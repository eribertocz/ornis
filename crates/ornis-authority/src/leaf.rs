//! The leaf certificates of the services (NET-2.3, NET-2.7).

use crate::wiped::WipedKey;
use crate::{AuthorityError, Certificate, Intermediate, SecretKey, Validity};
use ornis_clock::Clock;
use ornis_names::ServiceName;
use rcgen::{CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa, KeyUsagePurpose};
use std::net::IpAddr;
use std::time::{Duration, SystemTime};

/// The life of a leaf certificate: 30 days [Default] (NET-2.7).
pub const LEAF_LIFE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A leaf certificate for one name of NET-4.1, with its key.
#[derive(Debug)]
pub struct Leaf {
    name: ServiceName,
    certificate: Certificate,
    chain_pem: String,
    key: SecretKey,
}

impl Leaf {
    /// The name the leaf is for.
    pub const fn name(&self) -> &ServiceName {
        &self.name
    }

    /// The leaf certificate.
    pub const fn certificate(&self) -> &Certificate {
        &self.certificate
    }

    /// The leaf and the intermediate, in PEM, in the order a server sends them.
    pub fn chain_pem(&self) -> &str {
        &self.chain_pem
    }

    /// The key of the leaf, for the service that serves the name.
    pub const fn key(&self) -> &SecretKey {
        &self.key
    }

    /// The moment the leaf is due for renewal: two thirds of its life (NET-2.7).
    pub fn renewal_due(&self) -> SystemTime {
        renewal_due(self.certificate.validity())
    }

    /// Whether the leaf is due for renewal by `clock` (NET-2.7).
    pub fn is_due(&self, clock: &dyn Clock) -> bool {
        clock.now() >= self.renewal_due()
    }
}

/// The moment a certificate valid during `validity` is due for renewal: two thirds of its life.
pub fn renewal_due(validity: Validity) -> SystemTime {
    validity.not_before + validity.life() * 2 / 3
}

impl Intermediate {
    /// Issue a leaf for `requested`, which must be one of the names of NET-4.1 under the
    /// installation (NET-2.3): any other name, and any IP address, is refused. The leaf starts
    /// 5 minutes before `clock` and lasts [`LEAF_LIFE`] (NET-2.7).
    pub fn issue_leaf(&self, requested: &str, clock: &dyn Clock) -> Result<Leaf, AuthorityError> {
        if requested.parse::<IpAddr>().is_ok() {
            return Err(AuthorityError::AddressRefused);
        }
        let name = self
            .names
            .iter()
            .find(|name| name.host() == requested)
            .ok_or(AuthorityError::NameOutsideInstallation)?
            .clone();
        let validity = Validity::starting_before(clock.now(), LEAF_LIFE);
        let params = leaf_params(&name, validity)?;
        let key = WipedKey::new()?;
        let signed = params
            .signed_by(&key, &self.issuer)
            .map_err(|_| AuthorityError::Signing)?;
        let certificate = Certificate::new(&signed, validity);
        let chain_pem = format!("{}{}", certificate.pem(), self.certificate.pem());
        Ok(Leaf {
            name,
            certificate,
            chain_pem,
            key: SecretKey::new(key.serialize_pem()),
        })
    }
}

/// The parameters of the leaf of `name`.
pub(crate) fn leaf_params(name: &ServiceName, validity: Validity) -> Result<CertificateParams, AuthorityError> {
    let mut params = CertificateParams::new(vec![name.host()]).map_err(|_| AuthorityError::Signing)?;
    let mut subject = DistinguishedName::new();
    subject.push(DnType::CommonName, name.host());
    params.distinguished_name = subject;
    params.is_ca = IsCa::ExplicitNoCa;
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.use_authority_key_identifier_extension = true;
    validity.apply(&mut params);
    Ok(params)
}
