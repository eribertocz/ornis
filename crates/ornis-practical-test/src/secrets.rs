//! The two secrets of the candidate (PRT-3.2): the encryption key and the static administration
//! key, generated at the first start with the randomness interface and kept with the permissions
//! of PRT-2.8.

use crate::layout::{ADMINISTRATION_KEY_FILE, ENCRYPTION_KEY_FILE};
use crate::permissions::write_secret;
use crate::randomness::Randomness;
use std::fmt;
use std::path::Path;

/// The length of each secret, in bytes (PRT-3.2).
pub const SECRET_BYTES: usize = 32;

/// The static administration key: 64 hexadecimal characters. Its `Debug` form never shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct AdministrationKey(String);

impl AdministrationKey {
    /// The key, to be sent only in the header of the administration interface.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AdministrationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AdministrationKey(..)")
    }
}

/// Why the secrets could not be made or read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretsError {
    /// The randomness interface failed.
    Randomness,
    /// A secret could not be written or read.
    File,
}

/// The lower-case hexadecimal form of `bytes`.
pub fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Make the two secrets in `folder` where they are missing, and give the administration key.
pub fn ensure_secrets(folder: &Path, randomness: &dyn Randomness) -> Result<AdministrationKey, SecretsError> {
    let encryption = folder.join(ENCRYPTION_KEY_FILE);
    if !encryption.exists() {
        let mut bytes = [0; SECRET_BYTES];
        if !randomness.fill(&mut bytes) {
            return Err(SecretsError::Randomness);
        }
        write_secret(&encryption, &bytes).map_err(|_| SecretsError::File)?;
    }
    let administration = folder.join(ADMINISTRATION_KEY_FILE);
    if !administration.exists() {
        let mut bytes = [0; SECRET_BYTES];
        if !randomness.fill(&mut bytes) {
            return Err(SecretsError::Randomness);
        }
        write_secret(&administration, hexadecimal(&bytes).as_bytes()).map_err(|_| SecretsError::File)?;
    }
    let key = std::fs::read_to_string(&administration).map_err(|_| SecretsError::File)?;
    Ok(AdministrationKey(key.trim().to_owned()))
}
