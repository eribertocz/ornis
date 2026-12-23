//! The zips that the usual tools write (DLV-3.11), with the test case 7q of
//! `spec/delivery/contract.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_archive::{Entry, Limits, read_zip};
use std::io::{Cursor, Read};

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
        ("LICENSE", &b"invented licence"[..]),
        ("NOTICES", b""),
        ("accipiter.exe", b"invented program"),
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
    assert_eq!(
        read_zip(Cursor::new(bytes), Limits::DLV_14_11, &mut ornis_archive::list_only)
            .expect("the tar of Windows")
            .len(),
        5
    );
}
