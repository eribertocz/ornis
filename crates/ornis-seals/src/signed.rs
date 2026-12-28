//! The signature of a time stamp (RFC 5652, 5; RFC 3161, 2.4.2), and the one certificate that it names.

use crate::chain::Refused;
use aws_lc_rs::digest::{Algorithm, SHA1_FOR_LEGACY_USE_ONLY, SHA256, SHA384, SHA512, digest};
use cms::cert::CertificateChoices;
use cms::content_info::ContentInfo;
use cms::signed_data::{SignedAttributes, SignedData, SignerIdentifier, SignerInfo};
use rustls_pki_types::{CertificateDer, SignatureVerificationAlgorithm};
use webpki::EndEntityCert;
use webpki::aws_lc_rs as signatures;
use x509_cert::Certificate;
use x509_cert::der::asn1::{Any, ObjectIdentifier, OctetString};
use x509_cert::der::{Decode, Encode, Tag, Tagged};
use x509_cert::ext::pkix::SubjectKeyIdentifier;

const fn oid(text: &str) -> ObjectIdentifier {
    ObjectIdentifier::new_unwrap(text)
}

const SIGNED_DATA: ObjectIdentifier = oid("1.2.840.113549.1.7.2");
const TIME_STAMP: ObjectIdentifier = oid("1.2.840.113549.1.9.16.1.4");
const CONTENT_TYPE: ObjectIdentifier = oid("1.2.840.113549.1.9.3");
const MESSAGE_DIGEST: ObjectIdentifier = oid("1.2.840.113549.1.9.4");
/// The attributes that name the certificate of who signed, by its SHA-1 or by another digest (RFC 2634, RFC 5035).
const SIGNING_CERTIFICATE: ObjectIdentifier = oid("1.2.840.113549.1.9.16.2.12");
const SIGNING_CERTIFICATE_V2: ObjectIdentifier = oid("1.2.840.113549.1.9.16.2.47");

/// The digests that are strong enough.
const STRONG: [(ObjectIdentifier, &Algorithm, &[&dyn SignatureVerificationAlgorithm]); 3] = [
    (oid("2.16.840.1.101.3.4.2.1"), &SHA256, SHA256_SIGNATURES),
    (oid("2.16.840.1.101.3.4.2.2"), &SHA384, SHA384_SIGNATURES),
    (oid("2.16.840.1.101.3.4.2.3"), &SHA512, SHA512_SIGNATURES),
];

/// The signatures over each of them; the key of the certificate says which one it can be.
const SHA256_SIGNATURES: &[&dyn SignatureVerificationAlgorithm] = &[
    signatures::RSA_PKCS1_2048_8192_SHA256,
    signatures::RSA_PSS_2048_8192_SHA256_LEGACY_KEY,
    signatures::ECDSA_P256_SHA256,
    signatures::ECDSA_P384_SHA256,
];
const SHA384_SIGNATURES: &[&dyn SignatureVerificationAlgorithm] = &[
    signatures::RSA_PKCS1_2048_8192_SHA384,
    signatures::RSA_PSS_2048_8192_SHA384_LEGACY_KEY,
    signatures::ECDSA_P256_SHA384,
    signatures::ECDSA_P384_SHA384,
];
const SHA512_SIGNATURES: &[&dyn SignatureVerificationAlgorithm] = &[
    signatures::RSA_PKCS1_2048_8192_SHA512,
    signatures::RSA_PSS_2048_8192_SHA512_LEGACY_KEY,
    signatures::ECDSA_P256_SHA512,
    signatures::ECDSA_P384_SHA512,
];

/// A signature that was checked.
pub(crate) struct Signed {
    /// What was signed: the time stamp in DER.
    pub content: Vec<u8>,
    /// The certificate of who signed.
    pub leaf: Certificate,
    /// The same in DER, and then the other ones that came with it.
    pub certificates: Vec<Vec<u8>>,
}

fn unreadable<E>(_: E) -> Refused {
    Refused::Unreadable
}

/// The one value of the attribute `kind`.
fn value_of(attributes: &SignedAttributes, kind: ObjectIdentifier) -> Option<&Any> {
    let mut found = attributes.iter().filter(|attribute| attribute.oid == kind);
    let (attribute, None) = (found.next()?, found.next()) else {
        return None;
    };
    let mut values = attribute.values.iter();
    let value = values.next();
    value.filter(|_| values.next().is_none())
}

/// Whether `signer` names `certificate`.
fn is_named(signer: &SignerIdentifier, certificate: &Certificate) -> bool {
    let certificate = certificate.tbs_certificate();
    match signer {
        SignerIdentifier::IssuerAndSerialNumber(named) => {
            named.issuer == *certificate.issuer() && named.serial_number == *certificate.serial_number()
        }
        SignerIdentifier::SubjectKeyIdentifier(named) => {
            let own = certificate.get_extension::<SubjectKeyIdentifier>();
            matches!(own, Ok(Some((_, own))) if own == *named)
        }
    }
}

/// The parts of `sequence`.
fn parts(sequence: &Any) -> Option<Vec<Any>> {
    Vec::<Any>::from_der(&sequence.to_der().ok()?).ok()
}

/// Whether what is signed names the certificate `leaf` by its digest: without this the same signature could be shown with
/// another certificate of the same key (RFC 3161, 2.4.2).
fn is_bound(attributes: &SignedAttributes, leaf: &[u8]) -> bool {
    let first_digest = |value: &Any| {
        let certificates = parts(value)?.into_iter().next()?;
        parts(&parts(&certificates)?.into_iter().next()?)
    };
    let is_of = |algorithm: &'static Algorithm, named: &Any| {
        named.tag() == Tag::OctetString && named.value() == digest(algorithm, leaf).as_ref()
    };
    if let Some(value) = value_of(attributes, SIGNING_CERTIFICATE_V2) {
        let named = first_digest(value);
        return named.is_some_and(|named| match named.as_slice() {
            // Without a name it is SHA-256.
            [hash, ..] if hash.tag() == Tag::OctetString => is_of(&SHA256, hash),
            [kind, hash, ..] => {
                let kind = parts(kind).and_then(|kind| kind.into_iter().next());
                let kind = kind.and_then(|kind| kind.decode_as::<ObjectIdentifier>().ok());
                let known = STRONG.iter().find(|(known, ..)| Some(*known) == kind);
                known.is_some_and(|(_, algorithm, _)| is_of(algorithm, hash))
            }
            _ => false,
        });
    }
    // The older attribute has only SHA-1. It says which certificate it is, and proves nothing alone.
    let named = value_of(attributes, SIGNING_CERTIFICATE).and_then(first_digest);
    named.is_some_and(|named| named.first().is_some_and(|hash| is_of(&SHA1_FOR_LEGACY_USE_ONLY, hash)))
}

/// Whether `leaf` signed `content` as `signer` says.
fn check(signer: &SignerInfo, content: &[u8], leaf: &[u8]) -> Result<(), Refused> {
    let strong = STRONG.iter().find(|(known, ..)| *known == signer.digest_alg.oid);
    let (_, algorithm, signatures) = strong.ok_or(Refused::Weak)?;
    let attributes = signer.signed_attrs.as_ref().ok_or(Refused::Unreadable)?;
    let kind = value_of(attributes, CONTENT_TYPE).and_then(|kind| kind.decode_as::<ObjectIdentifier>().ok());
    let signed = value_of(attributes, MESSAGE_DIGEST).and_then(|signed| signed.decode_as::<OctetString>().ok());
    let signed = signed.ok_or(Refused::Unreadable)?;
    let is_of_content = kind == Some(TIME_STAMP) && signed.as_bytes() == digest(algorithm, content).as_ref();
    if !is_of_content || !is_bound(attributes, leaf) {
        return Err(Refused::Signature);
    }
    let certificate = CertificateDer::from(leaf);
    let certificate = EndEntityCert::try_from(&certificate).map_err(unreadable)?;
    let attributes = attributes.to_der().map_err(unreadable)?;
    let mut signatures = signatures.iter();
    let is_right = signatures.any(|algorithm| {
        let checked = certificate.verify_signature(*algorithm, &attributes, signer.signature.as_bytes());
        checked.is_ok()
    });
    is_right.then_some(()).ok_or(Refused::Signature)
}

/// Read the token `token` and check its signature. Whether anybody trusts who signed is another question.
pub(crate) fn signed(token: &[u8]) -> Result<Signed, Refused> {
    let token = ContentInfo::from_der(token).map_err(unreadable)?;
    if token.content_type != SIGNED_DATA {
        return Err(Refused::Unreadable);
    }
    let data = token.content.decode_as::<SignedData>().map_err(unreadable)?;
    let content = data.encap_content_info.econtent.ok_or(Refused::Unreadable)?;
    if data.encap_content_info.econtent_type != TIME_STAMP || content.tag() != Tag::OctetString {
        return Err(Refused::Unreadable);
    }
    let mut signers = data.signer_infos.0.iter();
    let (Some(signer), None) = (signers.next(), signers.next()) else {
        return Err(Refused::Unreadable);
    };
    let certificates = data.certificates.ok_or(Refused::Unreadable)?;
    let mut leaf = None;
    let mut others = Vec::new();
    for certificate in certificates.0.iter() {
        let CertificateChoices::Certificate(certificate) = certificate else {
            continue;
        };
        let der = certificate.to_der().map_err(unreadable)?;
        if leaf.is_none() && is_named(&signer.sid, certificate) {
            leaf = Some((certificate.clone(), der));
        } else {
            others.push(der);
        }
    }
    let (leaf, leaf_der) = leaf.ok_or(Refused::Signature)?;
    check(signer, content.value(), &leaf_der)?;
    others.insert(0, leaf_der);
    Ok(Signed {
        content: content.value().to_vec(),
        leaf,
        certificates: others,
    })
}
