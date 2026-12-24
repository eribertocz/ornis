//! The two levels of the local authority (NET-2.3): a root that signs one intermediate, both
//! with the name constraints of the installation.

use crate::constraints::installation_constraints;
use crate::{AuthorityError, SecretKey, Validity};
use ornis_clock::Clock;
use ornis_names::{InstallationName, ServiceName};
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    PKCS_ECDSA_P256_SHA256,
};
use std::fmt;
use std::time::Duration;

/// How long the root and the intermediate last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthorityLifetimes {
    /// The life of the root.
    pub root: Duration,
    /// The life of the intermediate.
    pub intermediate: Duration,
}

impl AuthorityLifetimes {
    /// 20 years for the root and 10 for the intermediate [Default] (NET-2.3).
    pub const INSTALLATION: Self = Self {
        root: Duration::from_secs(20 * YEAR),
        intermediate: Duration::from_secs(10 * YEAR),
    };
}

/// The seconds of a year of 365.25 days.
const YEAR: u64 = 31_557_600;

/// A new authority: the root certificate, its key, and the intermediate that issues the leaves.
///
/// The root key leaves this value only to be kept inside the encrypted backup (NET-2.3); the
/// intermediate is handed to the issuing helper (PRC-5.3).
pub struct NewAuthority {
    /// The root certificate.
    pub root: Certificate,
    /// The key of the root.
    pub root_key: SecretKey,
    /// The intermediate, signed by the root.
    pub intermediate: Intermediate,
}

/// A certificate in DER, with its period of validity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificate {
    pub(crate) der: Vec<u8>,
    pub(crate) pem: String,
    pub(crate) validity: Validity,
}

impl Certificate {
    /// The certificate `signed`, valid during `validity`.
    pub(crate) fn new(signed: &rcgen::Certificate, validity: Validity) -> Self {
        Self {
            der: signed.der().to_vec(),
            pem: signed.pem(),
            validity,
        }
    }

    /// The certificate in DER.
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    /// The certificate in PEM.
    pub fn pem(&self) -> &str {
        &self.pem
    }

    /// The period the certificate is valid.
    pub const fn validity(&self) -> Validity {
        self.validity
    }
}

/// The intermediate of the authority: its certificate, its key and the names it may sign.
pub struct Intermediate {
    pub(crate) certificate: Certificate,
    pub(crate) key: SecretKey,
    pub(crate) issuer: Issuer<'static, KeyPair>,
    pub(crate) names: [ServiceName; 5],
}

impl Intermediate {
    /// The certificate of the intermediate.
    pub const fn certificate(&self) -> &Certificate {
        &self.certificate
    }

    /// The key of the intermediate, readable only by the issuing helper (PRC-5.3).
    pub const fn key(&self) -> &SecretKey {
        &self.key
    }

    /// The names the intermediate may sign (NET-4.1).
    pub const fn names(&self) -> &[ServiceName; 5] {
        &self.names
    }
}

impl fmt::Debug for Intermediate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Intermediate")
            .field("names", &self.names)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for NewAuthority {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewAuthority")
            .field("intermediate", &self.intermediate)
            .finish_non_exhaustive()
    }
}

/// The parameters of a certificate authority of the installation.
pub(crate) fn authority_params(
    common_name: String,
    path_length: u8,
    names: &[ServiceName],
    validity: Validity,
) -> Result<CertificateParams, AuthorityError> {
    let mut params = CertificateParams::new(Vec::<String>::new()).map_err(|_| AuthorityError::Signing)?;
    let mut subject = DistinguishedName::new();
    subject.push(DnType::CommonName, common_name);
    params.distinguished_name = subject;
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(path_length));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.name_constraints = Some(installation_constraints(names));
    params.use_authority_key_identifier_extension = true;
    validity.apply(&mut params);
    Ok(params)
}

/// A new key of the authority.
pub(crate) fn new_key() -> Result<KeyPair, AuthorityError> {
    KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(|_| AuthorityError::KeyGeneration)
}

/// Create the authority of `installation`: a root valid from now, and one intermediate signed by
/// it, both limited to the names of NET-4.1 and to no IP address (NET-2.3).
pub fn create_authority(
    installation: &InstallationName,
    lifetimes: AuthorityLifetimes,
    clock: &dyn Clock,
) -> Result<NewAuthority, AuthorityError> {
    let validity = Validity::starting_before(clock.now(), lifetimes.root);
    let params = root_params(installation, validity)?;
    let key = new_key()?;
    let root = params.self_signed(&key).map_err(|_| AuthorityError::Signing)?;
    let issuer = Issuer::new(params, key);
    let intermediate = sign_intermediate(installation, &issuer, lifetimes.intermediate, clock)?;
    Ok(NewAuthority {
        root: Certificate::new(&root, validity),
        root_key: SecretKey::new(issuer.key().serialize_pem()),
        intermediate,
    })
}

/// A new intermediate of `installation`, signed by the root `root`, whose key is `root_key` (SEC-5.1). It
/// never lasts longer than the root.
pub fn renew_intermediate(
    installation: &InstallationName,
    root: &Certificate,
    root_key: &SecretKey,
    life: Duration,
    clock: &dyn Clock,
) -> Result<Intermediate, AuthorityError> {
    let key = KeyPair::from_pem(root_key.expose_pem()).map_err(|_| AuthorityError::Unreadable)?;
    if !root.holds_key(&key)? {
        return Err(AuthorityError::Unreadable);
    }
    let issuer = Issuer::new(root_params(installation, root.validity())?, key);
    let left = root
        .validity()
        .not_after
        .duration_since(clock.now())
        .unwrap_or_default();
    sign_intermediate(installation, &issuer, life.min(left), clock)
}

/// The parameters of the root.
fn root_params(installation: &InstallationName, validity: Validity) -> Result<CertificateParams, AuthorityError> {
    let names = ServiceName::all(installation);
    authority_params(format!("{installation} root"), 1, &names, validity)
}

/// An intermediate of `installation` signed by `root`.
fn sign_intermediate(
    installation: &InstallationName,
    root: &Issuer<'_, KeyPair>,
    life: Duration,
    clock: &dyn Clock,
) -> Result<Intermediate, AuthorityError> {
    let names = ServiceName::all(installation);
    let validity = Validity::starting_before(clock.now(), life);
    let params = authority_params(format!("{installation} intermediate"), 0, &names, validity)?;
    let key = new_key()?;
    let signed = params.signed_by(&key, root).map_err(|_| AuthorityError::Signing)?;
    Ok(Intermediate {
        certificate: Certificate::new(&signed, validity),
        key: SecretKey::new(key.serialize_pem()),
        issuer: Issuer::new(params, key),
        names,
    })
}
