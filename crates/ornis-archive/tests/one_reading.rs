//! One form of a tar (DLV-3.9), with the test cases 7l and 7m of `spec/delivery/contract.md`: an
//! archive and a layer are both refused when anything in them departs from the form.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, Tally, read_layer, read_tar, read_tar_gzip};
use ornis_findings::{Code, ReleaseFileName, Rule};
use std::io::Read;

/// The path of the program that one reader sees and another does not.
const PROGRAM: &str = "usr/local/bin/ceyx";

/// The two forms of a header.
#[derive(Clone, Copy)]
enum Form {
    Posix,
    Gnu,
}
use Form::{Gnu, Posix};

/// A header of this type, path and size, changed by `change` before its checksum is written.
fn block(form: Form, kind: u8, path: &str, size: u64, change: impl FnOnce(&mut [u8; 512])) -> Vec<u8> {
    let mut block = [0_u8; 512];
    block[..path.len()].copy_from_slice(path.as_bytes());
    block[100..108].copy_from_slice(b"0000755\0");
    block[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
    block[156] = kind;
    if matches!(kind, b'1' | b'2') {
        block[157] = b'x';
    }
    block[257..265].copy_from_slice(match form {
        Posix => b"ustar\x0000",
        Gnu => b"ustar  \0",
    });
    change(&mut block);
    with_checksum(block, i64::from)
}

fn with_checksum(mut block: [u8; 512], value: impl Fn(u8) -> i64) -> Vec<u8> {
    block[148..156].fill(b' ');
    let sum: i64 = block.iter().map(|byte| value(*byte)).sum();
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    block.to_vec()
}

fn same(_: &mut [u8; 512]) {}

fn padded(content: &[u8]) -> Vec<u8> {
    let mut content = content.to_vec();
    content.resize(content.len().next_multiple_of(512), 0);
    content
}

/// An entry with its content.
fn entry(form: Form, kind: u8, path: &str, content: &[u8]) -> Vec<u8> {
    let mut bytes = block(form, kind, path, content.len() as u64, same);
    bytes.extend_from_slice(&padded(content));
    bytes
}

/// An extended header `x` with these records.
fn extended(records: &[(&str, &[u8])]) -> Vec<u8> {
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
    entry(Posix, b'x', "extended", &text)
}

/// A long name `L` or a long target `K`.
fn long(kind: u8, text: &[u8]) -> Vec<u8> {
    entry(Gnu, kind, "././@LongLink", &[text, b"\0"].concat())
}

fn file() -> Vec<u8> {
    entry(Posix, b'0', "other", b"program")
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
    assert_bytes_refused(what, &archive(parts));
}

fn assert_bytes_refused(what: &str, bytes: &[u8]) {
    for reading in readings(bytes) {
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
fn dlv_3_9_case_7l_point_1_the_magic_and_the_version() {
    let magic = |text: &'static [u8; 8]| move |block: &mut [u8; 512]| block[257..265].copy_from_slice(text);
    for text in [
        b"ustar\x0011",
        b"ustar 00",
        b"ustar\0  ",
        b"ustar  0",
        b"\0\0\0\0\0\0\0\0",
        b"USTAR\x0000",
    ] {
        assert_refused("an entry", &[block(Posix, b'0', PROGRAM, 0, magic(text))]);
        let name = [PROGRAM.as_bytes(), b"\0"].concat();
        for kind in *b"LKx" {
            let header = block(Posix, kind, "long", name.len() as u64, magic(text));
            assert_refused("an extended header", &[header, padded(&name), file()]);
        }
    }
}

#[test]
fn dlv_3_9_case_7l_point_1_what_follows_the_device_numbers() {
    let put =
        |at: usize, text: &'static [u8]| move |block: &mut [u8; 512]| block[at..at + text.len()].copy_from_slice(text);
    for (at, text) in [(500, &b"x"[..]), (508, b"tar\0"), (511, b"\x01")] {
        assert_refused(
            "the end of a POSIX header",
            &[block(Posix, b'0', "ceyx", 0, put(at, text))],
        );
    }
    for (at, text) in [
        (345, &b"usr/local/bin"[..]),
        (345, b"\t1          1           /../usr/local/bin"),
        (345, b"00000000001\x0000000000001\0"),
        (400, b"x"),
        (511, b"\x01"),
    ] {
        assert_refused("a GNU header", &[block(Gnu, b'0', "ceyx", 0, put(at, text))]);
    }
}

#[test]
fn dlv_3_9_case_7l_point_2_the_numbers() {
    let fields = [(100, 8), (108, 8), (116, 8), (124, 12), (136, 12), (329, 8), (337, 8)];
    for (at, length) in fields {
        for text in [
            &b"\t0000001"[..],
            b"        ",
            b"000 0001",
            b"0000008\0",
            b"\x000000001",
            b"-000001\0",
            b"0000001\n",
            b"0x00001\0",
        ] {
            let change = |block: &mut [u8; 512]| {
                block[at..at + length].fill(0);
                block[at..at + 8].copy_from_slice(text);
            };
            assert_refused(&format!("{at} {text:?}"), &[block(Posix, b'0', PROGRAM, 0, change)]);
        }
        let zero = |block: &mut [u8; 512]| block[at..at + length].fill(0);
        assert_paths("a field of zero bytes", &[block(Posix, b'0', "x", 0, zero)], &["x"]);
        let spaces = |block: &mut [u8; 512]| {
            block[at..at + length].fill(0);
            block[at..at + 8].copy_from_slice(b"  0 \0 \0 ");
        };
        assert_paths("spaces", &[block(Posix, b'0', "x", 0, spaces)], &["x"]);
        let binary = |first: u8| {
            move |block: &mut [u8; 512]| {
                block[at..at + length].fill(0);
                block[at] = first;
            }
        };
        let is_allowed = matches!(at, 108 | 116 | 124 | 136);
        if is_allowed {
            assert_paths("base 256", &[block(Gnu, b'0', "x", 0, binary(0x80))], &["x"]);
        } else {
            assert_refused("base 256", &[block(Gnu, b'0', "x", 0, binary(0x80))]);
        }
        for first in [0xff, 0xc0, 0x81] {
            assert_refused(
                "a negative or a huge number",
                &[block(Gnu, b'0', "x", 0, binary(first))],
            );
        }
    }
    let size = |block: &mut [u8; 512]| block[124..136].copy_from_slice(b"\x80\0\0\0\0\0\0\0\0\0\0\x07");
    let parts = [block(Gnu, b'0', "x", 0, size), padded(b"program")];
    assert_paths("a size in base 256", &parts, &["x"]);
}

#[test]
fn dlv_3_9_case_7l_point_2_the_checksum_of_signed_bytes() {
    let mut header: [u8; 512] = block(Posix, b'0', "x", 0, same).try_into().expect("a block");
    header[0] = 0xe9;
    let signed = with_checksum(header, |byte| i64::from(byte.cast_signed()));
    assert_refused("the first header", std::slice::from_ref(&signed));
    assert_refused("a later header", &[file(), signed]);
    let unsigned = with_checksum(header, i64::from);
    let [plain, compressed, layer] = readings(&archive(&[unsigned]));
    for reading in [plain, layer] {
        assert_eq!(reading.expect("unsigned bytes")[0].path(), "\u{fffd}");
    }
    // Its name is not one of an archive (DLV-3.11).
    assert!(matches!(compressed, Err(ArchiveError::Ambiguous)));
}

#[test]
fn dlv_3_9_case_7l_point_3_the_types() {
    for kind in *b"7gSXNMVDAZ89\x01" {
        assert_refused("a type", &[block(Posix, kind, PROGRAM, 0, same)]);
        assert_refused("a type", &[block(Gnu, kind, PROGRAM, 0, same)]);
    }
    for kind in *b"\x000123456" {
        assert_paths("a type", &[block(Posix, kind, "x", 0, same)], &["x"]);
    }
}

#[test]
fn dlv_3_9_case_7l_point_3_the_extended_headers_of_an_entry() {
    let path = PROGRAM.as_bytes();
    let record = extended(&[("path", path)]);
    let harmless = extended(&[("uname", b"x")]);
    for (what, headers) in [
        ("two x", vec![record.clone(), record.clone()]),
        ("two x of other records", vec![record.clone(), harmless.clone()]),
        ("two long names", vec![long(b'L', path), long(b'L', b"x")]),
        ("two long targets", vec![long(b'K', path), long(b'K', b"x")]),
        ("a long name and x", vec![long(b'L', b"x"), harmless.clone()]),
        ("x and a long name", vec![harmless.clone(), long(b'L', b"x")]),
        ("x and a long target", vec![harmless.clone(), long(b'K', b"x")]),
        ("a long target and x", vec![long(b'K', b"x"), harmless.clone()]),
    ] {
        assert_refused(what, &[headers, vec![file()]].concat());
    }
    for header in [record, harmless, long(b'L', path), long(b'K', path)] {
        assert_refused("a header without its entry", &[file(), header]);
    }
    let global = entry(Posix, b'g', PROGRAM, b"13 comment=x\n");
    assert_refused("a global header", &[global, file()]);
}

#[test]
fn dlv_3_9_case_7l_point_3_the_sizes_and_the_names() {
    let inside = archive(&[entry(Posix, b'0', PROGRAM, b"program")]);
    let nothing = || extended(&[("size", b"0")]);
    for kind in *b"123456" {
        assert_refused("a size", &[entry(Posix, kind, "x", &inside)]);
        let size = extended(&[("size", b"512")]);
        let parts = [size, block(Posix, kind, "x", 0, same), vec![0; 512]];
        assert_refused("a size of a record", &parts);
        assert_refused(
            "a size that a record hides",
            &[nothing(), entry(Posix, kind, "x", b"x")],
        );
    }
    for kind in *b"\x0001234" {
        assert_refused("a name", &[block(Posix, kind, "usr/local/", 0, same)]);
        let record = extended(&[("path", b"usr/local/")]);
        assert_refused("a long name", &[record, block(Posix, kind, "x", 0, same)]);
    }
}

#[test]
fn dlv_3_9_case_7l_point_3_the_name_of_a_folder_that_another_one_hides() {
    let hidden = || block(Posix, 0, "usr/local/", 7, same);
    for name in [extended(&[("path", b"x")]), long(b'L', b"x")] {
        assert_refused("a file or a folder", &[name, hidden(), padded(b"program")]);
    }
    // A tool cuts a long name in the header, there where the name of a folder may end. With the
    // type `0` every reader takes the long name.
    let name = [&[b'f'; 99][..], b"/tool"].concat();
    let path = std::str::from_utf8(&name).expect("a text");
    for (form, long_name) in [(Gnu, long(b'L', &name)), (Posix, extended(&[("path", &name)]))] {
        for kind in *b"012" {
            let content = if kind == b'0' { &b"program"[..] } else { b"" };
            let cut = block(form, kind, &path[..100], content.len() as u64, same);
            assert_paths("a cut name", &[long_name.clone(), cut, padded(content)], &[path]);
        }
    }
}

#[test]
fn dlv_3_9_case_7l_point_4_the_records() {
    for name in [
        "comment",
        "hdrcharset",
        "charset",
        "GNU.sparse.name",
        "GNU.sparse.major",
        "SCHILY.realsize",
        "SCHILY.xattr.trusted.overlay.redirect",
        "SCHILY.xattr.trusted.overlay.opaque",
        "SCHILY.xattr.user.x",
        "SCHILY.acl.access",
        "LIBARCHIVE.symlinktype",
        "LIBARCHIVE.xattr.security.capability",
        "PATH",
        "path ",
        "",
    ] {
        assert_refused(name, &[extended(&[(name, PROGRAM.as_bytes())]), file()]);
    }
    let allowed: [(&str, &[u8]); 13] = [
        ("uid", b"1"),
        ("gid", b"1"),
        ("uname", b"x"),
        ("gname", b"x"),
        ("mtime", b"1.5"),
        ("atime", b"1.5"),
        ("ctime", b"1.5"),
        ("SCHILY.dev", b"1"),
        ("SCHILY.ino", b"1"),
        ("SCHILY.nlink", b"1"),
        ("SCHILY.fflags", b"x"),
        ("LIBARCHIVE.creationtime", b"1"),
        ("SCHILY.xattr.security.capability", b"\x01\0\0\x02"),
    ];
    assert_paths("every record", &[extended(&allowed), file()], &["other"]);
    for (name, value) in allowed
        .into_iter()
        .chain([("path", &b"x"[..]), ("linkpath", b"x"), ("size", b"7")])
    {
        assert_paths(
            "once",
            &[extended(&[(name, value)]), file()],
            &[if name == "path" { "x" } else { "other" }],
        );
        assert_refused("twice", &[extended(&[(name, value), (name, value)]), file()]);
    }
}

#[test]
fn dlv_3_9_case_7l_point_4_the_form_of_a_record() {
    for text in [
        &b"path"[..],
        b"99 path=x\n",
        b"8 path=x\n",
        b"9 path=x ",
        b"+9 path=x\n",
        b"010 path=x\n",
        b"011 path=x\n",
        b" 10 path=x\n",
        b"10\tpath=x\n",
        b"5 =x\n",
        b"7 path\n",
        b"10 path=x\n\0\0",
        b"0 ",
    ] {
        assert_refused("a record", &[entry(Posix, b'x', "extended", text), file()]);
    }
    for size in [&b"+7"[..], b"-1", b"7 ", b"0x7", b"", b"99999999999999999999"] {
        assert_refused("a size", &[extended(&[("size", size)]), file()]);
    }
}

#[test]
fn dlv_3_9_point_4_a_record_ends_where_its_length_says() {
    let long = format!("usr/{}\n{}/file", "long".repeat(20), "long".repeat(20));
    let capability = ("SCHILY.xattr.security.capability", &b"\x01\n\x02\n"[..]);
    let path = ("path", long.as_bytes());
    for records in [&[path][..], &[capability, path], &[path, capability]] {
        let [archive, compressed, layer] = readings(&archive(&[extended(records), file()]));
        for reading in [archive, layer] {
            let entries = reading.expect("a line end in a value");
            assert_eq!(entries.iter().map(Entry::path).collect::<Vec<_>>(), [&long]);
        }
        // The archive of a module has no such name (DLV-3.11).
        assert!(matches!(compressed, Err(ArchiveError::Ambiguous)), "{compressed:?}");
    }
    let target = [extended(&[("linkpath", b"a\nb")]), entry(Posix, b'2', "link", b"")];
    let [_, _, layer] = readings(&archive(&target));
    let entries = layer.expect("a line end in a target");
    assert_eq!(entries.first().and_then(Entry::target_bytes), Some(&b"a\nb"[..]));
}

#[test]
fn dlv_3_9_case_7l_point_5_the_names() {
    for name in ["path", "linkpath"] {
        for value in [&b""[..], b"usr\0x", b"usr\0", b"\0"] {
            assert_refused(name, &[extended(&[(name, value)]), file()]);
        }
    }
    for kind in *b"LK" {
        for text in [&b""[..], b"\0", b"usr\0x\0", b"usr\0\0"] {
            assert_refused("a long text", &[entry(Gnu, kind, "long", text), file()]);
        }
    }
    assert_refused("an empty path", &[block(Posix, b'0', "", 0, same)]);
    let no_target = |block: &mut [u8; 512]| block[157] = 0;
    for kind in *b"12" {
        assert_refused("an empty target", &[block(Posix, kind, "x", 0, no_target)]);
    }
    for at in [0, 157, 345] {
        let inside = |block: &mut [u8; 512]| block[at..at + 5].copy_from_slice(b"usr\0x");
        assert_refused("a zero byte in a field", &[block(Posix, b'2', "x", 0, inside)]);
    }
}

#[test]
fn dlv_3_9_case_7l_point_6_the_end() {
    let hidden = entry(Posix, b'0', PROGRAM, b"program");
    for (what, rest) in [
        ("nothing", vec![]),
        ("one empty block", vec![0; 512]),
        ("less than two", vec![0; 1023]),
        (
            "an entry after one",
            [vec![0; 512], hidden.clone(), vec![0; 1024]].concat(),
        ),
        ("an entry after two", [vec![0; 1024], hidden, vec![0; 1024]].concat()),
        ("one byte", [vec![0; 2000], vec![1]].concat()),
    ] {
        assert_bytes_refused(what, &[file(), rest].concat());
    }
    for zeros in [1024, 1025, 10_240] {
        for reading in readings(&[file(), vec![0; zeros]].concat()) {
            assert_eq!(reading.expect("an archive").len(), 1);
        }
    }
}

#[test]
fn dlv_3_9_what_is_not_a_tar_cannot_be_read() {
    let mut bytes = archive(&[file(), file()]);
    bytes[0] ^= 1;
    for bytes in [&bytes[..], b"", b"not a tar", &[b'x'; 2048]] {
        for reading in readings(bytes) {
            assert!(matches!(reading, Err(ArchiveError::Unreadable(_))), "{reading:?}");
        }
    }
    let whole = archive(&[file()]);
    for length in [100, 512, 515, 700, 1030] {
        for reading in readings(&whole[..length]) {
            assert!(
                matches!(reading, Err(ArchiveError::Unreadable(_))),
                "{length}: {reading:?}"
            );
        }
    }
    assert_refused("a later block that is not a header", &[file(), vec![b'x'; 512]]);
}

#[test]
fn dlv_3_9_another_form_is_an_unsafe_archive() {
    let file = ReleaseFileName::new("ceyx-0.2.0-linux-x86-64.tar.gz").expect("a name");
    let finding = ArchiveError::Ambiguous.finding(&file).expect("a finding");
    assert_eq!(finding.code(), Code::ArchiveUnsafe);
    assert_eq!(finding.rule(), Rule::DLV_3_5);
}

/// A tar that a tool wrote of one invented tree: `./`, `./usr/` with a folder of 120 characters
/// and a file in it, a program, a hard link to it and a symbolic link to the file.
const TOOLS: [(&str, &[u8]); 8] = [
    ("GNU tar, GNU", include_bytes!("data/gnu-tar-gnu.tar")),
    ("GNU tar, POSIX", include_bytes!("data/gnu-tar-posix.tar")),
    ("bsdtar, GNU", include_bytes!("data/bsdtar-gnutar.tar")),
    ("bsdtar, POSIX", include_bytes!("data/bsdtar-pax.tar")),
    ("Go, GNU", include_bytes!("data/go-gnu.tar")),
    ("Go, POSIX", include_bytes!("data/go-pax.tar")),
    ("Python, GNU", include_bytes!("data/python-gnu.tar")),
    ("Python, POSIX", include_bytes!("data/python-pax.tar")),
];

#[test]
fn dlv_3_9_case_7m_what_the_usual_tools_write_is_accepted() {
    let long = "long".repeat(30);
    for (tool, bytes) in TOOLS {
        for reading in readings(bytes) {
            let entries = reading.expect(tool);
            let mut paths: Vec<String> = entries.iter().map(Entry::normalized_path).collect();
            paths.sort();
            let expected = [
                String::new(),
                "usr".to_owned(),
                "usr/link".to_owned(),
                format!("usr/{long}"),
                format!("usr/{long}/file"),
                "usr/tool".to_owned(),
                "usr/tool-again".to_owned(),
            ];
            assert_eq!(paths, expected, "{tool}");
            let hard_links = entries
                .iter()
                .filter(|entry| matches!(entry.kind(), EntryKind::HardLink(_)));
            assert_eq!(hard_links.count(), 1, "{tool}");
            let target = entries.iter().find_map(|entry| match entry.kind() {
                EntryKind::SymbolicLink(target) => Some(target.clone()),
                _ => None,
            });
            assert_eq!(target, Some(format!("{long}/file")), "{tool}");
        }
    }
}

#[test]
fn dlv_3_9_case_7m_the_folder_of_a_posix_header() {
    let folder = |block: &mut [u8; 512]| block[345..354].copy_from_slice(b"usr/local");
    assert_paths("a folder", &[block(Posix, b'0', "x", 0, folder)], &["usr/local/x"]);
}
