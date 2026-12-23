//! Tar archives, plain or gzip-compressed.

use crate::Visit;
use crate::counting::{Counted, Meter, RatioGuard, Tripwire};
use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;
use crate::limits::{Limits, Tally};
use crate::path::{self, Links};
use flate2::bufread::MultiGzDecoder;
use std::io::{BufReader, Read};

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
    let compressed = Meter::default();
    let tripwire = Tripwire::default();
    let source = BufReader::with_capacity(BUFFER, Counted::new(reader, compressed.clone()));
    let decompressed = RatioGuard::new(
        MultiGzDecoder::new(source),
        compressed,
        limits.compression_ratio(),
        tripwire.clone(),
    );
    read_stream(decompressed, limits, links, &tripwire, visit)
}

fn read_stream(
    reader: impl Read,
    limits: Limits,
    links: Links,
    tripwire: &Tripwire,
    visit: Visit<'_>,
) -> Result<(), ArchiveError> {
    let settle = |error: ArchiveError| tripwire.tripped().map_or(error, ArchiveError::Limit);
    let mut archive = tar::Archive::new(reader);
    let mut tally = Tally::new(limits);
    let entries = archive.entries().map_err(|error| settle(error.into()))?;
    for item in entries {
        let mut item = item.map_err(|error| settle(error.into()))?;
        let entry = describe(&item, &mut tally)?;
        path::check(&entry, links)?;
        visit(&entry, &mut item).map_err(settle)?;
    }
    Ok(())
}

/// The entry of a tar header, once the tally admits it.
fn describe<R: Read>(item: &tar::Entry<'_, R>, tally: &mut Tally) -> Result<Entry, ArchiveError> {
    let path = item.path_bytes();
    let size = item.size();
    tally.admit(&path, size)?;
    let link = || {
        let target = item.link_name_bytes().unwrap_or_default();
        String::from_utf8_lossy(&target).into_owned()
    };
    let kind = match item.header().entry_type() {
        tar::EntryType::Regular | tar::EntryType::Continuous => EntryKind::File,
        tar::EntryType::Directory => EntryKind::Directory,
        tar::EntryType::Symlink => EntryKind::SymbolicLink(link()),
        tar::EntryType::Link => EntryKind::HardLink(link()),
        _ => EntryKind::Other,
    };
    Ok(Entry::new(&path, kind, size))
}
