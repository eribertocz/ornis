//! Who signed a time stamp: a certificate for that alone, issued by somebody that this computer trusts.

use rustls_pki_types::{CertificateDer, TrustAnchor, UnixTime};
use std::fmt;
use std::time::Duration;
use webpki::{ALL_VERIFICATION_ALGS, EndEntityCert, KeyUsage, anchor_from_trusted_cert};
use x509_cert::Certificate;
use x509_cert::der::asn1::ObjectIdentifier;
use x509_cert::ext::pkix::ExtendedKeyUsage;

/// The purpose of a certificate for time stamps (RFC 3161, 2.3), and the same as webpki reads it.
const TIME_STAMPING: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.3.8");
const TIME_STAMPING_COMPONENTS: &[u8] = &[43, 6, 1, 5, 5, 7, 3, 8];

/// Why an answer is not right. Nothing of it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It is no answer of RFC 3161, or a part that it must have is missing.
    Unreadable,
    /// The service did not grant it.
    NotGranted,
    /// It is of another digest.
    OtherDigest,
    /// It is of another question.
    OtherNonce,
    /// It is signed with a digest that is weaker than SHA-256.
    Weak,
    /// The signature is not of the certificate that it names, or not of this content.
    Signature,
    /// The certificate is not for time stamps alone.
    OtherPurpose,
    /// The chain of the certificate reaches no root that this computer trusts.
    Untrusted,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unreadable => "it is no answer of a time-stamping service",
            Self::NotGranted => "the service did not grant it",
            Self::OtherDigest => "it is of another digest",
            Self::OtherNonce => "it is of another question",
            Self::Weak => "its signature has a weak digest",
            Self::Signature => "its signature is wrong",
            Self::OtherPurpose => "its certificate is not for time stamps alone",
            Self::Untrusted => "this computer does not trust its certificate",
        })
    }
}

impl std::error::Error for Refused {}

/// Whether `certificate` is for time stamps and for nothing else.
pub(crate) fn is_for_time_stamps(certificate: &Certificate) -> bool {
    let purposes = certificate.tbs_certificate().get_extension::<ExtendedKeyUsage>();
    matches!(purposes, Ok(Some((_, purposes))) if purposes.0 == [TIME_STAMPING])
}

/// The roots that this computer trusts.
pub trait TrustedRoots: Send + Sync {
    /// All of them, in DER. A system that brings one only when a chain needs it is given the chain `certificates`, that of who
    /// signed first.
    fn roots(&self, certificates: &[Vec<u8>]) -> std::io::Result<Vec<Vec<u8>>>;
}

/// A list of roots.
impl TrustedRoots for Vec<Vec<u8>> {
    fn roots(&self, _: &[Vec<u8>]) -> std::io::Result<Vec<Vec<u8>>> {
        Ok(self.clone())
    }
}

/// Whether the chain of the first one of `certificates`, only through the others, reached one of `roots` at `instant` since
/// 1970. Without the roots nobody is trusted.
pub(crate) fn is_trusted(certificates: &[Vec<u8>], roots: &dyn TrustedRoots, instant: Duration) -> bool {
    let (Some((leaf, others)), Ok(roots)) = (certificates.split_first(), roots.roots(certificates)) else {
        return false;
    };
    let leaf = CertificateDer::from(leaf.as_slice());
    let others: Vec<CertificateDer<'_>> = others.iter().map(|other| other.as_slice().into()).collect();
    let roots: Vec<CertificateDer<'_>> = roots.iter().map(|root| root.as_slice().into()).collect();
    // One that cannot be read trusts nothing.
    let anchors = roots.iter().filter_map(|root| anchor_from_trusted_cert(root).ok());
    let anchors: Vec<TrustAnchor<'_>> = anchors.collect();
    let Ok(end) = EndEntityCert::try_from(&leaf) else {
        return false;
    };
    let usage = KeyUsage::required_if_present(TIME_STAMPING_COMPONENTS);
    let time = UnixTime::since_unix_epoch(instant);
    let path = end.verify_for_usage(ALL_VERIFICATION_ALGS, &anchors, &others, time, usage, None, None);
    path.is_ok()
}
