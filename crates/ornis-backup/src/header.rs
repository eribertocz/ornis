//! The header of `age` (BKP-2.2): to whom a file is encrypted, read before anything of it is opened.

use crate::BackupError;
use std::io::Read;

/// The first line of every file of `age`.
const FIRST: &str = "age-encryption.org/v1";
/// The one kind of recipient: ML-KEM-768 with X25519.
const KIND: &str = "mlkem768x25519";
/// The end of the kind of a line that encrypts to nobody: the library adds one to each header, on purpose, so that every
/// reader of the format goes on accepting kinds that it does not know.
const DECOY: &str = "-grease";
/// How many recipients a backup has: the installation key and the recovery key.
const RECIPIENTS: usize = 2;
/// The most bytes of a header: two recipients of some 1 600 bytes each, and the decoy.
const LIMIT: usize = 8 * 1024;

/// Read the header of `input`, and give its bytes, when it is for exactly two recipients of the post-quantum kind and
/// none of another.
pub(crate) fn read_header(input: &mut dyn Read) -> Result<Vec<u8>, BackupError> {
    let mut header = Vec::new();
    let (mut recipients, mut start) = (0, 0);
    loop {
        let mut byte = [0];
        input.read_exact(&mut byte)?;
        header.push(byte[0]);
        if header.len() > LIMIT {
            return Err(BackupError::Format);
        }
        if byte[0] != b'\n' {
            continue;
        }
        let line = header.get(start..header.len() - 1).unwrap_or_default();
        let line = std::str::from_utf8(line).map_err(|_| BackupError::Format)?;
        if start == 0 && line != FIRST {
            return Err(BackupError::Format);
        }
        if let Some(recipient) = line.strip_prefix("-> ") {
            match recipient.split(' ').next().unwrap_or_default() {
                KIND => recipients += 1,
                kind if kind.ends_with(DECOY) => {}
                _ => return Err(BackupError::Recipient),
            }
        }
        if line.starts_with("--- ") {
            break;
        }
        start = header.len();
    }
    if recipients == RECIPIENTS {
        Ok(header)
    } else {
        Err(BackupError::Recipient)
    }
}
