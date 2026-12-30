//! What a reading of a backup is told: the key that opens it, and who may have signed it.

use crate::archive::Entry;
use crate::error::BackupError;
use crate::file_key::FileKey;
use crate::keys::{InstallationKey, RecoveryKey, Signer};
use std::io::Read;
use zeroize::Zeroizing;

/// The most bytes of the file of a backup that says who signs it.
const KEYS_LIMIT: u64 = 1 << 20;

/// A key that opens a backup.
#[derive(Clone, Copy, Debug)]
pub enum Opener<'key> {
    /// That of the computer.
    Installation(&'key InstallationKey),
    /// The one that a person kept.
    Recovery(&'key RecoveryKey),
    /// That of this file alone.
    File(&'key FileKey),
}

/// Who may have signed a backup.
#[derive(Clone, Copy)]
pub enum Signers<'known> {
    /// One of these.
    Known(&'known [Signer]),
    /// One that the backup itself brings, as only its fingerprint is known outside (BKP-2.3): the whole path of the file that
    /// says it, and who reads from it the signers that are accepted.
    Inside(&'known str, &'known dyn Fn(&[u8]) -> Vec<Signer>),
}

impl<'known> From<&'known [Signer]> for Signers<'known> {
    fn from(known: &'known [Signer]) -> Self {
        Self::Known(known)
    }
}

impl<'known> From<&'known Vec<Signer>> for Signers<'known> {
    fn from(known: &'known Vec<Signer>) -> Self {
        Self::Known(known)
    }
}

impl<'known, const COUNT: usize> From<&'known [Signer; COUNT]> for Signers<'known> {
    fn from(known: &'known [Signer; COUNT]) -> Self {
        Self::Known(known)
    }
}

impl Opener<'_> {
    pub(crate) fn inner(&self) -> &dyn age::Identity {
        match self {
            Self::Installation(key) => key.inner(),
            Self::Recovery(key) => key.inner(),
            Self::File(key) => *key,
        }
    }
}

/// What the signature of a backup covers, and who signed it, for who checks it too (PRC-5.2, operation 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    /// The exact bytes of the manifest.
    pub manifest: Vec<u8>,
    /// Their signature.
    pub signature: Vec<u8>,
    /// Who made it.
    pub signer: Signer,
}

impl Signed {
    /// `manifest` with its `signature`, which one of `signers` made: its place among them.
    pub(crate) fn by_one_of(
        signers: &[Signer],
        manifest: Vec<u8>,
        signature: Vec<u8>,
    ) -> Result<(usize, Self), BackupError> {
        let mut known = signers.iter().enumerate();
        let signed_by = known.find(|(_, signer)| signer.has_signed(&manifest, &signature));
        let (place, signer) = signed_by.ok_or(BackupError::Signature)?;
        let signed = Self {
            signer: *signer,
            manifest,
            signature,
        };
        Ok((place, signed))
    }
}

impl<'known> Signers<'known> {
    /// Those that the file `entry` of the backup brings, when it is the one that says them; otherwise its `content` is not read.
    pub(crate) fn of_file(&self, entry: &Entry, content: &mut dyn Read) -> Result<Vec<Signer>, BackupError> {
        match self {
            Self::Inside(path, read) if *path == entry.path && entry.bytes <= KEYS_LIMIT => {
                let mut keys = Zeroizing::new(Vec::with_capacity(usize::try_from(entry.bytes).unwrap_or_default()));
                content.read_to_end(&mut keys)?;
                Ok(read(&keys))
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Every one of them, where the backup brought those `inside`.
    pub(crate) const fn all<'all>(&self, inside: &'all [Signer]) -> &'all [Signer]
    where
        'known: 'all,
    {
        match self {
            Self::Known(known) => known,
            Self::Inside(..) => inside,
        }
    }
}
