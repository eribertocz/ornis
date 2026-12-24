//! The machine-wide policies of the browsers of Linux, which do not read the store of the system there: the
//! browsers of the Chromium family read every file of a folder, and Firefox one single file.
//!
//! Proved with the real browsers in `tests/browsers.rs` [NET-2.5].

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
/// The policies of Firefox.
pub(crate) const FIREFOX: &str = "/etc/firefox/policies/policies.json";

/// The files of the Chromium family.
pub(crate) fn chromium_files() -> impl Iterator<Item = PathBuf> {
    CHROMIUM
        .into_iter()
        .map(|folder| PathBuf::from(folder).join("ornis.json"))
}

/// The bytes in base 64, as PEM has them: without its first and its last line.
fn base_64(root: Root<'_>) -> String {
    let lines = root.pem.lines().filter(|line| !line.starts_with("-----"));
    lines.map(str::trim).collect()
}

/// The policy of the Chromium family: the root is an authority, within the limits that it states itself.
pub(crate) fn chromium_policy(root: Root<'_>) -> String {
    format!("{}\n", json!({ "CACertificates": [base_64(root)] }))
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

/// The policies `text` of Firefox without the certificate file `file`, or `None` when they do not name it.
pub(crate) fn firefox_without(text: &str, file: &str) -> Option<String> {
    let mut document: Value = serde_json::from_str(text).ok()?;
    let certificates = document.get_mut("policies")?.get_mut("Certificates")?;
    let install = certificates.get_mut("Install")?.as_array_mut()?;
    let before = install.len();
    install.retain(|known| known != file);
    (install.len() < before).then_some(())?;
    let written = serde_json::to_string_pretty(&document).ok()?;
    Some(written + "\n")
}
