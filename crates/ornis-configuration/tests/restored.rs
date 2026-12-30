//! The configuration after a restore over an installation (BKP-5.11).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_configuration::{Configuration, KEYS, OF_THIS_COMPUTER, restored};

const NOW: &str = "# Of Tuesday.\nlanguage = 'en'\n\n[installation]\nname = 'office'\n\n[address]\nkind = 'domain'\ndomain = 'ornis.example.com' # Of now.\n\n[schedule]\nquiet_hour = '04:00'\n\n[backup]\ndaily_kept = 9\n\n[seals]\noutside_copy = 'not_wanted'\n";

fn text(backup: &str, now: &str) -> String {
    String::from_utf8(restored(backup.as_bytes(), now.as_bytes()).expect("restored")).expect("text")
}

fn read(text: &str) -> Configuration {
    Configuration::parse(text.as_bytes()).expect("valid")
}

/// Whatever the form in which each file writes its keys.
#[test]
fn bkp_5_11_the_address_the_backups_and_the_seals_are_those_of_now_and_the_rest_that_of_the_backup() {
    let forms = [
        "language = 'es'\n\n[installation]\nname = 'office'\ndevices = 'other_devices'\n\n[address]\nkind = 'internal'\n\n[backup]\ndaily_kept = 3\nweekly_kept = 2\n\n[mail]\nserver = 'mail.example.com'\n",
        "language = 'es'\ninstallation.name = 'office'\ninstallation.devices = 'other_devices'\naddress.kind = 'internal'\nbackup.weekly_kept = 2\nmail.server = 'mail.example.com'\n",
        "language = 'es'\ninstallation = { name = 'office', devices = 'other_devices' }\nbackup = { weekly_kept = 2 }\nmail = { server = 'mail.example.com' }\n",
    ];
    for backup in forms {
        let (backup_read, now) = (read(backup), read(NOW));
        let restored = text(backup, NOW);
        let found = read(&restored);
        let expected = Configuration {
            address: now.address,
            backup: now.backup,
            seals: now.seals,
            ..backup_read
        };
        assert_eq!(found, expected, "{restored}");
        assert_eq!(text(&restored, NOW), restored, "the same again");
        assert_eq!(
            text(backup, &restored),
            restored,
            "after a cut, over what was already written"
        );
        // And the other way round: what now does not say is a default, and not what the backup says.
        let back = read(&text(NOW, backup));
        assert_eq!(back.address, read(backup).address);
        assert_eq!(back.backup, read(backup).backup);
        assert_eq!((back.seals.outside_copy, back.language), (None, read(NOW).language));
    }
}

#[test]
fn bkp_5_11_everything_else_of_the_backup_stays_byte_for_byte() {
    let backup = "# Of Monday.\nlanguage   =   'es'   # A note.\n\n\n[installation]   # Another.\nname='office'\n";
    let restored = text(backup, NOW);
    assert!(restored.starts_with(backup), "{restored}");
    assert!(
        restored.contains("domain = 'ornis.example.com' # Of now."),
        "{restored}"
    );
    assert_eq!(text(backup, "language = 'en'\n"), backup);
}

#[test]
fn bkp_5_11_a_file_with_a_problem_is_not_taken() {
    let good = b"language = 'es'\n";
    for bad in [&b"language = 'xx'\n"[..], b"unknown = 1\n", b"[address", b"\xFF"] {
        assert!(restored(bad, good).is_err() && restored(good, bad).is_err());
    }
    // The parts are parts of the schema.
    for part in OF_THIS_COMPUTER {
        assert!(KEYS.iter().any(|key| key.starts_with(&format!("{part}."))), "{part}");
    }
}
