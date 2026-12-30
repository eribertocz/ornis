//! What the issuing helper says of the local authority: the root and its sealed key (NET-2.9). Nobody asks `ornis` for
//! it, which could give another.

use crate::refusal::Refusal;
use ornis_durable::Version;
use ornis_random::TaskIdentifier;
use serde::Deserialize;

/// The root of the local authority, and its key sealed to the recovery key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Authority {
    /// The root, in PEM.
    pub root: String,
    /// Its sealed key, once it is sealed.
    pub sealed: Option<String>,
}

/// The answer of the issuing helper, in the words of its schema.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    #[serde(rename = "version")]
    _version: Version<1>,
    outcome: String,
    reason: Option<String>,
    authority: Option<Told>,
    #[serde(rename = "chain")]
    _chain: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Told {
    #[serde(rename = "installation")]
    _installation: String,
    root: String,
    sealed: Option<String>,
}

impl Authority {
    /// The question, for the task `task`, in the words of `contract/updater-request-1.schema.json` of that helper.
    pub fn question(task: TaskIdentifier) -> Vec<u8> {
        format!(r#"{{"version":1,"task":"{task}","operation":{{"kind":"describe"}}}}"#).into_bytes()
    }

    /// What the answer `message` says; `None` where there is no authority, as with a certificate of an own domain.
    pub fn read(message: &[u8]) -> Result<Option<Self>, Refusal> {
        let answer: Answer = serde_json::from_slice(message).map_err(|_| Refusal::Authority)?;
        match (answer.outcome.as_str(), answer.reason.as_deref(), answer.authority) {
            ("done", _, Some(Told { root, sealed, .. })) => Ok(Some(Self { root, sealed })),
            ("refused", Some("absent"), _) => Ok(None),
            // Its files are there, and nobody can read them.
            ("failed", Some("kept"), _) => Err(Refusal::AuthorityLost),
            _ => Err(Refusal::Authority),
        }
    }
}
