//! An authority read back from its files (PRT-3.5): the root certificate, and the intermediate
//! with its key, for the installation they were made for. The root key is never read: it is not
//! kept outside the encrypted backup (NET-2.3).

use crate::authority::authority_params;
use crate::{AuthorityError, Certificate, Intermediate, SecretKey, Validity};
use ornis_names::{InstallationName, ServiceName};
use rcgen::{Issuer, KeyPair};
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject;
use x509_cert::der::Decode;

impl Certificate {
    /// The certificate written in `pem`, one certificate in PEM.
    pub fn from_pem(pem: &str) -> Result<Self, AuthorityError> {
        let der = CertificateDer::from_pem_slice(pem.as_bytes()).map_err(|_| AuthorityError::Unreadable)?;
        let parsed = x509_cert::Certificate::from_der(&der).map_err(|_| AuthorityError::Unreadable)?;
        let validity = parsed.tbs_certificate().validity();
        Ok(Self {
            der: der.to_vec(),
            pem: pem.to_owned(),
            validity: Validity {
                not_before: validity.not_before.to_system_time(),
                not_after: validity.not_after.to_system_time(),
            },
        })
    }
}

impl Intermediate {
    /// The intermediate of `installation` read back from its certificate and its key, both in PEM
    /// (PRT-3.5). It signs the same names as when it was created (NET-2.3); the key must be the
    /// key of the certificate.
    pub fn restore(
        installation: &InstallationName,
        certificate_pem: &str,
        key: SecretKey,
    ) -> Result<Self, AuthorityError> {
        let certificate = Certificate::from_pem(certificate_pem)?;
        let key_pair = KeyPair::from_pem(key.expose_pem()).map_err(|_| AuthorityError::Unreadable)?;
        if !certificate_holds_key(&certificate, &key_pair)? {
            return Err(AuthorityError::Unreadable);
        }
        let names = ServiceName::all(installation);
        let params = authority_params(
            format!("{installation} intermediate"),
            0,
            &names,
            certificate.validity(),
        )?;
        Ok(Self {
            certificate,
            key,
            issuer: Issuer::new(params, key_pair),
            names,
        })
    }
}

/// Whether the public key of `certificate` is the one of `key`.
fn certificate_holds_key(certificate: &Certificate, key: &KeyPair) -> Result<bool, AuthorityError> {
    let parsed = x509_cert::Certificate::from_der(certificate.der()).map_err(|_| AuthorityError::Unreadable)?;
    let public = parsed
        .tbs_certificate()
        .subject_public_key_info()
        .subject_public_key
        .raw_bytes();
    Ok(public == key.public_key_raw())
}
