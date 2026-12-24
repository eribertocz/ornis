//! A leaf whose key the issuing helper never sees (PRC-5.7): the updater makes the key and asks for the
//! certificate, and the helper signs only a request that is exactly one for a name of the installation.
//!
//! The request comes from another program: whatever its bytes are, only its name and its key are used, and
//! nothing else that it asks for is ever signed.

use crate::leaf::{LEAF_LIFE, leaf_params};
use crate::wiped::WipedKey;
use crate::{AuthorityError, Certificate, Intermediate, SecretKey, Validity};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use ornis_clock::Clock;
use ornis_names::ServiceName;
use rcgen::{PKCS_ECDSA_P256_SHA256, PublicKeyData, SignatureAlgorithm};
use rustls_pki_types::CertificateSigningRequestDer;
use rustls_pki_types::pem::PemObject;
use x509_cert::der::asn1::ObjectIdentifier;
use x509_cert::der::{Decode, Encode};
use x509_cert::ext::pkix::SubjectAltName;
use x509_cert::ext::pkix::name::GeneralName;
use x509_cert::request::{CertReq, ExtensionReq};

/// The longest request: one for a name has some hundred bytes.
const REQUEST_LENGTH: usize = 4096;
/// `ecdsa-with-SHA256`.
const SIGNATURE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.3.2");
/// `id-ecPublicKey`.
const PUBLIC_KEY: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.2.1");
/// `extensionRequest`, the attribute with the extensions that a request asks for.
const EXTENSIONS: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.14");
/// The curve P-256.
const CURVE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.3.1.7");
/// The bytes of a point of P-256 that is not compressed.
const POINT_LENGTH: usize = 65;

/// A new key and the request for its certificate.
#[derive(Debug)]
pub struct LeafRequest {
    /// The key, which never leaves the program that made it but to its secret place.
    pub key: SecretKey,
    /// The request, in PEM.
    pub request: String,
}

impl LeafRequest {
    /// A new key for `name`, and its request.
    pub fn new(name: &ServiceName) -> Result<Self, AuthorityError> {
        let key = WipedKey::new()?;
        let mut params = rcgen::CertificateParams::new(vec![name.host()]).map_err(|_| AuthorityError::Signing)?;
        params.distinguished_name = rcgen::DistinguishedName::new();
        params.distinguished_name.push(rcgen::DnType::CommonName, name.host());
        let request = params.serialize_request(&key).map_err(|_| AuthorityError::Signing)?;
        Ok(Self {
            key: SecretKey::new(key.serialize_pem()),
            request: request.pem().map_err(|_| AuthorityError::Signing)?,
        })
    }
}

/// The public key of a request.
struct RequestedKey(Vec<u8>);

impl PublicKeyData for RequestedKey {
    fn der_bytes(&self) -> &[u8] {
        &self.0
    }

    fn algorithm(&self) -> &'static SignatureAlgorithm {
        &PKCS_ECDSA_P256_SHA256
    }
}

/// The one name that `request` asks for.
fn requested_name(request: &CertReq) -> Option<String> {
    let mut attributes = request.info.attributes.iter();
    let attribute = attributes.next()?;
    let [value] = attribute.values.as_slice() else {
        return None;
    };
    let extensions = value.decode_as::<ExtensionReq>().ok()?.0;
    let [extension] = extensions.as_slice() else {
        return None;
    };
    let names = SubjectAltName::from_der(extension.extn_value.as_bytes()).ok()?.0;
    let is_only_names =
        attribute.oid == EXTENSIONS && extension.extn_id == <SubjectAltName as x509_cert::der::oid::AssociatedOid>::OID;
    match names.as_slice() {
        [GeneralName::DnsName(name)] if is_only_names && attributes.next().is_none() => Some(name.to_string()),
        _ => None,
    }
}

/// The public key of `request`, when it is one of P-256 and signed the request itself.
fn requested_key(request: &CertReq) -> Option<RequestedKey> {
    let public = &request.info.public_key;
    let curve = public
        .algorithm
        .parameters
        .as_ref()?
        .decode_as::<ObjectIdentifier>()
        .ok()?;
    let key = public.subject_public_key.as_bytes()?;
    let is_known = public.algorithm.oid == PUBLIC_KEY && curve == CURVE && key.len() == POINT_LENGTH;
    if !is_known || request.algorithm.oid != SIGNATURE || request.algorithm.parameters.is_some() {
        return None;
    }
    let signed = request.info.to_der().ok()?;
    let verified = UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, key).verify(&signed, request.signature.as_bytes()?);
    verified.ok().map(|()| RequestedKey(key.to_vec()))
}

/// The name and the key of `pem`, or `None` when it is not exactly a request for one name.
fn read(pem: &str) -> Option<(String, RequestedKey)> {
    if pem.len() > REQUEST_LENGTH {
        return None;
    }
    let der = CertificateSigningRequestDer::from_pem_slice(pem.as_bytes()).ok()?;
    let request = CertReq::from_der(&der).ok()?;
    let name = requested_name(&request)?;
    Some((name, requested_key(&request)?))
}

impl Intermediate {
    /// Sign the request `pem`: the leaf and this intermediate, in PEM, in the order in which a server sends
    /// them. Any name that is not one of NET-4.1 under the installation is refused (NET-2.3), also one below
    /// them, and so is a request for more than one name.
    pub fn sign_request(&self, pem: &str, clock: &dyn Clock) -> Result<(Certificate, String), AuthorityError> {
        let (requested, key) = read(pem).ok_or(AuthorityError::RequestRefused)?;
        let name = self.names.iter().find(|name| name.host() == requested);
        let name = name.ok_or(AuthorityError::NameOutsideInstallation)?;
        // A leaf never outlives the certificate that signs it.
        let left = self
            .certificate
            .validity()
            .not_after
            .duration_since(clock.now())
            .unwrap_or_default();
        let validity = Validity::starting_before(clock.now(), LEAF_LIFE.min(left));
        let signed = leaf_params(name, validity)?.signed_by(&key, &self.issuer);
        let certificate = Certificate::new(&signed.map_err(|_| AuthorityError::Signing)?, validity);
        let chain = format!("{}{}", certificate.pem(), self.certificate.pem());
        Ok((certificate, chain))
    }
}
