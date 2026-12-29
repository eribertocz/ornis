//! The key of one file: `age` draws it for each, and it opens that file and no other. Who keeps it for a while can read the
//! same backup again without the key that a person typed.

use crate::BackupError;
use age::secrecy::ExposeSecret;
use age::{DecryptError, Identity};
use age_core::format::{FILE_KEY_BYTES, FileKey as InnerKey, Stanza};
use std::cell::RefCell;
use std::fmt;
use zeroize::Zeroizing;

/// The key of one backup.
#[derive(Clone, PartialEq, Eq)]
pub struct FileKey(Zeroizing<[u8; FILE_KEY_BYTES]>);

impl FileKey {
    /// The key whose [`Self::expose`] is `text`.
    pub fn parse(text: &str) -> Result<Self, BackupError> {
        let digits = text.as_bytes();
        if digits.len() != 2 * FILE_KEY_BYTES {
            return Err(BackupError::Key);
        }
        let digit = |byte: &u8| {
            char::from(*byte)
                .to_digit(16)
                .and_then(|digit| u8::try_from(digit).ok())
        };
        let mut key = Zeroizing::new([0; FILE_KEY_BYTES]);
        for (byte, [high, low]) in key.iter_mut().zip(digits.as_chunks::<2>().0) {
            let (high, low) = digit(high).zip(digit(low)).ok_or(BackupError::Key)?;
            *byte = high << 4 | low;
        }
        Ok(Self(key))
    }

    /// Its text, only for the place that keeps it: 32 hexadecimal digits.
    pub fn expose(&self) -> Zeroizing<String> {
        let mut text = Zeroizing::new(String::with_capacity(2 * FILE_KEY_BYTES));
        for half in self.0.iter().flat_map(|byte| [byte >> 4, byte & 15]) {
            text.push(char::from_digit(half.into(), 16).unwrap_or('0'));
        }
        text
    }

    fn inner(&self) -> InnerKey {
        InnerKey::init_with_mut(|key| key.copy_from_slice(self.0.as_ref()))
    }
}

impl fmt::Debug for FileKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("FileKey(..)")
    }
}

impl Identity for FileKey {
    /// The header says by its own code whether the key is that of the file.
    fn unwrap_stanza(&self, _: &Stanza) -> Option<Result<InnerKey, DecryptError>> {
        Some(Ok(self.inner()))
    }
}

/// A key that opens files, which notes the key of the one that it opens.
pub(crate) struct Noting<'key> {
    key: &'key dyn Identity,
    noted: RefCell<Option<FileKey>>,
}

impl<'key> Noting<'key> {
    pub const fn new(key: &'key dyn Identity) -> Self {
        Self {
            key,
            noted: RefCell::new(None),
        }
    }

    /// The key of the file that was opened.
    pub fn noted(self) -> Result<FileKey, BackupError> {
        self.noted.into_inner().ok_or(BackupError::Key)
    }
}

impl Identity for Noting<'_> {
    fn unwrap_stanza(&self, stanza: &Stanza) -> Option<Result<InnerKey, DecryptError>> {
        let unwrapped = self.key.unwrap_stanza(stanza)?;
        if let Ok(key) = &unwrapped {
            *self.noted.borrow_mut() = Some(FileKey(Zeroizing::new(*key.expose_secret())));
        }
        Some(unwrapped)
    }
}
