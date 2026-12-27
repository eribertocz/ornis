//! The keys of the backups, in the folder that only the system opens: `keys.json`, a contract (ARC-2.5) with its schema
//! and an example in `contract/`. The recovery key is never in it, only its public half (BKP-2.2).

use ornis_backup::{BackupError, InstallationKey, Recipient, SigningKey};
use ornis_durable::{Disk, DocumentError, FileName, Version, read_document, replace_document};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use zeroize::Zeroizing;

/// The file of the keys.
pub const KEYS_FILE: &str = "keys.json";

/// The public half of the recovery key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptRecovery {
    /// It.
    pub recipient: String,
    /// Whether a person confirmed that the key is kept: from then on only BKP-2.11 replaces it.
    pub is_confirmed: bool,
}

/// Which of the two of BKP-2.11 allowed a new recovery key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AllowedBy {
    /// Who has the key in use.
    Key,
    /// An administrator of the computer.
    Administrator,
}

/// The recovery key that waits until a person confirms it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitingRecovery {
    /// Its public half.
    pub recipient: String,
    /// Who allowed it.
    pub allowed_by: AllowedBy,
}

/// A key of the computer that waits for the next good backup (BKP-2.6).
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitingKey {
    /// It.
    pub key: Zeroizing<String>,
    /// Whether the next backup is made with it: that of the signature, once a person said that its sheet is kept.
    pub is_used: bool,
    /// The instants of the backups made with it that the helper checked, whole. One that `ornis` did not keep proves nothing.
    pub proved_by: Vec<String>,
}

/// The two keys that a rotation made, each until it takes its place.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitingKeys {
    /// The task that made them, which never makes them twice.
    pub task: String,
    /// The installation key.
    #[serde(deserialize_with = "Option::deserialize")]
    pub installation: Option<WaitingKey>,
    /// The signing key.
    #[serde(deserialize_with = "Option::deserialize")]
    pub signing: Option<WaitingKey>,
}

/// The document of `keys.json`.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptKeys {
    pub(crate) version: Version<1>,
    pub(crate) installation_key: Zeroizing<String>,
    pub(crate) signing_key: Zeroizing<String>,
    pub(crate) recovery: KeptRecovery,
    #[serde(deserialize_with = "Option::deserialize")]
    pub(crate) waiting: Option<WaitingKeys>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub(crate) waiting_recovery: Option<WaitingRecovery>,
    /// Until when an administrator of the computer allows one new recovery key.
    #[serde(deserialize_with = "Option::deserialize")]
    pub(crate) allowed_until: Option<String>,
}

/// The keys, read.
pub struct Keys {
    /// The ones that open the backups in this computer, that of the next backup first.
    pub installations: Vec<InstallationKey>,
    /// The ones that sign them, that of the next backup first.
    pub signings: Vec<SigningKey>,
    /// The public half of the one that a person keeps.
    pub recovery: Recipient,
    /// Whether that person confirmed it.
    pub is_confirmed: bool,
}

/// The folder of the helper.
#[derive(Clone)]
pub struct Kept {
    disk: Arc<dyn Disk>,
    /// Two calls may change the keys, `ornis` and an administrator: one after the other.
    turn: Arc<Mutex<()>>,
}

fn file() -> Result<FileName, DocumentError> {
    FileName::new(KEYS_FILE).ok_or(DocumentError::Format)
}

/// The key that waits, when the next backup is made with it, and then the one in use.
fn in_order<Key>(
    waiting: Option<&WaitingKey>,
    in_use: &str,
    parse: impl Fn(&str) -> Result<Key, BackupError>,
) -> Result<Vec<Key>, DocumentError> {
    let waiting = waiting
        .filter(|waiting| waiting.is_used)
        .map(|waiting| waiting.key.as_str());
    let keys = waiting.into_iter().chain([in_use]).map(parse);
    keys.collect::<Result<_, _>>().map_err(|_| DocumentError::Format)
}

impl Kept {
    /// The folder `disk`.
    pub fn new(disk: Arc<dyn Disk>) -> Self {
        Self {
            disk,
            turn: Arc::default(),
        }
    }

    /// The document, and the right to change it until the guard is dropped.
    pub(crate) fn to_change(&self) -> Result<(MutexGuard<'_, ()>, Option<KeptKeys>), DocumentError> {
        let turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        Ok((turn, self.document()?))
    }

    /// The document as it is; `None` before the first keys are made.
    pub(crate) fn document(&self) -> Result<Option<KeptKeys>, DocumentError> {
        read_document(self.disk.as_ref(), &file()?)
    }

    /// The keys; `None` before the first ones are made.
    pub fn keys(&self) -> Result<Option<Keys>, DocumentError> {
        let Some(kept) = self.document()? else { return Ok(None) };
        let waiting = kept.waiting.as_ref();
        let installation = waiting.and_then(|waiting| waiting.installation.as_ref());
        let signing = waiting.and_then(|waiting| waiting.signing.as_ref());
        Ok(Some(Keys {
            installations: in_order(installation, &kept.installation_key, InstallationKey::parse)?,
            signings: in_order(signing, &kept.signing_key, SigningKey::parse)?,
            recovery: Recipient::parse(&kept.recovery.recipient).map_err(|_| DocumentError::Format)?,
            is_confirmed: kept.recovery.is_confirmed,
        }))
    }

    pub(crate) fn write(&self, kept: &KeptKeys) -> Result<(), DocumentError> {
        replace_document(self.disk.as_ref(), &file()?, kept)
    }
}
