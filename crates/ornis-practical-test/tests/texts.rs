//! The texts of the program (PRT-6, ENG-1.9) and their language (PRT-2.9).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_practical_test::catalog::{Catalog, CatalogError, Key, Language, Message};
use ornis_practical_test::language::{language_of_environment, language_of_locale, language_of_windows_identifier};
use ornis_practical_test::output::{Output, Printer};
use std::collections::BTreeMap;

/// The English texts of the table of PRT-6, by key.
fn specified_texts() -> BTreeMap<String, String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/behavior/practical-test.md");
    let text = std::fs::read_to_string(path).expect("the specification is readable");
    let table = text.split("## PRT-6 Texts").nth(1).expect("the section PRT-6");
    table
        .lines()
        .filter_map(|line| line.strip_prefix("| `practical-test."))
        .map(|row| {
            let (key, rest) = row.split_once("` | ").expect("a key and a text");
            (format!("practical-test.{key}"), rest.trim_end_matches(" |").to_owned())
        })
        .collect()
}

/// The placeholders of a text, in order.
fn placeholders(text: &str) -> Vec<String> {
    text.split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _)| name.to_owned())
        .collect()
}

#[test]
fn prt_6_the_english_catalog_is_the_table_of_the_specification() {
    let catalog = Catalog::of(Language::English).expect("the English catalog");
    let specified = specified_texts();
    assert_eq!(specified.len(), Key::ALL.len());
    for key in Key::ALL {
        assert_eq!(
            Some(catalog.template(key)),
            specified.get(key.id()).map(String::as_str),
            "{}",
            key.id()
        );
    }
    assert_eq!(catalog.keys().count(), Key::ALL.len());
}

#[test]
fn prt_6_the_spanish_catalog_is_complete_with_the_same_placeholders() {
    let english = Catalog::of(Language::English).expect("the English catalog");
    let spanish = Catalog::of(Language::Spanish).expect("the Spanish catalog");
    assert_eq!(spanish.keys().collect::<Vec<_>>(), english.keys().collect::<Vec<_>>());
    for key in Key::ALL {
        let mut expected = placeholders(english.template(key));
        let mut found = placeholders(spanish.template(key));
        expected.sort();
        found.sort();
        assert_eq!(found, expected, "{}", key.id());
        assert_ne!(spanish.template(key), english.template(key), "{}", key.id());
    }
}

#[test]
fn prt_6_a_catalog_without_a_key_is_refused() {
    assert_eq!(
        Catalog::parse("\"practical-test.usage\" = \"x\"").err(),
        Some(CatalogError::Missing("practical-test.administrator"))
    );
    assert_eq!(Catalog::parse("not toml =").err(), Some(CatalogError::Format));
}

#[test]
fn prt_6_each_text_is_printed_with_a_line_end_and_its_placeholders_filled() {
    let catalog = Catalog::of(Language::English).expect("the English catalog");
    let mut printer = Printer::new(catalog, Vec::new());
    printer.line(&Message::new(Key::NoFile).with("candidate", "rauthy"));
    printer.line(&Message::new(Key::Stopped).with("data", "/var/lib/{data}"));
    let printed = String::from_utf8(printer.into_stream()).expect("text");
    assert_eq!(
        printed,
        "rauthy publishes no program for this system.\nStopped. The data stays in /var/lib/{data}.\n"
    );
}

#[test]
fn prt_2_9_the_first_set_locale_variable_decides() {
    let environment = |values: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            values
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, value)| (*value).to_owned())
        }
    };
    assert_eq!(
        language_of_environment(environment(&[("LANG", "es_ES.UTF-8")])),
        Language::Spanish
    );
    assert_eq!(
        language_of_environment(environment(&[("LC_ALL", "en_US.UTF-8"), ("LANG", "es_ES.UTF-8")])),
        Language::English
    );
    assert_eq!(
        language_of_environment(environment(&[("LC_MESSAGES", "es_MX"), ("LANG", "en_US")])),
        Language::Spanish
    );
    assert_eq!(
        language_of_environment(environment(&[("LC_ALL", ""), ("LANG", "es")])),
        Language::Spanish
    );
    assert_eq!(language_of_environment(environment(&[])), Language::English);
}

#[test]
fn prt_2_9_spanish_only_when_the_language_is_es() {
    for locale in ["es", "es_AR.UTF-8", "es@euro", "es-419"] {
        assert_eq!(language_of_locale(locale), Language::Spanish, "{locale}");
    }
    for locale in ["en_US.UTF-8", "C", "POSIX", "est_EE", "pt_BR"] {
        assert_eq!(language_of_locale(locale), Language::English, "{locale}");
    }
}

#[test]
fn prt_2_9_the_user_interface_language_of_windows_decides() {
    assert_eq!(language_of_windows_identifier(0x0C0A), Language::Spanish);
    assert_eq!(language_of_windows_identifier(0x080A), Language::Spanish);
    assert_eq!(language_of_windows_identifier(0x0409), Language::English);
    assert_eq!(language_of_windows_identifier(0x0416), Language::English);
}
