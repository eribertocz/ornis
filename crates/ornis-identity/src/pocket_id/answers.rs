//! What Pocket ID 3 answers, only the fields that `ornis` reads.

use crate::door::{Account, Answered, Event, EventKind, ProviderError};
use ornis_access::{ObservedGroup, ObservedPasskey, ObservedScopes, SCOPES_CLAIM, Subject, is_of_scopes};
use ornis_clock::instant;
use serde::Deserialize;
use serde_json::Value;
use std::time::SystemTime;

/// A person of a list, or alone.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub username: String,
    pub is_admin: bool,
    pub disabled: bool,
    pub user_groups: Vec<GroupName>,
    pub custom_claims: Vec<Claim>,
}

/// A group of a person.
#[derive(Deserialize)]
pub struct GroupName {
    pub id: String,
    pub name: String,
}

/// A group with everything that `ornis` checks.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    pub custom_claims: Vec<Claim>,
    pub allowed_clients: Vec<Identified>,
}

/// A claim of a group.
#[derive(Deserialize)]
pub struct Claim {
    pub key: String,
    pub value: String,
}

/// Anything that has an identifier.
#[derive(Deserialize)]
pub struct Identified {
    pub id: String,
}

/// A passkey.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Passkey {
    pub id: String,
    pub created_at: String,
}

/// An entry of the log.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub created_at: String,
    #[serde(rename = "userID")]
    pub user_id: String,
}

/// The preview of the tokens of a person.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub access_token: serde_json::Map<String, Value>,
}

/// The answer to a login code that was asked for.
#[derive(Deserialize)]
pub struct Code {
    pub token: String,
}

/// The answer to a request of an access token.
#[derive(Deserialize)]
pub struct Token {
    pub access_token: String,
    pub expires_in: u64,
}

/// The instant `text`, in RFC 3339 and UTC with any fraction of a second.
pub fn moment(text: &str) -> Answered<SystemTime> {
    let whole = text.strip_suffix('Z').ok_or(ProviderError::Unintelligible)?;
    let (seconds, fraction) = whole.split_once('.').unwrap_or((whole, "0"));
    if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ProviderError::Unintelligible);
    }
    let milliseconds: String = fraction.chars().chain("000".chars()).take(3).collect();
    instant::read(&format!("{seconds}.{milliseconds}Z")).ok_or(ProviderError::Unintelligible)
}

fn subject(text: String) -> Answered<Subject> {
    Subject::try_from(text).map_err(|_| ProviderError::Unintelligible)
}

impl User {
    /// The person as the door gives it.
    pub fn account(self) -> Answered<Account> {
        Ok(Account {
            subject: subject(self.id)?,
            user_name: self.username,
            is_deactivated: self.disabled,
            is_provider_administrator: self.is_admin,
            has_own_scopes: self.custom_claims.iter().any(|claim| is_of_scopes(&claim.key)),
            groups: self.user_groups.into_iter().map(|group| group.name).collect(),
        })
    }
}

impl Group {
    /// The group as the door gives it.
    pub fn observed(self) -> ObservedGroup {
        ObservedGroup {
            name: self.name,
            claims: self
                .custom_claims
                .into_iter()
                .map(|claim| (claim.key, claim.value))
                .collect(),
            clients: self.allowed_clients.into_iter().map(|client| client.id).collect(),
        }
    }
}

impl Passkey {
    /// The passkey as the door gives it.
    pub fn observed(self) -> Answered<ObservedPasskey> {
        Ok(ObservedPasskey {
            created: moment(&self.created_at)?,
            identifier: self.id,
        })
    }
}

impl Entry {
    /// The entry, of `kind`, as the door gives it.
    pub fn event(self, kind: EventKind) -> Answered<Event> {
        Ok(Event {
            identifier: self.id,
            kind,
            subject: subject(self.user_id)?,
            instant: moment(&self.created_at)?,
        })
    }
}

impl Preview {
    /// The scopes that the access token carries (ACS-1.8).
    pub fn scopes(&self) -> ObservedScopes {
        match self.access_token.get(SCOPES_CLAIM) {
            None => ObservedScopes::Absent,
            Some(Value::String(scopes)) => ObservedScopes::Text(scopes.clone()),
            Some(_) => ObservedScopes::Other,
        }
    }
}
