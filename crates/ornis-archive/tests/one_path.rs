//! One file for each path of an archive (DLV-3.10), with the test case 7o of
//! `spec/delivery/contract.md`, for a `.tar.gz` and for a `.zip`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_archive::{ArchiveError, Entry};
use std::io::{Cursor, Write};
use support::{Format, gzip, header, list, tar_of};

/// What an archive of the tests holds.
#[derive(Clone, Copy)]
enum What {
    File(&'static str),
    Folder(&'static str),
    Link(&'static str, &'static str),
}
use What::{File, Folder, Link};

fn tar_gzip(parts: &[What]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for part in parts {
        let (path, kind, target) = match part {
            File(path) => (path, tar::EntryType::Regular, ""),
            Folder(path) => (path, tar::EntryType::Directory, ""),
            Link(path, target) => (path, tar::EntryType::Symlink, *target),
        };
        let mut header = header(path, 0);
        header.set_entry_type(kind);
        header.as_old_mut().linkname[..target.len()].copy_from_slice(target.as_bytes());
        header.set_cksum();
        bytes.extend_from_slice(header.as_bytes());
    }
    bytes.extend_from_slice(&[0; 1024]);
    gzip(&bytes)
}

fn zip(parts: &[What]) -> Vec<u8> {
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for part in parts {
        match part {
            File(path) => writer.start_file(*path, options),
            Folder(path) => writer.add_directory(*path, options),
            Link(path, target) => writer.add_symlink(*path, *target, options),
        }
        .expect("an entry");
    }
    writer.finish().expect("a zip archive").into_inner()
}

fn is_refused(read: &Result<Vec<Entry>, ArchiveError>) -> bool {
    matches!(read, Err(ArchiveError::Ambiguous))
}

#[test]
fn dlv_3_10_case_7o_a_path_that_two_systems_take_for_two_files() {
    for parts in [
        &[File("accipiter"), File("Accipiter")][..],
        &[File("bin/accipiter"), File("BIN/ACCIPITER")],
        &[File("stra\u{df}e"), File("STRASSE")],
        &[File("\u{212a}"), File("k")],
        &[File("accipiter"), Folder("Accipiter/")],
        &[File(".\\accipiter")],
        &[File("bin\\accipiter")],
        &[Link("a", "."), File("a/accipiter")],
        &[File("a/accipiter"), Link("a", ".")],
        &[Link("a", "."), File("a-b"), File("A/b/accipiter")],
        &[Link("a", "."), Folder("a/b/")],
    ] {
        let read = list(Format::TarGzip, &tar_gzip(parts));
        assert!(is_refused(&read), "tar: {read:?}");
        let read = list(Format::Zip, &zip(parts));
        assert!(is_refused(&read), "zip: {read:?}");
    }
    for parts in [
        &[File("accipiter"), File("./accipiter")][..],
        &[File("accipiter"), File("accipiter")],
        &[Folder("bin/"), Folder("bin/")],
        &[File("accipiter"), Link("accipiter", "other")],
    ] {
        let read = list(Format::TarGzip, &tar_gzip(parts));
        assert!(is_refused(&read), "tar: {read:?}");
    }
}

#[test]
fn dlv_3_10_paths_that_are_not_the_same_are_accepted() {
    let parts = [
        Link("a", "."),
        File("a-b/x"),
        File("ab"),
        Folder("bin/"),
        File("bin/a"),
        File("bin/b"),
        Link("bin/c", "../ab"),
    ];
    assert_eq!(list(Format::TarGzip, &tar_gzip(&parts)).expect("a tar").len(), 7);
    assert_eq!(list(Format::Zip, &zip(&parts)).expect("a zip").len(), 7);
}

/// A zip of two files, `one` stored and `two` deflated, and where its parts start.
fn two() -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (path, method) in [
        ("one", zip::CompressionMethod::Stored),
        ("two", zip::CompressionMethod::Deflated),
    ] {
        writer
            .start_file(path, options.compression_method(method))
            .expect("an entry");
        writer.write_all(b"invented content").expect("its content");
    }
    writer.finish().expect("a zip archive").into_inner()
}

fn position(bytes: &[u8], signature: &[u8; 4]) -> usize {
    bytes
        .windows(4)
        .position(|window| window == signature)
        .expect("a signature")
}

fn assert_zip_refused(what: &str, bytes: &[u8]) {
    let read = list(Format::Zip, bytes);
    assert!(is_refused(&read), "{what}: {read:?}");
}

#[test]
fn dlv_3_10_case_7o_a_local_header_that_says_something_else() {
    assert_eq!(list(Format::Zip, &two()).expect("a zip").len(), 2);
    for (what, at) in [
        ("the method", 8),
        ("the checksum", 14),
        ("the compressed size", 18),
        ("the size", 22),
        ("the length of the name", 26),
        ("the name", 30),
    ] {
        let mut bytes = two();
        bytes[at] ^= 1;
        assert_zip_refused(what, &bytes);
    }
}

/// The archive with these bytes put at a place before the central directory, whose position is
/// corrected, so that only what is put is wrong.
fn with_bytes(at: usize, put: &[u8]) -> Vec<u8> {
    let mut bytes = two();
    let end = position(&bytes, b"PK\x05\x06");
    let start = u32::from_le_bytes(bytes[end + 16..end + 20].try_into().expect("a position"));
    let start = start + u32::try_from(put.len()).expect("a short text");
    bytes[end + 16..end + 20].copy_from_slice(&start.to_le_bytes());
    bytes.splice(at..at, put.iter().copied());
    bytes
}

#[test]
fn dlv_3_10_case_7o_bytes_that_the_directory_does_not_list() {
    let directory = position(&two(), b"PK\x01\x02");
    assert_zip_refused("before the directory", &with_bytes(directory, b"hidden"));
    let second = 30 + 3 + 16;
    assert_eq!(&two()[second..second + 4], b"PK\x03\x04");
    assert_zip_refused("between two entries", &with_bytes(second, b"hidden"));
    assert_zip_refused("before the first entry", &with_bytes(0, b"hidden"));
    let mut after = two();
    after.extend_from_slice(b"hidden");
    assert_zip_refused("after the end", &after);
    let mut comment = two();
    let end = position(&comment, b"PK\x05\x06");
    comment[end + 20] = 6;
    comment.extend_from_slice(b"hidden");
    assert_zip_refused("in the comment of the archive", &comment);
    let mut between = two();
    between.splice(end..end, *b"hidden");
    assert_zip_refused("between the directory and the end", &between);
}

#[test]
fn dlv_3_10_an_entry_that_the_directory_lists_twice_or_not_at_all() {
    let mut twice = two();
    let directory = position(&twice, b"PK\x01\x02");
    let header: Vec<u8> = twice[directory..directory + 49].to_vec();
    twice.splice(directory..directory, header);
    let end = position(&twice, b"PK\x05\x06");
    for at in [8, 10] {
        twice[end + at] = 3;
    }
    let size = u32::from_le_bytes(twice[end + 12..end + 16].try_into().expect("a size")) + 49;
    twice[end + 12..end + 16].copy_from_slice(&size.to_le_bytes());
    assert_zip_refused("twice", &twice);
    let mut fewer = two();
    let end = position(&fewer, b"PK\x05\x06");
    for at in [8, 10] {
        fewer[end + at] = 1;
    }
    assert_zip_refused("less entries than the directory holds", &fewer);
}

/// A zip of one stored file whose sizes come after its content, in one of the four forms.
fn sizes_after(signature: bool, long: bool, checksum: u32) -> Vec<u8> {
    let content = b"invented content";
    let real = 0x85bb_085e_u32;
    let mut bytes = b"PK\x03\x04\x14\0\x08\0\0\0\0\0\0\0".to_vec();
    bytes.extend_from_slice(&[0; 12]);
    bytes.extend_from_slice(b"\x01\0\0\0f");
    bytes.extend_from_slice(content);
    if signature {
        bytes.extend_from_slice(b"PK\x07\x08");
    }
    bytes.extend_from_slice(&checksum.to_le_bytes());
    for _ in 0..2 {
        bytes.extend_from_slice(&(content.len() as u32).to_le_bytes());
        if long {
            bytes.extend_from_slice(&[0; 4]);
        }
    }
    let start = bytes.len() as u32;
    bytes.extend_from_slice(b"PK\x01\x02\x14\0\x14\0\x08\0\0\0\0\0\0\0");
    bytes.extend_from_slice(&real.to_le_bytes());
    bytes.extend_from_slice(&(content.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(content.len() as u32).to_le_bytes());
    bytes.extend_from_slice(b"\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0f");
    let size = bytes.len() as u32 - start;
    bytes.extend_from_slice(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(&start.to_le_bytes());
    bytes.extend_from_slice(&[0; 2]);
    bytes
}

#[test]
fn dlv_3_10_sizes_that_come_after_the_content() {
    let checksum = 0x85bb_085e;
    for signature in [true, false] {
        for long in [true, false] {
            let read = list(Format::Zip, &sizes_after(signature, long, checksum));
            assert_eq!(read.expect("a zip").len(), 1, "{signature} {long}");
            assert_zip_refused("another checksum", &sizes_after(signature, long, checksum ^ 1));
        }
    }
}

#[test]
fn dlv_3_10_another_name_in_an_extra_field() {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut options = zip::write::FileOptions::<zip::write::ExtendedFileOptions>::default()
        .compression_method(zip::CompressionMethod::Stored);
    options
        .add_extra_field(0x7075, b"\x01\0\0\0\0accipiter", false)
        .expect("an extra field");
    writer.start_file("other", options).expect("an entry");
    let bytes = writer.finish().expect("a zip archive").into_inner();
    assert_zip_refused("another name", &bytes);
}

#[test]
fn dlv_3_10_a_plain_tar_of_the_library_is_accepted_once_compressed() {
    let bytes = gzip(&tar_of(&[("accipiter", b"x"), ("LICENSE", b"x")]));
    assert_eq!(list(Format::TarGzip, &bytes).expect("a tar").len(), 2);
}
