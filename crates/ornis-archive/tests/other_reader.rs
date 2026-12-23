//! What this crate accepts, a reader that is not of Rust lists alike (DLV-3.9, DLV-3.10): the
//! modules `tarfile` and `zipfile` of Python, over the seeds of the fuzz targets. The crate reads the
//! same bytes in the same way on every system, so one with Python is enough.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, Tally, read_layer, read_zip};
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Lists each archive given: a line `=` for it, then one for each entry, with its type, its path,
/// its target and its content in hexadecimal digits, each after a letter.
const LISTING: &str = r#"
import sys, tarfile
def text(value):
    return value.encode("utf-8", "surrogateescape").hex()
for path in sys.argv[1:]:
    print("=")
    with tarfile.open(path, "r:", encoding="utf-8", errors="surrogateescape") as archive:
        for entry in archive:
            kind = "f" if entry.isreg() else "d" if entry.isdir() else "s" if entry.issym() else "h" if entry.islnk() else "o"
            target = text(entry.linkname) if kind in "sh" else ""
            content = archive.extractfile(entry).read().hex() if kind == "f" else ""
            print(kind, "p" + text(entry.name.rstrip("/")), "t" + target, "c" + content)
"#;

/// The same for a zip: each entry with its name and its content, which of a link is its target.
const ZIP_LISTING: &str = r#"
import sys, zipfile
for path in sys.argv[1:]:
    print("=")
    with zipfile.ZipFile(path) as archive:
        for entry in archive.infolist():
            print("p" + entry.filename.encode("ascii").hex(), "c" + archive.read(entry).hex())
"#;

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("a text");
        text
    })
}

/// The lines of an archive as this crate reads it, or `None` when it refuses it.
fn lines(bytes: &[u8]) -> Option<Vec<String>> {
    let mut lines = vec!["=".to_owned()];
    let mut visit = |entry: &Entry, content: &mut dyn Read| -> Result<(), ArchiveError> {
        let mut bytes = Vec::new();
        content.read_to_end(&mut bytes)?;
        let kind = match entry.kind() {
            EntryKind::File => "f",
            EntryKind::Directory => "d",
            EntryKind::SymbolicLink(_) => "s",
            EntryKind::HardLink(_) => "h",
            EntryKind::Other => "o",
        };
        let path = entry.path_bytes();
        let end = path.iter().rposition(|byte| *byte != b'/').map_or(0, |last| last + 1);
        lines.push(format!(
            "{kind} p{} t{} c{}",
            hexadecimal(&path[..end]),
            hexadecimal(entry.target_bytes().unwrap_or_default()),
            hexadecimal(&bytes)
        ));
        Ok(())
    };
    let read = read_layer(bytes, &mut Tally::new(Limits::DLV_14_11), &mut visit);
    read.is_ok().then_some(lines)
}

/// The lines of a zip as this crate reads it, or `None` when it refuses it.
fn zip_lines(bytes: &[u8]) -> Option<Vec<String>> {
    let mut lines = vec!["=".to_owned()];
    let mut visit = |entry: &Entry, content: &mut dyn Read| -> Result<(), ArchiveError> {
        let mut bytes = Vec::new();
        content.read_to_end(&mut bytes)?;
        let content = entry.target_bytes().unwrap_or(&bytes);
        lines.push(format!(
            "p{} c{}",
            hexadecimal(entry.path_bytes()),
            hexadecimal(content)
        ));
        Ok(())
    };
    let read = read_zip(std::io::Cursor::new(bytes), Limits::DLV_14_11, &mut visit);
    read.is_ok().then_some(lines)
}

/// The seeds of a fuzz target, in the order of their names.
fn seeds(target: &str) -> Vec<(PathBuf, Vec<u8>)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/corpus")
        .join(target);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .expect("the seeds")
        .map(|entry| entry.expect("a seed").path())
        .collect();
    paths.sort();
    let read = |path: PathBuf| {
        let bytes = std::fs::read(&path).expect("a readable seed");
        (path, bytes)
    };
    paths.into_iter().map(read).collect()
}

/// The two layers of a seed of `image_layers`.
fn layers(seed: &[u8]) -> [Vec<u8>; 2] {
    let (length, layers) = seed.split_first_chunk::<4>().expect("a length");
    let (first, second) = layers.split_at(u32::from_le_bytes(*length) as usize);
    [first.to_vec(), second.to_vec()]
}

#[test]
fn dlv_3_9_python_lists_alike_every_seed_that_is_accepted() {
    let mut archives: Vec<Vec<u8>> = seeds("archive_tar").into_iter().map(|(_, bytes)| bytes).collect();
    archives.extend(seeds("image_layers").iter().flat_map(|(_, seed)| layers(seed)));
    assert_python_lists(LISTING, "tar", &archives, lines, 40);
}

#[test]
fn dlv_3_10_python_lists_alike_every_zip_that_is_accepted() {
    let archives: Vec<Vec<u8>> = seeds("archive_zip").into_iter().map(|(_, bytes)| bytes).collect();
    assert_python_lists(ZIP_LISTING, "zip", &archives, zip_lines, 12);
}

/// Compares what Python lists of the archives that this crate accepts, more than `least`, with the
/// lines of this crate.
fn assert_python_lists(
    listing: &str,
    kind: &str,
    archives: &[Vec<u8>],
    lines: fn(&[u8]) -> Option<Vec<String>>,
    least: usize,
) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("other-reader-{kind}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let (mut files, mut expected) = (Vec::new(), Vec::new());
    for (index, bytes) in archives.iter().enumerate() {
        if let Some(lines) = lines(bytes) {
            let file = folder.join(format!("{index}.{kind}"));
            std::fs::write(&file, bytes).expect("written");
            files.push(file);
            expected.extend(lines);
        }
    }
    assert!(files.len() > least, "{} archives", files.len());
    let output = Command::new("python3")
        .args(["-I", "-c", listing])
        .args(&files)
        .output()
        .expect("Python runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let listed = String::from_utf8(output.stdout).expect("text");
    assert_eq!(listed.lines().collect::<Vec<_>>(), expected);
}
