//! The way to the backup helper of an installation that restores its backups.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use super::restoring::{Folders, locked};
use super::rotating::{backups, host::faults::Faults};
use ornis_clock::ManualClock;
use ornis_local_call::{CallError, Caller, Pieces};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// What happens in the world when the helper is asked for an operation of this name.
pub type Happens = Option<(&'static str, Box<dyn FnOnce() + Send>)>;

/// The way to the helper.
pub struct Helping {
    pub happens: Arc<Mutex<Happens>>,
    pub folders: Folders,
    pub helper: Arc<backups::Helper>,
    pub clock: ManualClock,
    pub faults: Faults,
    /// What it was asked.
    pub asked: Arc<Mutex<Vec<Value>>>,
}

impl Caller for Helping {
    fn call(&self, _: &[u8]) -> Result<Vec<u8>, CallError> {
        unreachable!("the helper serves with a stream")
    }

    fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        let message: Value = serde_json::from_slice(message).expect("JSON");
        locked(&self.asked).push(message.clone());
        let kind = &message["operation"]["kind"];
        if let Some((_, happens)) = locked(&self.happens).take_if(|(name, _)| *kind == *name) {
            happens();
        }
        let task = message["task"].as_str().expect("a task");
        let answer = || {
            let parts = (self.helper.as_ref(), &self.clock);
            let told = self.folders.answer(parts, (task, &message["operation"]), pieces);
            let (outcome, told) = told.map_or_else(|told| ("failed", told), |told| ("done", told));
            let mut answer = json!({ "version": 1, "outcome": outcome, "reason": null, "code": null, "item": null });
            for (key, value) in told.as_object().expect("an object") {
                answer[key] = value.clone();
            }
            if answer["outcome"] != "done" {
                locked(&self.asked).push(json!({ "operation": { "kind": answer.clone() } }));
            }
            Ok(answer.to_string().into_bytes())
        };
        self.faults.call(|| Err(CallError::Closed), answer)
    }
}
