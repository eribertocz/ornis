//! The certificate of a company (NET-3.6) and one of a public authority (NET-3.9), checked before they are used.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_certificates::{
    Accepted, Address, Expected, Invalid, KnownRoots, SystemRoots, TrustedRoots, check, installed,
};
use rcgen::KeyPair;
use rcgen::SanType;
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject;
use std::time::SystemTime;
use support::{Authority, now};

const ADDRESS: &str = "ornis.example.com";
/// The two names that serve every service of [`ADDRESS`].
const BOTH: [&str; 2] = ["ornis.example.com", "*.ornis.example.com"];

struct Company {
    root: Authority,
    intermediate: Authority,
}

impl Company {
    fn new() -> Self {
        let root = Authority::root("Example root");
        let intermediate = root.intermediate("Example intermediate");
        Self { root, intermediate }
    }

    fn roots(&self) -> KnownRoots {
        KnownRoots::new([self.root.der.clone()])
    }

    /// The file of a leaf: with its intermediate.
    fn file(&self, leaf: &str) -> String {
        format!("{leaf}{}", self.intermediate.pem)
    }

    fn check(&self, chain: &str, key: &str) -> Result<Accepted, Invalid> {
        let address = Address::parse(ADDRESS).expect("an address");
        check(chain, key, Expected::EveryService(&address), &self.roots(), now()).expect("readable roots")
    }
}

#[test]
fn net_3_6_a_whole_certificate_serves_every_service_and_only_its_certificates_are_kept() {
    let company = Company::new();
    let (leaf, key) = company.intermediate.leaf(&BOTH);
    let clean = company.file(&leaf);
    let accepted = company.check(&clean, &key).expect("it serves");
    assert_eq!((&accepted.chain, &accepted.root), (&clean, &company.root.pem));
    assert!(accepted.not_before < now() && now() < accepted.not_after);
    // Text around it, the root too, another certificate and another order: what is kept is the same.
    let other = Authority::root("Another").pem;
    let disordered = format!(
        "subject=/CN=x\n{}{other}{}{leaf}",
        company.intermediate.pem, company.root.pem
    );
    assert_eq!(company.check(&disordered, &key), Ok(accepted.clone()));
    let address = Address::parse(ADDRESS).expect("an address");
    let every = Expected::EveryService(&address);
    let there = installed(&accepted.chain, &key, every);
    assert_eq!(there, Some((accepted.not_before, accepted.not_after)));
    let (_, another) = company.intermediate.leaf(&BOTH);
    assert_eq!(installed(&accepted.chain, &another, every), None);
}

#[test]
fn net_3_6_a_key_of_rsa_or_of_another_curve_serves_too() {
    let company = Company::new();
    for algorithm in [&rcgen::PKCS_RSA_SHA256, &rcgen::PKCS_ECDSA_P384_SHA384] {
        let key = KeyPair::generate_for(algorithm).expect("a key");
        let leaf = company.intermediate.leaf_with(&BOTH, &key, (2026, 2028));
        assert!(company.check(&company.file(&leaf), &key.serialize_pem()).is_ok());
    }
}

#[test]
fn net_3_6_case_6b_each_cause_is_named_and_with_two_at_once_the_first() {
    let company = Company::new();
    let intermediate = &company.intermediate;
    let (good, key) = intermediate.leaf(&BOTH);
    let own = KeyPair::generate().expect("a key");
    let own_key = own.serialize_pem();
    let some = ["ornis.example.com", "id.ornis.example.com"];
    let missing = Invalid::NameMissing("data.ornis.example.com".to_owned());
    let made = |names: &[&str], years| intermediate.leaf_with(names, &own, years);
    let (ended, coming) = (made(&BOTH, (2024, 2025)), made(&BOTH, (2028, 2029)));
    let all = company.file(&good);
    let encrypted = key.replace("PRIVATE KEY", "ENCRYPTED PRIVATE KEY");
    let unreadable = [
        (String::new(), key.clone()),
        ("not a certificate".to_owned(), key.clone()),
        (all[..all.len() / 2].to_owned(), key.clone()),
        (all.clone(), String::new()),
        (all.clone(), encrypted),
        (all.clone(), key.replace("PRIVATE KEY", "EC PRIVATE KEY")),
        (all.clone(), format!("{key}{own_key}")),
        // A key given by mistake with the certificate is never written with it.
        (format!("{all}{key}"), key.clone()),
        ("x".repeat(70_000), key.clone()),
        // And two at once: unreadable, and of another key.
        ("not a certificate".to_owned(), own_key.clone()),
    ];
    for (chain, key) in &unreadable {
        assert_eq!(company.check(chain, key), Err(Invalid::Unreadable));
    }
    let dates = |found: Result<Accepted, Invalid>| matches!(found, Err(Invalid::Dates { .. }));
    assert_eq!(company.check(&all, &own_key), Err(Invalid::OtherKey));
    let file = |leaf: &str| company.file(leaf);
    assert_eq!(
        company.check(&file(&made(&some, (2026, 2028))), &own_key),
        Err(missing.clone())
    );
    assert!(dates(company.check(&file(&ended), &own_key)) && dates(company.check(&file(&coming), &own_key)));
    assert_eq!(company.check(&made(&BOTH, (2026, 2028)), &own_key), Err(Invalid::Chain));
    // Two at once: the first in the order of the rule.
    let (_, another) = intermediate.leaf(&BOTH);
    assert_eq!(
        company.check(&made(&some, (2026, 2028)), &another),
        Err(Invalid::OtherKey)
    );
    assert_eq!(company.check(&made(&some, (2024, 2025)), &own_key), Err(missing));
    assert!(dates(company.check(&ended, &own_key)));
}

#[test]
fn net_3_6_case_6c_a_star_serves_for_one_label_and_a_root_of_nobody_is_an_incomplete_chain() {
    let company = Company::new();
    let (leaf, key) = company.intermediate.leaf(&["ornis.example.com", "*.example.com"]);
    let missing = Invalid::NameMissing("id.ornis.example.com".to_owned());
    assert_eq!(company.check(&company.file(&leaf), &key), Err(missing));
    // One in another place than the first label, or beside other letters, serves for nothing.
    for wrong in ["data.*.example.com", "d*.ornis.example.com"] {
        let names = ["ornis.example.com", "id.ornis.example.com", wrong];
        let (leaf, key) = company.intermediate.leaf(&names);
        let missing = Invalid::NameMissing("data.ornis.example.com".to_owned());
        assert_eq!(company.check(&company.file(&leaf), &key), Err(missing));
    }
    let stranger = Company::new();
    let (leaf, key) = stranger.intermediate.leaf(&BOTH);
    assert_eq!(company.check(&stranger.file(&leaf), &key), Err(Invalid::Chain));
    // Not even with its root in the file.
    let whole = format!("{}{}", stranger.file(&leaf), stranger.root.pem);
    assert_eq!(company.check(&whole, &key), Err(Invalid::Chain));
}

#[test]
fn net_3_9_case_6h_a_certificate_of_the_authority_is_for_its_one_name_and_of_its_request() {
    let company = Company::new();
    let name = "data.ornis.example.com";
    let checked = |names: &[&str], from: &Company, now: SystemTime| {
        let (leaf, key) = from.intermediate.leaf(names);
        check(&from.file(&leaf), &key, Expected::Only(name), &company.roots(), now).expect("readable roots")
    };
    assert!(checked(&[name], &company, now()).is_ok());
    let missing = Err(Invalid::NameMissing(name.to_owned()));
    for wrong in [
        &["id.ornis.example.com"][..],
        &[name, "id.ornis.example.com"],
        &["*.ornis.example.com"],
        &[],
    ] {
        assert_eq!(checked(wrong, &company, now()), missing);
    }
    let others = [
        SanType::IpAddress([192, 0, 2, 7].into()),
        SanType::Rfc822Name("ana@example.com".try_into().expect("a mail name")),
        SanType::URI("https://other.example/".try_into().expect("an address")),
    ];
    for other in others {
        let (leaf, key) = company.intermediate.leaf_and(name, other.clone());
        let file = company.file(&leaf);
        let found = check(&file, &key, Expected::Only(name), &company.roots(), now());
        assert_eq!(found.expect("readable roots").err(), missing.clone().err(), "{other:?}");
    }
    assert_eq!(checked(&[name], &Company::new(), now()), Err(Invalid::Chain));
    let later = now() + std::time::Duration::from_secs(800 * 86_400);
    assert!(matches!(checked(&[name], &company, later), Err(Invalid::Dates { .. })));
    let (leaf, _) = company.intermediate.leaf(&[name]);
    let (_, other) = company.intermediate.leaf(&[name]);
    let found = check(
        &company.file(&leaf),
        &other,
        Expected::Only(name),
        &company.roots(),
        now(),
    );
    assert_eq!(found.expect("readable roots"), Err(Invalid::OtherKey));
}

/// The suite of every [`TrustedRoots`]: a chain that ends in a root of nobody, and what is no chain, have no way.
fn suite(roots: &dyn TrustedRoots) {
    let company = Company::new();
    let (leaf, _) = company.intermediate.leaf(&[ADDRESS]);
    let leaf = CertificateDer::from_pem_slice(leaf.as_bytes()).expect("a certificate");
    let others = [company.intermediate.der.clone(), company.root.der.clone()].map(CertificateDer::from);
    let way = |leaf: &CertificateDer<'_>, others: &[CertificateDer<'_>]| {
        roots.path(leaf, others, now()).expect("readable roots")
    };
    assert_eq!(way(&leaf, &others), None);
    assert_eq!(way(&leaf, &[]), None);
    assert_eq!(way(&CertificateDer::from(vec![1, 2, 3]), &others), None);
}

#[test]
fn arc_2_2_every_implementation_of_the_roots_passes_the_same_suite() {
    suite(&KnownRoots::default());
    suite(&KnownRoots::new([vec![0; 40], Authority::root("Another").der]));
    suite(&SystemRoots);
    #[cfg(not(target_os = "macos"))]
    suite(&ornis_certificates::StoredRoots);
}
