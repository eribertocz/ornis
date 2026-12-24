//! What the helper keeps, in the folder that only its account opens (PRC-5.9): one document, replaced whole,
//! and until it is sealed the root key in a file of its own, so that it can be erased (NET-2.9).

use ornis_authority::{Certificate, SecretKey};
use ornis_durable::{Disk, DocumentError, FileName, Version, read_document, replace, replace_document};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The document of the authority.
pub const AUTHORITY_FILE: &str = "authority.json";
/// The beginning of the name of the file of an open root key; its end says of which root it is.
pub const ROOT_KEY_PREFIX: &str = "root-key-";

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
    pub intermediate_key: String,
    /// The root key sealed to the recovery key, or `null` until it is.
    pub sealed_root_key: Option<String>,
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

    /// The authority, or `None` when none was made.
    pub fn authority(&self) -> Result<Option<KeptAuthority>, DocumentError> {
        read_document(self.disk.as_ref(), &name(AUTHORITY_FILE)?)
    }

    /// Put `authority` in the place of the one before.
    pub fn write_authority(&self, authority: &KeptAuthority) -> Result<(), DocumentError> {
        replace_document(self.disk.as_ref(), &name(AUTHORITY_FILE)?, authority)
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
    /// written over before it is deleted, so that its place on the disk does not keep it.
    pub fn erase_root_keys(&self, wanted: Option<&Certificate>) -> Result<(), DocumentError> {
        let wanted = wanted.map(root_key_file).transpose()?;
        for (file, bytes) in self.disk.files()? {
            if !file.as_str().starts_with(ROOT_KEY_PREFIX) || Some(&file) == wanted.as_ref() {
                continue;
            }
            // As long as the file, or a little more: a cut may have left only its beginning.
            let nothing = vec![0; usize::try_from(bytes).unwrap_or(0).clamp(512, 65_536)];
            self.disk.write(&file, &nothing)?;
            self.disk.remove(&file)?;
        }
        Ok(())
    }
}
