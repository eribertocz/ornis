//! The check of a certificate before it is used (NET-3.6, NET-3.9): what is wrong with it first, in one order.

use crate::address::Address;
use crate::pem::{certificates, parsed, public_key, written};
use crate::roots::TrustedRoots;
use rustls_pki_types::{CertificateDer, ServerName};
use std::fmt;
use std::time::SystemTime;
use webpki::EndEntityCert;
use x509_cert::der::Decode;
use x509_cert::der::oid::AssociatedOid;
use x509_cert::ext::pkix::name::GeneralName;
use x509_cert::ext::pkix::{BasicConstraints, SubjectAltName};

/// The first cause for which a certificate does not serve, in the order of NET-3.6.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// The certificate or its key cannot be read.
    Unreadable,
    /// The key is of another certificate.
    OtherKey,
    /// It does not have this name; or, one of a public authority, also has another.
    NameMissing(String),
    /// It is not valid at this moment.
    Dates {
        /// Its first moment.
        not_before: SystemTime,
        /// Its last one.
        not_after: SystemTime,
    },
    /// Its chain does not reach a root that this computer trusts.
    Chain,
}

impl Invalid {
    /// One word for it, for a program.
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Unreadable => "certificate-unreadable",
            Self::OtherKey => "certificate-other-key",
            Self::NameMissing(_) => "certificate-name-missing",
            Self::Dates { .. } => "certificate-dates",
            Self::Chain => "certificate-chain",
        }
    }

    /// What the word `word` says of `chain`, which was to be for the name `name`; `None` when it is none of them.
    pub fn of_word(word: &str, chain: &str, name: &str) -> Option<Self> {
        let dates = || {
            let leaf = parsed(&File::read(chain)?.leaf)?;
            let validity = leaf.tbs_certificate().validity();
            Some(Self::Dates {
                not_before: validity.not_before.to_system_time(),
                not_after: validity.not_after.to_system_time(),
            })
        };
        let others = [
            Self::Unreadable,
            Self::OtherKey,
            Self::NameMissing(name.to_owned()),
            Self::Chain,
        ];
        let mut all = others.into_iter().chain(dates());
        all.find(|invalid| invalid.word() == word)
    }
}

impl fmt::Display for Invalid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.word())
    }
}

impl std::error::Error for Invalid {}

/// What a certificate has to be for.
#[derive(Clone, Copy, Debug)]
pub enum Expected<'names> {
    /// Every service of this address: that of a company (NET-3.6).
    EveryService(&'names Address),
    /// This name and no other: that of a public authority (NET-3.9).
    Only(&'names str),
}

/// A certificate that serves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    /// The leaf and its intermediates in PEM, in the order in which a server sends them, and nothing else.
    pub chain: String,
    /// The root that it reaches, in PEM.
    pub root: String,
    /// Its first moment.
    pub not_before: SystemTime,
    /// Its last one.
    pub not_after: SystemTime,
}

/// Every name that `leaf` is for, of whatever kind.
fn names_of(leaf: &x509_cert::Certificate) -> Vec<GeneralName> {
    let mut extensions = leaf.tbs_certificate().extensions().into_iter().flatten();
    let names = extensions.find(|extension| extension.extn_id == SubjectAltName::OID);
    let names = names.and_then(|names| SubjectAltName::from_der(names.extn_value.as_bytes()).ok());
    names.map(|names| names.0).unwrap_or_default()
}

/// The first name of DNS that the certificate `leaf` is for.
#[cfg(any(target_os = "macos", windows))]
pub(crate) fn first_name(leaf: &CertificateDer<'_>) -> Option<String> {
    names_of(&parsed(leaf)?).into_iter().find_map(|name| match name {
        GeneralName::DnsName(name) => Some(name.to_string()),
        _ => None,
    })
}

/// Whether `certificate` signs others.
fn is_authority(certificate: &CertificateDer<'_>) -> bool {
    let parsed = parsed(certificate);
    let tbs = parsed.as_ref().map(x509_cert::Certificate::tbs_certificate);
    let mut extensions = tbs.and_then(|tbs| tbs.extensions()).into_iter().flatten();
    let basic = extensions.find(|extension| extension.extn_id == BasicConstraints::OID);
    basic.is_some_and(|basic| {
        let basic = BasicConstraints::from_der(basic.extn_value.as_bytes());
        basic.is_ok_and(|basic| basic.ca)
    })
}

/// The first name of `expected` that the certificate does not serve.
fn missing(end: &EndEntityCert<'_>, leaf: &x509_cert::Certificate, expected: Expected<'_>) -> Option<String> {
    let is_for = |name: &str| {
        // A name with `*` serves for one label, and only the first (RFC 6125, 6.4.3).
        ServerName::try_from(name).is_ok_and(|name| end.verify_is_valid_for_subject_name(&name).is_ok())
    };
    match expected {
        Expected::EveryService(address) => address.names().into_iter().find(|name| !is_for(name)),
        Expected::Only(name) => {
            let names = names_of(leaf);
            // An address or a mail name besides is another name too.
            let is_only =
                matches!(names.as_slice(), [GeneralName::DnsName(only)] if only.as_str().eq_ignore_ascii_case(name));
            (!is_only || !is_for(name)).then(|| name.to_owned())
        }
    }
}

/// The leaf of a file and the rest of it.
struct File {
    leaf: CertificateDer<'static>,
    others: Vec<CertificateDer<'static>>,
}

impl File {
    fn read(text: &str) -> Option<Self> {
        let mut others = certificates(text)?;
        // Some give the intermediates first.
        let leaf = others.iter().position(|one| !is_authority(one)).unwrap_or(0);
        let leaf = others.remove(leaf);
        Some(Self { leaf, others })
    }
}

/// Check the file `chain`, a leaf and its intermediates in PEM, with `key`, its key in PEM, as `expected` says and at
/// the moment `now`: the first cause for which it does not serve (NET-3.6). The outer error is that of the store of
/// the system, which could not be read: nothing is known then, and nothing may be used.
pub fn check(
    chain: &str,
    key: &str,
    expected: Expected<'_>,
    roots: &dyn TrustedRoots,
    now: SystemTime,
) -> std::io::Result<Result<Accepted, Invalid>> {
    let read = File::read(chain).and_then(|file| Some((parsed(&file.leaf)?, file)));
    let (Some((leaf, file)), Some(key)) = (read, public_key(key)) else {
        return Ok(Err(Invalid::Unreadable));
    };
    let Ok(end) = EndEntityCert::try_from(&file.leaf) else {
        return Ok(Err(Invalid::Unreadable));
    };
    if end.subject_public_key_info() != key {
        return Ok(Err(Invalid::OtherKey));
    }
    if let Some(name) = missing(&end, &leaf, expected) {
        return Ok(Err(Invalid::NameMissing(name)));
    }
    let validity = leaf.tbs_certificate().validity();
    let (not_before, not_after) = (
        validity.not_before.to_system_time(),
        validity.not_after.to_system_time(),
    );
    if now < not_before || now > not_after {
        return Ok(Err(Invalid::Dates { not_before, not_after }));
    }
    let Some(path) = roots.path(&file.leaf, &file.others, now)? else {
        return Ok(Err(Invalid::Chain));
    };
    let mut sent = vec![file.leaf.clone()];
    sent.extend(path.intermediates);
    let texts = written(&sent).zip(written(std::slice::from_ref(&path.root)));
    Ok(texts
        .map(|(chain, root)| Accepted {
            chain,
            root,
            not_before,
            not_after,
        })
        .ok_or(Invalid::Unreadable))
}

/// Let `roots` bring the root of `chain` to this computer, when the system brings one that a certificate needs: whoever
/// decides afterwards finds it in the store. Whether the certificate serves is not said here.
pub fn bring_root(chain: &str, roots: &dyn TrustedRoots, now: SystemTime) {
    if let Some(file) = File::read(chain) {
        let _brought = roots.path(&file.leaf, &file.others, now);
    }
}

/// The SHA-256 of the leaf of `chain`, in hexadecimal.
pub fn fingerprint(chain: &str) -> Option<String> {
    let leaf = File::read(chain)?.leaf;
    let digest = rustls::crypto::aws_lc_rs::cipher_suite::TLS13_AES_128_GCM_SHA256;
    let digest = digest.tls13()?.common.hash_provider.hash(&leaf);
    Some(digest.as_ref().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Whether `key` is that of the leaf of `chain`, whoever it is for and whenever it is valid.
pub(crate) fn is_of_key(chain: &str, key: &str) -> bool {
    let file = File::read(chain);
    let of_leaf = file
        .as_ref()
        .and_then(|file| Some(EndEntityCert::try_from(&file.leaf).ok()?.subject_public_key_info()));
    of_leaf.is_some_and(|public| Some(public) == public_key(key))
}

/// The period of the certificate `chain` that is already in its place with `key`: `None` when both are not a pair, or it
/// is not for `expected`. Whether it is still valid, or still trusted, is not asked: it serves until another one comes.
pub fn installed(chain: &str, key: &str, expected: Expected<'_>) -> Option<(SystemTime, SystemTime)> {
    let file = File::read(chain)?;
    let (leaf, end) = (parsed(&file.leaf)?, EndEntityCert::try_from(&file.leaf).ok()?);
    let is_it = end.subject_public_key_info() == public_key(key)? && missing(&end, &leaf, expected).is_none();
    let validity = leaf.tbs_certificate().validity();
    is_it.then(|| {
        (
            validity.not_before.to_system_time(),
            validity.not_after.to_system_time(),
        )
    })
}
