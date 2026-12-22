//! The calls of the administration interface (PRT-3.2 to PRT-3.4), as the pinned file writes
//! them, with the static administration key, and their `{…}` placeholders filled from the answers
//! of the calls before.

use crate::connection::CandidateApi;
use crate::http::Request;
use crate::pins::{Call, Pin};
use crate::placeholders::fill;
use crate::secrets::AdministrationKey;
use serde_json::Value;
use std::collections::BTreeMap;

/// The values of the placeholders, such as `installation` and `user_id`.
pub type Values = BTreeMap<String, String>;

/// Why a call failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallError {
    /// The pinned file has no such call.
    Unknown(String),
    /// The candidate did not answer, or answered with an error.
    Refused(String),
    /// The candidate has not what the call names: it answered `404`.
    Missing(String),
    /// The answer lacks a field the call names.
    Answer(String),
}

/// `value` with the placeholders of every string filled.
pub fn fill_value(value: &Value, values: &Values) -> Value {
    match value {
        Value::String(text) => Value::String(fill(text, |name| values.get(name).cloned())),
        Value::Array(items) => Value::Array(items.iter().map(|item| fill_value(item, values)).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, item)| (name.clone(), fill_value(item, values)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The request of `call`, every placeholder filled.
pub fn call_request(call: &Call, key_header: &str, key: &AdministrationKey, values: &Values) -> Request {
    let mut request = Request {
        method: call.method.clone(),
        target: fill(&call.path, |name| values.get(name).cloned()),
        ..Request::default()
    }
    .header(key_header, key.expose())
    .header("accept", "application/json");
    if let Some(body) = &call.body {
        let content_type = call.content_type.as_deref().unwrap_or("application/json");
        request = request.header("content-type", content_type);
        request.body = fill_value(body, values).to_string().into_bytes();
    }
    request
}

/// The text of a field of an answer.
fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// Read the placeholders the answer of `call` fills, each the last placeholder its text names. A
/// field `<list>[]` names the entry of the list whose `username` is `{username}` exactly; its
/// `id` fills the placeholder.
pub fn read_answer(call: &Call, answer: &Value, values: &mut Values) -> Result<(), CallError> {
    for (field, placeholder) in &call.answer {
        let found = if let Some(list) = field.strip_suffix("[]") {
            let wanted = values.get("username").cloned().unwrap_or_default();
            answer[list]
                .as_array()
                .and_then(|entries| {
                    entries
                        .iter()
                        .find(|entry| entry["username"].as_str() == Some(wanted.as_str()))
                })
                .and_then(|entry| text_of(&entry["id"]))
        } else {
            text_of(&answer[field.as_str()])
        };
        let name = placeholder
            .rsplit_once('{')
            .and_then(|(_, rest)| rest.split_once('}'))
            .map(|(name, _)| name.to_owned());
        match (found, name) {
            (Some(found), Some(name)) => {
                values.insert(name, found);
            }
            _ => return Err(CallError::Answer(field.clone())),
        }
    }
    Ok(())
}

/// The administration interface of one candidate.
pub struct Administration<'a> {
    /// The pin of the candidate.
    pub pin: &'a Pin,
    /// The connection to the candidate.
    pub api: &'a dyn CandidateApi,
    /// The static administration key.
    pub key: &'a AdministrationKey,
}

impl Administration<'_> {
    /// Make the call `name`, filling `values` from its answer.
    pub fn call(&self, name: &str, values: &mut Values) -> Result<(), CallError> {
        let administration = self
            .pin
            .administration
            .as_ref()
            .ok_or_else(|| CallError::Unknown(name.to_owned()))?;
        let call = self.pin.call(name).ok_or_else(|| CallError::Unknown(name.to_owned()))?;
        let request = call_request(call, &administration.key_header, self.key, values);
        let answer = self
            .api
            .send(&request)
            .map_err(|_| CallError::Refused(name.to_owned()))?;
        if answer.status == 404 {
            return Err(CallError::Missing(name.to_owned()));
        }
        if !(200..300).contains(&answer.status) {
            return Err(CallError::Refused(name.to_owned()));
        }
        if call.answer.is_empty() {
            return Ok(());
        }
        let parsed: Value = serde_json::from_slice(&answer.body).map_err(|_| CallError::Answer(name.to_owned()))?;
        read_answer(call, &parsed, values)
    }

    /// The link of the call `name` (`one_time_link`), every placeholder filled.
    pub fn link(&self, name: &str, values: &Values) -> Option<String> {
        let link = self.pin.call(name)?.link.as_ref()?;
        Some(fill(link, |placeholder| values.get(placeholder).cloned()))
    }
}
