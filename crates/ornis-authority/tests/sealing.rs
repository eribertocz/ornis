//! The root key sealed to the recovery key, and a new intermediate (NET-2.9, SEC-5.1).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_authority::{
    AuthorityError, AuthorityLifetimes, Certificate, RecoveryKey, RecoveryRecipient, SealedKey, create_authority,
    renew_intermediate,
};
use ornis_clock::{Clock, FixedClock};
use ornis_names::InstallationName;
use std::time::Duration;

const NOW: u64 = 1_800_000_000;
/// Two invented recovery keys, which open nothing outside these tests.
const RECOVERY: &str = include_str!("recovery-key-of-the-tests.txt");
const OTHER: &str = include_str!("other-recovery-key-of-the-tests.txt");

/// Of the older kind of age, X25519 alone: a key, its public half and a text encrypted to it.
const OLDER_KEY: &str = include_str!("older-recovery-key-of-the-tests.txt");
const OLDER_RECIPIENT: &str = include_str!("older-recipient-of-the-tests.txt");
const OLDER_SEALED: &str = include_str!("older-sealed-key-of-the-tests.txt");

fn office() -> InstallationName {
    InstallationName::parse("office").expect("a name")
}

fn recovery(text: &str) -> RecoveryKey {
    RecoveryKey::parse(text.trim()).expect("a recovery key")
}

#[test]
fn net_2_9_only_the_recovery_key_opens_the_root_key() {
    let clock = FixedClock::at_unix_seconds(NOW);
    let authority = create_authority(&office(), AuthorityLifetimes::INSTALLATION, &clock).expect("created");
    let key = &authority.root_key;
    let sealed = key.seal(&recovery(RECOVERY).recipient()).expect("sealed");
    let inside: String = key.expose_pem().lines().nth(1).expect("a line").to_owned();
    assert!(!sealed.as_str().contains(&inside) && !sealed.as_str().contains("PRIVATE"));
    let kept = SealedKey::from_text(sealed.as_str().to_owned()).expect("a sealed key");
    assert!(kept.open(&recovery(RECOVERY)).expect("opened") == *key);
    assert_eq!(kept.open(&recovery(OTHER)).err(), Some(AuthorityError::RecoveryKey));
    // Sealed again to another recovery key (BKP-2.5): the old one opens the new copy no more.
    let again = kept
        .open(&recovery(RECOVERY))
        .expect("opened")
        .seal(&recovery(OTHER).recipient())
        .expect("sealed");
    assert!(again.open(&recovery(OTHER)).expect("opened") == *key);
    assert_eq!(again.open(&recovery(RECOVERY)).err(), Some(AuthorityError::RecoveryKey));
}

/// The kinds of the recipients in the header of `sealed`, which is Base64 between two lines.
fn kinds_of(sealed: &str) -> Vec<String> {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let lines = sealed.lines().filter(|line| !line.starts_with("-----"));
    let values: Vec<usize> = lines
        .flat_map(str::bytes)
        .filter_map(|letter| LETTERS.iter().position(|one| *one == letter))
        .collect();
    let of_group = |group: &[usize]| {
        let bits = group.iter().fold(0, |bits, value| bits << 6 | value) << (6 * (4 - group.len()));
        let bytes = [bits >> 16, bits >> 8, bits].map(|byte| u8::try_from(byte & 0xFF).expect("a byte"));
        bytes.into_iter().take(group.len() - 1).collect::<Vec<u8>>()
    };
    let bytes: Vec<u8> = values.chunks(4).flat_map(of_group).collect();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let header = text.lines().take_while(|line| !line.starts_with("---"));
    let kinds = header.filter_map(|line| line.strip_prefix("-> ")?.split(' ').next().map(str::to_owned));
    kinds.collect()
}

#[test]
fn bkp_2_2_case_2a_and_net_2_9_only_the_post_quantum_keys_of_age() {
    let clock = FixedClock::at_unix_seconds(NOW);
    let authority = create_authority(&office(), AuthorityLifetimes::INSTALLATION, &clock).expect("created");
    let sealed = authority
        .root_key
        .seal(&recovery(RECOVERY).recipient())
        .expect("sealed");
    // A stanza of any name may be there too, so that programs do not count on their number.
    assert!(kinds_of(sealed.as_str()).contains(&"mlkem768x25519".to_owned()));
    assert!(!kinds_of(sealed.as_str()).contains(&"X25519".to_owned()));
    // The older kind is refused in the three places, and none of them reads it.
    assert_eq!(kinds_of(OLDER_SEALED).first().map(String::as_str), Some("X25519"));
    let refused = Some(AuthorityError::RecoveryKey);
    assert_eq!(RecoveryKey::parse(OLDER_KEY.trim()).err(), refused);
    assert_eq!(RecoveryRecipient::parse(OLDER_RECIPIENT.trim()).err(), refused);
    let older = SealedKey::from_text(OLDER_SEALED.to_owned()).expect("its form");
    assert_eq!(older.open(&recovery(RECOVERY)).err(), refused);
}

#[test]
fn net_2_9_what_is_no_recovery_key_is_refused_and_none_is_shown() {
    for wrong in ["", "age1", "AGE-SECRET-KEY-1", "ssh-ed25519 AAAA", RECOVERY] {
        assert_eq!(RecoveryRecipient::parse(wrong).err(), Some(AuthorityError::RecoveryKey));
    }
    let key = recovery(RECOVERY);
    assert_eq!(format!("{key:?}"), "RecoveryKey(..)");
    assert!(!format!("{:?}", key.recipient()).contains("SECRET"));
    for wrong in ["", "-----BEGIN PRIVATE KEY-----"] {
        assert_eq!(
            SealedKey::from_text(wrong.to_owned()).err(),
            Some(AuthorityError::Unreadable)
        );
    }
    let damaged = SealedKey::from_text("-----BEGIN AGE ENCRYPTED FILE-----\nAAAA".to_owned()).expect("its form");
    assert_eq!(damaged.open(&key).err(), Some(AuthorityError::RecoveryKey));
}

#[test]
fn sec_5_1_and_net_2_9_a_new_intermediate_under_the_same_root() {
    let clock = FixedClock::at_unix_seconds(NOW);
    let authority = create_authority(&office(), AuthorityLifetimes::INSTALLATION, &clock).expect("created");
    let life = AuthorityLifetimes::INSTALLATION.intermediate;
    let renew =
        |root: &Certificate, clock: &FixedClock| renew_intermediate(&office(), root, &authority.root_key, life, clock);
    let new = renew(&authority.root, &clock).expect("renewed");
    assert_ne!(new.certificate(), authority.intermediate.certificate());
    let anchor = webpki::anchor_from_trusted_cert(&authority.root.der().into())
        .expect("an anchor")
        .to_owned();
    let leaf = new.issue_leaf("office-id.local", &clock).expect("a leaf");
    let (leaf, above) = (leaf.certificate().der().into(), [new.certificate().der().into()]);
    let certificate = webpki::EndEntityCert::try_from(&leaf).expect("a leaf");
    let now = rustls_pki_types::UnixTime::since_unix_epoch(Duration::from_secs(NOW));
    let algorithms = webpki::ALL_VERIFICATION_ALGS;
    let usage = webpki::KeyUsage::server_auth();
    certificate
        .verify_for_usage(algorithms, &[anchor], &above, now, usage, None, None)
        .expect("a chain");
    // It never outlives its root, and the key of another root is refused.
    let late = FixedClock::at_unix_seconds(NOW + 15 * 31_557_600);
    let short = renew(&authority.root, &late).expect("renewed");
    assert!(short.certificate().validity().not_after <= authority.root.validity().not_after);
    let other = create_authority(&office(), AuthorityLifetimes::INSTALLATION, &clock).expect("created");
    assert!(renew(&other.root, &clock).is_err());
    assert!(late.now() > clock.now());
}
