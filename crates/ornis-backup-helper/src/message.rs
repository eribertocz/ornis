//! The local call of the helper (ARC-1.3): what `ornis` may ask. The schemas are in `contract/`. An unknown version,
//! operation or field is refused.

use crate::kept::AllowedBy;
use ornis_durable::{Version, Wiped};
use ornis_local_call::CallerKind;
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Deserializer, Serialize, de};
use std::fmt;
use zeroize::Zeroizing;

/// The most bytes of a recovery key as a person types it.
const TYPED_LIMIT: usize = 1024;

/// A request.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// The version of the call.
    pub version: Version<1>,
    /// The identifier of the task that asks (ARC-4.1).
    #[serde(deserialize_with = "read_task")]
    pub task: TaskIdentifier,
    /// What is asked.
    pub operation: Ask,
}

/// What the helper does.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Ask {
    /// Say which keys there are, never one of them.
    Describe {},
    /// Make the recovery key, and give it this one time. Once a person confirmed the first one, another one waits beside it,
    /// and only as BKP-2.11 allows.
    MakeRecoveryKey {
        /// The recovery key in use; without it, an administrator of the computer has to allow the new one.
        recovery: Option<Typed>,
    },
    /// A person confirmed that the recovery key is kept (BKP-2.2): the one that waits, when there is one.
    ConfirmRecoveryKey {},
    /// Forget the recovery key that waits.
    ForgetRecoveryKey {},
    /// Of an administrator of the computer alone: allow one new recovery key (BKP-2.11).
    AllowNewRecoveryKey {},
    /// Make a new installation key and a new signing key, which wait (SEC-5.1). The same task makes them once.
    MakeComputerKeys {},
    /// A person said that the sheet of this check code is kept (BKP-2.6).
    KeepCheckCode {
        /// The check code.
        fingerprint: String,
    },
    /// Put the keys that wait in force, once the right backup that was made with them is kept.
    SettleComputerKeys {
        /// The instant of that backup.
        backup: String,
    },
    /// Say how many bytes a backup would have now, more or less (BKP-1.5).
    Measure {},
    /// Empty the exchange folder of a module, before its command writes there and after (PRC-5.9).
    Empty {
        /// Its name, or `provider`.
        module: String,
    },
    /// Copy the durable places of a stopped module to its exchange folder (DLV-10.7).
    Copy {
        /// Its name.
        module: String,
    },
    /// Make the backup, of what the exchange folders hold and of everything of `ornis`, and give it as a stream.
    Backup {
        /// The parts that nobody can read, when a person said that the archive goes on without them (BKP-5.13).
        #[serde(default)]
        without: Vec<String>,
    },
    /// Read the backup that comes as a stream, and check its signature and every checksum (BKP-3.1).
    Check {
        /// The recovery key, to prove that it still opens the backups (BKP-3.2); without it, that of the computer.
        recovery: Option<Typed>,
    },
    /// Read the backup that this same task checked again, and put the part of each module in its exchange folder.
    Open {
        /// The key of the check.
        recovery: Option<Typed>,
    },
    /// Empty every exchange folder.
    Clear {},
    /// Read the backup that comes as a stream, to restore it (BKP-5.1): its signature, every checksum and its row. Its manifest
    /// goes back as a stream, for the updater.
    CheckRestore {
        /// The recovery key; without it, that of the computer, or that of the file once the restore of this task began.
        recovery: Option<Typed>,
        /// The check code of the sheet.
        fingerprint: Option<String>,
    },
    /// Keep what the restore of this task needs to go on after a cut (BKP-5.7).
    BeginRestore {},
    /// Read the same backup again and put it in its place, but what stays as it is now (BKP-5.11).
    PutRestored {
        /// The files of the state of `ornis` that would stay and cannot be read.
        lost: Vec<String>,
    },
    /// Make the places of a module again, for what was restored of it.
    PlaceRestored {
        /// Its name, or `provider` once its command filled its new folder.
        module: String,
    },
    /// Bring back everything that the restore of this task changed.
    UndoRestore {},
    /// Forget what was before it: the services opened.
    SettleRestore {},
}

impl Ask {
    /// Its name in the log.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Describe {} => "describe",
            Self::MakeRecoveryKey { .. } => "make-recovery-key",
            Self::ConfirmRecoveryKey {} => "confirm-recovery-key",
            Self::ForgetRecoveryKey {} => "forget-recovery-key",
            Self::AllowNewRecoveryKey {} => "allow-new-recovery-key",
            Self::MakeComputerKeys {} => "make-computer-keys",
            Self::KeepCheckCode { .. } => "keep-check-code",
            Self::SettleComputerKeys { .. } => "settle-computer-keys",
            Self::Measure {} => "measure",
            Self::Empty { .. } => "empty",
            Self::Copy { .. } => "copy",
            Self::Backup { .. } => "backup",
            Self::Check { .. } => "check",
            Self::Open { .. } => "open",
            Self::Clear {} => "clear",
            Self::CheckRestore { .. } => "check-restore",
            Self::BeginRestore {} => "begin-restore",
            Self::PutRestored { .. } => "put-restored",
            Self::PlaceRestored { .. } => "place-restored",
            Self::UndoRestore {} => "undo-restore",
            Self::SettleRestore {} => "settle-restore",
        }
    }

    /// Whether `caller` may ask it: each of the two calls has its own list, and none is in both (BKP-2.11).
    pub const fn is_open_to(&self, caller: CallerKind) -> bool {
        matches!(self, Self::AllowNewRecoveryKey {}) == matches!(caller, CallerKind::Administrator)
    }
}

/// The recovery key that a person typed: never shown (PRI-6), and overwritten when it is dropped.
#[derive(Deserialize)]
#[serde(try_from = "Zeroizing<String>")]
pub struct Typed(Zeroizing<String>);

impl TryFrom<Zeroizing<String>> for Typed {
    type Error = &'static str;

    fn try_from(text: Zeroizing<String>) -> Result<Self, Self::Error> {
        // The error does not say what the text was.
        if text.len() > TYPED_LIMIT {
            Err("too long")
        } else {
            Ok(Self(text))
        }
    }
}

impl Typed {
    /// The key without spaces and in capitals, as it was given (BKP-5.1).
    pub fn text(&self) -> Zeroizing<String> {
        // It never grows: a text that did would leave a part of the key where it was before.
        let mut text = Zeroizing::new(String::with_capacity(self.0.len()));
        let letters = self.0.chars().filter(|letter| !letter.is_whitespace());
        letters.for_each(|letter| text.push(letter.to_ascii_uppercase()));
        text
    }
}

impl fmt::Debug for Typed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Typed")
    }
}

fn read_task<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TaskIdentifier, D::Error> {
    let text = String::deserialize(deserializer)?;
    TaskIdentifier::parse(&text).ok_or_else(|| de::Error::custom("not an identifier"))
}

/// The request of `message`, or `None` when it is not one: the answer to whoever wrote it says nothing more.
pub fn parse(message: &[u8]) -> Option<Request> {
    serde_json::from_slice(message).ok()
}

/// How a request ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It is done.
    Done,
    /// It is not one of the list, or a check refused it: nothing changed.
    Refused,
    /// Something failed in the middle.
    Failed,
}

/// What an answer says besides how it ended: only what was asked.
#[derive(Default, Serialize)]
pub struct Told {
    /// The SHA-256 of the public signing key, or of the one of the backup that was made: the check code of the sheet, which
    /// is no secret (BKP-2.6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    /// Whether a person confirmed the recovery key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_confirmed: Option<bool>,
    /// The check code of the signing key that waits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting_fingerprint: Option<String>,
    /// Whether a person said that its sheet is kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_sheet_kept: Option<bool>,
    /// The public half of the recovery key in use, or of the one of the backup that was made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipient: Option<String>,
    /// That of the recovery key that waits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting_recipient: Option<String>,
    /// Who allowed that one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_by: Option<AllowedBy>,
    /// Whether an administrator of the computer allows a new recovery key now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_allowed: Option<bool>,
    /// The recovery key, only in the answer to who asked to make it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_key: Option<Zeroizing<String>>,
    /// The bytes that a backup would have, or those of the files of the one that was made or checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    /// The instant of the backup that was made or checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instant: Option<String>,
    /// The modules of that backup whose part has something to verify.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modules: Option<Vec<String>>,
    /// Whether that backup has the state of the bundled provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_provider: Option<bool>,
    /// Whether there is an installation in this computer, over which it would be restored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_over: Option<bool>,
    /// The public key of who signed the backup to restore, and the signature of its manifest, both in hexadecimal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signer: Option<String>,
    /// That signature.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// What would have stayed as it is now and came from the backup, because it could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_backup: Option<Vec<String>>,
}

/// The answer to every request.
#[derive(Serialize)]
pub struct Answer {
    /// The version of the call.
    pub version: Version<1>,
    /// How it ended.
    pub outcome: Outcome,
    /// Why it did not: one word, for a program.
    pub reason: Option<&'static str>,
    /// The code of the registry, when it has one.
    pub code: Option<&'static str>,
    /// The file, the part or the module that is to blame, when it is known.
    pub item: Option<String>,
    /// What was asked.
    #[serde(flatten)]
    pub told: Told,
}

impl Answer {
    /// The answer that something ended so.
    pub fn new(outcome: Outcome) -> Self {
        Self {
            version: Version,
            outcome,
            reason: None,
            code: None,
            item: None,
            told: Told::default(),
        }
    }

    /// The answer as it travels.
    pub fn written(&self) -> Vec<u8> {
        // A structure of texts always has a JSON form.
        Wiped::json(self).map(Wiped::take).unwrap_or_default()
    }
}
