//! How a certificate is named to the authority that gave it (RFC 9773, 4.1).

use instant_acme::CertificateIdentifier;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, Der};
use x509_cert::der::Decode;
use x509_cert::der::oid::AssociatedOid;
use x509_cert::ext::pkix::AuthorityKeyIdentifier;

/// The identifier of the leaf of `chain`, in PEM: the first certificate; `None` when it does not say who signed it.
pub(crate) fn identifier(chain: &str) -> Option<CertificateIdentifier<'static>> {
    let leaf = CertificateDer::pem_slice_iter(chain.as_bytes()).next()?.ok()?;
    let leaf = x509_cert::Certificate::from_der(&leaf).ok()?;
    let mut extensions = leaf.tbs_certificate().extensions()?.iter();
    let issuer = extensions.find(|extension| extension.extn_id == AuthorityKeyIdentifier::OID)?;
    let issuer = AuthorityKeyIdentifier::from_der(issuer.extn_value.as_bytes())
        .ok()?
        .key_identifier?;
    let serial = leaf.tbs_certificate().serial_number().as_bytes();
    Some(CertificateIdentifier::new(
        Der::from_slice(issuer.as_bytes()),
        Der::from_slice(serial),
    ))
}

/// The identifier of the leaf of `chain` as it is written in an address.
pub fn mark_of(chain: &str) -> Option<String> {
    identifier(chain).map(|identifier| identifier.to_string())
}
