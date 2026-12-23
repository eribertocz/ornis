//! The limits of an archive (DLV-14.11), with the test cases 10 and 11 of
//! `spec/delivery/check.md`.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` and `panic!` outside tests"
)]

mod support;

use ornis_archive::{
    ArchiveError, Entry, EntryKind, Limit, Limits, Tally, read_layer, read_tar, read_tar_gzip, read_zip,
};
use ornis_findings::{Code, ReleaseFileName, Rule};
use std::io::{Cursor, Read};
use support::{Counting, Format, list, list_tar};

fn limit(result: Result<Vec<Entry>, ArchiveError>) -> Limit {
    match result {
        Err(ArchiveError::Limit(limit)) => limit,
        other => panic!("not refused for a limit: {other:?}"),
    }
}

#[test]
fn dlv_14_11_the_limits_of_c6() {
    let limits = Limits::DLV_14_11;
    assert_eq!(limits.total_size(), 4 * 1024 * 1024 * 1024);
    assert_eq!(limits.entries(), 100_000);
    assert_eq!(limits.path_bytes(), 1024);
    assert_eq!(limits.link_bytes(), 4096);
    assert_eq!(limits.extended_bytes(), 1024 * 1024);
    assert_eq!(limits.layers(), 127);
    assert_eq!(limits.compression_ratio(), 200);
}

#[test]
fn dlv_14_11_case_10_an_archive_of_100_001_entries_stops_at_the_limit() {
    let bytes = support::gzip(&support::tar_of_empty_files(100_001));
    let mut visited = 0_u32;
    let mut visit = |_: &Entry, _: &mut dyn Read| {
        visited += 1;
        Ok(())
    };
    let result = read_tar_gzip(bytes.as_slice(), Limits::DLV_14_11, &mut visit);
    assert_eq!(limit(result), Limit::Entries);
    assert_eq!(visited, 100_000);
}

#[test]
fn dlv_14_11_an_archive_of_100_000_entries_is_read() {
    let bytes = support::gzip(&support::tar_of_empty_files(100_000));
    let entries = list(Format::TarGzip, &bytes).expect("within the limit");
    assert_eq!(entries.len(), 100_000);
}

#[test]
fn dlv_14_11_case_10_a_zip_of_100_001_entries_is_refused_before_any_entry_is_read() {
    let names: Vec<String> = (0..100_001).map(|index| format!("f{index}")).collect();
    let files: Vec<(&str, &[u8])> = names.iter().map(|name| (name.as_str(), &b""[..])).collect();
    let bytes = support::zip_of(&files);
    let mut visited = 0_u32;
    let mut visit = |_: &Entry, _: &mut dyn Read| {
        visited += 1;
        Ok(())
    };
    let result = read_zip(Cursor::new(&bytes), Limits::DLV_14_11, &mut visit);
    assert_eq!(limit(result), Limit::Entries);
    assert_eq!(visited, 0);
}

#[test]
fn dlv_14_11_case_11_a_gzip_stream_above_200_to_1_stops_at_the_limit() {
    let zeros = vec![0_u8; 64 * 1024 * 1024];
    let bytes = support::gzip(&support::tar_of(&[("LICENSE", b"l"), ("zeros", &zeros)]));
    let mut source = Counting { inner: &bytes, read: 0 };
    let result = read_tar_gzip(&mut source, Limits::DLV_14_11, &mut ornis_archive::list_only);
    assert_eq!(limit(result), Limit::CompressionRatio);
    assert!(source.read < bytes.len(), "read {} of {}", source.read, bytes.len());
}

#[test]
fn dlv_14_11_case_11_a_zip_entry_above_200_to_1_is_refused_before_it_is_read() {
    let zeros = vec![0_u8; 8 * 1024 * 1024];
    let bytes = support::zip_of(&[("LICENSE", b"l"), ("zeros", &zeros)]);
    let mut visited = Vec::new();
    let mut visit = |entry: &Entry, _: &mut dyn Read| {
        visited.push(entry.path().to_owned());
        Ok(())
    };
    let result = read_zip(Cursor::new(&bytes), Limits::DLV_14_11, &mut visit);
    assert_eq!(limit(result), Limit::CompressionRatio);
    assert_eq!(visited, ["LICENSE"]);
}

#[test]
fn dlv_14_11_ordinary_compressed_content_is_read() {
    let text: Vec<u8> = (0..200_000_u32).flat_map(|number| number.to_le_bytes()).collect();
    let bytes = support::gzip(&support::tar_of(&[("data", &text)]));
    assert_eq!(list(Format::TarGzip, &bytes).expect("within the ratio").len(), 1);
    let bytes = support::zip_of(&[("data", &text)]);
    assert_eq!(list(Format::Zip, &bytes).expect("within the ratio").len(), 1);
}

#[test]
fn dlv_14_11_a_path_of_1_025_bytes_passes_the_limit_and_1_024_does_not() {
    let longest = "a".repeat(1024);
    let bytes = support::tar_of(&[(longest.as_str(), b"x")]);
    assert_eq!(list_tar(&bytes).expect("a path of 1 024 bytes").len(), 1);
    let longer = "a".repeat(1025);
    let bytes = support::tar_of(&[(longer.as_str(), b"x")]);
    assert_eq!(limit(list_tar(&bytes)), Limit::PathLength);
    let bytes = support::zip_of(&[(longer.as_str(), b"x")]);
    assert_eq!(limit(list(Format::Zip, &bytes)), Limit::PathLength);
}

#[test]
fn dlv_14_11_a_total_above_4_gib_is_refused_before_its_content_is_read() {
    let mut bytes = support::header("big", 4 * 1024 * 1024 * 1024 + 1).as_bytes().to_vec();
    bytes.extend_from_slice(&[0_u8; 1024]);
    let mut visited = 0_u32;
    let mut visit = |_: &Entry, _: &mut dyn Read| {
        visited += 1;
        Ok(())
    };
    assert_eq!(
        limit(read_tar(bytes.as_slice(), Limits::DLV_14_11, &mut visit)),
        Limit::TotalSize
    );
    assert_eq!(visited, 0);
}

#[test]
fn dlv_14_11_a_limit_is_an_archive_limit_finding() {
    let archive = ReleaseFileName::new("ceyx-0.2.0-windows-x86-64.zip").expect("a name");
    let finding = ArchiveError::Limit(Limit::Entries)
        .finding(&archive)
        .expect("a finding");
    assert_eq!(finding.code(), Code::ArchiveLimit);
    assert_eq!(finding.rule(), Rule::DLV_14_11);
    assert_eq!(finding.file(), "ceyx-0.2.0-windows-x86-64.zip");
}

#[test]
fn dlv_14_11_an_archive_that_is_not_one_is_unreadable_without_a_finding() {
    let archive = ReleaseFileName::new("x.zip").expect("a name");
    for format in [Format::TarGzip, Format::Zip] {
        let error = list(format, b"not an archive").expect_err("refused");
        assert!(matches!(error, ArchiveError::Unreadable(_)), "{error:?}");
        assert!(error.finding(&archive).is_none());
    }
}

/// A tar header of an extended header of this type, which declares this size.
fn extended_header(kind: u8, size: u64) -> tar::Header {
    let mut header = support::header("././@LongLink", size);
    header.set_entry_type(tar::EntryType::new(kind));
    header.set_cksum();
    header
}

/// What the reader reads at once.
const AT_ONCE: u64 = 64 * 1024;

fn assert_stopped(start: &[u8], expected: Limit) {
    let (limit, read) = stopped(start);
    assert_eq!(limit, expected);
    assert!(read <= AT_ONCE, "read {read}");
}

/// The limit that stops an archive that starts with these bytes and goes on without end, and
/// how many bytes are read of it.
fn stopped(start: &[u8]) -> (Limit, u64) {
    let mut read = 0;
    let endless = start.chain(std::io::repeat(b'a').take(3 * 1024 * 1024 * 1024));
    let mut counted = Counted {
        inner: endless,
        read: &mut read,
    };
    let result = read_tar(&mut counted, Limits::DLV_14_11, &mut ornis_archive::list_only);
    (limit(result), read)
}

struct Counted<'a, R> {
    inner: R,
    read: &'a mut u64,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buffer)?;
        *self.read += read as u64;
        Ok(read)
    }
}

#[test]
fn dlv_14_11_case_10b_a_long_name_or_target_is_refused_by_its_declared_length() {
    const DECLARED: u64 = 3 * 1024 * 1024 * 1024;
    for (kind, expected) in [
        (b'L', Limit::PathLength),
        (b'K', Limit::LinkLength),
        (b'x', Limit::ExtendedHeader),
    ] {
        let first = extended_header(kind, DECLARED).as_bytes().to_vec();
        assert_stopped(&first, expected);
        // The same after an entry with content, and after another extended header.
        let mut later = support::header("f", 700).as_bytes().to_vec();
        later.extend_from_slice(&[b'c'; 1024]);
        let other = if kind == b'K' { b'L' } else { b'K' };
        if kind != b'x' {
            later.extend_from_slice(extended_header(other, 5).as_bytes());
            later.extend_from_slice(b"name\0");
            later.resize(512 * 5, 0);
        }
        later.extend_from_slice(&first);
        assert_stopped(&later, expected);
    }
}

/// A tar archive of a symbolic link with a target of this length.
fn tar_of_target(length: usize) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    let mut header = support::header("link", 0);
    header.set_entry_type(tar::EntryType::Symlink);
    builder
        .append_link(&mut header, "link", "t".repeat(length))
        .expect("a link");
    builder.into_inner().expect("a tar archive")
}

#[test]
fn dlv_14_11_a_target_of_4_097_bytes_passes_the_limit_and_4_096_does_not() {
    let entries = list_tar(&tar_of_target(4096)).expect("a target of 4 096 bytes");
    assert!(matches!(entries[0].kind(), EntryKind::SymbolicLink(target) if target.len() == 4096));
    let bytes = tar_of_target(4097);
    assert_eq!(limit(list_tar(&bytes)), Limit::LinkLength);
    let layer = read_layer(
        bytes.as_slice(),
        &mut Tally::new(Limits::DLV_14_11),
        &mut ornis_archive::list_only,
    );
    assert!(matches!(layer, Err(ArchiveError::Limit(Limit::LinkLength))));
}

#[test]
fn dlv_14_11_the_target_of_a_zip_link_has_the_same_limit() {
    for (length, accepted) in [(4096, true), (4097, false)] {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        writer.add_symlink("link", "t".repeat(length), options).expect("a link");
        let bytes = writer.finish().expect("a zip archive").into_inner();
        match list(Format::Zip, &bytes) {
            Ok(entries) => assert!(accepted && entries.len() == 1),
            refused => assert_eq!((accepted, limit(refused)), (false, Limit::LinkLength)),
        }
    }
}

/// A tar of one extended header of the POSIX form with one record of this name, long enough for
/// the header to have this size, then an empty file.
fn tar_of_record(size: usize, name: &str) -> Vec<u8> {
    let digits = size.to_string().len();
    let value = size - digits - name.len() - 3;
    let mut bytes = extended_header(b'x', size as u64).as_bytes().to_vec();
    bytes.extend_from_slice(format!("{size} {name}={}\n", "v".repeat(value)).as_bytes());
    bytes.resize(bytes.len().next_multiple_of(512), 0);
    bytes.extend_from_slice(&support::tar_of_header("f"));
    bytes
}

#[test]
fn dlv_14_11_case_10c_an_extended_header_of_1_mib_and_one_byte() {
    let longest = 1024 * 1024;
    let entries = list_tar(&tar_of_record(longest, "uname")).expect("an extended header of 1 MiB");
    assert_eq!(entries[0].path(), "f");
    assert_eq!(
        limit(list_tar(&tar_of_record(longest + 1, "uname"))),
        Limit::ExtendedHeader
    );
    assert_eq!(limit(list_tar(&tar_of_record(2000, "path"))), Limit::PathLength);
    assert_eq!(limit(list_tar(&tar_of_record(5000, "linkpath"))), Limit::LinkLength);
}

#[test]
fn dlv_14_11_case_10c_what_follows_the_end_counts_as_the_size() {
    let zeros = std::io::repeat(0).take(5 * 1024 * 1024 * 1024);
    let result = read_tar(zeros, Limits::DLV_14_11, &mut ornis_archive::list_only);
    assert_eq!(limit(result), Limit::TotalSize);
}

#[test]
fn dlv_14_11_the_content_of_the_extended_headers_counts_as_the_size() {
    let extended = 1024 * 1024;
    let mut bytes = tar_of_record(extended, "uname");
    bytes.truncate(512 + extended);
    let total = Limits::DLV_14_11.total_size();
    bytes.extend_from_slice(support::header("big", total - extended as u64 + 1).as_bytes());
    assert_eq!(limit(list_tar(&bytes)), Limit::TotalSize);
}

#[test]
fn dlv_14_11_case_10c_a_layer_of_2_gib_three_times() {
    // With the zeros of its end, 2 GiB.
    let size = 2 * 1024 * 1024 * 1024 - 1024;
    let header = support::header("big", size);
    let mut tally = Tally::new(Limits::DLV_14_11);
    let mut layer = || {
        let bytes = header
            .as_bytes()
            .chain(std::io::repeat(1).take(size))
            .chain(std::io::repeat(0).take(1024));
        read_layer(bytes, &mut tally, &mut ornis_archive::list_only)
    };
    assert!(layer().is_ok());
    assert!(layer().is_ok());
    assert!(matches!(layer(), Err(ArchiveError::Limit(Limit::TotalSize))));
}
