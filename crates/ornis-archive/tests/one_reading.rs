//! One reading of a tar (DLV-3.9), with the test cases 7l and 7m of `spec/delivery/contract.md`:
//! an archive and a layer are both refused when readers understand them in more than one way.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_archive::{ArchiveError, Entry, Limits, Tally, read_layer, read_tar, read_tar_gzip};
use ornis_findings::{Code, ReleaseFileName, Rule};
use std::io::Read;

/// The path of the program that one reader sees and another does not.
const PROGRAM: &str = "usr/local/bin/ceyx";

/// A header of this type, path and size in the POSIX or the GNU form, changed by `change` before
/// its checksum is written.
fn block(posix: bool, kind: u8, path: &str, size: u64, change: impl FnOnce(&mut [u8; 512])) -> Vec<u8> {
    let mut header = if posix {
        tar::Header::new_ustar()
    } else {
        tar::Header::new_gnu()
    };
    header.set_entry_type(tar::EntryType::new(kind));
    header.set_mode(0o755);
    header.set_size(size);
    header.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
    change(header.as_mut_bytes());
    header.set_cksum();
    header.as_bytes().to_vec()
}

fn padded(content: &[u8]) -> Vec<u8> {
    let mut content = content.to_vec();
    content.resize(content.len().next_multiple_of(512), 0);
    content
}

/// An entry with its content.
fn entry(kind: u8, path: &str, content: &[u8]) -> Vec<u8> {
    let mut bytes = block(true, kind, path, content.len() as u64, |_| {});
    bytes.extend_from_slice(&padded(content));
    bytes
}

/// The records of the POSIX form.
fn records(records: &[(&str, &[u8])]) -> Vec<u8> {
    let mut text = Vec::new();
    for (name, value) in records {
        let rest = name.len() + value.len() + 3;
        let length = (1..)
            .find(|digits| (rest + digits).to_string().len() == *digits)
            .expect("a length")
            + rest;
        text.extend_from_slice(format!("{length} {name}=").as_bytes());
        text.extend_from_slice(value);
        text.push(b'\n');
    }
    text
}

fn extended(kind: u8, given: &[(&str, &[u8])]) -> Vec<u8> {
    entry(kind, "extended", &records(given))
}

fn file() -> Vec<u8> {
    entry(b'0', "other", b"program")
}

fn archive(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = parts.concat();
    bytes.extend_from_slice(&[0_u8; 1024]);
    bytes
}

/// What each reader makes of the bytes: as an archive, compressed and not, and as a layer.
fn readings(bytes: &[u8]) -> [Result<Vec<Entry>, ArchiveError>; 3] {
    let limits = Limits::DLV_14_11;
    let mut layer = Vec::new();
    let read = read_layer(
        bytes,
        &mut Tally::new(limits),
        &mut |entry: &Entry, _: &mut dyn Read| {
            layer.push(entry.clone());
            Ok(())
        },
    );
    [
        read_tar(bytes, limits, &mut ornis_archive::list_only),
        read_tar_gzip(support::gzip(bytes).as_slice(), limits, &mut ornis_archive::list_only),
        read.map(|()| layer),
    ]
}

fn assert_refused(what: &str, parts: &[Vec<u8>]) {
    for reading in readings(&archive(parts)) {
        assert!(matches!(reading, Err(ArchiveError::Ambiguous)), "{what}: {reading:?}");
    }
}

fn assert_paths(what: &str, parts: &[Vec<u8>], expected: &[&str]) {
    for reading in readings(&archive(parts)) {
        let entries = reading.expect(what);
        let paths: Vec<&str> = entries.iter().map(Entry::path).collect();
        assert_eq!(paths, expected, "{what}");
    }
}

#[test]
fn dlv_3_9_case_7l_a_header_of_another_form() {
    let magic = |text: &'static [u8; 8]| move |block: &mut [u8; 512]| block[257..265].copy_from_slice(text);
    for text in [
        b"ustar\x0011",
        b"ustar 00",
        b"ustar\0  ",
        b"ustar  0",
        b"\0\0\0\0\0\0\0\0",
        b"USTAR\x0000",
    ] {
        assert_refused("a magic", &[block(true, b'0', PROGRAM, 0, magic(text))]);
        let name = [PROGRAM.as_bytes(), b"\0"].concat();
        let long = block(false, b'L', "long", name.len() as u64, magic(text));
        assert_refused("the magic of a long name", &[long, padded(&name), file()]);
        let given = records(&[("path", PROGRAM.as_bytes())]);
        let long = block(true, b'x', "long", given.len() as u64, magic(text));
        assert_refused("the magic of records", &[long, padded(&given), file()]);
    }
}

#[test]
fn dlv_3_9_case_7l_a_header_whose_path_starts_elsewhere_for_some_readers() {
    let star = |block: &mut [u8; 512]| block[508..512].copy_from_slice(b"tar\0");
    assert_refused("the end of another form", &[block(true, b'0', "ceyx", 0, star)]);
    let folder = |block: &mut [u8; 512]| block[345..358].copy_from_slice(b"usr/local/bin");
    assert_refused("times that are a folder", &[block(false, b'0', "ceyx", 0, folder)]);
}

#[test]
fn dlv_3_9_case_7l_a_value_given_twice() {
    let path = PROGRAM.as_bytes();
    let long = |kind: u8, text: &[u8]| {
        let text = [text, b"\0"].concat();
        [block(false, kind, "long", text.len() as u64, |_| {}), padded(&text)].concat()
    };
    for (name, value) in [("path", path), ("linkpath", path), ("size", b"7")] {
        let twice = extended(b'x', &[(name, value), (name, value)]);
        assert_refused("twice in one header", &[twice, file()]);
        let once = extended(b'x', &[(name, value)]);
        assert_refused("in two headers", &[once.clone(), once, file()]);
    }
    assert_refused("two long names", &[long(b'L', path), long(b'L', b"x"), file()]);
    assert_refused("two long targets", &[long(b'K', path), long(b'K', b"x"), file()]);
    let record = extended(b'x', &[("path", path)]);
    assert_refused("a long name and a record", &[long(b'L', b"x"), record.clone(), file()]);
    assert_refused("a record and a long name", &[record.clone(), long(b'L', b"x"), file()]);
    let target = extended(b'x', &[("linkpath", path)]);
    assert_refused("a long target and a record", &[long(b'K', b"x"), target, file()]);
    let comment = extended(b'x', &[("comment", b"x")]);
    assert_refused("a header that hides another", &[record, comment, file()]);
}

#[test]
fn dlv_3_9_case_7l_a_value_that_is_empty_or_has_a_zero_byte() {
    for name in ["path", "linkpath", "size"] {
        for value in [&b""[..], b"usr\0x", b"\0"] {
            assert_refused(name, &[extended(b'x', &[(name, value)]), file()]);
        }
    }
    for kind in *b"LK" {
        for text in [&b"\0"[..], b"usr\0x\0", b"", b"usr\0\0", b"usr\0\0\0"] {
            let long = block(false, kind, "long", text.len() as u64, |_| {});
            assert_refused("a long text", &[long, padded(text), file()]);
        }
    }
}

#[test]
fn dlv_3_9_case_7l_records_that_are_not_well_formed() {
    for text in [
        &b"path"[..],
        b"99 path=x\n",
        b"8 path=x\n",
        b"9 path=x ",
        b"+9 path=x\n",
        b"5 =x\n",
        b"7 path\n",
    ] {
        assert_refused("records", &[entry(b'x', "extended", text), file()]);
    }
    for size in [&b"+7"[..], b"-1", b"7 ", b"0x7", b"99999999999999999999"] {
        assert_refused("a size", &[extended(b'x', &[("size", size)]), file()]);
    }
}

#[test]
fn dlv_3_9_case_7l_a_sparse_file() {
    for name in [
        "GNU.sparse.name",
        "GNU.sparse.major",
        "GNU.sparse.map",
        "SCHILY.realsize",
    ] {
        assert_refused(name, &[extended(b'x', &[(name, PROGRAM.as_bytes())]), file()]);
        assert_refused(name, &[extended(b'g', &[(name, PROGRAM.as_bytes())]), file()]);
    }
    assert_refused("a sparse file of GNU", &[block(false, b'S', PROGRAM, 0, |_| {})]);
}

#[test]
fn dlv_3_9_case_7l_a_global_header_that_names_an_entry() {
    for (name, value) in [("path", PROGRAM.as_bytes()), ("linkpath", b"x"), ("size", b"7")] {
        assert_refused(name, &[extended(b'g', &[(name, value)]), file()]);
    }
    let path = extended(b'x', &[("path", PROGRAM.as_bytes())]);
    let global = extended(b'g', &[("comment", b"x")]);
    assert_refused("between a header and its entry", &[path, global, file()]);
}

#[test]
fn dlv_3_9_case_7l_a_size_or_a_name_that_does_not_fit_the_entry() {
    let inside = archive(&[entry(b'0', PROGRAM, b"program")]);
    for kind in *b"123456" {
        assert_refused("a size", &[entry(kind, "x", &inside)]);
        let size = extended(b'x', &[("size", b"512")]);
        assert_refused(
            "a size of a record",
            &[size, block(true, kind, "x", 0, |_| {}), vec![0; 512]],
        );
        let size = extended(b'x', &[("size", b"0")]);
        assert_refused("a size that a record hides", &[size, entry(kind, "x", b"x")]);
    }
    for kind in [0, b'0', b'1', b'2', b'3', b'7'] {
        assert_refused("a name", &[block(true, kind, "usr/local/", 0, |_| {})]);
        let long = extended(b'x', &[("path", b"usr/local/")]);
        assert_refused("a long name", &[long, block(true, kind, "x", 0, |_| {})]);
    }
}

#[test]
fn dlv_3_9_case_7l_what_follows_the_end() {
    let empty = vec![0_u8; 512];
    for (what, rest) in [
        (
            "an entry after one empty block",
            vec![empty.clone(), entry(b'0', PROGRAM, b"program")],
        ),
        (
            "an entry after two",
            vec![empty.clone(), empty.clone(), entry(b'0', PROGRAM, b"program")],
        ),
        ("one byte", vec![empty.clone(), vec![0; 100], vec![1]]),
    ] {
        assert_refused(what, &[vec![file()], rest].concat());
    }
    let long = extended(b'x', &[("path", PROGRAM.as_bytes())]);
    assert_refused("a header without its entry", &[file(), long]);
}

#[test]
fn dlv_3_9_a_size_that_is_not_a_number_for_every_reader() {
    for size in [
        b"            ",
        b"\0\0\0\0\0\0\0\0\0\0\0\0",
        b"0000000001 2",
        b"00000000019\0",
        b"0000\x000000007",
        b"-0000000001\0",
    ] {
        let change = |block: &mut [u8; 512]| block[124..136].copy_from_slice(size);
        assert_refused("a size", &[block(true, b'0', PROGRAM, 0, change)]);
    }
    let binary = |block: &mut [u8; 512]| block[124..136].copy_from_slice(b"\x80\0\0\0\0\0\0\0\0\0\0\x07");
    let parts = [block(false, b'0', "x", 0, binary), padded(b"program")];
    assert_paths("a binary size", &parts, &["x"]);
}

#[test]
fn dlv_3_9_a_type_that_readers_do_not_share() {
    for kind in *b"XNMVDAZ" {
        assert_refused("a type", &[block(true, kind, PROGRAM, 0, |_| {})]);
    }
}

#[test]
fn dlv_3_9_a_block_that_is_not_a_header_cannot_be_read() {
    let mut bytes = archive(&[file()]);
    bytes[0] ^= 1;
    for reading in readings(&bytes) {
        assert!(matches!(reading, Err(ArchiveError::Unreadable(_))), "{reading:?}");
    }
    let whole = archive(&[file()]);
    for length in [100, 512, 515, 700] {
        for reading in readings(&whole[..length]) {
            assert!(
                matches!(reading, Err(ArchiveError::Unreadable(_))),
                "{length}: {reading:?}"
            );
        }
    }
}

#[test]
fn dlv_3_9_a_tar_with_more_than_one_reading_is_an_unsafe_archive() {
    let file = ReleaseFileName::new("ceyx-0.2.0-linux-x86-64.tar.gz").expect("a name");
    let finding = ArchiveError::Ambiguous.finding(&file).expect("a finding");
    assert_eq!(finding.code(), Code::ArchiveUnsafe);
    assert_eq!(finding.rule(), Rule::DLV_3_5);
}

#[test]
fn dlv_3_9_case_7m_what_the_usual_tools_write_is_accepted() {
    let long = format!("usr/{}/x", "a".repeat(120));
    let text = [long.as_bytes(), b"\0"].concat();
    let name = [
        block(false, b'L', "././@LongLink", text.len() as u64, |_| {}),
        padded(&text),
    ]
    .concat();
    assert_paths(
        "a long name",
        &[name.clone(), block(false, b'0', "x", 0, |_| {})],
        &[&long],
    );
    let both = [
        name,
        block(false, b'K', "././@LongLink", text.len() as u64, |_| {}),
        padded(&text),
        block(false, b'2', "x", 0, |_| {}),
    ];
    assert_paths("a long name and a long target", &both, &[&long]);
    let given = extended(b'x', &[("path", long.as_bytes()), ("size", b"7"), ("mtime", b"1.5")]);
    assert_paths("a long name of records", &[given, file()], &[&long]);
    let global = block(true, b'g', "/tmp/GlobalHead.1.1", 13, |_| {});
    assert_paths(
        "a comment for every entry",
        &[global, padded(b"13 comment=x\n"), file()],
        &["other"],
    );
    let attribute = extended(b'x', &[("SCHILY.xattr.security.capability", b"\x01\0\0\x02")]);
    assert_paths("an extended attribute", &[attribute, file()], &["other"]);
    let folder = [
        block(false, b'5', "./", 0, |_| {}),
        block(false, b'5', "./usr/", 0, |_| {}),
    ];
    assert_paths("a name after a dot", &folder, &["./", "./usr/"]);
    let prefix = |block: &mut [u8; 512]| block[345..354].copy_from_slice(b"usr/local");
    assert_paths(
        "a folder of a header",
        &[block(true, b'0', "x", 0, prefix)],
        &["usr/local/x"],
    );
    assert_paths("padding", &[file(), vec![0; 10_240]], &["other"]);
}

#[test]
fn dlv_3_9_the_reader_and_the_usual_library_see_the_same_entries() {
    let long = "d/".repeat(300) + "x";
    let mut builder = tar::Builder::new(Vec::new());
    for (path, content) in [("a", &b"1"[..]), (long.as_str(), b"22"), ("b", b"")] {
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        builder.append_data(&mut header, path, content).expect("an entry");
    }
    let bytes = builder.into_inner().expect("an archive");
    let mut library = tar::Archive::new(bytes.as_slice());
    let expected: Vec<(String, u64, u64)> = library
        .entries()
        .expect("entries")
        .map(|entry| {
            let entry = entry.expect("an entry");
            let path = String::from_utf8(entry.path_bytes().into_owned()).expect("text");
            (path, entry.size(), entry.raw_file_position())
        })
        .collect();
    for reading in readings(&bytes) {
        let entries = reading.expect("a readable archive");
        let seen: Vec<_> = entries
            .iter()
            .map(|entry| (entry.path().to_owned(), entry.size(), entry.start()))
            .collect();
        assert_eq!(seen, expected);
    }
}
