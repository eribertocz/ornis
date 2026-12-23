//! The archives of a release, read as a stream and never extracted to disk (DLV-14.4).
//!
//! A gzip-compressed tar, a plain tar or a zip is read entry by entry: each entry is checked
//! against the limits of DLV-14.11 and the safety rules of DLV-3.5 before any of its content is
//! read, then handed with its content to a visitor that the caller gives. A refused entry is
//! never handed over, and reading stops at it. A tar is accepted in one form only (DLV-3.9), and an
//! archive of a module with one file for each path (DLV-3.10) and in one envelope (DLV-3.11). The layers of an image are read the same way, but their links may
//! point anywhere, for none is followed nor created (DLV-3.7). Nothing is written anywhere: the
//! reader only holds what the visitor keeps.
#![forbid(unsafe_code)]

mod counting;
mod entry;
mod error;
mod extended;
mod gzip;
mod headers;
mod inflate;
mod layout;
mod limits;
mod names;
mod one_path;
mod path;
mod tar_reader;
mod zip_directory;
mod zip_fields;
mod zip_form;
mod zip_reader;

pub use entry::{Entry, EntryKind};
pub use error::ArchiveError;
pub use layout::{LICENSE_PATH, NOTICES_PATH, has_enclosing_directory, has_root_file, layout_findings};
pub use limits::{Limit, Limits, Tally};
pub use tar_reader::{read_layer, read_layer_gzip, read_layer_stream, read_tar, read_tar_gzip, visit_tar};
pub use zip_reader::read_zip;

/// What the reader hands to the visitor for each entry it accepts: the entry and its content.
/// The content of a directory or a link is empty. The visitor may read as much of the content
/// as it needs; what it leaves unread is skipped within the same limits.
pub type Visit<'a> = &'a mut dyn FnMut(&Entry, &mut dyn std::io::Read) -> Result<(), ArchiveError>;

/// A visitor that reads nothing, to list the entries of an archive.
pub fn list_only(_: &Entry, _: &mut dyn std::io::Read) -> Result<(), ArchiveError> {
    Ok(())
}
