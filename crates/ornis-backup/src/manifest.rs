//! `manifest.json` (BKP-2.1): what is in a backup, and nothing more than its fields. Its schema is in `contract/`.

use crate::instant::BackupInstant;
use crate::names::Names;
use ornis_findings::Version;
use ornis_release_files::{Platform, Sha256};
use serde::{Deserialize, Serialize};

/// The version of the format; another is refused.
pub const MANIFEST_VERSION: u32 = 1;
/// The manifest, after every part.
pub const MANIFEST_FILE: &str = "manifest.json";
/// Its signature, the last file.
pub const SIGNATURE_FILE: &str = "manifest.sig";

/// The part with the configuration and the state of `ornis`.
pub const ORNIS: &str = "ornis";
/// The part with its record (ADM-6).
pub const RECORD: &str = "record";
/// The part with the root of the local authority and its sealed key (NET-2.9).
pub const AUTHORITY: &str = "authority";
/// The part with the secrets.
pub const SECRETS: &str = "secrets";
/// The part with the state of the bundled provider.
pub const PROVIDER: &str = "provider";
/// The parts that are of no module, in the order of the tar. All are there, also an empty one.
pub(crate) const OWN: [&str; 5] = [ORNIS, RECORD, AUTHORITY, SECRETS, PROVIDER];
/// Those of them that a partial archive may not have (BKP-5.13).
const LEFT_OUT: [&str; 2] = [AUTHORITY, PROVIDER];

/// Whether the parts of `names` that are not of a module come first and in their order, each that has to be there among them;
/// while the archive `is_open`, more may come.
pub(crate) fn are_in_order(names: &[&str], is_open: bool) -> bool {
    let mut left = names.iter().peekable();
    let is_next = |own: &&str| {
        let is_it = left.next_if_eq(&own).is_some();
        is_it || LEFT_OUT.contains(own) || (is_open && left.peek().is_none())
    };
    OWN.iter().all(is_next) && left.all(|name| !OWN.contains(name))
}

/// How the state in a part was copied (DLV-10.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// By the commands of the module.
    Commands,
    /// By copying its places while it was stopped.
    StoppedCopy,
    /// By no method of a module: a part of `ornis`, or a module without a durable place.
    None,
}

/// One file of a part, or one empty folder, whose path ends in `/`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    /// Its path in the folder of its part, with `/`.
    pub path: String,
    /// Its size.
    pub bytes: u64,
    /// Its checksum.
    #[serde(with = "checksum")]
    pub sha256: Sha256,
}

/// One folder of the backup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// One of the names of `ornis`, or that of a module.
    pub name: String,
    /// The version of what it holds.
    #[serde(with = "version")]
    pub version: Version,
    /// How it was copied.
    pub method: Method,
    /// Every file, by its path in byte order.
    pub files: Vec<FileEntry>,
}

/// The manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// [`MANIFEST_VERSION`].
    pub manifest: u32,
    /// The name of the installation.
    pub installation: String,
    /// The one instant of everything.
    pub instant: BackupInstant,
    /// The release of `ornis` that identifies the row.
    #[serde(with = "version")]
    pub row: Version,
    /// Where it was made.
    #[serde(with = "platform")]
    pub platform: Platform,
    /// The parts, in the order of the tar.
    pub parts: Vec<Part>,
}

/// Whether `name` may be the name of a part: that of a folder of the tar.
pub(crate) fn is_a_part(name: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    (1..=64).contains(&name.len()) && name.bytes().all(allowed) && Names::default().add(name).is_ok()
}

impl Part {
    /// Whether its files are in byte order, travel, and the empty folders are empty.
    fn is_right(&self) -> bool {
        let mut names = Names::default();
        let is_ordered = self.files.windows(2).all(|two| two[0].path < two[1].path);
        let is_right = |file: &FileEntry| match file.path.strip_suffix('/') {
            Some(folder) => file.bytes == 0 && file.sha256 == Sha256::of(&[]) && names.add(folder).is_ok(),
            None => names.add(&file.path).is_ok(),
        };
        is_a_part(&self.name) && is_ordered && self.files.iter().all(is_right)
    }
}

impl Manifest {
    /// The manifest of exactly `bytes`; `None` when it is not one of this format.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let read: Self = serde_json::from_slice(bytes).ok()?;
        read.is_right().then_some(read)
    }

    fn is_right(&self) -> bool {
        let names: Vec<&str> = self.parts.iter().map(|part| part.name.as_str()).collect();
        let is_once = |name: &&str| names.iter().filter(|known| known == &name).count() == 1;
        self.manifest == MANIFEST_VERSION
            && are_in_order(&names, false)
            && names.iter().all(is_once)
            && self.parts.iter().all(Part::is_right)
    }

    /// The part `name`.
    pub fn part(&self, name: &str) -> Option<&Part> {
        self.parts.iter().find(|part| part.name == name)
    }

    /// The bytes of the files of every part.
    pub fn bytes(&self) -> u64 {
        let files = self.parts.iter().flat_map(|part| &part.files);
        files.fold(0, |sum, file| sum.saturating_add(file.bytes))
    }
}

/// A member that is written as a text and read by a function of its type.
macro_rules! as_text {
    ($module:ident, $kind:ty, $written:expr, $read:expr) => {
        mod $module {
            use super::*;
            use serde::{Deserializer, Serializer, de::Error};

            pub(super) fn serialize<S: Serializer>(value: &$kind, serializer: S) -> Result<S::Ok, S::Error> {
                let written: fn(&$kind) -> String = $written;
                serializer.serialize_str(&written(value))
            }

            pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<$kind, D::Error> {
                let text = String::deserialize(deserializer)?;
                let read: fn(&str) -> Option<$kind> = $read;
                read(&text).ok_or_else(|| D::Error::custom(concat!("not a ", stringify!($module))))
            }
        }
    };
}

as_text!(checksum, Sha256, Sha256::to_hex, Sha256::from_lower_hex);
as_text!(version, Version, |version| version.as_str().to_owned(), Version::parse);
as_text!(
    platform,
    Platform,
    |platform| platform.as_str().to_owned(),
    Platform::parse
);
