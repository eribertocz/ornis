//! The two levels of the authority and its leaves (NET-2.3, NET-2.7, test case 1 of
//! `spec/behavior/addresses.md` for the certificates themselves).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_authority::{AuthorityError, LEAF_LIFE, SecretKey};
use ornis_names::{InstallationName, ServiceName};
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, Issuer, KeyPair, KeyUsagePurpose, SanType,
};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, SystemTime};
use support::{DAY, authority, clock, validate};
use x509_cert::der::Decode;

const NAME_CONSTRAINTS: &str = "2.5.29.30";

fn names() -> [ServiceName; 5] {
    ServiceName::all(&InstallationName::parse("office").expect("a valid name"))
}

/// A leaf signed with the key of the intermediate, without the issuing code: what a stolen
/// intermediate key could sign.
fn forged_leaf(authority: &ornis_authority::NewAuthority, names: Vec<SanType>) -> Vec<u8> {
    let key = KeyPair::from_pem(authority.intermediate.key().expose_pem()).expect("the intermediate key");
    let mut issuer_params = CertificateParams::new(Vec::<String>::new()).expect("parameters");
    let mut subject = DistinguishedName::new();
    subject.push(DnType::CommonName, "office intermediate");
    issuer_params.distinguished_name = subject;
    issuer_params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    issuer_params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    let issuer = Issuer::new(issuer_params, key);
    let mut params = CertificateParams::new(Vec::<String>::new()).expect("parameters");
    params.subject_alt_names = names;
    params.not_before = (clock().now_time() - Duration::from_secs(60)).into();
    params.not_after = (clock().now_time() + DAY).into();
    let leaf_key = KeyPair::generate().expect("a key");
    params
        .signed_by(&leaf_key, &issuer)
        .expect("a forged leaf")
        .der()
        .to_vec()
}

trait NowTime {
    fn now_time(&self) -> SystemTime;
}

impl NowTime for ornis_clock::FixedClock {
    fn now_time(&self) -> SystemTime {
        ornis_clock::Clock::now(self)
    }
}

fn name_constraints_are_critical(der: &[u8]) -> bool {
    let certificate = x509_cert::Certificate::from_der(der).expect("a certificate");
    certificate
        .tbs_certificate()
        .extensions()
        .into_iter()
        .flatten()
        .any(|extension| extension.extn_id.to_string() == NAME_CONSTRAINTS && extension.critical)
}

#[test]
fn net_2_3_the_root_and_the_intermediate_carry_critical_name_constraints() {
    let authority = authority();
    assert!(name_constraints_are_critical(authority.root.der()));
    assert!(name_constraints_are_critical(
        authority.intermediate.certificate().der()
    ));
}

#[test]
fn net_2_3_a_leaf_of_every_name_of_net_4_1_validates_under_the_root() {
    let authority = authority();
    for name in names() {
        let leaf = authority
            .intermediate
            .issue_leaf(&name.host(), &clock())
            .expect("a leaf");
        assert_eq!(
            validate(&authority, leaf.certificate().der(), &name.host(), clock().now_time()),
            Ok(())
        );
    }
}

#[test]
fn net_2_3_the_issuing_code_refuses_another_name_and_an_ip_address() {
    let authority = authority();
    for requested in ["other.local", "office.example", "OFFICE.local", "office"] {
        let refused = authority
            .intermediate
            .issue_leaf(requested, &clock())
            .expect_err(requested);
        assert_eq!(refused, AuthorityError::NameOutsideInstallation, "{requested}");
    }
    for requested in ["192.168.7.10", "::1", "fe80::1"] {
        let refused = authority
            .intermediate
            .issue_leaf(requested, &clock())
            .expect_err(requested);
        assert_eq!(refused, AuthorityError::AddressRefused, "{requested}");
    }
}

#[test]
fn net_2_3_case_2e_the_issuing_code_refuses_a_name_below_a_name_of_the_installation() {
    let authority = authority();
    for requested in ["x.office.local", "a.b.office-id.local"] {
        let refused = authority
            .intermediate
            .issue_leaf(requested, &clock())
            .expect_err(requested);
        assert_eq!(refused, AuthorityError::NameOutsideInstallation, "{requested}");
    }
}

#[test]
fn net_2_3_one_permitted_subtree_for_each_name_of_net_4_1() {
    let authority = authority();
    for name in names() {
        let below = format!("x.{}", name.host());
        let leaf = forged_leaf(
            &authority,
            vec![SanType::DnsName(below.as_str().try_into().expect("a name"))],
        );
        assert_eq!(
            validate(&authority, &leaf, &below, clock().now_time()),
            Ok(()),
            "RFC 5280: {below}"
        );
    }
}

#[test]
fn net_2_3_case_1_a_leaf_for_a_name_outside_the_installation_fails_path_validation() {
    let authority = authority();
    let inside = forged_leaf(
        &authority,
        vec![SanType::DnsName("office-ai.local".try_into().expect("a name"))],
    );
    assert_eq!(
        validate(&authority, &inside, "office-ai.local", clock().now_time()),
        Ok(()),
        "the forged leaf is valid"
    );
    for host in ["other.local", "office.example", "office-admin.local.example"] {
        let leaf = forged_leaf(&authority, vec![SanType::DnsName(host.try_into().expect("a name"))]);
        assert!(validate(&authority, &leaf, host, clock().now_time()).is_err(), "{host}");
    }
}

#[test]
fn net_2_3_case_1_a_leaf_for_an_ip_address_fails_path_validation() {
    let authority = authority();
    for address in [
        IpAddr::V4(Ipv4Addr::new(192, 168, 7, 10)),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ] {
        let leaf = forged_leaf(&authority, vec![SanType::IpAddress(address)]);
        let certificate = rustls_pki_types::CertificateDer::from(leaf.as_slice());
        let end_entity = webpki::EndEntityCert::try_from(&certificate).expect("a certificate");
        let verified = support::validate_path(&authority, &end_entity, clock().now_time());
        assert!(verified.is_err(), "{address}");
    }
}

#[test]
fn net_2_3_a_leaf_of_one_name_and_an_ip_address_fails_path_validation() {
    let authority = authority();
    let names = vec![
        SanType::DnsName("office.local".try_into().expect("a name")),
        SanType::IpAddress(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))),
    ];
    let leaf = forged_leaf(&authority, names);
    assert!(validate(&authority, &leaf, "office.local", clock().now_time()).is_err());
}

#[test]
fn net_2_7_a_leaf_lasts_30_days_and_starts_5_minutes_in_the_past() {
    let authority = authority();
    let leaf = authority
        .intermediate
        .issue_leaf("office-id.local", &clock())
        .expect("a leaf");
    let validity = leaf.certificate().validity();
    assert_eq!(LEAF_LIFE, 30 * DAY);
    assert_eq!(validity.not_before, clock().now_time() - Duration::from_secs(5 * 60));
    assert_eq!(validity.not_after, validity.not_before + 30 * DAY);
    let certificate = x509_cert::Certificate::from_der(leaf.certificate().der()).expect("a certificate");
    let encoded = certificate.tbs_certificate().validity();
    assert_eq!(encoded.not_before.to_system_time(), validity.not_before);
    assert_eq!(encoded.not_after.to_system_time(), validity.not_after);
}

#[test]
fn net_2_7_case_4_a_leaf_is_due_for_renewal_at_two_thirds_of_its_life() {
    let authority = authority();
    let leaf = authority
        .intermediate
        .issue_leaf("office.local", &clock())
        .expect("a leaf");
    let start = leaf.certificate().validity().not_before;
    assert_eq!(leaf.renewal_due(), start + 20 * DAY);
    let before = ornis_clock::FixedClock::at(start + 20 * DAY - Duration::from_secs(1));
    let at = ornis_clock::FixedClock::at(start + 20 * DAY);
    assert!(!leaf.is_due(&before));
    assert!(leaf.is_due(&at));
}

#[test]
fn net_2_7_a_leaf_is_sent_with_its_intermediate() {
    let authority = authority();
    let leaf = authority
        .intermediate
        .issue_leaf("office.local", &clock())
        .expect("a leaf");
    assert_eq!(leaf.chain_pem().matches("-----BEGIN CERTIFICATE-----").count(), 2);
    assert!(leaf.chain_pem().ends_with(authority.intermediate.certificate().pem()));
}

#[test]
fn prc_5_4_no_key_shows_in_a_debug_form() {
    let authority = authority();
    let leaf = authority
        .intermediate
        .issue_leaf("office.local", &clock())
        .expect("a leaf");
    for form in [
        format!("{authority:?}"),
        format!("{leaf:?}"),
        format!("{:?}", authority.root_key),
    ] {
        assert!(!form.contains("PRIVATE KEY"), "{form}");
    }
    assert_eq!(format!("{:?}", leaf.key()), "SecretKey(..)");
    let _: &SecretKey = authority.intermediate.key();
}
