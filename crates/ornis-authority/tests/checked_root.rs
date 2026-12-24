//! The root that the updater accepts (PRC-5.2, operation 4; NET-2.3): exactly that of the installation.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_authority::{AuthorityError, AuthorityLifetimes, Certificate, NewAuthority, create_authority};
use ornis_clock::{Clock, FixedClock};
use ornis_names::{InstallationName, ServiceName};
use rcgen::{
    BasicConstraints, CertificateParams, CidrSubnet, CustomExtension, DistinguishedName, DnType,
    ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, KeyPair, KeyUsagePurpose, NameConstraints, PKCS_ECDSA_P256_SHA256,
    PKCS_ECDSA_P384_SHA384,
};
use std::time::Duration;

const NOW: u64 = 1_800_000_000;
const YEAR: u64 = 31_557_600;

fn office() -> InstallationName {
    InstallationName::parse("office").expect("a name")
}

fn clock() -> FixedClock {
    FixedClock::at_unix_seconds(NOW)
}

fn authority() -> NewAuthority {
    create_authority(&office(), AuthorityLifetimes::INSTALLATION, &clock()).expect("created")
}

fn check(pem: &str) -> Result<Certificate, AuthorityError> {
    Certificate::checked_root(pem, &office(), clock().now())
}

/// A right root, as another program could make it.
fn params() -> CertificateParams {
    let mut params = CertificateParams::new(Vec::<String>::new()).expect("parameters");
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, "office root");
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(1));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let names = ServiceName::all(&office());
    params.name_constraints = Some(NameConstraints {
        permitted_subtrees: names.iter().map(|name| GeneralSubtree::DnsName(name.host())).collect(),
        excluded_subtrees: vec![
            GeneralSubtree::IpAddress(CidrSubnet::V4([0; 4], [0; 4])),
            GeneralSubtree::IpAddress(CidrSubnet::V6([0; 16], [0; 16])),
        ],
    });
    params.not_before = (clock().now() - Duration::from_secs(300)).into();
    params.not_after = (clock().now() + Duration::from_secs(19 * YEAR)).into();
    params
}

fn signed(change: impl FnOnce(&mut CertificateParams)) -> String {
    let mut params = params();
    change(&mut params);
    params
        .self_signed(&KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).expect("a key"))
        .expect("signed")
        .pem()
}

fn constraints(params: &mut CertificateParams) -> &mut NameConstraints {
    params.name_constraints.as_mut().expect("constraints")
}

#[test]
fn prc_5_2_the_root_of_the_installation_is_accepted_and_only_itself_goes_on() {
    let root = authority().root;
    let checked = check(root.pem()).expect("accepted");
    assert_eq!((checked.der(), checked.validity()), (root.der(), root.validity()));
    let text = |pem: &str| pem.lines().map(str::trim).collect::<Vec<_>>().join("\n");
    assert_eq!(text(checked.pem()), text(root.pem()));
    check(&signed(|_| {})).expect("one that another program made as NET-2.3 says");
    // What surrounds the certificate is left behind.
    let more = format!("# a text of somebody\n{}{}", root.pem(), authority().root.pem());
    assert_eq!(check(&more).expect("accepted").pem(), checked.pem());
}

#[test]
fn prc_5_2_case_24_and_case_22c_a_root_that_can_sign_more_is_refused() {
    let dns = |name: &str| GeneralSubtree::DnsName(name.to_owned());
    let wrong: Vec<(&str, String)> = vec![
        ("no constraints", signed(|params| params.name_constraints = None)),
        (
            "a public site",
            signed(|params| constraints(params).permitted_subtrees.push(dns("example.com"))),
        ),
        (
            "every local name",
            signed(|params| constraints(params).permitted_subtrees = vec![dns("local")]),
        ),
        (
            "every name",
            signed(|params| constraints(params).permitted_subtrees[4] = dns("")),
        ),
        (
            "one name less",
            signed(|params| drop(constraints(params).permitted_subtrees.pop())),
        ),
        (
            "one name twice",
            signed(|params| constraints(params).permitted_subtrees[4] = dns("office.local")),
        ),
        (
            "nothing permitted",
            signed(|params| constraints(params).permitted_subtrees.clear()),
        ),
        (
            "addresses of IPv6",
            signed(|params| drop(constraints(params).excluded_subtrees.pop())),
        ),
        (
            "some addresses",
            signed(|params| {
                constraints(params).excluded_subtrees[0] =
                    GeneralSubtree::IpAddress(CidrSubnet::V4([10, 0, 0, 0], [255, 0, 0, 0]));
            }),
        ),
        (
            "mail addresses",
            signed(|params| {
                constraints(params)
                    .permitted_subtrees
                    .push(GeneralSubtree::Rfc822Name("example.com".into()));
            }),
        ),
        (
            "another installation",
            signed(|params| {
                let other = InstallationName::parse("other").expect("a name");
                let names = ServiceName::all(&other).map(|name| dns(&name.host()));
                constraints(params).permitted_subtrees = names.to_vec();
            }),
        ),
        (
            "no authority",
            signed(|params| {
                params.is_ca = IsCa::NoCa;
            }),
        ),
        (
            "a longer path",
            signed(|params| params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained)),
        ),
        (
            "another path",
            signed(|params| params.is_ca = IsCa::Ca(BasicConstraints::Constrained(2))),
        ),
        (
            "another use",
            signed(|params| params.key_usages.push(KeyUsagePurpose::DigitalSignature)),
        ),
        (
            "a purpose",
            signed(|params| params.extended_key_usages = vec![ExtendedKeyUsagePurpose::CodeSigning]),
        ),
        (
            "an unknown extension",
            signed(|params| {
                params.custom_extensions = vec![CustomExtension::from_oid_content(&[1, 2, 3], vec![5, 0])];
            }),
        ),
        (
            "names of its own",
            signed(|params| {
                params.subject_alt_names = vec![rcgen::SanType::DnsName("office.local".try_into().expect("text"))];
            }),
        ),
        (
            "another name",
            signed(|params| params.distinguished_name.push(DnType::OrganizationName, "x")),
        ),
        (
            "21 years",
            signed(|params| params.not_after = (clock().now() + Duration::from_secs(21 * YEAR)).into()),
        ),
        (
            "it ended",
            signed(|params| params.not_after = (clock().now() - Duration::from_secs(1)).into()),
        ),
        (
            "not begun",
            signed(|params| params.not_before = (clock().now() + Duration::from_secs(60)).into()),
        ),
    ];
    for (what, pem) in wrong {
        assert_eq!(check(&pem), Err(AuthorityError::RootRefused), "{what}");
    }
    let authority = authority();
    assert_eq!(
        check(authority.intermediate.certificate().pem()),
        Err(AuthorityError::RootRefused)
    );
    let key = KeyPair::generate_for(&PKCS_ECDSA_P384_SHA384).expect("a key");
    let other_kind = params().self_signed(&key).expect("signed").pem();
    assert_eq!(check(&other_kind), Err(AuthorityError::RootRefused));
}

#[test]
fn prc_5_2_a_root_with_one_bit_changed_is_never_trusted() {
    let root = authority().root;
    let lines: Vec<&str> = root.pem().lines().collect();
    let body: String = lines[1..lines.len() - 1].concat();
    let mut refused = 0;
    for position in 0..body.len() {
        for letter in ['A', 'z', '/'] {
            let mut changed = body.clone();
            changed.replace_range(position..=position, &letter.to_string());
            let pem = format!("{}\n{changed}\n{}\n", lines[0], lines[lines.len() - 1]);
            match check(&pem) {
                Err(error) => {
                    assert_eq!(error, AuthorityError::RootRefused);
                    refused += 1;
                }
                // The same bytes: the letter was that one, or the last bits mean nothing.
                Ok(checked) => assert!(checked.der() == root.der(), "the letter {position}"),
            }
        }
    }
    assert!(refused > body.len() * 2);
    for wrong in [
        "",
        "x",
        &"A".repeat(100_000),
        "-----BEGIN CERTIFICATE-----\n-----END CERTIFICATE-----\n",
    ] {
        assert_eq!(check(wrong), Err(AuthorityError::RootRefused));
    }
}
