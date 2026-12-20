//! The installation name and the names of the services (NET-2.1, NET-4.1).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_names::{InstallationName, InstallationNameError, Service, ServiceName};

fn name(text: &str) -> InstallationName {
    InstallationName::parse(text).expect("a valid installation name")
}

#[test]
fn net_2_1_the_proposal_removes_accents_and_lowers_letters() {
    assert_eq!(InstallationName::propose("Kélvin Ötzïng"), Some(name("kelvin-otzing")));
    assert_eq!(InstallationName::propose("ÑANDÚ"), Some(name("nandu")));
}

#[test]
fn net_2_1_case_2b_the_proposal_of_an_organization_with_points_and_spaces() {
    assert_eq!(InstallationName::propose("Ñandú S.A."), Some(name("nandu-s-a")));
}

#[test]
fn net_2_1_every_other_character_becomes_one_hyphen() {
    assert_eq!(InstallationName::propose("Acme & Co.Ltd"), Some(name("acme-co-ltd")));
    assert_eq!(InstallationName::propose("Straße 9"), Some(name("stra-e-9")));
    assert_eq!(InstallationName::propose("--Ørsted_1!!"), Some(name("rsted-1")));
}

#[test]
fn net_2_1_the_proposal_is_cut_at_40_characters_and_trimmed_again() {
    let organization = format!("{} {}", "a".repeat(39), "b".repeat(10));
    assert_eq!(InstallationName::propose(&organization), Some(name(&"a".repeat(39))));
    let organization = format!("{}é{}", "a".repeat(38), "c".repeat(10));
    assert_eq!(
        InstallationName::propose(&organization),
        Some(name(&format!("{}ec", "a".repeat(38))))
    );
}

#[test]
fn net_2_1_case_2c_no_proposal_shorter_than_3_characters() {
    assert_eq!(InstallationName::propose("Ab"), None);
    assert_eq!(InstallationName::propose("ß"), None);
    assert_eq!(InstallationName::propose("- . -"), None);
}

#[test]
fn net_2_1_case_2d_a_hyphen_at_an_end_or_41_characters_is_refused() {
    assert_eq!(InstallationName::parse("-office"), Err(InstallationNameError::Edge));
    assert_eq!(InstallationName::parse("office-"), Err(InstallationNameError::Edge));
    assert_eq!(
        InstallationName::parse(&"a".repeat(41)),
        Err(InstallationNameError::Length)
    );
}

#[test]
fn net_2_1_a_name_has_3_to_40_characters() {
    assert_eq!(InstallationName::parse("ab"), Err(InstallationNameError::Length));
    assert!(InstallationName::parse("abc").is_ok());
    assert!(InstallationName::parse(&"a".repeat(40)).is_ok());
}

#[test]
fn net_2_1_a_name_holds_only_lower_case_ascii_letters_digits_and_hyphens() {
    assert!(InstallationName::parse("office-2").is_ok());
    assert!(InstallationName::parse("a-b").is_ok());
    for text in ["Office", "office.2", "office_2", "offíce", "office 2"] {
        assert_eq!(
            InstallationName::parse(text),
            Err(InstallationNameError::Character),
            "{text}"
        );
    }
}

#[test]
fn net_2_1_the_five_names_of_net_4_1_are_built_from_the_installation_name() {
    let hosts: Vec<String> = ServiceName::all(&name("office"))
        .iter()
        .map(ServiceName::host)
        .collect();
    assert_eq!(
        hosts,
        [
            "office.local",
            "office-id.local",
            "office-data.local",
            "office-ai.local",
            "office-admin.local"
        ]
    );
    let services: Vec<Service> = ServiceName::all(&name("office"))
        .iter()
        .map(ServiceName::service)
        .collect();
    assert_eq!(services, Service::ALL);
}

#[test]
fn net_2_1_every_name_has_two_labels() {
    for service_name in ServiceName::all(&name("office")) {
        assert_eq!(service_name.host().split('.').count(), 2, "{service_name}");
        assert_eq!(service_name.to_string(), service_name.host());
    }
}
