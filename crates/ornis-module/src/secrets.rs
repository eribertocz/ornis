//! The secret places of a module (DLV-6.4, PRC-5.7): one file for each key of its sheet that takes
//! a secret, a certificate or the authorities, in its secret folder, named as the key.

use crate::layout::Layout;
use crate::name::Owner;
use ornis_release_sheet::ReleaseSheet;
use std::fmt;
use std::path::PathBuf;

/// What a secret place holds, which decides who makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretKind {
    /// So many random bytes, in hexadecimal, that only the updater makes.
    Generated(u8),
    /// The secret of a client of an issuer.
    ClientSecret,
    /// The key of the certificate.
    CertificateKey,
    /// The certificate.
    Certificate,
    /// The authorities that the module trusts.
    Authorities,
}

/// One file of the secret folder of a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretPlace {
    /// The key of the configuration that names it.
    pub key: String,
    /// What it holds.
    pub kind: SecretKind,
    /// The file.
    pub path: PathBuf,
}

/// The identifier `id` of an issuer entry: 1 to 32 lower-case letters, digits and hyphens. It is part
/// of the name of a file, so nothing else is one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct IssuerIdentifier(String);

impl IssuerIdentifier {
    /// The identifier `text`, or `None` when it is not one.
    pub fn new(text: &str) -> Option<Self> {
        let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        ((1..=32).contains(&text.len()) && text.bytes().all(allowed)).then(|| Self(text.to_owned()))
    }
}

impl fmt::Display for IssuerIdentifier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

fn place(layout: &Layout, owner: Owner, key: &str, kind: SecretKind) -> SecretPlace {
    SecretPlace {
        key: key.to_owned(),
        kind,
        path: layout.secrets(owner).join(key),
    }
}

/// Every secret place that `sheet` declares by itself, in the order of the sheet.
pub fn secret_places(sheet: &ReleaseSheet, owner: Owner, layout: &Layout) -> Vec<SecretPlace> {
    let Some(configuration) = sheet.configuration() else {
        return Vec::new();
    };
    let bindings = &configuration.bindings;
    let generated = bindings
        .generated_secrets
        .iter()
        .map(|secret| (Some(&secret.key), SecretKind::Generated(secret.bytes)));
    let files = [
        (bindings.tls_certificate.as_ref(), SecretKind::Certificate),
        (bindings.tls_key.as_ref(), SecretKind::CertificateKey),
        (bindings.tls_trust_bundle.as_ref(), SecretKind::Authorities),
    ];
    generated
        .chain(files)
        .filter_map(|(key, kind)| Some(place(layout, owner, key?.as_str(), kind)))
        .collect()
}

/// The place of the client secret of the entry `issuer`, or `None` when the module takes none.
pub fn issuer_secret(
    sheet: &ReleaseSheet,
    owner: Owner,
    layout: &Layout,
    issuer: &IssuerIdentifier,
) -> Option<SecretPlace> {
    let bindings = &sheet.configuration()?.bindings;
    let (issuers, keys) = (bindings.issuers.as_ref()?, bindings.issuer_keys.as_ref()?);
    let secret = keys.client_secret.as_ref()?;
    let key = format!("{}.{issuer}.{}", issuers.as_str(), secret.as_str());
    Some(place(layout, owner, &key, SecretKind::ClientSecret))
}
