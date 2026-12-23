//! The layers of an image (DLV-3.7), read with the limits of any archive (DLV-14.11): a link may
//! point anywhere, and the path of an entry keeps the limits of DLV-3.5.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` and `panic!` outside tests"
)]

mod support;

use ornis_archive::{
    ArchiveError, Entry, EntryKind, Limit, Limits, Tally, read_layer, read_layer_gzip, read_layer_stream, read_tar,
};
use std::io::Read;

/// The entries of a plain and of a compressed layer, or why each was refused.
fn both(bytes: &[u8]) -> [Result<Vec<Entry>, ArchiveError>; 2] {
    let (mut plain, mut compressed) = (Vec::new(), Vec::new());
    let read = read_layer(
        bytes,
        &mut Tally::new(Limits::DLV_14_11),
        &mut |entry: &Entry, _: &mut dyn Read| {
            plain.push(entry.clone());
            Ok(())
        },
    );
    let gzip = support::gzip(bytes);
    let read_gzip = read_layer_gzip(
        gzip.as_slice(),
        &mut Tally::new(Limits::DLV_14_11),
        &mut |entry: &Entry, _: &mut dyn Read| {
            compressed.push(entry.clone());
            Ok(())
        },
    );
    [read.map(|()| plain), read_gzip.map(|()| compressed)]
}

/// A tar archive of one link to a target.
fn tar_of_link(kind: tar::EntryType, path: &str, target: &str) -> Vec<u8> {
    let mut header = support::header(path, 0);
    header.set_entry_type(kind);
    header
        .as_old_mut()
        .linkname
        .get_mut(..target.len())
        .expect("a short target")
        .copy_from_slice(target.as_bytes());
    header.set_cksum();
    let mut archive = header.as_bytes().to_vec();
    archive.extend_from_slice(&[0_u8; 1024]);
    archive
}

#[test]
fn dlv_3_7_a_link_of_a_layer_may_point_anywhere() {
    for target in ["/usr/share/zoneinfo/UTC", "../../../etc/x", "..\\x", "C:\\x"] {
        let bytes = tar_of_link(tar::EntryType::Symlink, "etc/localtime", target);
        for entries in both(&bytes) {
            let entries = entries.expect("a readable layer");
            assert_eq!(entries[0].kind(), &EntryKind::SymbolicLink(target.to_owned()));
        }
        let bytes = tar_of_link(tar::EntryType::Link, "etc/localtime", target);
        for entries in both(&bytes) {
            let entries = entries.expect("a readable layer");
            assert_eq!(entries[0].kind(), &EntryKind::HardLink(target.to_owned()));
        }
        let archive = read_tar(bytes.as_slice(), Limits::DLV_14_11, &mut ornis_archive::list_only);
        assert!(matches!(archive, Err(ArchiveError::Unsafe(_))), "{target}");
    }
}

#[test]
fn dlv_3_7_the_path_of_an_entry_of_a_layer_keeps_the_limits_of_an_archive() {
    for path in ["/x", "../x", "a/../../x", "a\\..\\x", "C:x"] {
        let link = tar_of_link(tar::EntryType::Symlink, path, "x");
        for result in both(&support::tar_of_header(path)).into_iter().chain(both(&link)) {
            match result {
                Err(ArchiveError::Unsafe(refused)) => assert_eq!(refused, path),
                other => panic!("not refused as unsafe: {other:?}"),
            }
        }
    }
}

#[test]
fn dlv_14_11_a_layer_keeps_every_limit_of_an_archive() {
    let long = "a".repeat(1025);
    let mut big = support::header("big", 4 * 1024 * 1024 * 1024 + 1).as_bytes().to_vec();
    big.extend_from_slice(&[0_u8; 1024]);
    let cases = [
        (support::tar_of_empty_files(100_001), Limit::Entries),
        (support::tar_of(&[(long.as_str(), b"x")]), Limit::PathLength),
        (big, Limit::TotalSize),
    ];
    for (bytes, expected) in cases {
        for result in both(&bytes) {
            assert!(matches!(result, Err(ArchiveError::Limit(limit)) if limit == expected));
        }
    }
    let zeros = vec![0_u8; 8 * 1024 * 1024];
    let [plain, compressed] = both(&support::tar_of(&[("zeros", &zeros)]));
    assert!(plain.is_ok());
    assert!(matches!(compressed, Err(ArchiveError::Limit(Limit::CompressionRatio))));
}

#[test]
fn dlv_3_8_the_stream_of_a_layer_is_given_whole_and_within_the_ratio() {
    let mut bytes = support::tar_of(&[("a", b"a")]);
    bytes.extend_from_slice(&[0_u8; 700]);
    let whole = |stream: &mut dyn Read| {
        let mut content = Vec::new();
        stream.read_to_end(&mut content).map(|_| content)
    };
    let gzip = support::gzip(&bytes);
    let read = read_layer_stream(gzip.as_slice(), Limits::DLV_14_11, whole);
    assert_eq!(read.expect("a readable stream"), bytes);
    let zeros = support::gzip(&vec![0_u8; 8 * 1024 * 1024]);
    let refused = read_layer_stream(zeros.as_slice(), Limits::DLV_14_11, whole);
    assert!(matches!(refused, Err(ArchiveError::Limit(Limit::CompressionRatio))));
}

#[test]
fn dlv_3_8_a_path_and_a_target_that_are_not_utf_8_keep_their_bytes() {
    let mut header = support::header("x", 0);
    header.set_entry_type(tar::EntryType::Symlink);
    header.as_old_mut().name[0] = 0xff;
    header.as_old_mut().linkname[0] = 0xfe;
    header.set_cksum();
    let mut bytes = header.as_bytes().to_vec();
    bytes.extend_from_slice(&[0_u8; 1024]);
    for entries in both(&bytes) {
        let entries = entries.expect("a readable layer");
        assert_eq!(entries[0].path(), "\u{fffd}");
        assert_eq!(entries[0].path_bytes(), [0xff]);
        assert_eq!(entries[0].target_bytes(), Some(&[0xfe][..]));
    }
}
