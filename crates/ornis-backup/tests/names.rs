//! The names that travel (BKP-2.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_backup::{BackupError, Names, PATH_LIMIT};
use support::{Keys, files, try_backup};

#[test]
fn bkp_2_7_case_6d_each_name_that_does_not_travel_fails_naming_the_file() {
    let long = "a".repeat(5000);
    let deep = ["a"; PATH_LIMIT].join("/");
    let refused = [
        "..",
        "a/../b",
        ".",
        "a/./b",
        "",
        "a//b",
        "/a",
        r"..\..\x",
        "a:b",
        "a<b",
        "a>b",
        "a\"b",
        "a|b",
        "a?b",
        "a*b",
        "a\nb",
        "a\u{85}b",
        "a.",
        "a ",
        "folder./b",
        "CON",
        "con",
        "nul.txt",
        "a/Aux.tar.gz",
        "com1",
        "LPT9.x",
        "COM²",
        "conin$",
        "CON .txt",
        &long,
        &deep,
    ];
    for path in refused {
        assert_eq!(
            Names::default().add(path),
            Err(BackupError::Name(path.into())),
            "{path:?}"
        );
    }
    for path in [
        "a",
        ".hidden",
        "..a",
        "a b",
        "a..b",
        "console",
        "com",
        "com0",
        "com10",
        "lpt",
        "nula",
        "ñandú/日本",
        "a/CONfig.x",
    ] {
        assert_eq!(Names::default().add(path), Ok(()), "{path:?}");
    }
}

#[test]
fn bkp_2_7_case_6d_two_names_that_differ_only_in_case_are_refused_in_one_folder_alone() {
    for (one, two) in [("A", "a"), ("x/A/b", "x/a/c"), ("Ñ", "ñ"), ("a", "A/b")] {
        let mut names = Names::default();
        names.add(one).expect("the first one travels");
        assert_eq!(names.add(two), Err(BackupError::Name(two.into())), "{one} {two}");
    }
    let mut names = Names::default();
    // In the order of a backup, where everything of a folder comes together.
    for path in ["strasse", "straße", "x/A", "x/B", "x/B/A", "y/A"] {
        assert_eq!(names.add(path), Ok(()), "{path}");
    }
}

#[test]
fn bkp_2_7_a_backup_with_such_a_name_is_not_made() {
    let keys = Keys::new();
    let mut all = files();
    all[5].1 = vec![("A", vec![1]), ("a", vec![2])];
    assert_eq!(try_backup(&keys, &all).err(), Some(BackupError::Name("a".into())));
}

#[test]
fn bkp_2_7_case_6j_a_component_of_256_bytes_and_a_path_of_4097_are_refused() {
    let refused = |path: &str| assert_eq!(Names::default().add(path), Err(BackupError::Name(path.to_owned())));
    assert_eq!(Names::default().add(&"a".repeat(255)), Ok(()));
    refused(&"a".repeat(256));
    // The limit counts bytes, and not letters.
    refused(&"ñ".repeat(128));
    // Sixteen components of 255 bytes and their signs are 4 095 bytes.
    let longest = vec!["a".repeat(255); 16].join("/");
    assert_eq!((longest.len(), Names::default().add(&longest)), (4095, Ok(())));
    refused(&format!("{longest}/b"));
}
