//! Tar archives, plain or gzip-compressed.

use crate::Visit;
use crate::counting::{Capped, Counted, Meter, RatioGuard, Tripwire};
use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;
use crate::headers::{HeaderGuard, HeaderPosition};
use crate::limits::{Limits, Tally};
use crate::path::{self, Links};
use flate2::bufread::MultiGzDecoder;
use std::io::{self, BufReader, Read};

/// The size of the buffer the compressed stream is read through.
const BUFFER: usize = 64 * 1024;

/// Reads a plain tar archive, such as an OCI image layout archive (DLV-3.3), entry by entry,
/// within the limits, and gives every entry it accepts to the visitor. It returns the entries,
/// in the order of the archive.
pub fn read_tar(reader: impl Read, limits: Limits, visit: Visit<'_>) -> Result<Vec<Entry>, ArchiveError> {
    let mut listing = Vec::new();
    read_plain(reader, limits, Links::Inside, &mut listed(&mut listing, visit))?;
    Ok(listing)
}

/// Reads a gzip-compressed tar archive (DLV-3.2) as [`read_tar`] does. The decompressed stream
/// is refused as soon as it passes the compression ratio to the compressed bytes read so far.
pub fn read_tar_gzip(reader: impl Read, limits: Limits, visit: Visit<'_>) -> Result<Vec<Entry>, ArchiveError> {
    let mut listing = Vec::new();
    read_gzip(reader, limits, Links::Inside, &mut listed(&mut listing, visit))?;
    Ok(listing)
}

/// Reads a plain layer of an image as [`read_tar`] does, except that a link may point anywhere
/// (DLV-3.7), and without a list of the entries.
pub fn read_layer(reader: impl Read, limits: Limits, visit: Visit<'_>) -> Result<(), ArchiveError> {
    read_plain(reader, limits, Links::Any, visit)
}

/// Reads a gzip-compressed layer of an image as [`read_layer`] does, within the compression ratio.
pub fn read_layer_gzip(reader: impl Read, limits: Limits, visit: Visit<'_>) -> Result<(), ArchiveError> {
    read_gzip(reader, limits, Links::Any, visit)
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

fn read_plain(reader: impl Read, limits: Limits, links: Links, visit: Visit<'_>) -> Result<(), ArchiveError> {
    read_stream(reader, limits, links, &Tripwire::default(), visit)
}

fn read_gzip(reader: impl Read, limits: Limits, links: Links, visit: Visit<'_>) -> Result<(), ArchiveError> {
    let tripwire = Tripwire::default();
    read_stream(decompressed(reader, limits, &tripwire), limits, links, &tripwire, visit)
}

/// The decompressed stream, within the compression ratio.
fn decompressed(reader: impl Read, limits: Limits, tripwire: &Tripwire) -> impl Read {
    let compressed = Meter::default();
    let source = BufReader::with_capacity(BUFFER, Counted::new(reader, compressed.clone()));
    RatioGuard::new(
        MultiGzDecoder::new(source),
        compressed,
        limits.compression_ratio(),
        tripwire.clone(),
    )
}

/// Gives the whole decompressed stream of a gzip-compressed layer to `read`, what follows the end
/// of its tar archive included, within the compression ratio and the largest tar archive that the
/// limits allow (DLV-3.8).
pub fn read_layer_stream<T>(
    reader: impl Read,
    limits: Limits,
    read: impl FnOnce(&mut dyn Read) -> io::Result<T>,
) -> Result<T, ArchiveError> {
    let tripwire = Tripwire::default();
    let stream = decompressed(reader, limits, &tripwire);
    let mut stream = Capped::new(stream, HeaderGuard::largest_archive(limits), tripwire.clone());
    read(&mut stream).map_err(|error| tripwire.tripped().map_or(error.into(), ArchiveError::Limit))
}

fn read_stream(
    reader: impl Read,
    limits: Limits,
    links: Links,
    tripwire: &Tripwire,
    visit: Visit<'_>,
) -> Result<(), ArchiveError> {
    let settle = |error: ArchiveError| tripwire.tripped().map_or(error, ArchiveError::Limit);
    let headers = HeaderPosition::default();
    let guarded = HeaderGuard::new(reader, limits, headers.clone(), tripwire.clone());
    let mut archive = tar::Archive::new(guarded);
    let mut tally = Tally::new(limits);
    let entries = archive.entries().map_err(|error| settle(error.into()))?;
    for item in entries {
        let mut item = item.map_err(|error| settle(error.into()))?;
        headers.after(stored_size(&mut item)?);
        let entry = describe(&item, &mut tally)?;
        path::check(&entry, links)?;
        visit(&entry, &mut item).map_err(settle)?;
    }
    Ok(())
}

/// The size of an entry in the archive. Of a sparse file, the entry gives instead the size of
/// the file it describes.
fn stored_size<R: Read>(item: &mut tar::Entry<'_, R>) -> io::Result<u64> {
    if !item.header().entry_type().is_gnu_sparse() {
        return Ok(item.size());
    }
    let declared = item.header().entry_size()?;
    let extensions = item.pax_extensions()?.into_iter().flatten().flatten();
    let written = extensions
        .filter(|extension| extension.key_bytes() == b"size")
        .find_map(|extension| extension.value().ok()?.parse().ok());
    Ok(written.unwrap_or(declared))
}

/// The entry of a tar header, once the tally admits it.
fn describe<R: Read>(item: &tar::Entry<'_, R>, tally: &mut Tally) -> Result<Entry, ArchiveError> {
    let path = item.path_bytes();
    let size = item.size();
    tally.admit(&path, size)?;
    let target = item.link_name_bytes().unwrap_or_default();
    let text = || String::from_utf8_lossy(&target).into_owned();
    let kind = match item.header().entry_type() {
        tar::EntryType::Regular | tar::EntryType::Continuous => EntryKind::File,
        tar::EntryType::Directory => EntryKind::Directory,
        tar::EntryType::Symlink => EntryKind::SymbolicLink(text()),
        tar::EntryType::Link => EntryKind::HardLink(text()),
        _ => EntryKind::Other,
    };
    if matches!(kind, EntryKind::SymbolicLink(_) | EntryKind::HardLink(_)) {
        tally.admit_link(&target)?;
    }
    Ok(Entry::new(&path, kind, size).with_target(&target))
}
