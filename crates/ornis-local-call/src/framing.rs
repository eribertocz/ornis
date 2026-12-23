//! How a message travels: its length in four bytes, the first the most significant, then its bytes.

use crate::door::CallError;
use std::io::{Read, Write};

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
    let mut bytes = length.to_be_bytes().to_vec();
    bytes.extend_from_slice(message);
    stream.write_all(&bytes)?;
    Ok(stream.flush()?)
}

/// Read one message. One over the limit is refused by its declared length, before the rest is read,
/// and no memory is taken for bytes that did not come.
pub fn read_message(stream: &mut dyn Read) -> Result<Vec<u8>, CallError> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u64::from(u32::from_be_bytes(length));
    if length > MESSAGE_LIMIT as u64 {
        return Err(CallError::TooLarge);
    }
    let mut message = Vec::new();
    stream.take(length).read_to_end(&mut message)?;
    if (message.len() as u64) < length {
        return Err(CallError::Closed);
    }
    Ok(message)
}
