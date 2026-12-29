//! The keys of the backups, in the folder that only the system opens: `keys.json`, a contract (ARC-2.5) with its schema
//! and an example in `contract/`. The recovery key is never in it, only its public half (BKP-2.2).

use crate::restore_kept::BeforeFolder;
use ornis_backup::{BackupError, InstallationKey, Recipient, Signer, SigningKey};
use ornis_durable::{Disk, DocumentError, FileName, Version, read_document, replace, replace_document};
use serde::de::DeserializeOwned;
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

impl KeptKeys {
    /// Who signs with any of them: the keys that a backup brings say who may have signed it.
    pub(crate) fn signers(&self) -> Vec<Signer> {
        let waiting = self.waiting.as_ref().and_then(|waiting| waiting.signing.as_ref());
        let waiting = waiting.map(|waiting| &waiting.key);
        let keys = waiting.into_iter().chain([&self.signing_key]);
        keys.filter_map(|key| SigningKey::parse(key).ok())
            .map(|key| key.signer())
            .collect()
    }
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
    pub(crate) before: BeforeFolder,
    /// Two calls may change the keys, `ornis` and an administrator: one after the other.
    turn: Arc<Mutex<()>>,
}

fn named(name: &str) -> Result<FileName, DocumentError> {
    FileName::new(name).ok_or(DocumentError::Format)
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
    /// The folder `disk`, with `before` in it while a restore goes on.
    pub fn new(disk: Arc<dyn Disk>, before: BeforeFolder) -> Self {
        Self {
            disk,
            before,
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
        self.read_beside(KEYS_FILE)
    }

    /// The document `name` of the folder of the helper.
    pub(crate) fn read_beside<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, DocumentError> {
        read_document(self.disk.as_ref(), &named(name)?)
    }

    pub(crate) fn write_beside<T: Serialize>(&self, name: &str, document: &T) -> Result<(), DocumentError> {
        replace_document(self.disk.as_ref(), &named(name)?, document)
    }

    pub(crate) fn remove_beside(&self, name: &str) -> Result<(), DocumentError> {
        Ok(self.disk.remove(&named(name)?)?)
    }

    /// The exact bytes of the keys, for a restore that may still be undone.
    pub(crate) fn bytes(&self) -> Result<Option<Zeroizing<Vec<u8>>>, DocumentError> {
        Ok(self.disk.read(&named(KEYS_FILE)?)?.map(Zeroizing::new))
    }

    /// Put `bytes`, which are the keys of a backup, in the place of those that are there; `None` deletes them.
    pub(crate) fn put(&self, bytes: Option<&[u8]>) -> Result<(), DocumentError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(bytes) = bytes else {
            return self.remove_beside(KEYS_FILE);
        };
        Ok(replace(self.disk.as_ref(), &named(KEYS_FILE)?, bytes)?)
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
        self.write_beside(KEYS_FILE, kept)
    }
}
