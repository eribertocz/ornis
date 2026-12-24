//! The machine-wide policies of the browsers of Linux, which do not read the store of the system there: the
//! browsers of the Chromium family read every file of a folder, and Firefox one single file.
//!
//! Proved with the real browsers in `tests/browsers.rs` [NET-2.5].

use crate::pem;
use crate::store::{Root, TrustError};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

/// The folders of the policies of the Chromium family, one for each browser.
const CHROMIUM: [&str; 4] = [
    "/etc/opt/chrome/policies/managed",
    "/etc/chromium/policies/managed",
    "/etc/chromium-browser/policies/managed",
    "/etc/opt/edge/policies/managed",
];
/// The policy of the Chromium family with the authorities that are trusted.
const CERTIFICATES: &str = "CACertificates";
/// The policies of Firefox.
pub(crate) const FIREFOX: &str = "/etc/firefox/policies/policies.json";

/// The files of the Chromium family.
pub(crate) fn chromium_files() -> impl Iterator<Item = PathBuf> {
    CHROMIUM
        .into_iter()
        .map(|folder| PathBuf::from(folder).join("ornis.json"))
}

/// The policy of the Chromium family: the root is an authority, within the limits that it states itself.
pub(crate) fn chromium_policy(root: Root<'_>) -> String {
    format!("{}\n", json!({ CERTIFICATES: [pem::body(root.pem)] }))
}

/// The member `name` of `object`, made with `empty` when it is not there.
fn member<'value>(object: &'value mut Map<String, Value>, name: &str, empty: Value) -> &'value mut Value {
    object.entry(name).or_insert(empty)
}

/// The policies `text` of Firefox with the certificate file `file`, or new ones without `text`. A text that
/// is not a policy file is not touched.
pub(crate) fn firefox_policies(text: Option<&str>, file: &str) -> Result<String, TrustError> {
    let mut document: Value = match text {
        Some(text) => serde_json::from_str(text).map_err(|_| TrustError::Policy)?,
        None => json!({}),
    };
    let object = document.as_object_mut().ok_or(TrustError::Policy)?;
    let policies = member(object, "policies", json!({}))
        .as_object_mut()
        .ok_or(TrustError::Policy)?;
    let certificates = member(policies, "Certificates", json!({}))
        .as_object_mut()
        .ok_or(TrustError::Policy)?;
    let install = member(certificates, "Install", json!([]))
        .as_array_mut()
        .ok_or(TrustError::Policy)?;
    if !install.iter().any(|known| known == file) {
        install.push(json!(file));
    }
    let written = serde_json::to_string_pretty(&document).map_err(|_| TrustError::Policy)?;
    Ok(written + "\n")
}

/// Remove `own` from the list `list` of the policies `text`, which `policies` finds in them. A text that has it in
/// another place, or that cannot be read, is an error: nobody can tell what is of `ornis` there.
fn without(
    text: &str,
    own: &str,
    list: impl Fn(&mut Value) -> Option<&mut Value>,
) -> Result<Option<String>, TrustError> {
    // As it is written inside a text of JSON.
    let written_in = |text: &str| text.contains(own) || text.contains(&own.replace('/', "\\/"));
    if !written_in(text) {
        return Ok(None);
    }
    let mut document: Value = serde_json::from_str(text).map_err(|_| TrustError::Policy)?;
    let known = list(&mut document).and_then(Value::as_array_mut);
    known.ok_or(TrustError::Policy)?.retain(|known| known != own);
    let left = serde_json::to_string_pretty(&document).map_err(|_| TrustError::Policy)?;
    if written_in(&left) {
        return Err(TrustError::Policy);
    }
    Ok(Some(left + "\n"))
}

/// The policies `text` of Firefox without the certificate file `file`, or `None` when they do not name it.
pub(crate) fn firefox_without(text: &str, file: &str) -> Result<Option<String>, TrustError> {
    without(text, file, |document| {
        document
            .get_mut("policies")?
            .get_mut("Certificates")?
            .get_mut("Install")
    })
}

/// The policies `text` of the Chromium family without the certificate `body`, or `None` when it is not there.
pub(crate) fn chromium_without(text: &str, body: &str) -> Result<Option<String>, TrustError> {
    without(text, body, |document| document.get_mut(CERTIFICATES))
}
