//! The texts in every language (ENG-1.9, EXP-4.1, EXP-4.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_catalog::log_message;
use ornis_catalog::{Catalog, CatalogError, Catalogs, ErrorKey, ErrorMessage, Key, Language, LogKey, Message};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn catalogs() -> Catalogs {
    Catalogs::read().expect("the catalogs of the program are complete")
}

fn texts(language: Language) -> BTreeMap<String, String> {
    let catalogs = catalogs();
    let catalog = catalogs.of(language).expect("a catalog");
    catalog
        .texts()
        .map(|(key, text)| (key.to_owned(), text.to_owned()))
        .collect()
}

fn placeholders(text: &str) -> BTreeSet<&str> {
    let parts = text.split('{').skip(1);
    parts
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _)| name)
        .collect()
}

/// The rows of the tables of `spec/reference/texts.md`: the key, and its cells.
fn specified() -> BTreeMap<String, Vec<String>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/reference/texts.md");
    let text = std::fs::read_to_string(path).expect("the texts of the specification are readable");
    let rows = text.lines().filter_map(|line| line.strip_prefix("| `"));
    rows.filter_map(|row| row.split_once("` | "))
        .map(|(key, cells)| {
            let cells = cells.trim_end_matches('|').split('|');
            (
                key.to_owned(),
                // A quotation mark inside a text is written `\"` there.
                cells
                    .map(|cell| cell.trim().trim_matches('"').replace("\\\"", "\""))
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn exp_4_3_every_language_has_the_same_keys_and_placeholders() {
    let english = texts(Language::ENGLISH);
    assert!(Language::of_code("es").is_some());
    for language in Language::all() {
        let other = texts(language);
        assert!(english.keys().eq(other.keys()), "{language}");
        for (key, text) in &other {
            assert!(!text.is_empty(), "{language} {key}");
            assert_eq!(placeholders(text), placeholders(&english[key]), "{language} {key}");
        }
    }
}

#[test]
fn eng_1_9_case_4_a_catalog_without_a_key_or_with_another_is_refused() {
    let line = |(key, text): (&String, &String)| format!("\"{key}\" = {text:?}\n");
    let all = texts(Language::ENGLISH);
    let whole: String = all.iter().map(line).collect();
    assert!(Catalog::parse(&whole).is_ok());
    let without: String = all.iter().skip(1).map(line).collect();
    let first = all.keys().next().expect("a key").clone();
    assert_eq!(Catalog::parse(&without).err(), Some(CatalogError::Missing(first)));
    let more = whole + "invented = \"x\"\n";
    assert_eq!(
        Catalog::parse(&more).err(),
        Some(CatalogError::Unknown("invented".into()))
    );
    assert_eq!(Catalog::parse("a = 1").err(), Some(CatalogError::Format));
}

/// Every text of the catalog is one of the specification. One that only the specification has
/// comes with the issue that shows it.
#[test]
fn ntc_2_3_the_texts_are_those_of_the_specification() {
    let specified = specified();
    let (english, spanish) = (
        texts(Language::ENGLISH),
        texts(Language::of_code("es").expect("Spanish")),
    );
    for (key, text) in &english {
        let cells = specified.get(key).map(Vec::as_slice).unwrap_or_default();
        assert!(
            cells.ends_with(&[text.clone(), spanish[key].clone()]),
            "{key}: {cells:?}"
        );
    }
    for key in LogKey::ALL {
        assert_eq!(specified[key.identifier()], [log_message(*key, &[])], "{key:?}");
    }
}

#[test]
fn exp_4_1_every_error_says_what_happened_and_what_to_do_beside_its_code() {
    let catalogs = catalogs();
    for language in Language::all() {
        for key in ErrorKey::ALL {
            let error = ErrorMessage::new(*key, Some("ORN_CFG_INVALID"));
            let text = catalogs.of(language).expect("a catalog").render_error(&error);
            assert!(!text.happened.is_empty() && !text.next.is_empty(), "{language} {key:?}");
            assert!(text.line().ends_with(" [ORN_CFG_INVALID]"));
            assert!(!text.happened.contains("ORN_"));
        }
    }
    let error = ErrorMessage::new(ErrorKey::CONFIGURATION_VALUE_INVALID, Some("ORN_CFG_INVALID"))
        .with("line", "7")
        .with("key", "schedule.quiet_hour")
        .with("file", "ornis.toml")
        .with("forms", "\"02:30\"");
    assert_eq!(
        catalogs
            .of(Language::ENGLISH)
            .expect("a catalog")
            .render_error(&error)
            .line(),
        "Line 7 of the file ornis.toml has a value that is not valid for the key schedule.quiet_hour. \
         Write it in this form, and start again: \"02:30\" [ORN_CFG_INVALID]"
    );
}

#[test]
fn eng_1_9_a_value_is_never_read_for_placeholders() {
    let catalogs = catalogs();
    let english = catalogs.of(Language::ENGLISH).expect("a catalog");
    let message = Message::new(Key::NOTICE_PORT_TAKEN).with("port", "{port}{");
    assert_eq!(english.render(&message), "Another program uses the port {port}{.");
    let message = Message::new(Key::NOTICE_PORT_TAKEN).with("other", "x");
    assert_eq!(english.render(&message), "Another program uses the port {port}.");
}

#[test]
fn exp_4_3_the_language_of_a_locale_is_one_of_the_catalog() {
    for (locale, code) in [
        ("es_ES.UTF-8", "es"),
        ("ES-CO", "es"),
        ("es", "es"),
        ("en_GB", "en"),
        ("fr_FR", "en"),
        ("C", "en"),
        ("", "en"),
        ("log", "en"),
    ] {
        assert_eq!(Language::of_locale(locale).code(), code, "{locale}");
    }
}

#[test]
fn exp_4_3_the_language_is_that_of_the_system() {
    let of = |variables: &[(&str, &str)]| {
        let variable = |name: &str| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| (*value).to_owned())
        };
        Language::of_environment(variable).code()
    };
    assert_eq!(of(&[("LANG", "es_CO.UTF-8")]), "es");
    assert_eq!(of(&[("LC_ALL", ""), ("LC_MESSAGES", "es"), ("LANG", "en_US")]), "es");
    assert_eq!(of(&[("LC_ALL", "C"), ("LANG", "es")]), "en");
    assert_eq!(of(&[]), "en");
    assert_eq!(Language::of_windows_identifier(0x0C0A).code(), "es");
    assert_eq!(Language::of_windows_identifier(0x0409).code(), "en");
}

#[test]
fn adm_1_9_the_language_of_a_browser_is_the_first_of_the_catalog_that_it_prefers() {
    for (accept, code) in [
        ("es-CO,es;q=0.9,en;q=0.8", "es"),
        ("fr, en;q=0.5, es;q=0.7", "es"),
        ("en-GB,es;q=0.9", "en"),
        ("ES", "es"),
        ("es;q=0, en;q=0.1", "en"),
        ("es;q=0", "en"),
        ("fr", "en"),
        ("", "en"),
        (";;q=,,-", "en"),
    ] {
        assert_eq!(Language::of_browser(accept).code(), code, "{accept}");
    }
}
