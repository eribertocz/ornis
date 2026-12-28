//! What an error of the configuration says to write, and where (CFG-1.5).
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` and `panic!` outside tests"
)]

use ornis_catalog::{Catalogs, Language};
use ornis_configuration::{CONFIGURATION_FILE, Configuration, ConfigurationError, KEYS, Problem};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The first part of every key.
const FIRST_PARTS: &str = "access, address, backup, connections, exposure, identity, installation, language, mail, \
                           network, roles, schedule, seals, upgrades";
const BACKUP: &str = "backup.daily_kept, backup.folder, backup.weekly_kept";
const ROLES: &str = "roles.administrator.group, roles.auditor.group, roles.author.group, roles.reader.group";

fn problems(text: &str) -> Vec<Problem> {
    match Configuration::parse(text.as_bytes()) {
        Err(ConfigurationError::Keys(problems)) => problems,
        other => panic!("{text}: {other:?}"),
    }
}

/// The one form of a row of `rows` for `key`, where a part `<…>` is any.
fn row<'rows>(rows: &'rows [(String, String)], key: &str) -> Option<&'rows str> {
    let is_of = |written: &str| {
        let (written, parts): (Vec<_>, Vec<_>) = (written.split('.').collect(), key.split('.').collect());
        let mut both = written.iter().zip(&parts);
        written.len() == parts.len() && both.all(|(written, part)| written == part || written.starts_with('<'))
    };
    let row = rows.iter().find(|(keys, _)| keys.split('`').any(is_of));
    row.map(|(_, cell)| cell.as_str())
}

/// The rows of each table of `text` that begins with `header`: the first cell and the second.
fn rows_of(text: &str, header: &str) -> Vec<(String, String)> {
    let tables = text.split(header).skip(1);
    let rows = tables.flat_map(|table| table.split("\n\n").next().unwrap_or_default().lines());
    rows.filter(|line| line.starts_with("| "))
        .map(|line| {
            let line = line.replace("\\|", "/");
            let mut cells = line.split('|').skip(1).map(|cell| cell.trim().to_owned());
            (cells.next().expect("the keys"), cells.next().expect("a cell"))
        })
        .collect()
}

/// `{forms}` of every key of `KEYS`, as the tables of CFG-1.5 and CFG-2 give them.
fn specified() -> BTreeMap<&'static str, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/reference/configuration.md");
    let text = std::fs::read_to_string(path).expect("the specification is readable");
    let forms = rows_of(&text, "| Keys | `{forms}` |");
    let types = rows_of(&text, "| Key | Type | Default | Rule |");
    let of_type = |key: &str| {
        let kind = row(&types, key).expect("a key of CFG-2");
        if kind == "boolean" {
            return "true, false".to_owned();
        }
        let words: Vec<String> = kind
            .split('`')
            .skip(1)
            .step_by(2)
            .map(|word| format!("\"{word}\""))
            .collect();
        words.join(", ")
    };
    let of = |key: &'static str| {
        let own = row(&forms, key).map(|cell| cell.trim_matches('`').to_owned());
        (key, own.unwrap_or_else(|| of_type(key)))
    };
    KEYS.into_iter().map(of).collect()
}

/// The values that `forms` gives, as TOML writes them; of the two folders, that of the system of the test.
fn values(key: &str, forms: &str) -> Vec<String> {
    if forms.starts_with('[') {
        return vec![forms.to_owned()];
    }
    let values = forms.split([',', '…']).map(str::trim).filter(|value| !value.is_empty());
    let is_of_system = |value: &&str| !key.ends_with(".folder") || value.starts_with('\'') == cfg!(windows);
    values.filter(is_of_system).map(str::to_owned).collect()
}

#[test]
fn cfg_1_5_a_wrong_value_gives_its_line_and_the_forms_of_its_key() {
    let specified = specified();
    for key in KEYS {
        let forms = &specified[key];
        assert!(!forms.is_empty(), "{key}");
        let (table, name) = key.rsplit_once('.').unwrap_or(("", key));
        let header = if table.is_empty() {
            String::new()
        } else {
            format!("[{table}]")
        };
        for text in [
            format!("# one\n\n{key} = [[]]\n"),
            format!("# one\n{header}\n{name} = [\n[]\n]\n"),
            format!("\r\n\r\n{key} = [[]]\r\n"),
        ] {
            let expected = Problem::ValueInvalid {
                key,
                line: 3,
                forms: forms.clone(),
            };
            assert_eq!(problems(&text), [expected], "{text}");
        }
    }
}

#[test]
fn cfg_1_5_each_form_that_an_error_gives_is_accepted_by_its_key() {
    for (key, forms) in specified() {
        let values = values(key, &forms);
        assert!(!values.is_empty(), "{key}: {forms}");
        for value in values {
            let text = format!("{key} = {value}");
            assert!(Configuration::parse(text.as_bytes()).is_ok(), "{text}");
        }
    }
}

#[test]
fn cfg_1_5_an_unknown_key_gives_its_line_and_the_keys_that_may_be_there() {
    let identity = "identity.console_client, identity.issuer, identity.path";
    for (text, key, line, keys) in [
        // Inside a known part, with a header, as a dotted key and under a role.
        ("[backup]\ndaily_kept = 3\ndaily = 3\n", "backup.daily", 3, BACKUP),
        (
            "\nidentity.client_secret = 'x'\n",
            "identity.client_secret",
            2,
            identity,
        ),
        ("[roles.guest]\n\ngroup = 'x'\n", "roles.guest.group", 3, ROLES),
        (
            "[roles.reader]\ngroups = 'x'\n",
            "roles.reader.groups",
            2,
            "roles.reader.group",
        ),
        // Under a key that has no other below, and in the place of a part.
        ("backup.folder.deep = 1", "backup.folder.deep", 1, "backup.folder"),
        ("\nlanguage.spoken = 'es'", "language.spoken", 2, "language"),
        ("\n\nbackup = 3", "backup", 3, BACKUP),
        ("[[backup]]\nfolder = '/a'\n[[backup]]\n", "backup", 1, BACKUP),
        // In a part that no key has.
        ("\n[storage]\nplace = 1\n", "storage.place", 3, FIRST_PARTS),
        ("\nzebra = 1", "zebra", 2, FIRST_PARTS),
        ("\n[empty]\n", "empty", 2, FIRST_PARTS),
        // The end of a known part is a dot.
        ("back = 1", "back", 1, FIRST_PARTS),
        // Quoted: its dot does not part it.
        ("\n'backup.folder' = '/a'", "\"backup.folder\"", 2, FIRST_PARTS),
        ("[backup]\n\n\"a.b\" = 1", "backup.\"a.b\"", 3, BACKUP),
        // In a table between braces, on one line and on more.
        ("\nbackup = { daily_kept = 3, hourly = 1 }", "backup.hourly", 2, BACKUP),
        (
            "backup = {\n  daily_kept = 3,\n  hourly = 1,\n}\n",
            "backup.hourly",
            3,
            BACKUP,
        ),
        // The name is also in a comment and in a value before.
        ("# zebra\nmail.user = 'zebra'\n\"zebra\" = 1\n", "zebra", 3, FIRST_PARTS),
    ] {
        let expected = Problem::KeyUnknown {
            key: key.to_owned(),
            line,
            keys: keys.to_owned(),
        };
        assert_eq!(problems(text), [expected], "{text}");
    }
}

#[test]
fn cfg_1_5_two_wrong_keys_of_a_file_each_have_their_line() {
    let text = "[schedule]\nquiet_hour = '25:00'\nzone = 'x'\n\n[backup]\nhourly = 1\n";
    let error = Configuration::parse(text.as_bytes()).expect_err("three wrong keys");
    let catalogs = Catalogs::read().expect("the catalogs");
    let lines = |code: &str| -> Vec<String> {
        let language = Language::of_code(code).expect("a language");
        let catalog = catalogs.of(language).expect("a catalog");
        let messages = error.messages(CONFIGURATION_FILE);
        messages
            .iter()
            .map(|message| catalog.render_error(message).line())
            .collect()
    };
    assert_eq!(
        lines("en"),
        [
            format!(
                "Line 6 of the file ornis.toml has a key that does not exist: backup.hourly. Write one of these in its \
                 place, or remove it, and start again: {BACKUP} [ORN_CFG_INVALID]"
            ),
            "Line 2 of the file ornis.toml has a value that is not valid for the key schedule.quiet_hour. Write it in \
             this form, and start again: \"02:30\" [ORN_CFG_INVALID]"
                .to_owned(),
            "Line 3 of the file ornis.toml has a key that does not exist: schedule.zone. Write one of these in its \
             place, or remove it, and start again: schedule.quiet_hour [ORN_CFG_INVALID]"
                .to_owned(),
        ]
    );
    // The same values in the other language, and no value of the file.
    let spanish = lines("es");
    assert!(
        spanish[1].contains(" 2 ") && spanish[1].contains("schedule.quiet_hour") && spanish[1].contains("\"02:30\"")
    );
    assert!(
        spanish
            .iter()
            .all(|line| !line.contains('{') && !line.contains("25:00"))
    );
}

/// The keys that `code` reads: the text that comes first in each call of a reader of keys.
fn read_by(code: &str) -> Vec<String> {
    let calls = ["take", "text", "word", "flag", "number"].map(|name| format!(".{name}("));
    let of_call = |call: &String| -> Vec<String> {
        let after = code.split(call.as_str()).skip(1);
        let keys = after.filter_map(|after| after.trim_start().strip_prefix('"')?.split('"').next());
        keys.map(str::to_owned).collect()
    };
    calls.iter().flat_map(of_call).collect()
}

/// `KEYS` is the only list: the code reads each of its keys once, and no other.
#[test]
fn pri_13_rdm_4_14_no_code_names_a_key_that_is_not_in_the_list() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = std::fs::read_dir(source).expect("the code");
    let code = files.map(|file| std::fs::read_to_string(file.expect("a file").path()).expect("readable"));
    let read: Vec<String> = code.flat_map(|code| read_by(&code)).collect();
    assert_eq!(read.len(), KEYS.len());
    assert_eq!(BTreeSet::from_iter(read), BTreeSet::from(KEYS.map(str::to_owned)));
}
