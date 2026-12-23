//! The form of a zip archive (DLV-3.10, DLV-3.11), with the test cases 7p and 7q of
//! `spec/delivery/contract.md`: each archive departs from the form in one thing.
#![allow(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/raw_zip.rs"]
mod raw_zip;
mod support;

use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, read_zip};
use raw_zip::{RawEntry, RawZip, SIZES_AFTER, deflated, field, long, short};
use std::io::{Cursor, Read};
use support::{Format, list};

const CONTENT: &[u8] = b"an invented content, an invented content";

fn read(entries: &[RawEntry]) -> Result<Vec<Entry>, ArchiveError> {
    list(Format::Zip, &RawZip::of(entries).bytes())
}

fn assert_accepted(what: &str, entry: RawEntry) -> Entry {
    read(&[entry]).expect(what).pop().expect(what)
}

fn assert_refused(what: &str, entry: RawEntry) {
    assert_bytes_refused(what, &RawZip::of(&[entry]).bytes());
}

fn assert_bytes_refused(what: &str, bytes: &[u8]) {
    let read = list(Format::Zip, bytes);
    assert!(matches!(read, Err(ArchiveError::Ambiguous)), "{what}: {read:?}");
}

fn stored() -> RawEntry {
    RawEntry::stored("x", CONTENT)
}

fn deflate() -> RawEntry {
    RawEntry::deflated("x", CONTENT)
}

fn after() -> RawEntry {
    RawEntry::with_sizes_after("x", CONTENT)
}

fn two() -> RawZip {
    RawZip::of(&[stored(), RawEntry::deflated("y", CONTENT)])
}

#[test]
fn dlv_3_11_the_archives_of_these_tests_are_accepted() {
    for entry in [stored(), deflate(), after()] {
        assert_eq!(assert_accepted("a file", entry).kind(), &EntryKind::File);
    }
    assert_eq!(list(Format::Zip, &two().bytes()).expect("two files").len(), 2);
}

#[test]
fn dlv_3_11_case_7p_the_system_that_made_an_entry() {
    for system in [0, 3, 10, 11, 14] {
        assert_accepted("a system", stored().but(|entry| entry.system = system));
    }
    for system in [1, 2, 4, 7, 19, 255] {
        assert_refused("another system", stored().but(|entry| entry.system = system));
    }
}

#[test]
fn dlv_3_11_case_7p_the_method_and_the_flags() {
    for method in [1, 6, 9, 12, 14, 93, 99] {
        assert_refused("a method", stored().but(|entry| entry.method = method));
    }
    for bit in [0, 6, 13] {
        let listed = stored().but(|entry| entry.flags = 1 << bit);
        assert_refused("encrypted in the directory", listed);
        let local = stored().but(|entry| entry.local_flags = 1 << bit);
        assert_refused("encrypted in the local header", local);
    }
    let text = stored().but(|entry| {
        entry.flags = 1 << 11;
        entry.local_flags = 1 << 11;
    });
    assert_accepted("a name in UTF-8", text);
}

#[test]
fn dlv_3_11_case_7p_a_comment_of_an_entry() {
    assert_refused("a comment", stored().but(|entry| entry.comment = b"c".to_vec()));
}

#[test]
fn dlv_3_11_case_7p_the_extra_fields() {
    for kind in [0x000a, 0x5455, 0x5855, 0x7855, 0x7875] {
        let entry = stored().but(|entry| {
            entry.extra = field(kind, b"time");
            entry.local_extra = field(kind, b"");
        });
        assert_accepted("a field", entry);
    }
    // Another name, in the form of Info-ZIP, and other fields that some readers look at.
    let name = [&[1][..], &short(&[raw_zip::checksum(b"x")]), b"other"].concat();
    let same_name = [&[1][..], &short(&[raw_zip::checksum(b"x")]), b"x"].concat();
    for (kind, content) in [
        (0x7075, &name[..]),
        (0x7075, &same_name),
        (0x6375, &name),
        (0x9901, b"\x02\0AE\x03\0\0"),
        (0x756e, b""),
        (0, b""),
    ] {
        assert_refused("listed", stored().but(|entry| entry.extra = field(kind, content)));
        let local = stored().but(|entry| entry.local_extra = field(kind, content));
        assert_refused("local", local);
    }
    let time = field(0x5455, b"time");
    for broken in [&time[..3], &time[..7]] {
        assert_refused("listed", stored().but(|entry| entry.extra = broken.to_vec()));
        assert_refused("local", stored().but(|entry| entry.local_extra = broken.to_vec()));
    }
}

/// The sizes of a header marked, the real ones, in the other order, in a Zip64 field.
fn in_zip64(sizes: &mut [u32; 3]) -> Vec<u8> {
    let real = [u64::from(sizes[2]), u64::from(sizes[1])];
    sizes[1..].fill(u32::MAX);
    field(1, &long(&real))
}

#[test]
fn dlv_3_10_the_sizes_in_a_zip64_field() {
    let marked = || {
        stored().but(|entry| {
            entry.extra = in_zip64(&mut entry.listed);
            entry.local_extra = in_zip64(&mut entry.local);
        })
    };
    assert_accepted("both", marked());
    for (what, entry) in [
        (
            "listed twice",
            marked().but(|entry| entry.extra.extend(entry.extra.clone())),
        ),
        (
            "local twice",
            marked().but(|entry| entry.local_extra.extend(entry.local_extra.clone())),
        ),
        ("another local size", marked().but(|entry| entry.local_extra[4] ^= 1)),
        ("no field", marked().but(|entry| entry.extra.clear())),
        (
            "a short field",
            marked().but(|entry| entry.extra = field(1, &long(&[40]))),
        ),
    ] {
        assert_refused(what, entry);
    }
}

#[test]
fn dlv_3_11_case_7p_a_folder() {
    let folder = || RawEntry::stored("x/", b"");
    let unix = |mode: u32| mode << 16;
    for attributes in [0, 0x10, unix(0o755), unix(0o040_755), unix(0o040_755) | 0x10] {
        let entry = folder().but(|entry| entry.attributes = attributes);
        assert_eq!(assert_accepted("a folder", entry).kind(), &EntryKind::Directory);
    }
    for mode in [0o100_644, 0o120_777, 0o010_644, 0o020_644, 0o060_644, 0o140_644] {
        for system in [0, 3] {
            let entry = folder().but(|entry| (entry.attributes, entry.system) = (unix(mode), system));
            assert_refused("a folder that is something else", entry);
        }
    }
    assert_refused("a folder with a content", RawEntry::stored("x/", b"x"));
    assert_refused("a folder with a deflated content", RawEntry::deflated("x/", b"x"));
    assert_accepted("a deflated folder without a content", RawEntry::deflated("x/", b""));
}

#[test]
fn dlv_3_11_case_7p_what_is_not_a_folder() {
    let with = |system: u8, attributes: u32| {
        RawEntry::stored("x", b"target").but(|entry| (entry.system, entry.attributes) = (system, attributes))
    };
    let link = 0o120_777 << 16;
    for system in [0, 10, 11, 14] {
        assert_refused("a link made by another system", with(system, link));
        assert_accepted("a file of Windows with a mode", with(system, 0o100_644 << 16));
        assert_accepted("a file of DOS", with(system, 0x20));
    }
    assert_accepted("a file without attributes", with(3, 0));
    let entry = assert_accepted("a link", with(3, link));
    assert_eq!(entry.kind(), &EntryKind::SymbolicLink("target".to_owned()));
    for attributes in [0o040_755 << 16, 0o010_644 << 16, 0o020_644 << 16, 0o140_644 << 16, 0x10] {
        for system in [0, 3] {
            assert_refused("another type", with(system, attributes));
        }
    }
}

#[test]
fn dlv_3_11_the_target_of_a_link() {
    let link = |target: &[u8]| RawEntry::deflated("x", target).but(|entry| entry.attributes = 0o120_777 << 16);
    assert_accepted("a target", link(b"y"));
    for target in [&b""[..], b"y\0", b"y\0z", b"\0"] {
        assert_refused("a target", link(target));
    }
    let entry = assert_accepted("a target that is not text", link(b"\xe9"));
    assert_eq!(entry.target_bytes(), Some(&b"\xe9"[..]));
    assert_refused("a wrong checksum", link(b"y").but(wrong_checksum));
}

fn wrong_checksum(entry: &mut RawEntry) {
    entry.listed[0] ^= 1;
    entry.local[0] ^= 1;
}

#[test]
fn dlv_3_11_case_7p_a_stored_entry_with_a_descriptor() {
    let descriptor = [&b"PK\x07\x08"[..], &short(&stored().listed)].concat();
    let entry = stored().but(|entry| {
        entry.flags = SIZES_AFTER;
        entry.local_flags = SIZES_AFTER;
        entry.after = descriptor;
    });
    assert_refused("a descriptor", entry.clone());
    assert_refused("only listed", stored().but(|entry| entry.flags = SIZES_AFTER));
    assert_refused("only local", entry.but(|entry| entry.flags = 0));
}

#[test]
fn dlv_3_10_the_four_forms_of_a_descriptor() {
    let [checksum, compressed, size] = after().listed;
    let wide = [u64::from(compressed), u64::from(size)];
    let forms = |[checksum, compressed, size]: [u32; 3]| {
        let sizes = [u64::from(compressed), u64::from(size)];
        [
            short(&[checksum, compressed, size]),
            [&b"PK\x07\x08"[..], &short(&[checksum, compressed, size])].concat(),
            [short(&[checksum]), long(&sizes)].concat(),
            [&b"PK\x07\x08"[..], &short(&[checksum]), &long(&sizes)].concat(),
        ]
    };
    for form in forms([checksum, compressed, size]) {
        let entry = after().but(|entry| entry.after = form.clone());
        // An entry after it too, so that where it ends counts.
        let read = read(&[entry.clone(), RawEntry::stored("y", b"y")]);
        assert_eq!(read.expect("a descriptor").len(), 2);
        assert_refused("a longer one", entry.clone().but(|entry| entry.after.push(0)));
        assert_refused("a shorter one", entry.but(|entry| entry.after.truncate(form.len() - 1)));
    }
    for wrong in [
        [checksum ^ 1, compressed, size],
        [checksum, compressed ^ 1, size],
        [checksum, compressed, size ^ 1],
    ] {
        for form in forms(wrong) {
            assert_refused("another value", after().but(|entry| entry.after = form));
        }
    }
    let other = [&b"PK\x07\x09"[..], &short(&[checksum]), &long(&wide)].concat();
    assert_refused("another signature", after().but(|entry| entry.after = other));
    for after_it in [vec![], vec![0; 16], vec![0; 1000]] {
        assert_refused("no descriptor", after().but(|entry| entry.after = after_it));
    }
}

#[test]
fn dlv_3_11_the_sizes_in_the_local_header_of_an_entry_with_a_descriptor() {
    let real = after().listed;
    for zeros in 0..8 {
        let value = |index: usize| if zeros & 1 << index == 0 { real[index] } else { 0 };
        let local = [value(0), value(1), value(2)];
        assert_accepted("zero or real", after().but(|entry| entry.local = local));
        if zeros != 0 {
            assert_refused("zero without a descriptor", deflate().but(|entry| entry.local = local));
        }
    }
    for index in 0..3 {
        let other = after().but(|entry| entry.local[index] = real[index] ^ 1);
        assert_refused("another value", other);
    }
}

#[test]
fn dlv_3_10_the_two_headers_of_an_entry() {
    let local = |change: fn(&mut Vec<u8>)| two().but(|zip| change(&mut zip.entries)).bytes();
    assert_bytes_refused("the signature", &local(|bytes| bytes[0] = b'Q'));
    assert_bytes_refused("the method", &local(|bytes| bytes[8] = 8));
    assert_bytes_refused("the name", &local(|bytes| bytes[30] = b'z'));
    let listed = |change: fn(&mut Vec<u8>)| two().but(|zip| change(&mut zip.directory)).bytes();
    assert_bytes_refused("the signature of the directory", &listed(|bytes| bytes[0] = b'Q'));
    assert_refused("another disk", stored().but(|entry| entry.disk = 1));
}

/// A deflated content of stored blocks, that holds a whole entry `hidden`.
fn entry_inside() -> (RawEntry, usize) {
    let hidden = RawZip::of(&[RawEntry::stored("hidden", b"hidden")]).entries;
    let outer = RawEntry::stored("x", &hidden);
    (outer, 30 + 1)
}

#[test]
fn dlv_3_10_an_entry_starts_where_the_one_before_ends() {
    // The directory lists an entry that is inside the content of another one.
    let (outer, start) = entry_inside();
    let mut zip = RawZip::of(&[outer]);
    let hidden = RawZip::of(&[RawEntry::stored("hidden", b"hidden")]).directory;
    let listed = zip.directory.len();
    zip.directory.extend(hidden);
    zip.directory[listed + 42..listed + 46].copy_from_slice(&(start as u32).to_le_bytes());
    zip.counts = [0, 0, 2, 2];
    assert_bytes_refused("inside", &zip.bytes());
    // Two entries of the directory for one local header.
    let twice = RawZip::of(&[stored()]).but(|zip| {
        zip.directory.extend(zip.directory.clone());
        zip.counts = [0, 0, 2, 2];
    });
    assert_bytes_refused("twice", &twice.bytes());
    // The size of an entry that takes the next one as its content.
    let whole = two();
    let rest = whole.entries.len() as u32 - 31;
    let taken = whole.but(|zip| {
        for at in [18, 22] {
            zip.entries[at..at + 4].copy_from_slice(&rest.to_le_bytes());
            zip.directory[at + 2..at + 6].copy_from_slice(&rest.to_le_bytes());
        }
    });
    assert_bytes_refused("over the next one", &taken.bytes());
}

#[test]
fn dlv_3_10_the_first_entry_starts_the_archive() {
    let mut zip = two();
    zip.entries.splice(0..0, *b"hidden");
    let header = zip.directory.len() / 2;
    for at in [42, header + 42] {
        zip.directory[at] += 6;
    }
    assert_bytes_refused("bytes before it", &zip.bytes());
    assert!(
        list(Format::Zip, &RawZip::of(&[]).bytes())
            .expect("no entry")
            .is_empty()
    );
    let nothing = RawZip::of(&[]).but(|zip| zip.entries = b"hidden".to_vec());
    assert_bytes_refused("bytes and no entry", &nothing.bytes());
}

#[test]
fn dlv_3_10_the_order_of_the_directory_is_free() {
    let mut zip = two();
    let first = zip.directory.len() / 2;
    zip.directory.rotate_left(first);
    let entries = list(Format::Zip, &zip.bytes()).expect("two files");
    let paths: Vec<&str> = entries.iter().map(Entry::path).collect();
    assert_eq!(paths, ["y", "x"]);
}

#[test]
fn dlv_3_10_the_directory_ends_where_it_says() {
    // The bytes after its last entry are within its size.
    let more = two().but(|zip| zip.directory.extend(b"hidden"));
    assert_bytes_refused("more bytes", &more.bytes());
    let more = two()
        .but(|zip| zip.directory.extend(b"hidden"))
        .with_zip64(|_, _, _| {});
    assert_bytes_refused("more bytes, with Zip64", &more.bytes());
    for (what, zip) in [
        (
            "a smaller size",
            two().but(|zip| zip.size = Some(zip.directory.len() as u32 - 1)),
        ),
        (
            "a larger size",
            two().but(|zip| zip.size = Some(zip.directory.len() as u32 + 1)),
        ),
        (
            "bytes before the end",
            two().but(|zip| zip.before_end = b"hidden".to_vec()),
        ),
        (
            "bytes before the directory",
            two().but(|zip| zip.entries.extend(b"hidden")),
        ),
    ] {
        assert_bytes_refused(what, &zip.bytes());
    }
    let mut comment = two().bytes();
    let length = comment.len();
    comment[length - 2] = 1;
    assert_bytes_refused("a comment that is not there", &comment);
    comment.push(b'c');
    assert_bytes_refused("a comment", &comment);
}

#[test]
fn dlv_3_10_the_disks_and_the_counts_of_the_end() {
    for counts in [
        [1, 0, 2, 2],
        [0, 1, 2, 2],
        [0, 0, 1, 2],
        [0, 0, 2, 1],
        [0, 0, 1, 1],
        [0, 0, 3, 3],
    ] {
        let zip = two().but(|zip| zip.counts = counts);
        assert_bytes_refused(&format!("{counts:?}"), &zip.bytes());
    }
}

#[test]
fn dlv_3_10_the_zip64_records() {
    let read = list(Format::Zip, &two().with_zip64(|_, _, _| {}).bytes());
    assert_eq!(read.expect("Zip64").len(), 2);
    let refused = |what: &str, zip: RawZip| assert_bytes_refused(what, &zip.bytes());
    refused("a disk", two().with_zip64(|disks, _, _| disks[0] = 1));
    refused(
        "the disk of the directory",
        two().with_zip64(|disks, _, _| disks[1] = 1),
    );
    refused(
        "the disk of the record",
        two().with_zip64(|_, _, locator| locator.0 = 1),
    );
    refused(
        "the entries of the disk",
        two().with_zip64(|_, values, _| values[0] = 1),
    );
    refused("the entries", two().with_zip64(|_, values, _| values[1] = 1));
    refused("the size", two().with_zip64(|_, values, _| values[2] += 1));
    refused("the start", two().with_zip64(|_, values, _| values[3] -= 1));
    // The directory says less than what is before the records.
    refused(
        "both",
        two()
            .but(|zip| zip.directory.extend(b"hidden"))
            .with_zip64(|_, values, _| values[2] -= 6),
    );
    // Something between the record and its locator.
    let between = two()
        .with_zip64(|_, _, _| {})
        .but(|zip| drop(zip.before_end.splice(56..56, *b"hidden")));
    refused("between the two", between);
    for count in [0, 2] {
        let disks = two().with_zip64(|_, _, _| {}).but(|zip| zip.before_end[72] = count);
        refused("the number of disks", disks);
    }
    // Its own size says that it ends elsewhere.
    for size in [43, 45, 0] {
        let sized = two().with_zip64(|_, _, _| {}).but(|zip| zip.before_end[4] = size);
        refused("the size of the record", sized);
    }
    // A field of the end record that is not marked says something else.
    for (index, value) in [(0, 1), (1, 1), (2, 1), (3, 1)] {
        refused(
            "a count",
            two().with_zip64(|_, _, _| {}).but(|zip| zip.counts[index] = value),
        );
    }
    refused(
        "another size",
        two().with_zip64(|_, _, _| {}).but(|zip| zip.size = Some(1)),
    );
    refused(
        "another start",
        two().with_zip64(|_, _, _| {}).but(|zip| zip.start = Some(1)),
    );
}

#[test]
fn dlv_3_11_case_7p_every_entry_is_read_to_its_end() {
    for name in ["LICENSE", "NOTICES", "accipiter.exe", "x/"] {
        let content: &[u8] = if name == "x/" { b"" } else { CONTENT };
        let entry = || RawEntry::deflated(name, content);
        assert_accepted(name, entry());
        assert_refused("a wrong checksum", entry().but(wrong_checksum));
        let entry = || RawEntry::stored(name, content);
        assert_refused("a wrong checksum", entry().but(wrong_checksum));
    }
    let resized = |by: i32, index: usize| {
        deflate().but(|entry| {
            entry.listed[index] = entry.listed[index].wrapping_add_signed(by);
            entry.local = entry.listed;
        })
    };
    for by in [-1, 1] {
        assert_refused("a wrong size", resized(by, 2));
    }
    assert_refused("a byte after its end", resized(1, 1).but(|entry| entry.data.push(0)));
    let short = resized(-1, 1).but(|entry| entry.data.truncate(entry.data.len() - 1));
    assert_refused("without its end", short);
    let broken = deflate().but(|entry| entry.data.fill(0xff));
    assert_refused("not a deflated stream", broken);
    // The whole content without the block that ends the stream.
    let open = deflate().but(|entry| {
        let length = CONTENT.len() as u16;
        entry.data = [&[0][..], &length.to_le_bytes(), &(!length).to_le_bytes(), CONTENT].concat();
        entry.listed[1] = entry.data.len() as u32;
        entry.local = entry.listed;
    });
    assert_refused("a stream that does not end", open.clone());
    assert_accepted("the same with its last block", open.but(|entry| entry.data[0] = 1));
}

#[test]
fn dlv_3_11_what_the_visitor_leaves_is_read_too() {
    let bytes = RawZip::of(&[deflate().but(wrong_checksum), RawEntry::stored("y", b"y")]).bytes();
    for wanted in [0, 1, 1000] {
        let mut visit = |_: &Entry, content: &mut dyn Read| {
            content.take(wanted).read_to_end(&mut Vec::new())?;
            Ok(())
        };
        let read = read_zip(Cursor::new(&bytes), Limits::DLV_14_11, &mut visit);
        assert!(matches!(read, Err(ArchiveError::Ambiguous)), "{wanted}: {read:?}");
    }
}

#[test]
fn dlv_3_11_the_content_is_what_was_written() {
    assert_ne!(deflated(CONTENT), CONTENT);
    for entry in [stored(), deflate(), after()] {
        let mut content = Vec::new();
        let mut visit = |_: &Entry, bytes: &mut dyn Read| {
            bytes.read_to_end(&mut content)?;
            Ok(())
        };
        let bytes = RawZip::of(&[entry]).bytes();
        read_zip(Cursor::new(bytes), Limits::DLV_14_11, &mut visit).expect("a file");
        assert_eq!(content, CONTENT);
    }
}

/// Zips that a tool wrote of one invented tree: a program, `LICENSE`, `NOTICES` and `bin/tool`,
/// and, where the tool allows it, an empty file, a folder and a link.
const TOOLS: [(&str, &[u8]); 12] = [
    ("bsdtar", include_bytes!("data/bsdtar.zip")),
    ("bsdtar, by the name", include_bytes!("data/bsdtar-a.zip")),
    ("Info-ZIP", include_bytes!("data/info-zip.zip")),
    ("Info-ZIP, Zip64", include_bytes!("data/info-zip-64.zip")),
    ("Info-ZIP, to a pipe", include_bytes!("data/info-zip-stream.zip")),
    ("Python", include_bytes!("data/python.zip")),
    ("Python, stored", include_bytes!("data/python-stored.zip")),
    ("Python, to a pipe", include_bytes!("data/python-stream.zip")),
    ("Python, Zip64", include_bytes!("data/python-zip64.zip")),
    ("Python, on Windows", include_bytes!("data/python-windows.zip")),
    ("Go", include_bytes!("data/go.zip")),
    ("Go, from files", include_bytes!("data/go-fs.zip")),
];

#[test]
fn dlv_3_11_case_7q_what_the_usual_tools_write_is_accepted() {
    for (tool, bytes) in TOOLS {
        let mut contents = Vec::new();
        let mut visit = |entry: &Entry, content: &mut dyn Read| {
            let mut bytes = Vec::new();
            content.read_to_end(&mut bytes)?;
            contents.push((entry.normalized_path(), bytes));
            Ok(())
        };
        read_zip(Cursor::new(bytes), Limits::DLV_14_11, &mut visit).expect(tool);
        for (path, content) in [
            ("LICENSE", b"invented licence\n".to_vec()),
            ("NOTICES", b"invented notices\n".to_vec()),
            ("accipiter.exe", b"invented program ".repeat(40)),
        ] {
            assert!(contents.contains(&(path.to_owned(), content)), "{tool}: {path}");
        }
    }
}

/// The `tar` of Windows writes a zip when the name of the archive says so.
#[cfg(windows)]
#[test]
fn dlv_3_11_case_7q_what_the_tar_of_windows_writes_is_accepted() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("tar-of-windows");
    std::fs::create_dir_all(folder.join("bin")).expect("a folder");
    for (path, content) in [
        ("LICENSE", CONTENT),
        ("NOTICES", b""),
        ("accipiter.exe", CONTENT),
        ("bin/tool", b"x"),
    ] {
        std::fs::write(folder.join(path), content).expect("written");
    }
    let system = std::env::var_os("SystemRoot").expect("the folder of the system");
    let tar = std::path::Path::new(&system).join("System32").join("tar.exe");
    let output = std::process::Command::new(tar)
        .args([
            "-a",
            "-c",
            "-f",
            "written.zip",
            "LICENSE",
            "NOTICES",
            "accipiter.exe",
            "bin",
        ])
        .current_dir(&folder)
        .output()
        .expect("tar runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let bytes = std::fs::read(folder.join("written.zip")).expect("the archive");
    assert_eq!(list(Format::Zip, &bytes).expect("the tar of Windows").len(), 5);
}
