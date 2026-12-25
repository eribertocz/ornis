//! The names under an own domain (NET-4.1) and where their challenges are (NET-3.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_certificates::Address;

fn address(text: &str) -> Address {
    Address::parse(text).expect("an address")
}

#[test]
fn net_3_1_every_service_has_its_name_under_the_domain() {
    let names = address("ornis.example.com").names();
    let expected = ["", "id.", "data.", "ai.", "admin."].map(|before| format!("{before}ornis.example.com"));
    assert_eq!(names, expected);
    assert_eq!(
        address("example.com").name_of("accipiter").as_deref(),
        Some("data.example.com")
    );
    assert_eq!(address("example.com").name_of("mergus"), None);
}

#[test]
fn net_3_1_what_is_no_name_of_dns_is_no_address() {
    let long = format!("{}.example.com", "a".repeat(64));
    // `admin.` no longer fits before it.
    let full = format!(
        "{}.com",
        ["a".repeat(61), "b".repeat(61), "c".repeat(61), "d".repeat(61)].join(".")
    );
    for wrong in [
        "",
        "example",
        ".example.com",
        "example.com.",
        "-a.example.com",
        "a-.example.com",
        "EXAMPLE.com",
        "a_b.example.com",
        "*.example.com",
        "192.168.1.1",
        "a.example.com/x",
        "a.example.com\n",
        &long,
        &full,
    ] {
        assert_eq!(Address::parse(wrong), None, "{wrong}");
    }
}

#[test]
fn net_3_7_case_6d_the_record_is_of_the_name_inside_the_zone_and_of_the_zone_outside_it() {
    let address = address("ornis.example.com");
    let record = |name: &str, zone: &str| {
        let challenge = address.challenge(name, zone)?;
        Some((challenge.record().to_owned(), challenge.delegation()))
    };
    let own = "_acme-challenge.data.ornis.example.com".to_owned();
    for zone in [
        "example.com",
        "ornis.example.com",
        "data.ornis.example.com",
        own.as_str(),
    ] {
        assert_eq!(
            record("data.ornis.example.com", zone),
            Some((own.clone(), None)),
            "{zone}"
        );
    }
    // A zone whose name only ends the same is another one.
    for zone in ["acme.example.net", "s.example.com", "ample.com"] {
        let written = format!("{own}.{zone}");
        let line = format!("{own}. CNAME {written}.");
        assert_eq!(
            record("data.ornis.example.com", zone),
            Some((written, Some(line))),
            "{zone}"
        );
    }
    assert_eq!(record("www.ornis.example.com", "example.com"), None);
    assert_eq!(record("example.com", "example.com"), None);
}

#[test]
fn net_3_7_a_record_longer_than_a_name_of_dns_is_none() {
    let label = "a".repeat(60);
    let address = address(&format!("{label}.{label}.{label}.example.com"));
    let name = address.name_of("ceyx").expect("a name");
    assert!(address.challenge(&name, "example.com").is_some());
    assert_eq!(address.challenge(&name, &format!("{label}.example.net")), None);
}
