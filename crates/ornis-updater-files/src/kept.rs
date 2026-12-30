//! What the updater keeps, in a folder that only it writes (PRC-5.8, PRC-7.8). Each file is replaced
//! whole, and is on the disk when the call returns.

use crate::address::AddressRecord;
use ornis_durable::{Disk, DocumentError, FileName, Version, read_document, replace, replace_document};
use ornis_module::Hold;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The installed row (PRC-5.8, 1).
pub const INSTALLED_FILE: &str = "installed.json";
/// The operation that is not settled (PRC-5.8, 2).
pub const JOURNAL_FILE: &str = "journal.json";
/// The services opened for `ornis` only (PRC-7.8).
pub const PERMISSION_FILE: &str = "permission.json";
/// The renewal of the provider that is not settled.
pub const RENEWAL_FILE: &str = "renewal.json";
/// The highest table that it verified (PRC-5.8, 3).
pub const TABLE_FILE: &str = "compatibility.json";

/// What was done to the network (PRC-5.8, 4).
pub const ADDRESS_FILE: &str = "address.json";

/// The signing keys of the backups (PRC-5.8, 5).
pub const SIGNING_KEYS_FILE: &str = "signing-keys.json";

/// The document of `signing-keys.json`: the check code of every key that the backup helper made or restored. It is only added
/// to, so that a backup of any time says by itself whether this installation signed it (PRC-5.2, operation 3).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SigningKeys {
    /// The version of the document.
    pub version: Version<1>,
    /// The SHA-256 of each public key, in the order in which they were recorded.
    pub fingerprints: Vec<String>,
}

/// The versions of the trust material that it used last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trust {
    /// The version of the root.
    pub root: u64,
    /// The version of the timestamp.
    pub timestamp: u64,
}

/// The document of `installed.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Installed {
    /// The version of the document.
    pub version: Version<1>,
    /// The row whose programs are there.
    pub row: String,
    /// The one before.
    pub previous: Option<String>,
    /// The door of the installation.
    pub door: String,
    /// Whether the bundled provider is on.
    pub provider: bool,
    /// Whether the first start ended.
    pub complete: bool,
    /// The trust material used last; `null` before 0.4.0.
    pub trust: Option<Trust>,
}

/// The operations of the updater that have steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Task {
    /// The first row.
    Install,
    /// Operation 5.
    Uninstall,
}

/// The steps of an operation, by their identifiers, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Copy and verify the files.
    Verify,
    /// Unpack the programs.
    Programs,
    /// Make the accounts, the services, the folders and the secrets, and the stable path.
    Services,
    /// Remove everything.
    Remove,
}

/// The document of `journal.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    /// The version of the document.
    pub version: Version<1>,
    /// The identifier of the task.
    pub task: String,
    /// The operation.
    pub operation: Task,
    /// The row that was installed when it began.
    pub from: Option<String>,
    /// The rows that it passes through.
    pub path: Vec<String>,
    /// The row whose files it places, once it is known.
    pub row: Option<String>,
    /// The step that began last.
    pub step: Step,
    /// Whether only its end is left: before that it is undone, after that it is finished.
    pub committed: bool,
}

/// The document of `renewal.json`: the renewal of the folder of the provider that is not settled (PRC-5.2,
/// operation 11). It is apart from the journal, which keeps every service from starting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Renewal {
    /// The version of the document.
    pub version: Version<1>,
    /// The identifier of the task.
    pub task: String,
    /// Whether the provider answered from its new folder: before that it is undone, after that it is finished.
    pub committed: bool,
}

/// The folder of the updater.
#[derive(Clone)]
pub struct Kept {
    disk: Arc<dyn Disk>,
}

fn name(file: &str) -> Result<FileName, DocumentError> {
    FileName::new(file).ok_or(DocumentError::Format)
}

impl Kept {
    /// What is kept in `disk`.
    pub fn new(disk: Arc<dyn Disk>) -> Self {
        Self { disk }
    }

    fn read<T: DeserializeOwned>(&self, file: &str) -> Result<Option<T>, DocumentError> {
        read_document(self.disk.as_ref(), &name(file)?)
    }

    fn write<T: Serialize>(&self, file: &str, document: &T) -> Result<(), DocumentError> {
        replace_document(self.disk.as_ref(), &name(file)?, document)
    }

    fn remove(&self, file: &str) -> Result<(), DocumentError> {
        Ok(self.disk.remove(&name(file)?)?)
    }

    /// The installed row.
    pub fn installed(&self) -> Result<Option<Installed>, DocumentError> {
        self.read(INSTALLED_FILE)
    }

    /// Keep the installed row.
    pub fn write_installed(&self, installed: &Installed) -> Result<(), DocumentError> {
        self.write(INSTALLED_FILE, installed)
    }

    /// The operation that is not settled.
    pub fn journal(&self) -> Result<Option<Journal>, DocumentError> {
        self.read(JOURNAL_FILE)
    }

    /// Keep how far an operation is, before its next step.
    pub fn write_journal(&self, journal: &Journal) -> Result<(), DocumentError> {
        self.write(JOURNAL_FILE, journal)
    }

    /// The operation is settled.
    pub fn remove_journal(&self) -> Result<(), DocumentError> {
        self.remove(JOURNAL_FILE)
    }

    /// The renewal of the provider that is not settled.
    pub fn renewal(&self) -> Result<Option<Renewal>, DocumentError> {
        self.read(RENEWAL_FILE)
    }

    /// Keep how far it is.
    pub fn write_renewal(&self, renewal: &Renewal) -> Result<(), DocumentError> {
        self.write(RENEWAL_FILE, renewal)
    }

    /// It is settled.
    pub fn remove_renewal(&self) -> Result<(), DocumentError> {
        self.remove(RENEWAL_FILE)
    }

    /// Whether no operation is left in the middle. What cannot be read counts as one.
    pub fn is_settled(&self) -> bool {
        matches!((self.journal(), self.renewal()), (Ok(None), Ok(None)))
    }

    /// Open the services of `permission` for `ornis` only.
    pub fn write_permission(&self, permission: &Hold) -> Result<(), DocumentError> {
        self.write(PERMISSION_FILE, permission)
    }

    /// End that.
    pub fn remove_permission(&self) -> Result<(), DocumentError> {
        self.remove(PERMISSION_FILE)
    }

    /// The signing keys that were recorded; none before the first one.
    pub fn signing_keys(&self) -> Result<Vec<String>, DocumentError> {
        let keys: Option<SigningKeys> = self.read(SIGNING_KEYS_FILE)?;
        Ok(keys.unwrap_or_default().fingerprints)
    }

    /// Record the signing key of this `fingerprint`. Again, it changes nothing.
    pub fn record_signing_key(&self, fingerprint: &str) -> Result<(), DocumentError> {
        let mut keys: SigningKeys = self.read(SIGNING_KEYS_FILE)?.unwrap_or_default();
        if keys.fingerprints.iter().any(|known| known == fingerprint) {
            return Ok(());
        }
        keys.fingerprints.push(fingerprint.to_owned());
        self.write(SIGNING_KEYS_FILE, &keys)
    }

    /// What was done to the network.
    pub fn address(&self) -> Result<Option<AddressRecord>, DocumentError> {
        self.read(ADDRESS_FILE)
    }

    /// Keep what is done to the network, before it is done.
    pub fn write_address(&self, address: &AddressRecord) -> Result<(), DocumentError> {
        self.write(ADDRESS_FILE, address)
    }

    /// Nothing of the network is left.
    pub fn remove_address(&self) -> Result<(), DocumentError> {
        self.remove(ADDRESS_FILE)
    }

    /// The exact bytes of the highest table that it verified.
    pub fn table(&self) -> Result<Option<Vec<u8>>, DocumentError> {
        Ok(self.disk.read(&name(TABLE_FILE)?)?)
    }

    /// Keep a table, with its exact bytes.
    pub fn write_table(&self, bytes: &[u8]) -> Result<(), DocumentError> {
        Ok(replace(self.disk.as_ref(), &name(TABLE_FILE)?, bytes)?)
    }

    /// Delete everything but the journal, the lines of the updater included: its folder is then empty
    /// once the journal goes.
    pub fn forget(&self) -> Result<(), DocumentError> {
        for (file, _) in self.disk.files()? {
            if file.as_str() != JOURNAL_FILE {
                self.disk.remove(&file)?;
            }
        }
        Ok(())
    }
}
