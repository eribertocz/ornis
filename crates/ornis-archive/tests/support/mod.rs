//! Archives the tests build themselves, for the cases the fixture releases do not cover.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test helper: a failed expectation is a failed test; each test file uses part of it"
)]

use flate2::Compression;
use flate2::write::GzEncoder;
use ornis_archive::{ArchiveError, Entry, Limits, list_only, read_tar, read_tar_gzip, read_zip};
use std::io::{Cursor, Read, Write};

/// A tar header of a regular file of this path and declared size, written byte for byte.
pub fn header(path: &str, size: u64) -> tar::Header {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Regular);
    header.set_mode(0o644);
    header.set_size(size);
    header.set_mtime(0);
    let name = &mut header.as_old_mut().name;
    name.get_mut(..path.len())
        .expect("a short path")
        .copy_from_slice(path.as_bytes());
    header.set_cksum();
    header
}

/// A tar archive of files, each with its path and content; long paths are written with the GNU
/// extension.
pub fn tar_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (path, content) in files {
        let mut header = tar::Header::new_gnu();
        header.set_mode(0o644);
        header.set_size(content.len() as u64);
        builder.append_data(&mut header, path, *content).expect("an entry");
    }
    builder.into_inner().expect("a tar archive")
}

/// A tar archive of `count` empty files.
pub fn tar_of_empty_files(count: usize) -> Vec<u8> {
    let mut archive = Vec::with_capacity(count * 512 + 1024);
    for index in 0..count {
        archive.extend_from_slice(header(&format!("f{index}"), 0).as_bytes());
    }
    archive.extend_from_slice(&[0_u8; 1024]);
    archive
}

pub fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(data).expect("compressed");
    encoder.finish().expect("a gzip stream")
}

/// A zip archive of deflated files.
pub fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, content) in files {
        writer.start_file(*path, options).expect("an entry");
        writer.write_all(content).expect("its content");
    }
    writer.finish().expect("a zip archive").into_inner()
}

/// The format of an archive of a release.
#[derive(Clone, Copy, Debug)]
pub enum Format {
    TarGzip,
    Zip,
}

/// Lists an archive within the limits of DLV-14.11.
pub fn list(format: Format, bytes: &[u8]) -> Result<Vec<Entry>, ArchiveError> {
    let limits = Limits::DLV_14_11;
    match format {
        Format::TarGzip => read_tar_gzip(bytes, limits, &mut list_only),
        Format::Zip => read_zip(Cursor::new(bytes), limits, &mut list_only),
    }
}

/// Lists a plain tar archive within the limits of DLV-14.11.
pub fn list_tar(bytes: &[u8]) -> Result<Vec<Entry>, ArchiveError> {
    read_tar(bytes, Limits::DLV_14_11, &mut list_only)
}

/// A reader that counts the bytes read from it.
pub struct Counting<'a> {
    pub inner: &'a [u8],
    pub read: usize,
}

impl Read for Counting<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.read += read;
        Ok(read)
    }
}

/// A tar archive of one empty file whose path is written byte for byte, such as `/etc/x`.
pub fn tar_of_header(path: &str) -> Vec<u8> {
    let mut archive = header(path, 0).as_bytes().to_vec();
    archive.extend_from_slice(&[0_u8; 1024]);
    archive
}
