//! An invented company: its root, its intermediate and the leaves that it gives.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use rcgen::{
    BasicConstraints, CertificateParams, CrlDistributionPoint, CustomExtension, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose, PublicKeyData, SanType, date_time_ymd,
};
use rustls_pki_types::CertificateSigningRequestDer;
use rustls_pki_types::pem::PemObject;
use std::time::{Duration, SystemTime};
use x509_cert::der::Decode;

/// The moment of the tests: 15 January 2027.
pub const NOW: u64 = 1_800_000_000;

pub fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOW)
}

/// The public key of a request, one of P-256.
#[derive(Debug, PartialEq, Eq)]
pub struct Requested(Vec<u8>);

impl Requested {
    /// That of the request `pem`.
    pub fn of(pem: &str) -> Self {
        let der = CertificateSigningRequestDer::from_pem_slice(pem.as_bytes()).expect("a request");
        let request = x509_cert::request::CertReq::from_der(&der).expect("a request");
        let key = &request.info.public_key.subject_public_key;
        Self(key.as_bytes().expect("a key").to_vec())
    }
}

impl PublicKeyData for Requested {
    fn der_bytes(&self) -> &[u8] {
        &self.0
    }

    fn algorithm(&self) -> &'static rcgen::SignatureAlgorithm {
        &rcgen::PKCS_ECDSA_P256_SHA256
    }
}

/// An authority: its certificate and what it signs with.
pub struct Authority {
    pub pem: String,
    pub der: Vec<u8>,
    issuer: Issuer<'static, KeyPair>,
}

/// `pem` with the ends of line that `ornis` writes: the library ends them as the system does.
pub fn unix(pem: &str) -> String {
    pem.replace("\r\n", "\n")
}

fn authority_params(name: &str) -> CertificateParams {
    let mut params = CertificateParams::new(Vec::new()).expect("parameters");
    params.distinguished_name.push(DnType::CommonName, name);
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    (params.not_before, params.not_after) = (date_time_ymd(2020, 1, 1), date_time_ymd(2040, 1, 1));
    params
}

impl Authority {
    /// A root called `name`.
    pub fn root(name: &str) -> Self {
        let (params, key) = (authority_params(name), KeyPair::generate().expect("a key"));
        let made = params.self_signed(&key).expect("signed");
        Self {
            pem: unix(&made.pem()),
            der: made.der().to_vec(),
            issuer: Issuer::new(params, key),
        }
    }

    /// An intermediate called `name` under this one.
    pub fn intermediate(&self, name: &str) -> Self {
        let (params, key) = (authority_params(name), KeyPair::generate().expect("a key"));
        let made = params.signed_by(&key, &self.issuer).expect("signed");
        Self {
            pem: unix(&made.pem()),
            der: made.der().to_vec(),
            issuer: Issuer::new(params, key),
        }
    }

    /// A leaf for `names` with `key`, valid from the year `from` to the year `until`.
    pub fn leaf_with(&self, names: &[&str], key: &impl PublicKeyData, (from, until): (i32, i32)) -> String {
        let names = names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let mut params = CertificateParams::new(names).expect("names");
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        (params.not_before, params.not_after) = (date_time_ymd(from, 1, 1), date_time_ymd(until, 1, 1));
        unix(&params.signed_by(key, &self.issuer).expect("signed").pem())
    }

    /// A leaf for `name` that is also for `other`, a name of another kind, with a new key: both in PEM.
    pub fn leaf_and(&self, name: &str, other: SanType) -> (String, String) {
        let key = KeyPair::generate().expect("a key");
        let mut params = CertificateParams::new(vec![name.to_owned()]).expect("a name");
        params.subject_alt_names.push(other);
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        (params.not_before, params.not_after) = (date_time_ymd(2026, 1, 1), date_time_ymd(2028, 1, 1));
        let made = params.signed_by(&key, &self.issuer).expect("signed");
        (unix(&made.pem()), unix(&key.serialize_pem()))
    }

    /// A leaf for `name`, valid now, that says that its issuer and what was revoked are at `address`.
    pub fn leaf_that_asks(&self, name: &str, address: &str) -> String {
        /// The object identifier of the access to the authority (RFC 5280, 4.2.2.1).
        const ACCESS: [u64; 9] = [1, 3, 6, 1, 5, 5, 7, 1, 1];
        let of = |tag: u8, content: &[u8]| {
            let length = u8::try_from(content.len()).expect("a short one");
            [&[tag, length], content].concat()
        };
        // The certificate of the issuer (2) and the server that says whether it is revoked (1).
        let way = |last: u8| {
            let kind = of(0x06, &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, last]);
            of(0x30, &[kind, of(0x86, address.as_bytes())].concat())
        };
        let access = of(0x30, &[way(2), way(1)].concat());
        let mut params = CertificateParams::new(vec![name.to_owned()]).expect("a name");
        params.custom_extensions = vec![CustomExtension::from_oid_content(&ACCESS, access)];
        params.crl_distribution_points = vec![CrlDistributionPoint {
            uris: vec![address.to_owned()],
        }];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        (params.not_before, params.not_after) = (date_time_ymd(2026, 1, 1), date_time_ymd(2028, 1, 1));
        let key = KeyPair::generate().expect("a key");
        unix(&params.signed_by(&key, &self.issuer).expect("signed").pem())
    }

    /// A leaf for `names` with the public key `key`, valid now.
    pub fn sign(&self, names: &[&str], key: &impl PublicKeyData) -> String {
        self.leaf_with(names, key, (2026, 2028))
    }

    /// A leaf for `names` with a new key, valid now: both in PEM.
    pub fn leaf(&self, names: &[&str]) -> (String, String) {
        self.leaf_with_new_key(names, (2026, 2028))
    }

    /// The same, valid from the year `from` to the year `until`.
    pub fn leaf_with_new_key(&self, names: &[&str], (from, until): (i32, i32)) -> (String, String) {
        let key = KeyPair::generate().expect("a key");
        (self.leaf_with(names, &key, (from, until)), unix(&key.serialize_pem()))
    }
}
