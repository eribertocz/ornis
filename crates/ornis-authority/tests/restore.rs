//! The authority read back from its files across runs of the practical test (PRT-3.5).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_authority::{AuthorityError, Certificate, Intermediate, SecretKey};
use ornis_names::InstallationName;
use support::{authority, clock, validate};

fn office() -> InstallationName {
    InstallationName::parse("office").expect("a valid name")
}

fn key_file(key: &SecretKey) -> SecretKey {
    let folder = std::env::temp_dir().join(format!("ornis-authority-restore-{}", std::process::id()));
    let _removed = std::fs::remove_dir_all(&folder);
    let path = folder.join("intermediate-key.pem");
    key.write_to(&path).expect("the key is written");
    let read = SecretKey::read_from(&path).expect("the key is read");
    std::fs::remove_dir_all(&folder).expect("the folder is removed");
    read
}

#[test]
fn prt_3_5_the_intermediate_read_back_signs_leaves_that_validate_under_the_same_root() {
    let authority = authority();
    let key = key_file(authority.intermediate.key());
    let restored = Intermediate::restore(&office(), authority.intermediate.certificate().pem(), key)
        .expect("the intermediate is read back");
    assert_eq!(restored.certificate(), authority.intermediate.certificate());
    assert_eq!(restored.names(), authority.intermediate.names());
    let leaf = restored.issue_leaf("office-id.local", &clock()).expect("a leaf");
    validate(
        &authority,
        leaf.certificate().der(),
        "office-id.local",
        clock().now_time(),
    )
    .expect("the leaf validates under the root");
}

#[test]
fn prt_3_5_the_root_certificate_read_back_is_the_same_certificate() {
    let authority = authority();
    let read = Certificate::from_pem(authority.root.pem()).expect("the root is read back");
    assert_eq!(read, authority.root);
}

#[test]
fn prt_3_5_a_key_that_is_not_the_intermediate_key_is_refused() {
    let authority = authority();
    let other = support::authority();
    let refused = Intermediate::restore(&office(), authority.intermediate.certificate().pem(), other.root_key);
    assert_eq!(refused.err(), Some(AuthorityError::Unreadable));
}

#[test]
fn prt_3_5_a_text_that_is_not_a_certificate_is_refused() {
    assert_eq!(
        Certificate::from_pem("not a certificate").err(),
        Some(AuthorityError::Unreadable)
    );
}

trait NowTime {
    fn now_time(&self) -> std::time::SystemTime;
}

impl NowTime for ornis_clock::FixedClock {
    fn now_time(&self) -> std::time::SystemTime {
        ornis_clock::Clock::now(self)
    }
}
