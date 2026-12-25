//! Reading the files that a person or an authority gives: whatever their bytes are, only whole certificates and one
//! key come out.

use rustls::crypto::aws_lc_rs::sign::any_supported_type;
use rustls_pki_types::pem::{PemObject, SectionKind};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, SubjectPublicKeyInfoDer};
use x509_cert::der::pem::LineEnding;
use x509_cert::der::{Decode, EncodePem};
use zeroize::Zeroizing;

/// The longest file: a chain with keys of RSA has less than twenty thousand bytes.
const LONGEST: usize = 64 * 1024;
/// The most certificates of a file: no public nor company chain has as many.
const MOST: usize = 10;

/// One section of a file, whose bytes are overwritten when it is dropped: it may be a key, also in the wrong file.
type Section = (SectionKind, Zeroizing<Vec<u8>>);

/// The sections of the file `text`, or `None` when one is cut or not of base64. The library that reads them keeps the
/// base64 of a section in a buffer of its own, which it does not overwrite.
fn sections(text: &str) -> Option<Vec<Section>> {
    (text.len() <= LONGEST).then_some(())?;
    <(SectionKind, Vec<u8>)>::pem_slice_iter(text.as_bytes())
        .map(|section| section.map(|(kind, der)| (kind, Zeroizing::new(der))))
        .collect::<Result<_, _>>()
        .ok()
}

/// The certificates of `text`, in their order: at least one, and nothing else, so that a key given by mistake in this
/// file is never written with it.
pub(crate) fn certificates(text: &str) -> Option<Vec<CertificateDer<'static>>> {
    let sections = sections(text)?;
    let is_only = sections.iter().all(|(kind, _)| *kind == SectionKind::Certificate);
    (is_only && (1..=MOST).contains(&sections.len())).then_some(())?;
    let certificates = sections.into_iter().map(|(_, der)| CertificateDer::from(der.to_vec()));
    certificates
        .map(|der| parsed(&der).map(|_| der.clone()))
        .collect::<Option<Vec<_>>>()
}

/// `der` read as a certificate.
pub(crate) fn parsed(der: &[u8]) -> Option<x509_cert::Certificate> {
    x509_cert::Certificate::from_der(der).ok()
}

/// The public half of the one key of `text`, PKCS #8 and not encrypted.
pub(crate) fn public_key(text: &str) -> Option<SubjectPublicKeyInfoDer<'static>> {
    let sections = sections(text)?;
    let [(SectionKind::PrivateKey, der)] = sections.as_slice() else {
        return None;
    };
    // The key that is read lives in the library of cryptography, which overwrites its own.
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(der.as_slice()));
    any_supported_type(&key).ok()?.public_key().map(|key| key.into_owned())
}

/// `certificates` as one text, without anything else that their file had.
pub(crate) fn written(certificates: &[CertificateDer<'_>]) -> Option<String> {
    certificates
        .iter()
        .map(|der| parsed(der)?.to_pem(LineEnding::LF).ok())
        .collect()
}
