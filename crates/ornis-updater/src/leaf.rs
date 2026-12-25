//! The leaf of a service (PRC-5.7, 2; NET-2.7): its key is made here and never leaves but to its secret place.
//! The issuing helper sees only a request, and gives the certificate.

use crate::address::AddressRecord;
use crate::kept::Installed;
use crate::message::{Period, Told};
use crate::refusal::Refusal;
use crate::secrets::folder_of;
use crate::updater::Updater;
use ornis_authority::{Certificate, LeafRequest, SecretKey, Validity, renewal_due, sha256_fingerprint};
use ornis_certificates::Files;
use ornis_findings::Module;
use ornis_local_call::Caller;
use ornis_module::{Folder, Owner, SecretKind, provider_secret, secret_places};
use ornis_names::{InstallationName, Service, ServiceName};
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The names of the files of the console, which has no release sheet that gives them.
const CONSOLE: [&str; 2] = ["console.tls.certificate", "console.tls.key"];

/// Those of the provider, which has none either.
const PROVIDER: [&str; 2] = [provider_secret::CERTIFICATE, provider_secret::CERTIFICATE_KEY];

/// Who signs the leaves.
pub trait LeafIssuer: Send + Sync {
    /// The root of its authority, in PEM, for the task `task`. The updater asks it here and trusts no other,
    /// whatever `ornis` gives (PRC-5.2, operation 4).
    fn root(&self, task: TaskIdentifier) -> Result<String, Refusal>;

    /// Sign `request`, a certificate signing request in PEM: the leaf and the intermediate, in PEM.
    fn sign(&self, task: TaskIdentifier, request: &str) -> Result<String, Refusal>;
}

/// The issuing helper, through its local call for the updater.
pub struct HelperIssuer {
    caller: Arc<dyn Caller>,
}

impl HelperIssuer {
    /// The helper at the other end of `caller`.
    pub fn new(caller: Arc<dyn Caller>) -> Self {
        Self { caller }
    }
}

/// The call, in the words of its schema (`contract/updater-request-1.schema.json` of the helper).
#[derive(Serialize)]
struct Request<'request> {
    version: u32,
    task: String,
    operation: Ask<'request>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Ask<'request> {
    Describe {},
    Sign { request: &'request str },
}

/// The answer of the helper, in the words of its schema.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelperAnswer {
    #[serde(rename = "version")]
    _version: ornis_durable::Version<1>,
    outcome: String,
    reason: Option<String>,
    authority: Option<Authority>,
    chain: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Authority {
    #[serde(rename = "installation")]
    _installation: String,
    root: String,
    #[serde(rename = "sealed")]
    _sealed: Option<String>,
}

fn not_signed(reason: &str) -> Refusal {
    Refusal::NotSigned(reason.to_owned())
}

impl HelperAnswer {
    /// The answer `message`, when its operation was done: the root, and what was signed.
    pub fn read(message: &[u8]) -> Result<(Option<String>, Option<String>), Refusal> {
        let answer: Self = serde_json::from_slice(message).map_err(|_| not_signed("answer"))?;
        if answer.outcome == "done" {
            return Ok((answer.authority.map(|authority| authority.root), answer.chain));
        }
        // Only a plain word of the other program reaches the log.
        let reason = answer.reason.unwrap_or_default();
        let is_plain = reason.len() <= 40 && reason.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-');
        Err(not_signed(if is_plain { &reason } else { "answer" }))
    }
}

impl HelperIssuer {
    fn ask(&self, task: TaskIdentifier, operation: Ask<'_>) -> Result<(Option<String>, Option<String>), Refusal> {
        let request = Request {
            version: 1,
            task: task.to_string(),
            operation,
        };
        let message = serde_json::to_vec(&request).map_err(|_| not_signed("request"))?;
        let answer = self
            .caller
            .call(&message)
            .map_err(|error| not_signed(&error.to_string()))?;
        HelperAnswer::read(&answer)
    }
}

impl LeafIssuer for HelperIssuer {
    fn root(&self, task: TaskIdentifier) -> Result<String, Refusal> {
        self.ask(task, Ask::Describe {})?.0.ok_or_else(|| not_signed("absent"))
    }

    fn sign(&self, task: TaskIdentifier, request: &str) -> Result<String, Refusal> {
        self.ask(task, Ask::Sign { request })?
            .1
            .ok_or_else(|| not_signed("answer"))
    }
}

/// Where the certificate of a service goes: its secret folder, and the names of the files.
pub(crate) struct Places {
    pub(crate) folder: Folder,
    pub(crate) files: Files,
}

/// The period `validity`, as it travels.
fn period_of(validity: Validity) -> Period {
    Period::new(validity.not_before, validity.not_after)
}

impl Updater {
    pub(crate) fn places_of(&self, installed: &Installed, name: &str) -> Result<Places, Refusal> {
        let installation = self.installation(installed)?;
        for (owner, [certificate, key], authorities) in [
            (Owner::Ornis, CONSOLE, None),
            (Owner::Provider, PROVIDER, Some(provider_secret::AUTHORITIES)),
        ] {
            if name == owner.as_str() {
                return Ok(Places {
                    folder: folder_of(&installation, owner)?,
                    files: Files {
                        certificate: certificate.to_owned(),
                        key: key.to_owned(),
                        authorities: authorities.map(str::to_owned),
                    },
                });
            }
        }
        let module = Module::ALL.into_iter().find(|module| module.as_str() == name);
        let module = module.ok_or(Refusal::Unknown)?;
        let (sheet, owner) = (
            installation.sheet(module).ok_or(Refusal::Unknown)?,
            Owner::Module(module),
        );
        let places = secret_places(sheet, owner, &self.layout);
        let key_of = |kind| {
            places
                .iter()
                .find(|place| place.kind == kind)
                .map(|place| place.key.clone())
        };
        Ok(Places {
            folder: folder_of(&installation, owner)?,
            files: Files {
                certificate: key_of(SecretKind::Certificate).ok_or(Refusal::Unknown)?,
                key: key_of(SecretKind::CertificateKey).ok_or(Refusal::Unknown)?,
                authorities: key_of(SecretKind::Authorities),
            },
        })
    }

    /// The root in force: the one of the helper, and only when this computer trusts it.
    fn root_in_force(
        &self,
        task: TaskIdentifier,
        record: &AddressRecord,
        label: &InstallationName,
    ) -> Result<Certificate, Refusal> {
        let root = Certificate::checked_root(&self.issuer.root(task)?, label, self.clock.now());
        let root = root.map_err(|_| not_signed("answer"))?;
        let digits: String = sha256_fingerprint(&root)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if record.root != Some(digits) {
            return Err(not_signed("root"));
        }
        Ok(root)
    }

    /// How long the leaf that is there lasts, when it is whole: of the key beside it, for `name`, under `root`,
    /// and with the same root for the module.
    fn kept_leaf(&self, places: &Places, name: &ServiceName, root: &Certificate) -> Result<Option<Validity>, Refusal> {
        let read = |file: &str| -> Result<Option<String>, Refusal> {
            let bytes = self.ground.read_secret(&places.folder.path.join(file))?;
            Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()))
        };
        let (Some(chain), Some(key)) = (read(&places.files.certificate)?, read(&places.files.key)?) else {
            return Ok(None);
        };
        if let Some(authorities) = &places.files.authorities
            && read(authorities)?.as_deref() != Some(root.pem())
        {
            return Ok(None);
        }
        Ok(root.leaf_under(&chain, &SecretKey::from_pem(key), name))
    }

    /// Give the service `name` a leaf when it has none of its key, its name and the root in force, when two thirds of
    /// its life have passed (NET-2.7), or `again` whatever is left, after a new intermediate for example. The answer
    /// says how long the one that is there lasts.
    pub(crate) fn write_leaf(
        &self,
        installed: &Installed,
        task: TaskIdentifier,
        name: &str,
        again: bool,
    ) -> Result<Told, Refusal> {
        let places = self.places_of(installed, name)?;
        let service = Service::of_owner(name).ok_or(Refusal::Unknown)?;
        let record = self.address()?;
        let label = InstallationName::parse(&record.installation).map_err(|_| Refusal::NoAddress)?;
        let (root, name) = (
            self.root_in_force(task, &record, &label)?,
            ServiceName::new(&label, service),
        );
        let there = self.kept_leaf(&places, &name, &root)?;
        if let Some(there) = there.filter(|there| !again && self.clock.now() < renewal_due(*there)) {
            return Ok(Told {
                certificate: Some(period_of(there)),
                ..Told::default()
            });
        }
        let asked = LeafRequest::new(&name).map_err(|_| not_signed("key"))?;
        let chain = self.issuer.sign(task, &asked.request)?;
        let leaf = root
            .leaf_under(&chain, &asked.key, &name)
            .ok_or_else(|| not_signed("answer"))?;
        let mut files = vec![
            (places.files.key.as_str(), asked.key.expose_pem().as_bytes()),
            (places.files.certificate.as_str(), chain.as_bytes()),
        ];
        if let Some(authorities) = &places.files.authorities {
            files.push((authorities, root.pem().as_bytes()));
        }
        self.ground.write_secrets(&places.folder, &files)?;
        Ok(Told {
            certificate: Some(period_of(leaf)),
            is_new: true,
            before: there.map(period_of),
            ..Told::default()
        })
    }
}
