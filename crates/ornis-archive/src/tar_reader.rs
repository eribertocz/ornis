//! Tar archives, plain or gzip-compressed, accepted only in the one form that every reader
//! understands alike (DLV-3.9).

use crate::Visit;
use crate::counting::{Counted, Meter, RatioGuard, Tripwire};
use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;
use crate::extended::Extended;
use crate::gzip::{Members, one_member};
use crate::headers::{BLOCK, Header, HeaderKind};
use crate::limits::{Limits, Tally};
use crate::names;
use crate::one_path;
use crate::path::{self, Links};
use std::io::{self, BufReader, Read};

/// The size of the buffer the compressed stream is read through.
const BUFFER: usize = 64 * 1024;

/// Reads a plain tar archive, such as an OCI image layout archive (DLV-3.3), entry by entry,
/// within the limits, and gives every entry it accepts to the visitor. It returns the entries,
/// in the order of the archive.
pub fn read_tar(reader: impl Read, limits: Limits, visit: Visit<'_>) -> Result<Vec<Entry>, ArchiveError> {
    let mut listing = Vec::new();
    visit_tar(reader, limits, &mut listed(&mut listing, visit))?;
    Ok(listing)
}

/// Reads a gzip-compressed tar archive (DLV-3.2) as [`read_tar`] does, with one file for each path
/// (DLV-3.10) and the envelope of an archive (DLV-3.11). The decompressed stream is refused as soon
/// as it passes the compression ratio to the compressed bytes read so far.
pub fn read_tar_gzip(reader: impl Read, limits: Limits, visit: Visit<'_>) -> Result<Vec<Entry>, ArchiveError> {
    let mut listing = Vec::new();
    let tripwire = Tripwire::default();
    let compressed = Meter::default();
    let member = one_member(Counted::new(reader, compressed.clone()), tripwire.clone())?;
    let stream = RatioGuard::new(member, compressed, limits.compression_ratio(), tripwire.clone());
    let mut named = |entry: &Entry, content: &mut dyn Read| {
        names::check(entry)?;
        visit(entry, content)
    };
    let read = read_stream(
        stream,
        &mut Tally::new(limits),
        Links::Inside,
        &mut listed(&mut listing, &mut named),
    );
    tripwire.settle(read)?;
    one_path::check(&listing)?;
    Ok(listing)
}

/// Reads a plain tar archive as [`read_tar`] does, without a list of the entries.
pub fn visit_tar(reader: impl Read, limits: Limits, visit: Visit<'_>) -> Result<(), ArchiveError> {
    read_stream(
        BufReader::with_capacity(BUFFER, reader),
        &mut Tally::new(limits),
        Links::Inside,
        visit,
    )
}

/// Reads a plain layer of an image as [`visit_tar`] does, except that a symbolic link may point
/// anywhere (DLV-3.7). The tally is that of the whole image: every layer adds to it (DLV-14.11).
pub fn read_layer(reader: impl Read, tally: &mut Tally, visit: Visit<'_>) -> Result<(), ArchiveError> {
    read_stream(BufReader::with_capacity(BUFFER, reader), tally, Links::Any, visit)
}

/// Reads a gzip-compressed layer of an image as [`read_layer`] does, within the compression ratio
/// and the gzip members that the layers before it leave (DLV-14.11).
pub fn read_layer_gzip(reader: impl Read, tally: &mut Tally, visit: Visit<'_>) -> Result<(), ArchiveError> {
    let tripwire = Tripwire::default();
    let members = Meter::default();
    let left = tally.gzip_members_left();
    let stream = decompressed(reader, tally.limits(), members.clone(), left, &tripwire);
    let read = tripwire.settle(read_stream(stream, tally, Links::Any, visit));
    tally.add_gzip_members(members.get());
    read
}

/// Gives the whole decompressed stream of a gzip-compressed layer to `read`, within the
/// compression ratio. A layer that [`read_layer_gzip`] accepts has a stream within the limits.
pub fn read_layer_stream<T>(
    reader: impl Read,
    limits: Limits,
    read: impl FnOnce(&mut dyn Read) -> io::Result<T>,
) -> Result<T, ArchiveError> {
    let tripwire = Tripwire::default();
    let mut stream = decompressed(reader, limits, Meter::default(), limits.gzip_members(), &tripwire);
    tripwire.settle(read(&mut stream).map_err(ArchiveError::from))
}

/// The visitor that also adds each entry it accepts to the listing.
fn listed<'a>(
    listing: &'a mut Vec<Entry>,
    visit: Visit<'a>,
) -> impl FnMut(&Entry, &mut dyn Read) -> Result<(), ArchiveError> + 'a {
    move |entry, content| {
        visit(entry, content)?;
        listing.push(entry.clone());
        Ok(())
    }
}

/// The decompressed stream of a layer, within the compression ratio and with at most `allowed` gzip
/// members, counted in `members`.
fn decompressed(reader: impl Read, limits: Limits, members: Meter, allowed: u64, tripwire: &Tripwire) -> impl Read {
    let compressed = Meter::default();
    let source = BufReader::with_capacity(BUFFER, Counted::new(reader, compressed.clone()));
    RatioGuard::new(
        Members::new(source, members, allowed, tripwire.clone()),
        compressed,
        limits.compression_ratio(),
        tripwire.clone(),
    )
}

/// The next block, or `None` at the end of the stream.
fn next_block(reader: &mut impl Read) -> io::Result<Option<[u8; BLOCK]>> {
    let mut block = [0; BLOCK];
    let mut filled = 0;
    while let Some(rest) = block.get_mut(filled..).filter(|rest| !rest.is_empty()) {
        match reader.read(rest) {
            Ok(0) if filled == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(read) => filled = filled.saturating_add(read),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(Some(block))
}

/// Reads what follows a content of this size up to the next header.
fn skip_padding(reader: &mut impl Read, size: u64) -> io::Result<()> {
    let block = u64::try_from(BLOCK).unwrap_or(u64::MAX);
    let padding = size.next_multiple_of(block).saturating_sub(size);
    skip(&mut reader.take(padding))
}

/// Reads a content up to its end, which the stream must reach.
fn skip<R: Read>(content: &mut io::Take<R>) -> io::Result<()> {
    io::copy(content, &mut io::sink())?;
    if content.limit() == 0 {
        Ok(())
    } else {
        Err(io::ErrorKind::UnexpectedEof.into())
    }
}

fn read_stream(reader: impl Read, tally: &mut Tally, links: Links, visit: Visit<'_>) -> Result<(), ArchiveError> {
    let position = Meter::default();
    let mut reader = Counted::new(reader, position.clone());
    let mut extended = Extended::default();
    loop {
        let is_first = position.get() == 0;
        let Some(block) = next_block(&mut reader)? else {
            // Without one block it is not a tar; after one, it lacks its end.
            let empty = || io::Error::from(io::ErrorKind::UnexpectedEof).into();
            return Err(if is_first { empty() } else { ArchiveError::Ambiguous });
        };
        if block.iter().all(|byte| *byte == 0) {
            read_end(&mut reader, tally)?;
            return if extended.is_empty() {
                Ok(())
            } else {
                Err(ArchiveError::Ambiguous)
            };
        }
        let header = Header::parse(&block).map_err(|error| match error {
            ArchiveError::Unreadable(_) if !is_first => ArchiveError::Ambiguous,
            error => error,
        })?;
        let Some(kind) = kind_of(header.kind) else {
            read_extended(&mut reader, &header, tally, &mut extended)?;
            continue;
        };
        let entry = entry(header, kind, std::mem::take(&mut extended), tally)?.starting_at(position.get());
        path::check(&entry, links)?;
        let mut content = reader.by_ref().take(entry.size());
        visit(&entry, &mut content)?;
        skip(&mut content)?;
        skip_padding(&mut reader, entry.size())?;
    }
}

/// What an entry is, the target of a link still to be given; `None` for an extended header.
fn kind_of(kind: HeaderKind) -> Option<EntryKind> {
    match kind {
        HeaderKind::File => Some(EntryKind::File),
        HeaderKind::Directory => Some(EntryKind::Directory),
        HeaderKind::Device => Some(EntryKind::Other),
        HeaderKind::HardLink => Some(EntryKind::HardLink(String::new())),
        HeaderKind::SymbolicLink => Some(EntryKind::SymbolicLink(String::new())),
        HeaderKind::LongPath | HeaderKind::LongTarget | HeaderKind::Records => None,
    }
}

/// Reads what follows the first empty block: only zeros, at least one block more, which count as
/// the size of the archive.
fn read_end(reader: &mut impl Read, tally: &mut Tally) -> Result<(), ArchiveError> {
    let zeros = vec![0; BUFFER];
    let mut buffer = zeros.clone();
    let mut total = 0_usize;
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) if total < BLOCK => return Err(ArchiveError::Ambiguous),
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        };
        total = total.saturating_add(read);
        tally.admit_size(u64::try_from(read).unwrap_or(u64::MAX))?;
        if buffer.get(..read) != zeros.get(..read) {
            return Err(ArchiveError::Ambiguous);
        }
    }
}

/// Reads the content of an extended header, refused by its declared length before it is kept.
fn read_extended(
    reader: &mut impl Read,
    header: &Header,
    tally: &mut Tally,
    extended: &mut Extended,
) -> Result<(), ArchiveError> {
    tally.admit_extended(header.kind, header.size)?;
    let mut content = Vec::new();
    let mut declared = reader.by_ref().take(header.size);
    declared.read_to_end(&mut content)?;
    skip(&mut declared)?;
    skip_padding(reader, header.size)?;
    extended.add(header.kind, &content, tally.limits())
}

/// The entry of a header and of the extended headers before it, once the tally admits it.
fn entry(header: Header, kind: EntryKind, extended: Extended, tally: &mut Tally) -> Result<Entry, ArchiveError> {
    let path = extended.path.unwrap_or(header.path);
    let target = extended.target.unwrap_or(header.target);
    let size = extended.size.unwrap_or(header.size);
    tally.admit(&path, size)?;
    let is_file = matches!(kind, EntryKind::File);
    let is_folder = matches!(kind, EntryKind::Directory);
    let has_content = size != 0 || header.size != 0;
    let is_link = matches!(kind, EntryKind::HardLink(_) | EntryKind::SymbolicLink(_));
    if (has_content && !is_file)
        || (path.ends_with(b"/") && !is_folder)
        || path.is_empty()
        || (is_link && target.is_empty())
    {
        return Err(ArchiveError::Ambiguous);
    }
    let text = || String::from_utf8_lossy(&target).into_owned();
    let kind = match kind {
        EntryKind::HardLink(_) => EntryKind::HardLink(text()),
        EntryKind::SymbolicLink(_) => EntryKind::SymbolicLink(text()),
        other => other,
    };
    Ok(Entry::new(&path, kind, size).with_target(&target))
}
