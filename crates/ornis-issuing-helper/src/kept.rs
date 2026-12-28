//! What the helper keeps, in the folder that only its account opens (PRC-5.9): one document, replaced whole,
//! and until it is sealed the root key in a file of its own, so that it can be erased (NET-2.9).

use ornis_authority::{Certificate, SecretKey};
use ornis_durable::{Disk, DocumentError, FileName, Version, replace};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The document of the authority.
pub const AUTHORITY_FILE: &str = "authority.json";
/// The room of the document, which has two certificates, one key and one sealed key.
const LONGEST: usize = 64 * 1024;
/// The beginning of the name of the file of an open root key; its end says of which root it is.
pub const ROOT_KEY_PREFIX: &str = "root-key-";

/// A key in PEM, whose memory is overwritten when it is dropped. It has no `Debug` form (PRI-6).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WipedText(String);

impl From<&str> for WipedText {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}

impl WipedText {
    /// The text, only to be read as a key.
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl Drop for WipedText {
    fn drop(&mut self) {
        wipe(&mut std::mem::take(&mut self.0).into_bytes());
    }
}

/// Overwrite `bytes`, which held a key.
fn wipe(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(bytes);
}

/// The document of `authority.json`. It holds the intermediate key: no `Debug` form shows it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptAuthority {
    /// The version of the document.
    pub version: Version<1>,
    /// The label of the installation, recorded when the authority was made (PRC-5.3).
    pub installation: String,
    /// The root, in PEM.
    pub root: String,
    /// The intermediate, in PEM.
    pub intermediate: String,
    /// The key of the intermediate, in PEM.
    pub intermediate_key: WipedText,
    /// The root key sealed to the recovery key, or `null` until it is.
    pub sealed_root_key: Option<String>,
    /// The authority that a task may still bring back (SEC-5.3), or `null`.
    #[serde(deserialize_with = "Option::deserialize")]
    pub before: Option<EarlierAuthority>,
}

/// The authority as it was when a task began to change it, always with its root key sealed.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarlierAuthority {
    /// The task, which alone brings it back.
    pub task: String,
    /// The label of the installation.
    pub installation: String,
    /// The root, in PEM.
    pub root: String,
    /// The intermediate, in PEM.
    pub intermediate: String,
    /// The key of the intermediate, in PEM.
    pub intermediate_key: WipedText,
    /// The root key sealed to the recovery key.
    pub sealed_root_key: String,
}

/// The folder of the helper.
#[derive(Clone)]
pub struct Kept {
    disk: Arc<dyn Disk>,
}

fn name(file: &str) -> Result<FileName, DocumentError> {
    FileName::new(file).ok_or(DocumentError::Format)
}

/// The file of the open key of the root `root`.
fn root_key_file(root: &Certificate) -> Result<FileName, DocumentError> {
    let fingerprint = ornis_authority::sha256_fingerprint(root);
    let digits: String = fingerprint[..8].iter().map(|byte| format!("{byte:02x}")).collect();
    name(&format!("{ROOT_KEY_PREFIX}{digits}"))
}

impl Kept {
    /// What is kept in `disk`.
    pub fn new(disk: Arc<dyn Disk>) -> Self {
        Self { disk }
    }

    /// The document of `file`, or `None` when there is none. It may hold a key: what was read is overwritten.
    pub(crate) fn read<T: DeserializeOwned>(&self, file: &str) -> Result<Option<T>, DocumentError> {
        let Some(mut bytes) = self.disk.read(&name(file)?)? else {
            return Ok(None);
        };
        let read = serde_json::from_slice(&bytes).map_err(|_| DocumentError::Format);
        wipe(&mut bytes);
        read
    }

    /// Put `document` in the place of the one of `file`.
    pub(crate) fn write<T: Serialize>(&self, file: &str, document: &T) -> Result<(), DocumentError> {
        // With its room from the beginning: a text that grows leaves copies.
        let mut bytes = Vec::with_capacity(LONGEST);
        let written = serde_json::to_writer(&mut bytes, document).map_err(|_| DocumentError::Format);
        bytes.push(b'\n');
        let written = written.and_then(|()| Ok(replace(self.disk.as_ref(), &name(file)?, &bytes)?));
        wipe(&mut bytes);
        written
    }

    /// Delete `file`.
    pub(crate) fn remove(&self, file: &str) -> Result<(), DocumentError> {
        Ok(self.disk.remove(&name(file)?)?)
    }

    /// The authority, or `None` when none was made.
    pub fn authority(&self) -> Result<Option<KeptAuthority>, DocumentError> {
        self.read(AUTHORITY_FILE)
    }

    /// Put `authority` in the place of the one before.
    pub fn write_authority(&self, authority: &KeptAuthority) -> Result<(), DocumentError> {
        self.write(AUTHORITY_FILE, authority)
    }

    /// The open key of the root `root`, or `None` when it is not there.
    pub fn root_key(&self, root: &Certificate) -> Result<Option<SecretKey>, DocumentError> {
        let Some(bytes) = self.disk.read(&root_key_file(root)?)? else {
            return Ok(None);
        };
        String::from_utf8(bytes)
            .map(|pem| Some(SecretKey::from_pem(pem)))
            .map_err(|_| DocumentError::Format)
    }

    /// Keep `key`, the open key of the root `root`, before the document that names that root.
    pub fn write_root_key(&self, root: &Certificate, key: &SecretKey) -> Result<(), DocumentError> {
        Ok(replace(
            self.disk.as_ref(),
            &root_key_file(root)?,
            key.expose_pem().as_bytes(),
        )?)
    }

    /// Erase every open root key but that of `wanted`, what an unfinished write left included: each file is
    /// written over in its own place before it is deleted, so that its place on the disk does not keep it, and it is
    /// deleted also when that fails. A file system that copies on write, or a disk that spreads its writes, may keep the
    /// earlier place: there only the encryption of the disk protects it. The first failure is told, once every file was tried.
    pub fn erase_root_keys(&self, wanted: Option<&Certificate>) -> Result<(), DocumentError> {
        let wanted = wanted.map(root_key_file).transpose()?;
        let mut result = Ok(());
        for (file, _) in self.disk.files()? {
            if !file.as_str().starts_with(ROOT_KEY_PREFIX) || Some(&file) == wanted.as_ref() {
                continue;
            }
            let overwritten = self.disk.overwrite(&file);
            let removed = self.disk.remove(&file);
            result = result.and(overwritten).and(removed);
        }
        Ok(result?)
    }
}
