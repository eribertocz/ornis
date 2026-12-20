//! What the tests of the authority share: an authority made at a fixed time, and path
//! validation with `rustls-webpki`, as a client of the names would do it.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test file: a failed expectation is a failed test"
)]

use ornis_authority::{AuthorityLifetimes, NewAuthority, create_authority};
use ornis_clock::FixedClock;
use ornis_names::InstallationName;
use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
use std::time::{Duration, SystemTime};

pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);
pub const NOW: u64 = 1_800_000_000;

pub fn clock() -> FixedClock {
    FixedClock::at_unix_seconds(NOW)
}

pub fn authority() -> NewAuthority {
    let installation = InstallationName::parse("office").expect("a valid name");
    let lifetimes = AuthorityLifetimes {
        root: 3650 * DAY,
        intermediate: 730 * DAY,
    };
    create_authority(&installation, lifetimes, &clock()).expect("an authority")
}

/// Validate `leaf` for `host` under the root of `authority`, at `at`, as a server certificate.
pub fn validate(authority: &NewAuthority, leaf: &[u8], host: &str, at: SystemTime) -> Result<(), webpki::Error> {
    let leaf = CertificateDer::from(leaf);
    let end_entity = webpki::EndEntityCert::try_from(&leaf)?;
    validate_path(authority, &end_entity, at)?;
    let name = ServerName::try_from(host.to_owned()).expect("a server name");
    end_entity.verify_is_valid_for_subject_name(&name)
}

/// Validate the path of `end_entity` to the root of `authority`, at `at`, as a server certificate.
pub fn validate_path(
    authority: &NewAuthority,
    end_entity: &webpki::EndEntityCert<'_>,
    at: SystemTime,
) -> Result<(), webpki::Error> {
    let root = CertificateDer::from(authority.root.der());
    let anchors = [webpki::anchor_from_trusted_cert(&root).expect("a trust anchor")];
    let intermediate = [CertificateDer::from(authority.intermediate.certificate().der())];
    let time = UnixTime::since_unix_epoch(at.duration_since(SystemTime::UNIX_EPOCH).expect("after the epoch"));
    end_entity
        .verify_for_usage(
            webpki::ALL_VERIFICATION_ALGS,
            &anchors,
            &intermediate,
            time,
            webpki::KeyUsage::server_auth(),
            None,
            None,
        )
        .map(|_| ())
}
