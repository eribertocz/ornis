//! The files that somebody else staged: copied, verified and installed from the copy (PRC-5.5,
//! INS-1.3), whatever happens to the originals.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::Layout;
use ornis_release_files::Platform;
use ornis_services::{DiskRows, Rows};
use ornis_updater::{Refusal, RowSource};
use serde_json::{Value, json};
use support::staging::{Staged, source, verified};
use support::{ROW, World, files, table, task, version};

fn platform(name: &str) -> Platform {
    Platform::parse(name).expect("a platform")
}

fn linux() -> Platform {
    platform("linux-x86-64")
}

/// The staged row.
fn staged(test: &str) -> Staged {
    let files = files();
    Staged::new(test, &files, &table(&files, |_| {}))
}

/// The paths of the files that an installation on Linux reads, each `<folder>/<name>`.
fn read_files(staged: &Staged) -> Vec<String> {
    verified(staged, linux()).expect("verified");
    let mut found = Vec::new();
    for folder in std::fs::read_dir(staged.0.join("copies")).expect("copies") {
        let folder = folder.expect("a folder");
        for file in std::fs::read_dir(folder.path()).expect("a folder") {
            let (folder, file) = (folder.file_name(), file.expect("a file").file_name());
            found.push(format!("{}/{}", folder.to_string_lossy(), file.to_string_lossy()));
        }
    }
    found.sort();
    found
}

#[test]
fn ins_1_3_a_row_is_verified_on_each_platform_of_the_office_door() {
    let staged = staged("whole");
    for name in ["linux-x86-64", "windows-x86-64"] {
        let row = verified(&staged, platform(name)).expect("verified");
        assert_eq!(row.version, version(ROW));
        let owners: Vec<&str> = row.files.parts.iter().map(|part| part.owner.as_str()).collect();
        assert_eq!(owners, ["ornis", "accipiter", "ceyx", "menura", "mergus"]);
        assert!(
            row.files
                .parts
                .iter()
                .all(|part| part.archive.starts_with(staged.0.join("copies")))
        );
    }
    // Three files of each release, the sheet, the checksums, the archive and their signatures, and the table.
    assert_eq!(read_files(&staged).len(), 5 * 6 + 2);
    source(&staged, linux()).clear().expect("cleared");
    assert!(!staged.0.join("copies").exists());
}

#[test]
fn ins_1_3_and_prc_5_2_case_8_each_file_altered_missing_or_replaced_is_refused_and_named() {
    let staged = staged("altered");
    for file in read_files(&staged) {
        let path = staged.given().join(&file);
        let good = std::fs::read(&path).expect("readable");
        // A signature that fails names the file that it signs.
        let (_, name) = file.split_once('/').expect("a folder");
        let signed = name.strip_suffix(".sigstore.json").unwrap_or(name);
        let refused = |what: &str| match verified(&staged, linux()) {
            Err(Refusal::Unverified(named)) => {
                assert!(named == signed || named == name, "{what} {file}: {named}");
            }
            other => unreachable!("{what} {file}: {other:?}"),
        };
        let mut altered = good.clone();
        let middle = altered.len() / 2;
        altered[middle] ^= 1;
        std::fs::write(&path, &altered).expect("written");
        refused("altered");
        std::fs::write(&path, &good[..good.len() / 2]).expect("written");
        refused("cut");
        std::fs::remove_file(&path).expect("removed");
        refused("missing");
        std::fs::create_dir(&path).expect("made");
        refused("a folder");
        std::fs::remove_dir(&path).expect("removed");
        #[cfg(unix)]
        {
            let elsewhere = staged.0.join("elsewhere");
            std::fs::write(&elsewhere, &good).expect("written");
            std::os::unix::fs::symlink(&elsewhere, &path).expect("a link");
            refused("a link");
            std::fs::remove_file(&path).expect("removed");
            let made = std::process::Command::new("mkfifo").arg(&path).status().expect("ran");
            assert!(made.success());
            // It does not wait for whoever writes in the pipe.
            refused("a pipe");
            std::fs::remove_file(&path).expect("removed");
        }
        std::fs::write(&path, &good).expect("written");
    }
    verified(&staged, linux()).expect("verified again");
}

#[test]
fn prc_5_5_case_13_a_file_replaced_after_the_check_is_never_installed() {
    let staged = staged("replaced");
    let row = verified(&staged, linux()).expect("verified");
    for (folder, _) in [("ornis", 0), ("accipiter", 0), ("menura", 0)] {
        for file in std::fs::read_dir(staged.given().join(folder)).expect("a folder") {
            std::fs::write(file.expect("a file").path(), "of an attacker").expect("written");
        }
    }
    let layout = Layout::linux(&staged.0.join("root"));
    let rows = DiskRows::new(layout.clone());
    rows.unpack(&row.version, &row.files).expect("unpacked");
    assert!(!support::is_in(layout.programs(), b"of an attacker"));
    assert!(layout.row(&row.version).join("accipiter/accipiter").is_file());
}

/// Cases 14 to 16 of `compatibility-table.md`: the whole operation is refused, and nothing is installed.
#[test]
fn cmp_1_5_cmp_2_5_cases_14_15_and_16_a_row_that_was_refused_leaves_nothing() {
    const SHEET: &str = "mergus-0.9.0-release.json";
    type Change<'change> = (&'change str, &'change dyn Fn(&mut Value), Refusal);
    let changes: [Change<'_>; 3] = [
        (
            "another-sheet",
            &|row| row["sheets"]["mergus"] = json!("0f".repeat(32)),
            Refusal::Unverified(SHEET.into()),
        ),
        (
            "without-sheets",
            &|row| drop(row.as_object_mut().expect("a row").remove("sheets")),
            Refusal::Unverified("ornis-0.3.0-compatibility.json".into()),
        ),
        (
            "without-ceyx",
            &|row| {
                for field in ["modules", "sheets"] {
                    row[field].as_object_mut().expect("an object").remove("ceyx");
                }
                row["not_included"] = json!(["ceyx", "nucifraga"]);
            },
            Refusal::RowRefused,
        ),
    ];
    let files = files();
    for (test, change, refusal) in changes {
        let staged = Staged::new(test, &files, &table(&files, |table| change(&mut table["rows"][0])));
        let world = World::new(test);
        let installed = world.updater().install(task(), &source(&staged, linux()));
        assert_eq!(installed, Err(refusal), "{test}");
        assert!(world.is_bare() && !staged.0.join("copies").exists(), "{test}");
    }
}
