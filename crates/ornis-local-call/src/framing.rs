//! How a message travels: its length in four bytes, the first the most significant, then its bytes.

use crate::door::CallError;
use std::io::{Read, Write};
use zeroize::Zeroizing;

/// The most bytes of a message: 1 MiB (ARC-1.3).
pub const MESSAGE_LIMIT: usize = 1 << 20;

/// Refuse a message over the limit, before anything is opened for it.
pub(crate) fn check_size(message: &[u8]) -> Result<(), CallError> {
    let fits = message.len() <= MESSAGE_LIMIT;
    fits.then_some(()).ok_or(CallError::TooLarge)
}

/// Write one message. One over the limit is refused before a byte is written.
pub fn write_message(stream: &mut dyn Write, message: &[u8]) -> Result<(), CallError> {
    check_size(message)?;
    let length = u32::try_from(message.len()).map_err(|_| CallError::TooLarge)?;
    // Apart, so that no copy is made of a message that may hold a key.
    stream.write_all(&length.to_be_bytes())?;
    stream.write_all(message)?;
    Ok(stream.flush()?)
}

/// Read one message. One over the limit is refused by its declared length, before memory is taken for it. Its memory is
/// taken once and never grows, so no part of it stays anywhere else; that of one that was cut is overwritten.
pub fn read_message(stream: &mut dyn Read) -> Result<Vec<u8>, CallError> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = usize::try_from(u32::from_be_bytes(length)).map_err(|_| CallError::TooLarge)?;
    if length > MESSAGE_LIMIT {
        return Err(CallError::TooLarge);
    }
    let mut message = Zeroizing::new(vec![0; length]);
    stream.read_exact(&mut message)?;
    Ok(std::mem::take(&mut *message))
}
