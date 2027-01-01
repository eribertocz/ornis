//! "Not wanted" for the outside copy changes one key of the file (ADM-1.12).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_configuration::{Configuration, OutsideCopy, with_outside_copy};

/// A folder of the system where the test runs.
const FOLDER: &str = if cfg!(windows) { r"D:\copies" } else { "/srv/copies" };

fn changed(text: &str, chosen: Option<OutsideCopy>) -> String {
    String::from_utf8(with_outside_copy(text.as_bytes(), chosen).expect("changed")).expect("text")
}

#[test]
fn adm_1_12_only_the_key_of_the_outside_copy_changes_and_its_undo_takes_it_away() {
    for written in [
        "",
        "# Ours.\n[installation]\nname = 'office' # the name\n\n[backup]\ndaily_kept = 9\n",
        "installation.name = 'office'\nseals.folder = 'FOLDER' # there\n",
        "[seals]\nfolder = 'FOLDER'\n[backup]\ndaily_kept = 9\n",
    ] {
        let text = &written.replace("FOLDER", FOLDER);
        let refused = changed(text, Some(OutsideCopy::NotWanted));
        let configuration = Configuration::parse(refused.as_bytes()).expect("valid");
        assert_eq!(
            configuration.seals.outside_copy,
            Some(OutsideCopy::NotWanted),
            "{refused}"
        );
        assert_eq!(changed(&refused, Some(OutsideCopy::NotWanted)), refused);
        let undone = changed(&refused, None);
        assert!(!undone.contains("outside_copy"), "{undone}");
        let (mut left, mut before) = (undone.lines(), text.lines());
        assert!(before.all(|line| left.any(|other| other == line)), "{undone}");
    }
}

#[test]
fn adm_1_12_a_file_with_a_problem_is_not_changed() {
    assert!(with_outside_copy(b"nothing = 1", Some(OutsideCopy::NotWanted)).is_err());
}

#[test]
fn cfg_1_3_the_name_of_the_organization_is_as_the_person_wrote_it() {
    let of = |name: &str| {
        let text = format!("[installation]\norganization = {name:?}\n");
        Configuration::parse(text.as_bytes()).map(|configuration| configuration.installation.organization)
    };
    let longest = "ñ".repeat(100);
    for name in ["Cooperativa Andina, S.A.", "1", &longest] {
        assert_eq!(of(name), Ok(Some(name.to_owned())));
    }
    for wrong in ["", "one\ntwo", "\u{85}", &"n".repeat(101)] {
        assert!(of(wrong).is_err(), "{wrong:?}");
    }
}
