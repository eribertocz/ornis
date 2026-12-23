//! The gzip streams of a release: that of an archive, with one member in one form (DLV-3.11), and
//! that of a layer, with members that count for the limit of the image (DLV-14.11).

use crate::counting::{Meter, Stop, Tripwire};
use crate::error::ArchiveError;
use crate::headers::{BLOCK, has_any_checksum};
use crate::inflate::Inflated;
use crate::limits::Limit;
use flate2::CrcReader;
use flate2::bufread::GzDecoder;
use std::io::{self, BufRead, BufReader, Read};

/// How a member starts: its two signature bytes and the only method.
const START: [u8; 3] = [0x1f, 0x8b, 8];
/// The flag that says that the name of the file follows the header.
const HAS_NAME: u8 = 1 << 3;
/// The part of the header that every member has.
const HEADER_BYTES: usize = 10;

/// The content of the only member of a gzip stream. Its end is the end of the stream, with the
/// size and the checksum of the content.
pub(crate) struct OneMember<R> {
    content: CrcReader<Inflated<R>>,
    has_ended: bool,
    tripwire: Tripwire,
}

/// Starts to read the gzip stream of an archive, once its header is of the form of DLV-3.11.
pub(crate) fn one_member<R: Read>(
    mut source: R,
    tripwire: Tripwire,
) -> Result<OneMember<impl BufRead + use<R>>, ArchiveError> {
    let mut first = Vec::with_capacity(BLOCK);
    let block = u64::try_from(BLOCK).unwrap_or(u64::MAX);
    source.by_ref().take(block).read_to_end(&mut first)?;
    if !first.starts_with(&START) {
        return Err(io::Error::from(io::ErrorKind::InvalidData).into());
    }
    let flags = first.get(START.len()).copied().unwrap_or_default();
    let is_tar = first.as_slice().try_into().is_ok_and(has_any_checksum);
    if flags & !HAS_NAME != 0 || is_tar {
        return Err(ArchiveError::Ambiguous);
    }
    let mut source = BufReader::new(io::Cursor::new(first).chain(source));
    source.read_exact(&mut [0; HEADER_BYTES])?;
    if flags & HAS_NAME != 0 {
        skip_name(&mut source)?;
    }
    Ok(OneMember {
        content: CrcReader::new(Inflated::new(source)),
        has_ended: false,
        tripwire,
    })
}

/// Reads a name up to the zero byte that ends it, without keeping it.
fn skip_name(source: &mut impl Read) -> io::Result<()> {
    for byte in source.bytes() {
        if byte? == 0 {
            return Ok(());
        }
    }
    Err(io::ErrorKind::UnexpectedEof.into())
}

impl<R: BufRead> OneMember<R> {
    /// Reads what follows the content: its checksum and its size, and nothing more.
    fn end(&mut self) -> io::Result<()> {
        let expected = [self.content.crc().sum(), self.content.crc().amount()];
        let source = self.content.get_mut().source();
        let mut end = [[0; 4]; 2];
        source.read_exact(end.as_flattened_mut())?;
        let is_right = end.map(u32::from_le_bytes) == expected;
        if is_right && source.fill_buf()?.is_empty() {
            self.has_ended = true;
            Ok(())
        } else {
            Err(self.tripwire.trip(Stop::AnotherForm))
        }
    }
}

impl<R: BufRead> Read for OneMember<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.content.read(buffer)?;
        if read == 0 && !buffer.is_empty() && !self.has_ended {
            self.end()?;
        }
        Ok(read)
    }
}

/// The content of every member of the gzip stream of a layer, one after the other. It stops at
/// the first member over those allowed, before it is read.
pub(crate) struct Members<R> {
    /// The member being read; none after the last one.
    member: Option<GzDecoder<R>>,
    count: Meter,
    allowed: u64,
    tripwire: Tripwire,
}

impl<R: BufRead> Members<R> {
    /// The members of a stream, counted in `count`.
    pub(crate) fn new(source: R, count: Meter, allowed: u64, tripwire: Tripwire) -> Self {
        count.add(1);
        Self {
            member: Some(GzDecoder::new(source)),
            count,
            allowed,
            tripwire,
        }
    }
}

impl<R: BufRead> Read for Members<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while let Some(member) = self.member.as_mut() {
            if self.count.get() > self.allowed {
                return Err(self.tripwire.trip(Stop::Limit(Limit::GzipMembers)));
            }
            let read = member.read(buffer)?;
            if read > 0 || buffer.is_empty() {
                return Ok(read);
            }
            if member.get_mut().fill_buf()?.is_empty() {
                self.member = None;
            } else {
                self.member = self.member.take().map(|member| GzDecoder::new(member.into_inner()));
                self.count.add(1);
            }
        }
        Ok(0)
    }
}
