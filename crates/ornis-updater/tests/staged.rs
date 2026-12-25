//! The files that somebody else staged: copied, verified and installed from the copy (PRC-5.5,
//! INS-1.3), whatever happens to the originals.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_compatibility::Project;
use ornis_findings::Module;
use ornis_module::Layout;
use ornis_release_files::Platform;
use ornis_services::{DiskRows, Rows};
use ornis_test_fixtures::{Release, ReleaseFiles};
use ornis_updater::{Refusal, RowSource};
use serde_json::{Value, json};
use std::path::Path;
use support::staging::{Staged, TABLE};
use support::{ROW, files, releases, signer, table, version};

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
    staged.verified(linux()).expect("verified");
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
        let row = staged.verified(platform(name)).expect("verified");
        assert_eq!(row.version, version(ROW));
        let owners: Vec<&str> = row.files.parts.iter().map(|part| part.owner.as_str()).collect();
        assert_eq!(owners, ["ornis", "accipiter", "menura"]);
        assert!(
            row.files
                .parts
                .iter()
                .all(|part| part.archive.starts_with(staged.0.join("copies")))
        );
    }
    // Four files of each release, the sheet, the checksums, the archive and their signatures, and the table.
    assert_eq!(read_files(&staged).len(), 3 * 6 + 2);
    staged.source(linux()).clear().expect("cleared");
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
        let refused = |what: &str| match staged.verified(linux()) {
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
    staged.verified(linux()).expect("verified again");
}

#[test]
fn prc_5_5_case_13_a_file_replaced_after_the_check_is_never_installed() {
    let staged = staged("replaced");
    let row = staged.verified(linux()).expect("verified");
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

/// Case 5s of `identity-provider.md`: the signed table says which program of the provider is right, and no other is.
#[test]
fn idp_4_3_case_5s_only_the_program_that_the_table_names_is_the_provider() {
    const PROGRAM: &str = "pocket-id-linux-amd64";
    let files = files();
    let row = |sha256: String| {
        let of = move |platform: &str| json!({ "platform": platform, "name": PROGRAM, "sha256": sha256 });
        json!({ "name": "pocket-id", "version": "3.3.0", "signer": "its workflow",
            "files": [of("linux-x86-64"), of("windows-x86-64")] })
    };
    let good = b"the program of the provider".to_vec();
    let digest = ornis_release_files::Sha256::of(&good).to_hex();
    let with_provider = |test: &str, provider: Value, program: Option<&[u8]>| {
        let staged = Staged::new(
            test,
            &files,
            &table(&files, |table| {
                table["rows"][0]["bundled_provider"] = provider;
            }),
        );
        let folder = staged.given().join("provider");
        std::fs::create_dir_all(&folder).expect("a folder");
        if let Some(program) = program {
            std::fs::write(folder.join(PROGRAM), program).expect("written");
        }
        staged
    };
    let staged = with_provider("provider", row(digest.clone()), Some(&good));
    let verified = staged.verified(linux()).expect("verified");
    let copy = verified.files.provider.expect("its program");
    assert!(copy.starts_with(staged.0.join("copies")));
    assert_eq!(std::fs::read(copy).expect("readable"), good);

    let mut altered = good.clone();
    altered[3] ^= 1;
    for (test, program) in [
        ("byte", Some(&altered[..])),
        ("version", Some(&b"3.2.0"[..])),
        ("none", None),
    ] {
        is_unverified(&with_provider(test, row(digest.clone()), program), PROGRAM);
    }
    // A row that does not say which program is right is not installed.
    let mut without = row(digest);
    without.as_object_mut().expect("an object").remove("files");
    let staged = with_provider("without", without, Some(&good));
    assert_eq!(staged.verified(linux()).err(), Some(Refusal::RowRefused));
}

/// The row with the release of `module` changed.
fn with(test: &str, module: Module, change: impl Fn(Release) -> Release) -> Staged {
    let files: Vec<ReleaseFiles> = releases()
        .into_iter()
        .map(|(project, release)| {
            if project == Project::Module(module) {
                change(release)
            } else {
                release
            }
        })
        .map(|release| release.build().expect("built"))
        .collect();
    let table = table(&files, |_| {});
    Staged::new(test, &files, &table)
}

fn is_unverified(staged: &Staged, name: &str) {
    assert_eq!(staged.verified(linux()).err(), Some(Refusal::Unverified(name.into())));
}

#[test]
fn ins_1_3_a_release_signed_by_another_or_that_contradicts_itself_is_refused() {
    const ARCHIVE: &str = "accipiter-0.9.0-linux-x86-64.tar.gz";
    const SHEET: &str = "accipiter-0.9.0-release.json";
    let of_accipiter = |test: &str, change: &dyn Fn(Release) -> Release| with(test, Module::Accipiter, change);
    // The workflow of another module, a branch, and a repository of the same name.
    let menura = signer(Project::Module(Module::Menura));
    is_unverified(
        &of_accipiter("other", &|release| release.signed_by(menura.clone())),
        SHEET,
    );
    let own = signer(Project::Module(Module::Accipiter));
    let branch = own.clone().with_reference("refs/heads/main");
    is_unverified(
        &of_accipiter("branch", &|release| release.signed_by(branch.clone())),
        SHEET,
    );
    let namesake = own.clone().with_repository_identifier(1);
    is_unverified(
        &of_accipiter("namesake", &|release| release.signed_by(namesake.clone())),
        SHEET,
    );
    let one = of_accipiter("one", &|release| {
        release.with_signature_signed_by(ARCHIVE, menura.clone())
    });
    is_unverified(&one, ARCHIVE);
    // Signed by the right one, but its files do not agree.
    is_unverified(
        &of_accipiter("sheet", &|release| release.with_wrong_sheet_sha256(ARCHIVE)),
        ARCHIVE,
    );
    is_unverified(
        &of_accipiter("checksums", &|release| release.with_wrong_checksum(ARCHIVE)),
        ARCHIVE,
    );
    is_unverified(
        &of_accipiter("form", &|release| release.with_checksums_unsorted()),
        "accipiter-0.9.0-sha256sums.txt",
    );
    is_unverified(
        &of_accipiter("invalid", &|release| release.with_sheet_bytes(b"{}")),
        SHEET,
    );
    let another = of_accipiter("version", &|release| {
        release.with_sheet_value("/version", json!("0.9.1"))
    });
    is_unverified(&another, SHEET);
}

#[test]
fn prc_5_2_and_cmp_1_2_only_the_row_of_this_program_that_was_not_withdrawn_and_has_this_system() {
    let files = files();
    let refused = |test: &str, change: &dyn Fn(&mut Value)| {
        let staged = Staged::new(test, &files, &table(&files, change));
        assert_eq!(staged.verified(linux()).err(), Some(Refusal::RowRefused), "{test}");
    };
    refused("withdrawn", &|table| {
        table["rows"][0]["status"] = json!("withdrawn");
        table["rows"][0]["withdrawn_for"] = json!(["GHSA-xxxx-xxxx-xxxx"]);
        table["rows"][0]["move_to"] = json!("0.3.1");
    });
    refused("platform", &|table| {
        table["rows"][0]["platforms"] = json!(["windows-x86-64"])
    });
    refused("absent", &|table| table["rows"][0]["ornis"] = json!("0.2.9"));
    // A table of the right form that a module signed.
    let staged = Staged::new("table", &files, &table(&files, |_| {}));
    staged.sign_table(&table(&files, |_| {}), Project::Module(Module::Menura));
    is_unverified(&staged, TABLE);
    // The release of the table is the only one that counts, whatever is beside it.
    let other = Staged::new(
        "other-version",
        &files,
        &table(&files, |table| table["rows"][0]["modules"]["menura"] = json!("9.9.9")),
    );
    is_unverified(&other, "menura-9.9.9-release.json");
    assert!(Path::new(&other.given()).exists());
}
