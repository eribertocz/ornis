//! The envelope of an archive (DLV-3.11), with the test case 7p of `spec/delivery/contract.md`:
//! the names of both formats and the gzip stream of a `.tar.gz`. `zip_form.rs` has the rest.
#![allow(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/raw_zip.rs"]
mod raw_zip;
mod support;

use ornis_archive::{ArchiveError, Entry};
use raw_zip::{RawEntry, RawZip, checksum, deflated};
use support::{Format, gzip, header, list, tar_of};

fn tar_of_name(name: &[u8], kind: tar::EntryType) -> Vec<u8> {
    let mut header = header("", 0);
    header.set_entry_type(kind);
    header.as_old_mut().name[..name.len()].copy_from_slice(name);
    header.set_cksum();
    [header.as_bytes().as_slice(), &[0; 1024]].concat()
}

/// An archive of each format with one entry of this name, an empty file or a folder.
fn archives(name: &[u8]) -> [(Format, Vec<u8>); 2] {
    let kind = if name.ends_with(b"/") {
        tar::EntryType::Directory
    } else {
        tar::EntryType::Regular
    };
    let entry = if name.ends_with(b"/") { "x/" } else { "x" };
    let entry = RawEntry::stored(entry, b"").but(|entry| entry.name = name.to_vec());
    [
        (Format::TarGzip, gzip(&tar_of_name(name, kind))),
        (Format::Zip, RawZip::of(&[entry]).bytes()),
    ]
}

fn assert_name_refused(name: &[u8]) {
    for (format, bytes) in archives(name) {
        let read = list(format, &bytes);
        let text = String::from_utf8_lossy(name);
        // A name such as `a:b` is also an absolute path on Windows.
        let is_unsafe = matches!(read, Err(ArchiveError::Ambiguous | ArchiveError::Unsafe(_)));
        assert!(is_unsafe, "{format:?} {text:?}: {read:?}");
    }
}

fn assert_name_accepted(name: &str) {
    for (format, bytes) in archives(name.as_bytes()) {
        let entries = list(format, &bytes).expect(name);
        assert_eq!(entries.iter().map(Entry::path).collect::<Vec<_>>(), [name]);
    }
}

#[test]
fn dlv_3_11_case_7p_point_1_the_characters_of_a_name() {
    assert_name_accepted("azAZ09 ._-+@(),=x");
    for character in (0x01..=0xff_u8).filter(|byte| !byte.is_ascii_alphanumeric() && !b" ._-+@(),=/".contains(byte)) {
        assert_name_refused(&[b'a', character, b'b']);
        assert_name_refused(&[b"folder/", &[b'a', character][..], b"/b"].concat());
    }
    // Windows writes a short name of `accipiter.exe` like this.
    assert_name_refused(b"ACCIPI~1.EXE");
    for name in ["\u{e9}", "a\u{202e}b", "\u{ff0f}", "e\u{301}"] {
        assert_name_refused(name.as_bytes());
    }
}

#[test]
fn dlv_3_11_case_7p_point_1_a_zero_byte_in_the_name_of_a_zip() {
    let entry = RawEntry::stored("x", b"").but(|entry| entry.name = b"accipiter.exe\0.txt".to_vec());
    let read = list(Format::Zip, &RawZip::of(&[entry]).bytes());
    assert!(matches!(read, Err(ArchiveError::Ambiguous)), "{read:?}");
}

#[test]
fn dlv_3_11_case_7p_point_1_the_end_of_a_name() {
    for name in [
        "accipiter.exe.",
        "accipiter.exe ",
        "a./b",
        "a /b",
        "a./",
        "...",
        "a/...",
        " ",
        "a. ",
    ] {
        assert_name_refused(name.as_bytes());
    }
    for name in [".a", " a", "a.b", "a b/c", "./a", "./a/./b", "a//b", "./", "a/", "..a"] {
        assert_name_accepted(name);
    }
    assert_name_refused(b".");
    assert_name_refused(b"./.");
}

#[test]
fn dlv_3_11_case_7p_point_1_the_names_of_a_device() {
    for name in [
        "CON",
        "con",
        "Prn",
        "AUX",
        "nul",
        "COM1",
        "com9",
        "LPT1",
        "lpt9",
        "nul.txt",
        "NUL.tar.gz",
        "con .txt",
        "aux/x",
        "x/aux/y",
        "bin/com1.exe",
        "nul/",
    ] {
        assert_name_refused(name.as_bytes());
    }
    for name in [
        "CONSOLE", "com", "COM0", "COM10", "lpt", "LPTx", "xnul", "nul-x", "x.nul", "null", "com1x", "a.con",
    ] {
        assert_name_accepted(name);
    }
}

/// A gzip member of a content, with these flags and what they say that follows the header.
fn member(flags: u8, fields: &[u8], content: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0x1f, 0x8b, 8, flags, 0, 0, 0, 0, 0, 255];
    bytes.extend_from_slice(fields);
    bytes.extend(deflated(content));
    bytes.extend(checksum(content).to_le_bytes());
    bytes.extend((content.len() as u32).to_le_bytes());
    bytes
}

fn assert_gzip_refused(what: &str, bytes: &[u8]) {
    let read = list(Format::TarGzip, bytes);
    assert!(matches!(read, Err(ArchiveError::Ambiguous)), "{what}: {read:?}");
}

fn assert_gzip_accepted(what: &str, bytes: &[u8]) {
    assert_eq!(list(Format::TarGzip, bytes).expect(what).len(), 1);
}

fn tar() -> Vec<u8> {
    tar_of(&[("LICENSE", b"invented licence")])
}

#[test]
fn dlv_3_11_case_7p_point_2_the_flags_of_the_gzip_header() {
    assert_gzip_accepted("no flag", &member(0, b"", &tar()));
    assert_gzip_accepted("a name", &member(8, b"accipiter.tar\0", &tar()));
    assert_gzip_accepted("a long name", &member(8, &[&[b'n'; 5000][..], b"\0"].concat(), &tar()));
    assert_gzip_accepted("an empty name", &member(8, b"\0", &tar()));
    for (what, flags, fields) in [
        ("text", 1, &b""[..]),
        ("a checksum of the header", 2, b"\0\0"),
        ("an extra field", 4, b"\x04\0AB\0\0"),
        ("a comment", 16, b"comment\0"),
        ("a name and a comment", 24, b"name\0comment\0"),
        ("a bit without a meaning", 32, b""),
        ("the last bit", 128, b""),
    ] {
        assert_gzip_refused(what, &member(flags, fields, &tar()));
    }
}

#[test]
fn dlv_3_11_case_7p_point_2_one_gzip_member() {
    let tar = tar();
    let whole = member(0, b"", &tar);
    let (first, last) = tar.split_at(512);
    let end = tar.len() - 512;
    for (what, parts) in [
        ("two halves", vec![member(0, b"", first), member(0, b"", last)]),
        (
            "an end of its own",
            vec![member(0, b"", &tar[..end]), member(0, b"", &tar[end..])],
        ),
        ("an empty one after", vec![whole.clone(), member(0, b"", b"")]),
        ("zeros after", vec![whole.clone(), vec![0; 512]]),
        ("a byte after", vec![whole.clone(), vec![0]]),
        ("another archive after", vec![whole.clone(), whole.clone()]),
    ] {
        assert_gzip_refused(what, &parts.concat());
    }
}

/// The member with a name that makes of its first 512 bytes a tar header.
fn member_that_is_a_tar_header(write: impl Fn(u32) -> [u8; 8], magic: &[u8]) -> Vec<u8> {
    let mut bytes = member(8, &[&[b'0'; 600][..], b"\0"].concat(), &tar());
    bytes[257..257 + magic.len()].copy_from_slice(magic);
    bytes[148..156].fill(b' ');
    let sum: u32 = bytes[..512].iter().map(|byte| u32::from(*byte)).sum();
    bytes[148..156].copy_from_slice(&write(sum));
    bytes
}

#[test]
fn dlv_3_11_case_7p_point_2_a_gzip_stream_that_is_a_tar_header() {
    let text = |text: String| <[u8; 8]>::try_from(text.as_bytes()).expect("8 bytes");
    let binary = |sum: u32| {
        let [a, b, c, d] = sum.to_be_bytes();
        [0x80, 0, 0, 0, a, b, c, d]
    };
    for magic in [&b""[..], b"ustar  "] {
        for (what, bytes) in [
            (
                "7 digits",
                member_that_is_a_tar_header(|sum| text(format!("{sum:07o} ")), magic),
            ),
            (
                "spaces",
                member_that_is_a_tar_header(|sum| text(format!("{sum:7o} ")), magic),
            ),
            (
                "a tab",
                member_that_is_a_tar_header(|sum| text(format!("\t{sum:06o}x")), magic),
            ),
        ] {
            assert_gzip_refused(what, &bytes);
        }
        let other = member_that_is_a_tar_header(|sum| text(format!("{:07o} ", sum + 1)), magic);
        assert_gzip_accepted("another checksum", &other);
    }
    // In base 256 the zero bytes end the name, and what follows is no longer a deflated stream.
    assert_gzip_refused("base 256", &member_that_is_a_tar_header(binary, b"ustar  "));
}

#[test]
fn dlv_3_11_case_7p_point_4_the_checksum_and_the_size_of_a_gzip_stream() {
    let whole = member(0, b"", &tar());
    for from_the_end in [1, 4, 5, 8] {
        let mut bytes = whole.clone();
        let at = bytes.len() - from_the_end;
        bytes[at] ^= 1;
        assert_gzip_refused("another end", &bytes);
    }
    for missing in [1, 8, 9, 20] {
        let read = list(Format::TarGzip, &whole[..whole.len() - missing]);
        assert!(matches!(read, Err(ArchiveError::Unreadable(_))), "{missing}: {read:?}");
    }
}

#[test]
fn dlv_14_7_what_is_not_gzip_cannot_be_read() {
    for bytes in [&b""[..], b"\x1f", b"\x1f\x8b", b"\x1f\x8b\x07\0\0\0\0\0\0\0", &tar()] {
        let read = list(Format::TarGzip, bytes);
        assert!(matches!(read, Err(ArchiveError::Unreadable(_))), "{read:?}");
    }
}
