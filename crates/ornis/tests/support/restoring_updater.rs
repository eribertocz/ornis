//! The way to the updater of an installation that restores its backups.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use super::restoring::{Folders, all};
use super::rotating::{self, host::faults::Faults};
use ornis::identity::ProviderHost;
use ornis_backup::Signer;
use ornis_local_call::{CallError, Caller, Pieces};
use serde_json::{Value, json};

/// The way to the updater: the one of a rotation, and what a restore asks besides.
pub struct Updating {
    pub folders: Folders,
    pub rotating: rotating::Updating,
    pub faults: Faults,
}

impl Caller for Updating {
    fn call(&self, _: &[u8]) -> Result<Vec<u8>, CallError> {
        unreachable!("the updater serves with a stream")
    }

    fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        let read: Value = serde_json::from_slice(message).expect("JSON");
        let operation = &read["operation"];
        let done = || {
            Ok(json!({ "version": 1, "outcome": "done", "reason": null, "code": null, "address": null, "certificate": null, "refused_by_others": null }).to_string().into_bytes())
        };
        match operation["kind"].as_str().expect("a kind") {
            "restore-row" => self.faults.call(
                || Err(CallError::Closed),
                || {
                    let manifest = all(pieces).expect("the manifest");
                    let signer = Signer::parse(operation["signer"].as_str().expect("a key")).expect("a key");
                    let digits = operation["signature"].as_str().expect("a signature").as_bytes();
                    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).expect("digits"), 16);
                    let signature: Vec<u8> = digits.chunks(2).map(|pair| byte(pair).expect("a byte")).collect();
                    assert!(signer.has_signed(&manifest, &signature));
                    assert_eq!(operation["fingerprint"], signer.fingerprint().to_hex());
                    done()
                },
            ),
            "provider" => self.faults.call(
                || Err(CallError::Closed),
                || {
                    if operation["on"] == true {
                        std::fs::write(&self.folders.settings, "{}").expect("written");
                    } else {
                        std::fs::remove_file(&self.folders.settings).expect("removed");
                    }
                    done()
                },
            ),
            // Its service is the one that its host has.
            "service" if operation["service"] == "ornis-provider" => {
                assert_eq!(operation["action"], "stop");
                let stopped = self.folders.host.stop(rotating::first_task());
                stopped.map_err(|_| CallError::Closed)?;
                done()
            }
            _ => {
                let answer = self.rotating.call(message)?;
                let ended: Value = serde_json::from_slice(&answer).expect("JSON");
                if operation["action"] == "start" && ended["outcome"] == "done" {
                    self.folders
                        .after_command(operation["service"].as_str().expect("a name"));
                }
                Ok(answer)
            }
        }
    }
}
