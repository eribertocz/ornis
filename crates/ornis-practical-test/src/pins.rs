//! The pinned candidates of `spec/platform/practical-test.json` (PRT-3.1, PRT-3.2): the version,
//! the file of each platform with its SHA-256, the settings, the commands and the calls of the
//! administration interface.

use crate::candidate::CandidateName;
use crate::placeholders::fill;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// The pinned file, as the specification writes it.
pub const PINNED: &str = include_str!("../../../spec/platform/practical-test.json");

/// The pinned file.
#[derive(Clone, Debug, Deserialize)]
pub struct Pins {
    /// Every candidate.
    pub candidates: Vec<Pin>,
}

/// One pinned candidate.
#[derive(Clone, Debug, Deserialize)]
pub struct Pin {
    /// The name of the candidate.
    pub candidate: String,
    /// Its version.
    pub version: String,
    /// The file of each platform, as the candidate publishes it.
    pub files: Vec<PinnedFile>,
    /// The candidate's export command (M5), its arguments with `{file}`.
    #[serde(default)]
    pub export_command: Vec<String>,
    /// The candidate's import command (M5), its arguments with `{file}`.
    #[serde(default)]
    pub import_command: Vec<String>,
    /// The settings, with `{installation}`, `{state}` and `{credentials}`.
    pub environment: BTreeMap<String, String>,
    /// The administration interface (PRT-3.2).
    #[serde(default)]
    pub administration: Option<Administration>,
}

/// The file of one platform.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct PinnedFile {
    /// A platform of DLV-2.2, such as `linux-x86-64`.
    pub platform: String,
    /// The address of the file in the candidate's release.
    pub url: String,
    /// The SHA-256 of the file, lower-case hexadecimal.
    pub sha256: String,
}

impl PinnedFile {
    /// The file name of the address, the `<program>` of PRT-2.7.
    pub fn program_name(&self) -> &str {
        self.url.rsplit('/').next().unwrap_or(&self.url)
    }
}

/// The administration interface of a candidate.
#[derive(Clone, Debug, Deserialize)]
pub struct Administration {
    /// The base address, with `{installation}`.
    pub base: String,
    /// The header that carries the static administration key.
    pub key_header: String,
    /// Every call, by its name.
    pub calls: BTreeMap<String, Call>,
}

/// One call of the administration interface.
#[derive(Clone, Debug, Deserialize)]
pub struct Call {
    /// The method, such as `POST`.
    pub method: String,
    /// The path, with `{…}` placeholders.
    pub path: String,
    /// The media type of the body, `application/json` when absent.
    #[serde(default)]
    pub content_type: Option<String>,
    /// The body, with `{…}` placeholders in its strings.
    #[serde(default)]
    pub body: Option<Value>,
    /// The fields of the answer, each naming the placeholder it fills.
    #[serde(default)]
    pub answer: BTreeMap<String, String>,
    /// The link built from the answer (`one_time_link`).
    #[serde(default)]
    pub link: Option<String>,
}

/// Why the pinned file cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinsError;

impl Pins {
    /// The pinned file of the specification.
    pub fn pinned() -> Result<Self, PinsError> {
        Self::parse(PINNED)
    }

    /// The pinned candidates written in `text`.
    pub fn parse(text: &str) -> Result<Self, PinsError> {
        serde_json::from_str(text).map_err(|_| PinsError)
    }

    /// The pin of `candidate`.
    pub fn of(&self, candidate: CandidateName) -> Option<&Pin> {
        self.candidates.iter().find(|pin| pin.candidate == candidate.as_str())
    }
}

impl Pin {
    /// The file of `platform`, if the candidate publishes one.
    pub fn file_of(&self, platform: &str) -> Option<&PinnedFile> {
        self.files.iter().find(|file| file.platform == platform)
    }

    /// A call of the administration interface, by its name.
    pub fn call(&self, name: &str) -> Option<&Call> {
        self.administration.as_ref()?.calls.get(name)
    }
}

/// The platform of DLV-2.2 this program was built for.
pub const fn this_platform() -> &'static str {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x86-64"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "linux-arm64"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "macos-x86-64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "macos-arm64"
    } else if cfg!(all(windows, target_arch = "x86_64")) {
        "windows-x86-64"
    } else {
        "other"
    }
}

/// The settings of the candidate with `{installation}`, `{state}` and `{credentials}` replaced
/// (PRT-3.2).
pub fn settings(pin: &Pin, installation: &str, state: &str, credentials: &str) -> BTreeMap<String, String> {
    let values = BTreeMap::from([
        ("installation".to_owned(), installation.to_owned()),
        ("state".to_owned(), state.to_owned()),
        ("credentials".to_owned(), credentials.to_owned()),
    ]);
    pin.environment
        .iter()
        .map(|(name, value)| (name.clone(), fill(value, |name| values.get(name).cloned())))
        .collect()
}
