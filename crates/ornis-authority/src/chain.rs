//! Whether a leaf that is kept is the one that a service needs (PRC-5.7, 2): of its key, of its name and of the root
//! in force. Its dates alone say none of it.

use crate::wiped::WipedKey;
use crate::{Certificate, SecretKey, Validity};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use ornis_names::ServiceName;
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject;
use x509_cert::der::oid::AssociatedOid;
use x509_cert::der::{Decode, Encode};
use x509_cert::ext::pkix::SubjectAltName;
use x509_cert::ext::pkix::name::GeneralName;

/// Whether `issuer` signed `signed`, with a key of P-256.
pub(crate) fn is_signed_by(signed: &x509_cert::Certificate, issuer: &x509_cert::Certificate) -> Option<bool> {
    let (tbs, above) = (signed.tbs_certificate(), issuer.tbs_certificate());
    let key = above.subject_public_key_info().subject_public_key.as_bytes()?;
    let public = UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, key);
    let verified = public.verify(&tbs.to_der().ok()?, signed.signature().as_bytes()?);
    Some(verified.is_ok() && tbs.issuer() == above.subject())
}

/// Whether `leaf` is for `name` and no other.
fn is_for(leaf: &x509_cert::Certificate, name: &ServiceName) -> Option<bool> {
    let mut extensions = leaf.tbs_certificate().extensions()?.iter();
    let names = extensions.find(|extension| extension.extn_id == SubjectAltName::OID)?;
    let names = SubjectAltName::from_der(names.extn_value.as_bytes()).ok()?.0;
    Some(matches!(names.as_slice(), [GeneralName::DnsName(one)] if one.as_str() == name.host()))
}

impl Certificate {
    /// The period of the leaf of `chain`, the leaf and its intermediate in PEM, when it is of `key`, for `name`
    /// alone, and signed under this root; `None` otherwise.
    pub fn leaf_under(&self, chain: &str, key: &SecretKey, name: &ServiceName) -> Option<Validity> {
        let chain: Result<Vec<CertificateDer<'_>>, _> = CertificateDer::pem_slice_iter(chain.as_bytes()).collect();
        let chain = chain.ok()?;
        let [leaf, intermediate] = chain.as_slice() else {
            return None;
        };
        let read = |der: &[u8]| x509_cert::Certificate::from_der(der).ok();
        let (leaf, intermediate, root) = (read(leaf)?, read(intermediate)?, read(self.der())?);
        let key = WipedKey::from_pem(key.expose_pem()).ok()?;
        let public = leaf
            .tbs_certificate()
            .subject_public_key_info()
            .subject_public_key
            .raw_bytes();
        let is_it = public == key.public_key_raw()
            && is_for(&leaf, name)?
            && is_signed_by(&leaf, &intermediate)?
            && is_signed_by(&intermediate, &root)?;
        let validity = leaf.tbs_certificate().validity();
        is_it.then(|| Validity {
            not_before: validity.not_before.to_system_time(),
            not_after: validity.not_after.to_system_time(),
        })
    }
}
