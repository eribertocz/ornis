//! The fields of the records of a zip archive, and the extra fields that an entry may have
//! (DLV-3.11).

use crate::error::ArchiveError;

/// The extra field that holds the sizes and the position that do not fit in 4 bytes.
const ZIP64: u16 = 0x0001;
/// The only extra fields of an entry: that one, and the times and the owner of the file.
const ACCEPTED: [u16; 6] = [ZIP64, 0x000a, 0x5455, 0x5855, 0x7855, 0x7875];
/// What a size or a position holds when the Zip64 field has the real one.
pub(crate) const IN_ZIP64: u32 = u32::MAX;

/// Refuses the archive unless what is expected holds.
pub(crate) fn is(expected: bool) -> Result<(), ArchiveError> {
    if expected { Ok(()) } else { Err(ArchiveError::Ambiguous) }
}

/// The fields of a record, read one after the other.
pub(crate) struct Fields<'a>(pub(crate) &'a [u8]);

impl Fields<'_> {
    fn take<const LENGTH: usize>(&mut self) -> Result<[u8; LENGTH], ArchiveError> {
        let (taken, rest) = self.0.split_first_chunk().ok_or(ArchiveError::Ambiguous)?;
        self.0 = rest;
        Ok(*taken)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, ArchiveError> {
        self.take().map(u16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self) -> Result<u32, ArchiveError> {
        self.take().map(u32::from_le_bytes)
    }

    pub(crate) fn u64(&mut self) -> Result<u64, ArchiveError> {
        self.take().map(u64::from_le_bytes)
    }
}

/// The content of the Zip64 field, empty without one, once every extra field is an accepted one
/// and that one is given at most once.
fn zip64(extra: &[u8]) -> Result<&[u8], ArchiveError> {
    let mut fields = Fields(extra);
    let mut found = None;
    while !fields.0.is_empty() {
        let kind = fields.u16()?;
        let length = usize::from(fields.u16()?);
        let (content, rest) = fields.0.split_at_checked(length).ok_or(ArchiveError::Ambiguous)?;
        fields.0 = rest;
        is(ACCEPTED.contains(&kind))?;
        if kind == ZIP64 {
            is(found.replace(content).is_none())?;
        }
    }
    Ok(found.unwrap_or_default())
}

/// The real sizes and position of a header, from the Zip64 field for those marked.
pub(crate) fn real<const COUNT: usize>(marked: [u32; COUNT], extra: &[u8]) -> Result<[u64; COUNT], ArchiveError> {
    let mut zip64 = Fields(zip64(extra)?);
    let mut real = marked.map(u64::from);
    for (value, marked) in real.iter_mut().zip(marked) {
        if marked == IN_ZIP64 {
            *value = zip64.u64()?;
        }
    }
    Ok(real)
}
