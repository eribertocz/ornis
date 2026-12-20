//! `configuration` of the typed sheet (DLV-6).

use crate::de;
use crate::text::{ArchivePath, ConfigurationKey, RoleName, Url};
use ornis_findings::Module;
use serde::Deserialize;

/// `configuration.format` (DLV-6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigurationFormat {
    /// TOML.
    Toml,
}

/// `configuration.bindings.tls_reload` (DLV-6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TlsReload {
    /// On `SIGHUP`; on Windows, a restart.
    Signal,
    /// Only on restart.
    Restart,
    /// Never applies.
    None,
}

/// `configuration.bindings.secret_reference` (DLV-6.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretReference {
    /// Secrets are written as `{ file = "<path>" }`.
    FileTable,
}

/// `configuration.bindings.issuer_keys` (DLV-6.7): keys inside each issuer entry.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct IssuerKeys {
    /// The key of the client identifier.
    pub client_id: Option<ConfigurationKey>,
    /// The key of the client secret.
    pub client_secret: Option<ConfigurationKey>,
    /// The key of the claim that holds the groups.
    pub groups_claim: Option<ConfigurationKey>,
    /// The key of the ceiling of scopes.
    pub scope_ceiling: Option<ConfigurationKey>,
}

/// `configuration.bindings.role_mapping` (DLV-6.7).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RoleMapping {
    /// Where the mapping group → role is written.
    pub key: ConfigurationKey,
    /// The roles the module publishes.
    pub roles: Vec<RoleName>,
}

/// One entry of `configuration.bindings.generated_secrets[]` (DLV-6.7).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct GeneratedSecret {
    /// Where the secret is written.
    pub key: ConfigurationKey,
    /// Its length, 16 to 64 bytes.
    pub bytes: u8,
}

/// One member of `configuration.bindings.peers`: where the address of another module is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    /// The other module.
    pub module: Module,
    /// The key of its address.
    pub key: ConfigurationKey,
}

/// `configuration.bindings`: the keys `ornis` writes (DLV-6.6, DLV-6.7).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Bindings {
    /// Where the service listens: the address.
    pub listen_address: Option<ConfigurationKey>,
    /// Where the service listens: the port.
    pub listen_port: Option<ConfigurationKey>,
    /// The certificate file the service serves with.
    pub tls_certificate: Option<ConfigurationKey>,
    /// The key file the service serves with.
    pub tls_key: Option<ConfigurationKey>,
    /// A file of extra authorities for outbound HTTPS.
    pub tls_trust_bundle: Option<ConfigurationKey>,
    /// How the module takes a renewed certificate.
    pub tls_reload: TlsReload,
    /// The address persons and modules use to reach the service.
    pub public_url: Option<ConfigurationKey>,
    /// The array of issuers of DLV-12.2.
    pub issuers: Option<ConfigurationKey>,
    /// Keys inside each issuer entry.
    pub issuer_keys: Option<IssuerKeys>,
    /// Where the mapping group → role is written.
    pub role_mapping: Option<RoleMapping>,
    /// Secrets generated once at installation.
    pub generated_secrets: Vec<GeneratedSecret>,
    /// Where the address of each other module is written, in the order of the module names.
    #[serde(deserialize_with = "de::peers")]
    pub peers: Vec<Peer>,
    /// The language of texts for persons.
    pub language: Option<ConfigurationKey>,
    /// How secrets are written.
    pub secret_reference: SecretReference,
}

/// `configuration` (DLV-6), when the module has a configuration file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Configuration {
    /// The file format.
    pub format: ConfigurationFormat,
    /// Where the published description of every key lives.
    pub reference: Url,
    /// The path in the archive of a JSON Schema of the file.
    pub schema: Option<ArchivePath>,
    /// The keys `ornis` writes.
    pub bindings: Bindings,
}
