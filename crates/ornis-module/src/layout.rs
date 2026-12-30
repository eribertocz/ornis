//! The folders of the office door (PRC-5.9): the only place that names them.

use crate::name::{Owner, ServiceName};
use ornis_findings::Version;
use std::path::{Path, PathBuf};

/// The system whose names the folders have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    /// Linux.
    Linux,
    /// Windows.
    Windows,
}

/// Where everything of an installation is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    system: System,
    programs: PathBuf,
    configuration: PathBuf,
    data: PathBuf,
    logs: PathBuf,
    call: PathBuf,
    issuing_calls: [PathBuf; 2],
    backup_call: PathBuf,
    backup_administrator_call: PathBuf,
}

impl Layout {
    /// The folders of Linux under `root`, which is `/` but in a test.
    pub fn linux(root: &Path) -> Self {
        Self {
            system: System::Linux,
            programs: root.join("opt/ornis/programs"),
            configuration: root.join("etc/ornis"),
            data: root.join("var/lib/ornis"),
            logs: root.join("var/log/ornis"),
            call: root.join("run/ornis-updater/call"),
            issuing_calls: ["ornis", "updater"].map(|asker| root.join("run/ornis-issuing-helper").join(asker)),
            backup_call: root.join("run/ornis-backup-helper/call"),
            backup_administrator_call: root.join("run/ornis-backup-helper/administrator"),
        }
    }

    /// The folders of Windows, under the folder that the system states for programs and the one
    /// that it states for shared data.
    pub fn windows(programs: &Path, data: &Path) -> Self {
        let data = data.join("Ornis");
        Self {
            system: System::Windows,
            programs: programs.join("Ornis").join("programs"),
            configuration: data.join("configuration"),
            logs: data.join("logs"),
            data,
            call: PathBuf::from(r"\\.\pipe\ornis-updater"),
            issuing_calls: [
                r"\\.\pipe\ornis-issuing-helper-ornis".into(),
                r"\\.\pipe\ornis-issuing-helper-updater".into(),
            ],
            backup_call: r"\\.\pipe\ornis-backup-helper".into(),
            backup_administrator_call: r"\\.\pipe\ornis-backup-helper-administrator".into(),
        }
    }

    /// The system.
    pub const fn system(&self) -> System {
        self.system
    }

    /// The folder of the rows.
    pub fn programs(&self) -> &Path {
        &self.programs
    }

    /// The folder that holds that of the rows.
    pub fn programs_parent(&self) -> PathBuf {
        self.programs.parent().unwrap_or(&self.programs).to_owned()
    }

    /// The file with the address of the console, which everybody reads: the icon opens it (PRC-3.1).
    pub fn console(&self) -> PathBuf {
        self.programs_parent().join("console.json")
    }

    /// The folder of the programs of `row`.
    pub fn row(&self, row: &Version) -> PathBuf {
        self.programs.join(row.as_str())
    }

    /// The stable path of the programs of the installed row.
    pub fn current(&self) -> PathBuf {
        self.programs.join("current")
    }

    /// The stable path of the program `name` of `owner`, written without `.exe`.
    pub fn program(&self, owner: Owner, name: &str) -> PathBuf {
        let file = match self.system {
            System::Linux => name.to_owned(),
            System::Windows => format!("{name}.exe"),
        };
        self.current().join(owner.as_str()).join(file)
    }

    /// The stable path of what the service host reads of `service`, beside the programs.
    pub fn hosted(&self, service: &ServiceName) -> PathBuf {
        self.current().join("services").join(format!("{service}.json"))
    }

    /// The folder of every configuration.
    pub fn configurations(&self) -> &Path {
        &self.configuration
    }

    /// The folder of the configuration of `owner`.
    pub fn configuration(&self, owner: Owner) -> PathBuf {
        self.configuration.join(owner.as_str())
    }

    /// The file `{configuration}` of `owner`.
    pub fn configuration_file(&self, owner: Owner) -> PathBuf {
        self.configuration(owner).join(format!("{}.toml", owner.as_str()))
    }

    /// The folder that holds the state, the secrets, the staging folder and that of the updater.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// The folder of the state of everyone.
    pub fn states(&self) -> PathBuf {
        self.data.join("state")
    }

    /// The state of `owner`: that of `ornis`, or the folder of the places of a module.
    pub fn state(&self, owner: Owner) -> PathBuf {
        self.states().join(owner.as_str())
    }

    /// The folder of the secrets of everyone.
    pub fn all_secrets(&self) -> PathBuf {
        self.data.join("secrets")
    }

    /// The folder of the secrets of `owner`.
    pub fn secrets(&self, owner: Owner) -> PathBuf {
        self.all_secrets().join(owner.as_str())
    }

    /// The folder of the logs of everyone.
    pub fn all_logs(&self) -> &Path {
        &self.logs
    }

    /// The folder of the logs of `owner`.
    pub fn logs(&self, owner: Owner) -> PathBuf {
        self.logs.join(owner.as_str())
    }

    /// The folder that a command of `owner` receives as `{destination}` or `{source}` (DLV-5.6).
    pub fn exchange(&self, owner: Owner) -> PathBuf {
        self.exchanges().join(owner.as_str())
    }

    /// The folder of the exchange folders.
    pub fn exchanges(&self) -> PathBuf {
        self.data.join("exchange")
    }

    /// The folder where `ornis` leaves the files of a row.
    pub fn staging(&self) -> PathBuf {
        self.data.join("staging")
    }

    /// The folder that only the updater writes.
    pub fn updater(&self) -> PathBuf {
        self.data.join("updater")
    }

    /// The address of the local call of the updater: a socket on Linux, a pipe on Windows.
    pub fn call(&self) -> &Path {
        &self.call
    }

    /// The address of a local call of the issuing helper (PRC-5.9): that of `ornis`, or else that of the
    /// updater.
    pub fn issuing_call(&self, is_of_ornis: bool) -> &Path {
        &self.issuing_calls[usize::from(!is_of_ornis)]
    }

    /// The address of the local call of the backup helper, which is of `ornis` alone.
    pub fn backup_call(&self) -> &Path {
        &self.backup_call
    }

    /// The call of the backup helper that only an administrator of the computer opens (BKP-2.11).
    pub fn backup_administrator_call(&self) -> &Path {
        &self.backup_administrator_call
    }
}
