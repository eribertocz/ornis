//! The keys of the backups, in the folder that only the system opens: `keys.json`, a contract (ARC-2.5) with its schema
//! and an example in `contract/`. The recovery key is never in it, only its public half (BKP-2.2).

use ornis_backup::{InstallationKey, Recipient, RecoveryKey, SigningKey};
use ornis_durable::{Disk, DocumentError, FileName, Version, read_document, replace_document};
use ornis_random::Randomness;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use zeroize::Zeroizing;

/// The file of the keys.
pub const KEYS_FILE: &str = "keys.json";

/// The public half of the recovery key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptRecovery {
    /// It.
    pub recipient: String,
    /// Whether a person confirmed that the key is kept: from then on it is not replaced.
    pub is_confirmed: bool,
}

/// The document of `keys.json`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptKeys {
    version: Version<1>,
    installation_key: Zeroizing<String>,
    signing_key: Zeroizing<String>,
    recovery: KeptRecovery,
}

/// The keys, read.
pub struct Keys {
    /// The one that opens the backups in this computer.
    pub installation: InstallationKey,
    /// The one that signs them.
    pub signing: SigningKey,
    /// The public half of the one that a person keeps.
    pub recovery: Recipient,
    /// Whether that person confirmed it.
    pub is_confirmed: bool,
}

/// The folder of the helper.
#[derive(Clone)]
pub struct Kept {
    disk: Arc<dyn Disk>,
}

fn file() -> Result<FileName, DocumentError> {
    FileName::new(KEYS_FILE).ok_or(DocumentError::Format)
}

impl Kept {
    /// The folder `disk`.
    pub fn new(disk: Arc<dyn Disk>) -> Self {
        Self { disk }
    }

    fn document(&self) -> Result<Option<KeptKeys>, DocumentError> {
        read_document(self.disk.as_ref(), &file()?)
    }

    /// The keys; `None` before the first ones are made.
    pub fn keys(&self) -> Result<Option<Keys>, DocumentError> {
        let Some(kept) = self.document()? else { return Ok(None) };
        let damaged = |_| DocumentError::Format;
        Ok(Some(Keys {
            installation: InstallationKey::parse(&kept.installation_key).map_err(damaged)?,
            signing: SigningKey::parse(&kept.signing_key).map_err(damaged)?,
            recovery: Recipient::parse(&kept.recovery.recipient).map_err(damaged)?,
            is_confirmed: kept.recovery.is_confirmed,
        }))
    }

    /// Make a recovery key, and with the first one the keys of the computer too. It is given once and kept nowhere.
    pub fn make(&self, randomness: &dyn Randomness) -> Result<RecoveryKey, DocumentError> {
        let recovery = RecoveryKey::generate();
        let (installation_key, signing_key) = match self.document()? {
            Some(kept) => (kept.installation_key, kept.signing_key),
            None => {
                let signing = SigningKey::draw(randomness).map_err(|_| DocumentError::Format)?;
                (InstallationKey::generate().expose(), signing.expose())
            }
        };
        self.write(&KeptKeys {
            version: Version,
            installation_key,
            signing_key,
            recovery: KeptRecovery {
                recipient: recovery.recipient().to_string(),
                is_confirmed: false,
            },
        })?;
        Ok(recovery)
    }

    /// Keep that a person confirmed the recovery key. Whether there is one.
    pub fn confirm(&self) -> Result<bool, DocumentError> {
        let Some(mut kept) = self.document()? else {
            return Ok(false);
        };
        if !kept.recovery.is_confirmed {
            kept.recovery.is_confirmed = true;
            self.write(&kept)?;
        }
        Ok(true)
    }

    fn write(&self, kept: &KeptKeys) -> Result<(), DocumentError> {
        replace_document(self.disk.as_ref(), &file()?, kept)
    }
}
