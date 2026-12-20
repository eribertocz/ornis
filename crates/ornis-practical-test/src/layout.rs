//! Where the program keeps its data (PRT-2.4, PRT-2.7).

use crate::candidate::CandidateName;
use std::path::{Path, PathBuf};

/// The system the folders are laid out for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    /// Linux, and every system that is not Windows.
    Linux,
    /// Windows.
    Windows,
}

impl System {
    /// This system.
    pub const fn current() -> Self {
        if cfg!(windows) { Self::Windows } else { Self::Linux }
    }
}

/// The folder of the data on Linux (PRT-2.4).
pub const LINUX_DATA: &str = "/var/lib/ornis-practical-test";
/// The folder of the data under `%ProgramData%` on Windows (PRT-2.4).
pub const WINDOWS_DATA_NAME: &str = "ornis-practical-test";

/// The file names of the credentials of the candidate: the leaf and the intermediate, the leaf's
/// key, and the two secrets of PRT-3.2, as `{credentials}` of the pinned settings names them.
pub const LEAF_FILE: &str = "leaf.pem";
/// The key of the leaf of the candidate.
pub const LEAF_KEY_FILE: &str = "leaf-key.pem";
/// The encryption key of the candidate (PRT-3.2).
pub const ENCRYPTION_KEY_FILE: &str = "encryption-key";
/// The static administration key of the candidate (PRT-3.2).
pub const ADMINISTRATION_KEY_FILE: &str = "static-api-key";
/// Every credential, in the order they are handed to the candidate.
pub const CREDENTIAL_FILES: [&str; 4] = [LEAF_FILE, LEAF_KEY_FILE, ENCRYPTION_KEY_FILE, ADMINISTRATION_KEY_FILE];

/// The folders and files of the data of one candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    system: System,
    data: PathBuf,
    candidate: CandidateName,
}

impl Layout {
    /// The layout under `data` for `candidate` on `system`.
    pub const fn new(system: System, data: PathBuf, candidate: CandidateName) -> Self {
        Self {
            system,
            data,
            candidate,
        }
    }

    /// `<data>`.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// `<data>/authority/`, the intermediate, its key and the installation it was made for.
    pub fn authority(&self) -> PathBuf {
        self.data.join("authority")
    }

    /// `<data>/<candidate>`.
    pub fn candidate_folder(&self) -> PathBuf {
        self.data.join(self.candidate.as_str())
    }

    /// `<files>`: `<data>\<candidate>` on Windows, `<data>/<candidate>/files` elsewhere.
    pub fn files(&self) -> PathBuf {
        match self.system {
            System::Windows => self.candidate_folder(),
            System::Linux => self.candidate_folder().join("files"),
        }
    }

    /// The folder where the leaf, its key and the secrets are written: `<files>` on Linux,
    /// `<data>\<candidate>\credentials` on Windows.
    pub fn credentials(&self) -> PathBuf {
        match self.system {
            System::Windows => self.candidate_folder().join("credentials"),
            System::Linux => self.files(),
        }
    }

    /// The candidate's downloaded program, `<files>/<program>`.
    pub fn program(&self, program: &str) -> PathBuf {
        self.files().join(program)
    }

    /// The state of the candidate on Windows, `<data>\<candidate>\state` (PRT-2.7).
    pub fn windows_state(&self) -> PathBuf {
        self.candidate_folder().join("state")
    }

    /// The copy of this program the Windows service runs (PRT-2.7).
    pub fn host_copy(&self) -> PathBuf {
        self.candidate_folder().join("ornis-practical-test.exe")
    }

    /// The file that records the process of a running `start`, so that `stop` ends it.
    pub fn running(&self) -> PathBuf {
        self.data.join("running")
    }
}

/// `<data>` on this system: `%ProgramData%\ornis-practical-test` on Windows,
/// `/var/lib/ornis-practical-test` elsewhere (PRT-2.4).
pub fn data_folder(system: System, program_data: Option<PathBuf>) -> PathBuf {
    match system {
        System::Windows => program_data
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
            .join(WINDOWS_DATA_NAME),
        System::Linux => PathBuf::from(LINUX_DATA),
    }
}

/// The state folder of the candidate on Linux, its `StateDirectory` (PRT-2.7).
pub fn linux_state(candidate: CandidateName) -> String {
    format!("/var/lib/{}", candidate.service_name())
}

/// The folder of the credentials of a Linux unit (`LoadCredential=`, PRT-2.7).
pub fn linux_credentials(unit: &str) -> String {
    format!("/run/credentials/{unit}.service")
}
