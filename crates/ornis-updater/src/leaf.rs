//! The leaf of a service (PRC-5.7, 2; NET-2.7): its key is made here and never leaves but to its secret place.
//! The issuing helper sees only a request, and gives the certificate.

use crate::kept::Installed;
use crate::message::Period;
use crate::refusal::Refusal;
use crate::secrets::folder_of;
use crate::updater::Updater;
use ornis_authority::{Certificate, LeafRequest, renewal_due, sha256_fingerprint};
use ornis_clock::instant;
use ornis_findings::Module;
use ornis_local_call::Caller;
use ornis_module::{Folder, Owner, SecretKind, secret_places};
use ornis_names::{InstallationName, Service, ServiceName};
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The names of the files of the console, which has no release sheet that gives them.
const CONSOLE: [&str; 2] = ["console.tls.certificate", "console.tls.key"];

/// What the issuing helper gives for a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issued {
    /// The leaf and the intermediate, in PEM.
    pub chain: String,
    /// The root, in PEM.
    pub root: String,
}

/// Who signs the leaves.
pub trait LeafIssuer: Send + Sync {
    /// Sign `request`, a certificate signing request in PEM, for the task `task`.
    fn sign(&self, task: TaskIdentifier, request: &str) -> Result<Issued, Refusal>;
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
    operation: Sign<'request>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename = "sign")]
struct Sign<'request> {
    request: &'request str,
}

/// The parts of the answer that are needed here.
#[derive(Deserialize)]
struct Answer {
    outcome: String,
    reason: Option<String>,
    authority: Option<Authority>,
    chain: Option<String>,
}

#[derive(Deserialize)]
struct Authority {
    root: String,
}

impl LeafIssuer for HelperIssuer {
    fn sign(&self, task: TaskIdentifier, request: &str) -> Result<Issued, Refusal> {
        let failed = |reason: &str| Refusal::NotSigned(reason.to_owned());
        let request = Request {
            version: 1,
            task: task.to_string(),
            operation: Sign { request },
        };
        let message = serde_json::to_vec(&request).map_err(|_| failed("request"))?;
        let answer = self.caller.call(&message).map_err(|error| failed(&error.to_string()))?;
        let answer: Answer = serde_json::from_slice(&answer).map_err(|_| failed("answer"))?;
        match (answer.outcome.as_str(), answer.authority, answer.chain) {
            ("done", Some(authority), Some(chain)) => Ok(Issued {
                chain,
                root: authority.root,
            }),
            _ => {
                // Only a plain word of the other program reaches the log.
                let reason = answer.reason.unwrap_or_default();
                let is_plain = reason.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-');
                Err(failed(if is_plain { &reason } else { "answer" }))
            }
        }
    }
}

/// Where the leaf of a service goes.
struct Places {
    folder: Folder,
    certificate: String,
    key: String,
    /// The file of the authorities that the module trusts, when its sheet has one.
    authorities: Option<String>,
}

/// The period of the certificate `pem`, as it travels.
fn period_of(certificate: &Certificate) -> Period {
    let validity = certificate.validity();
    Period {
        from: instant::written(validity.not_before),
        until: instant::written(validity.not_after),
    }
}

impl Updater {
    fn places_of(&self, installed: &Installed, name: &str) -> Result<Places, Refusal> {
        let installation = self.installation(installed)?;
        if name == Owner::Ornis.as_str() {
            let [certificate, key] = CONSOLE.map(str::to_owned);
            return Ok(Places {
                folder: folder_of(&installation, Owner::Ornis)?,
                certificate,
                key,
                authorities: None,
            });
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
            certificate: key_of(SecretKind::Certificate).ok_or(Refusal::Unknown)?,
            key: key_of(SecretKind::CertificateKey).ok_or(Refusal::Unknown)?,
            authorities: key_of(SecretKind::Authorities),
        })
    }

    /// Give the service `name` a leaf when it has none, when two thirds of its life have passed (NET-2.7), or
    /// `again` whatever is left, after a new intermediate for example. The answer says how long the one that
    /// is there lasts.
    pub(crate) fn write_leaf(
        &self,
        installed: &Installed,
        task: TaskIdentifier,
        name: &str,
        again: bool,
    ) -> Result<Period, Refusal> {
        let places = self.places_of(installed, name)?;
        let service = Service::of_owner(name).ok_or(Refusal::Unknown)?;
        let record = self.address()?;
        let label = InstallationName::parse(&record.installation).map_err(|_| Refusal::NoAddress)?;
        let there = self.ground.read_secret(&places.folder.path.join(&places.certificate))?;
        let there = there.and_then(|bytes| Certificate::from_pem(&String::from_utf8(bytes).ok()?).ok());
        if let Some(there) = there.filter(|there| !again && self.clock.now() < renewal_due(there.validity())) {
            return Ok(period_of(&there));
        }
        let asked = LeafRequest::new(&ServiceName::new(&label, service));
        let asked = asked.map_err(|_| Refusal::NotSigned("key".to_owned()))?;
        let issued = self.issuer.sign(task, &asked.request)?;
        let unsigned = |_| Refusal::NotSigned("answer".to_owned());
        let leaf = Certificate::from_pem(&issued.chain).map_err(unsigned)?;
        // The root that this computer trusts, and no other, goes to the module.
        let root = Certificate::checked_root(&issued.root, &label, self.clock.now()).map_err(unsigned)?;
        let digits: String = sha256_fingerprint(&root)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if record.root != Some(digits) {
            return Err(Refusal::NotSigned("root".to_owned()));
        }
        let mut files = vec![
            (places.key.as_str(), asked.key.expose_pem().as_bytes()),
            (places.certificate.as_str(), issued.chain.as_bytes()),
        ];
        if let Some(authorities) = &places.authorities {
            files.push((authorities, root.pem().as_bytes()));
        }
        self.ground.write_secrets(&places.folder, &files)?;
        Ok(period_of(&leaf))
    }
}
