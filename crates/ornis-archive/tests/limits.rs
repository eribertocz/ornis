//! The limits of an archive (DLV-14.11), with the test cases 10 and 11 of
//! `spec/delivery/check.md`.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` and `panic!` outside tests"
)]

mod support;

use ornis_archive::{ArchiveError, Entry, Limit, Limits, read_tar, read_tar_gzip, read_zip};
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
