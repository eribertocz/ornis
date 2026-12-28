//! The files of a row, whoever staged them: the signature of each, and that they agree (INS-1.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_compatibility::Project;
use ornis_findings::Module;
use ornis_release_files::Platform;
use ornis_row_files::{FilesOfRow, NotVerified, VerifiedFiles};
use ornis_test_fixtures::{Release, ReleaseFiles};
use serde_json::{Value, json};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use support::{ROW, Staged, TABLE, TestVerifier, files, releases, signer, table, version};

fn platform(name: &str) -> Platform {
    Platform::parse(name).expect("a platform")
}

fn linux() -> Platform {
    platform("linux-x86-64")
}

/// Verify the files where they are: who copies them, and how, is tried with the updater.
fn verified(staged: &Staged) -> Result<VerifiedFiles, NotVerified<ErrorKind>> {
    let files = FilesOfRow {
        version: &version(ROW),
        platform: linux(),
        verifier: &TestVerifier,
        trust: Path::new(""),
        copy: &|folder, name| {
            let path: PathBuf = staged.given().join(folder).join(name);
            let is_there = path.is_file();
            is_there
                .then_some(path)
                .ok_or_else(|| NotVerified::File(name.to_owned()))
        },
    };
    files.verified()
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
    let copy = verified(&staged).expect("verified").provider.expect("its program");
    assert_eq!(std::fs::read(copy).expect("readable"), good);

    let mut altered = good.clone();
    altered[3] ^= 1;
    for (test, program) in [
        ("byte", Some(&altered[..])),
        ("older-program", Some(&b"3.2.0"[..])),
        ("none", None),
    ] {
        is_unverified(&with_provider(test, row(digest.clone()), program), PROGRAM);
    }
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
    assert_eq!(verified(staged).err(), Some(NotVerified::File(name.into())));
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
        assert_eq!(verified(&staged).err(), Some(NotVerified::Row), "{test}");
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

/// Case 14: a tag that was moved and signed again after the admission, by the right workflow.
#[test]
fn cmp_1_5_case_14_a_release_signed_by_the_right_workflow_whose_sheet_is_not_the_one_of_the_row_is_refused() {
    const SHEET: &str = "accipiter-0.9.0-release.json";
    let good = files();
    let moved = with("moved", Module::Accipiter, |release| {
        release.with_sheet_value("/source/commit", json!("f".repeat(40)))
    });
    verified(&moved).expect("the row that names it");
    // The table of the row that was admitted.
    moved.sign_table(&table(&good, |_| {}), Project::Ornis);
    is_unverified(&moved, SHEET);
    // Nothing else of that module is even read before.
    for file in std::fs::read_dir(moved.given().join("accipiter")).expect("a folder") {
        let path = file.expect("a file").path();
        if !path.ends_with(SHEET) {
            std::fs::remove_file(path).expect("removed");
        }
    }
    is_unverified(&moved, SHEET);
}

/// Case 15, the part of the updater: a table with such a row is not one that it reads, whoever signed it.
#[test]
fn cmp_1_5_idp_4_3_acs_1_11_case_15_a_row_without_its_sheets_its_files_or_its_scopes_is_refused() {
    let files = files();
    type Change<'change> = (&'change str, &'change dyn Fn(&mut Value));
    let changes: [Change<'_>; 5] = [
        ("no-sheets", &|row| {
            drop(row.as_object_mut().expect("a row").remove("sheets"))
        }),
        ("one-missing", &|row| {
            drop(row["sheets"].as_object_mut().expect("the sheets").remove("ceyx"));
        }),
        ("one-more", &|row| row["sheets"]["nucifraga"] = json!("0b".repeat(32))),
        ("no-files", &|row| {
            row["bundled_provider"] = json!({ "name": "pocket-id", "version": "3.3.0", "signer": "its workflow" });
        }),
        ("no-scopes", &|row| {
            row["clients"]["ceyx"] = json!({ "redirect_paths": ["/back"], "sign_out_paths": [],
                "back_channel_logout_path": null, "offline_access": false });
        }),
    ];
    for (test, change) in changes {
        let staged = Staged::new(test, &files, &table(&files, |table| change(&mut table["rows"][0])));
        assert_eq!(verified(&staged).err(), Some(NotVerified::File(TABLE.into())), "{test}");
    }
}

/// Case 16, the part of the updater: the table has a good signature, and so has every file.
#[test]
fn cmp_2_5_case_16_a_row_whose_releases_do_not_fit_or_without_ceyx_is_refused() {
    let accepts = json!([{ "module": "accipiter", "versions": ">=2.0.0, <3.0.0", "contracts": [] }]);
    let apart = with("apart", Module::Ceyx, |release| {
        release.with_sheet_value("/accepts", accepts.clone())
    });
    assert_eq!(verified(&apart).err(), Some(NotVerified::Row));
    let mut files = files();
    files.retain(|files| files.module() != "ceyx");
    let without = Staged::new(
        "without-ceyx",
        &files,
        &table(&files, |table| {
            table["rows"][0]["not_included"] = json!(["ceyx", "nucifraga"])
        }),
    );
    assert_eq!(verified(&without).err(), Some(NotVerified::Row));
}
