//! What `ornis-service-host` reads of the service that it runs: one file beside the programs,
//! written by the updater when it installs the row, so that nothing of a release sheet is ever part
//! of a unit or of a command line of the service manager.

use crate::layout::System;
use crate::name::ServiceName;
use ornis_durable::Version;
use ornis_release_sheet::{ReleaseSheet, TlsReload};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The version of the document.
pub const HOSTED_VERSION: u32 = 1;

/// The settings that a service receives as environment variables at each start (IDP-4.7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostedSettings {
    /// The file that `ornis` writes. The service does not start without it.
    pub file: PathBuf,
    /// The names that the file may have: with any other the service does not start.
    pub names: BTreeSet<String>,
    /// The ones that the updater gives, whatever the file says.
    pub own: BTreeMap<String, String>,
}

/// How a service takes a new certificate (DLV-6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NewCertificate {
    /// With a signal, and no connection in progress ends.
    Signal,
    /// Only when it starts.
    Restart,
}

impl NewCertificate {
    /// How the module of `sheet` takes one on `system`, which may have no signal for it.
    pub(crate) fn of(sheet: &ReleaseSheet, system: System) -> Option<Self> {
        match sheet.configuration()?.bindings.tls_reload {
            TlsReload::Signal if system == System::Linux => Some(Self::Signal),
            TlsReload::Signal | TlsReload::Restart => Some(Self::Restart),
            TlsReload::None => None,
        }
    }
}

/// The document of one service. It holds no secret: every account may read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hosted {
    /// The version of the document.
    pub version: Version<HOSTED_VERSION>,
    /// The name of the service.
    pub service: ServiceName,
    /// The name of the service in the hold (PRC-7.3); `null` for one that no task holds.
    pub held_as: Option<String>,
    /// The program that it runs.
    pub program: PathBuf,
    /// The arguments of the service.
    pub arguments: Vec<String>,
    /// The arguments with which the same program says that the service is ready (DLV-8.4).
    pub probe: Option<Vec<String>>,
    /// The arguments of the commands that the same account may run in place of the service while it
    /// is stopped, each by its name (PRC-1.1).
    pub commands: BTreeMap<String, Vec<String>>,
    /// Its settings, for one that takes them as environment variables; `null` for any other.
    pub settings: Option<HostedSettings>,
    /// The meaning of each exit code of the program, from its release sheet (DLV-7.6).
    pub exit_codes: BTreeMap<u8, String>,
    /// The service that must be ready, stopped or held before this one starts (PRC-2.4).
    pub after: Option<ServiceName>,
    /// How it takes a new certificate; `null` for one that has none.
    pub new_certificate: Option<NewCertificate>,
    /// The seconds that a clean stop may take (DLV-7.3).
    pub stop_seconds: u16,
    /// The memory limit, in bytes (PRC-6.1).
    pub memory_bytes: Option<u64>,
    /// The most processes that it has at a time, on Linux with their threads (PRC-6.2).
    pub most_processes: Option<u32>,
    /// The file of the hold (PRC-7.3).
    pub hold: PathBuf,
    /// The file of the permission (PRC-7.8).
    pub permission: PathBuf,
    /// The file of a pause (PRC-3.2).
    pub pause: PathBuf,
    /// The file that exists while the updater has not settled its own operation (PRC-5.5): a service
    /// that a task may hold does not start meanwhile, because its programs may be half replaced.
    pub unsettled: PathBuf,
    /// The folder of its logs (PRC-8.6).
    pub logs: PathBuf,
    /// The most bytes of its logs (PRC-8.1).
    pub log_bytes: u64,
}

impl Hosted {
    /// Make it the run of one command of the same program, with `arguments`: nobody waits for it, no
    /// task holds it and it has no probe (PRC-1.1).
    pub fn becomes_command(&mut self, arguments: Vec<String>) {
        self.arguments = arguments;
        self.held_as = None;
        self.probe = None;
        self.after = None;
        self.new_certificate = None;
    }

    /// The file that exists while the service runs and is ready. It holds the number of the process
    /// that wrote it, so that what an earlier run left is known.
    pub fn ready_mark(&self) -> PathBuf {
        self.logs.join(format!("{}.ready", self.service))
    }

    /// The file with the bytes of memory that the service uses, where only its own account may ask for
    /// them (Windows).
    pub fn memory_mark(&self) -> PathBuf {
        self.logs.join(format!("{}.memory", self.service))
    }
}
