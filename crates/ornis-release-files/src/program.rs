//! The names of programs (DLV-3.6).

use crate::platform::{Platform, System};
use ornis_findings::Deliverer;

/// The ending of a program on Windows.
const WINDOWS_ENDING: &str = ".exe";

/// The name of a program: `<module>` or `<module>-<suffix>`, without `.exe`, where `<module>` may
/// be `ornis` (DLV-3.6, DLV-14.16). The
/// suffix is one or more groups of lower-case letters and digits joined by `-`, as the schema
/// of the release sheet writes it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProgramName {
    module: Deliverer,
    name: String,
}

impl ProgramName {
    /// The program name of this text, or `None` when it is not a name of DLV-3.6.
    pub fn parse(text: &str) -> Option<Self> {
        let module = Deliverer::ALL.into_iter().find(|module| {
            text.strip_prefix(module.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.strip_prefix('-').is_some_and(is_suffix))
        })?;
        Some(Self {
            module,
            name: text.to_owned(),
        })
    }

    /// The program of a file name inside an archive of this platform: the name itself, with
    /// `.exe` on Windows and only there.
    pub fn from_file_name(file_name: &str, platform: Platform) -> Option<Self> {
        match platform.system() {
            System::Windows => Self::parse(file_name.strip_suffix(WINDOWS_ENDING)?),
            System::Linux | System::Macos => Self::parse(file_name),
        }
    }

    /// The module the program belongs to, or `ornis`.
    pub fn module(&self) -> Deliverer {
        self.module
    }

    /// The name, for example `accipiter-worker`.
    pub fn as_str(&self) -> &str {
        &self.name
    }

    /// The file name of the program on a platform: with `.exe` on Windows (DLV-3.6).
    pub fn file_name(&self, platform: Platform) -> String {
        match platform.system() {
            System::Windows => format!("{}{WINDOWS_ENDING}", self.name),
            System::Linux | System::Macos => self.name.clone(),
        }
    }
}

fn is_suffix(text: &str) -> bool {
    text.split('-').all(|group| {
        !group.is_empty()
            && group
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}
