//! The root as the updater accepts it (PRC-5.2, operation 4): `ornis` gives it, and it was maybe taken over.
//! Only a root that can sign nothing but the names of this installation is ever trusted by a computer.

use crate::{AuthorityError, Certificate};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use ornis_names::{InstallationName, ServiceName};
use std::time::{Duration, SystemTime};
use x509_cert::der::asn1::{Ia5StringRef, ObjectIdentifier, OctetString};
use x509_cert::der::oid::AssociatedOid;
use x509_cert::der::{Decode, Encode};
use x509_cert::ext::pkix::constraints::name::{GeneralSubtree, GeneralSubtrees};
use x509_cert::ext::pkix::name::GeneralName;
use x509_cert::ext::pkix::{
    AuthorityKeyIdentifier, BasicConstraints, KeyUsage, KeyUsages, NameConstraints, SubjectKeyIdentifier,
};

/// The longest root in PEM: one with five names has less than two thousand bytes.
const ROOT_LENGTH: usize = 8192;
/// The longest life of a root: 20 years, and a day for the rounding.
const LONGEST_LIFE: Duration = Duration::from_secs(20 * 31_557_600 + 86_400);

/// `ecdsa-with-SHA256`.
const SIGNATURE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.3.2");

/// The extensions of the root, and whether each has to be critical.
const EXTENSIONS: [(ObjectIdentifier, bool); 5] = [
    (AuthorityKeyIdentifier::OID, false),
    (SubjectKeyIdentifier::OID, false),
    (KeyUsage::OID, true),
    (BasicConstraints::OID, true),
    (NameConstraints::OID, true),
];

/// Whether every subtree of `subtrees` is whole, and their bases are exactly `expected`, in any order.
fn are_exactly(subtrees: Option<GeneralSubtrees>, expected: &[GeneralName]) -> bool {
    let subtrees = subtrees.unwrap_or_default();
    let is_whole = |subtree: &GeneralSubtree| subtree.minimum == 0 && subtree.maximum.is_none();
    subtrees.len() == expected.len()
        && subtrees.iter().all(is_whole)
        && expected
            .iter()
            .all(|base| subtrees.iter().any(|subtree| subtree.base == *base))
}

/// Whether `constraints` permit the names of `installation` and nothing more, and no address (NET-2.3).
fn are_of(constraints: NameConstraints, installation: &InstallationName) -> Option<bool> {
    let names = ServiceName::all(installation);
    let permitted: Option<Vec<GeneralName>> = names
        .iter()
        .map(|name| Some(GeneralName::DnsName(Ia5StringRef::new(&name.host()).ok()?.into())))
        .collect();
    let excluded: Option<Vec<GeneralName>> = [8, 32]
        .into_iter()
        .map(|length| {
            let every = OctetString::new(vec![0; length]).ok()?;
            Some(GeneralName::IpAddress(every))
        })
        .collect();
    Some(
        are_exactly(constraints.permitted_subtrees, &permitted?)
            && are_exactly(constraints.excluded_subtrees, &excluded?),
    )
}

/// Whether the extensions of `parsed` are those of a root of `installation`, each once, and no other.
fn has_its_extensions(parsed: &x509_cert::Certificate, installation: &InstallationName) -> Option<bool> {
    let extensions = parsed.tbs_certificate().extensions()?;
    let is_known = |(identifier, is_critical): &(ObjectIdentifier, bool)| {
        let of_it: Vec<_> = extensions
            .iter()
            .filter(|extension| extension.extn_id == *identifier)
            .collect();
        matches!(of_it.as_slice(), [one] if one.critical == *is_critical)
    };
    // The identifier of the key of the issuer is not needed in a root.
    let known = EXTENSIONS.iter().filter(|known| is_known(known)).count();
    if known != extensions.len() || !EXTENSIONS[2..].iter().all(is_known) {
        return Some(false);
    }
    let bytes = |identifier: ObjectIdentifier| {
        let extension = extensions.iter().find(|extension| extension.extn_id == identifier)?;
        Some(extension.extn_value.as_bytes())
    };
    let basic = BasicConstraints::from_der(bytes(BasicConstraints::OID)?).ok()?;
    let usage = KeyUsage::from_der(bytes(KeyUsage::OID)?).ok()?;
    let constraints = NameConstraints::from_der(bytes(NameConstraints::OID)?).ok()?;
    let is_authority = basic.ca && basic.path_len_constraint == Some(1);
    let signs = usage.0 == KeyUsages::KeyCertSign | KeyUsages::CRLSign;
    Some(is_authority && signs && are_of(constraints, installation)?)
}

/// Whether `parsed` signed itself, with a key of P-256, and says so in both of its places.
fn is_signed_by_itself(parsed: &x509_cert::Certificate) -> Option<bool> {
    let (tbs, algorithm) = (parsed.tbs_certificate(), parsed.signature_algorithm());
    if algorithm != tbs.signature() || algorithm.oid != SIGNATURE || algorithm.parameters.is_some() {
        return Some(false);
    }
    let key = tbs.subject_public_key_info().subject_public_key.as_bytes()?;
    let public = UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, key);
    let verified = public.verify(&tbs.to_der().ok()?, parsed.signature().as_bytes()?);
    Some(verified.is_ok() && tbs.issuer() == tbs.subject())
}

impl Certificate {
    /// The root `pem`, when it is one of `installation` and can sign nothing more: exactly the critical name
    /// constraints of NET-2.3, no extension that is not known, its own signature, and a life of at most 20
    /// years that holds `now`.
    pub fn checked_root(pem: &str, installation: &InstallationName, now: SystemTime) -> Result<Self, AuthorityError> {
        const REFUSED: AuthorityError = AuthorityError::RootRefused;
        if pem.len() > ROOT_LENGTH {
            return Err(REFUSED);
        }
        let read = Self::from_pem(pem).map_err(|_| REFUSED)?;
        let parsed = x509_cert::Certificate::from_der(read.der()).map_err(|_| REFUSED)?;
        let validity = read.validity();
        let is_now = validity.not_before <= now && now < validity.not_after && validity.life() <= LONGEST_LIFE;
        let is_named = parsed.tbs_certificate().subject().to_string() == format!("CN={installation} root");
        let is_right = is_now
            && is_named
            && is_signed_by_itself(&parsed) == Some(true)
            && has_its_extensions(&parsed, installation) == Some(true);
        if !is_right {
            return Err(REFUSED);
        }
        // Only the certificate itself goes on: whatever else the text held stays behind.
        let pem = pem_of(read.der());
        Ok(Self { pem, ..read })
    }
}

/// `der` as the text of one certificate.
fn pem_of(der: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::from("-----BEGIN CERTIFICATE-----\n");
    for line in der.chunks(48) {
        for group in line.chunks(3) {
            let bits = group.iter().fold(0u32, |bits, byte| bits << 8 | u32::from(*byte)) << (8 * (3 - group.len()));
            for place in 0..4 {
                let index = (bits >> (18 - 6 * place) & 0x3F) as usize;
                let is_there = place <= group.len();
                text.push(if is_there { char::from(LETTERS[index]) } else { '=' });
            }
        }
        text.push('\n');
    }
    text + "-----END CERTIFICATE-----\n"
}
