//! Reading the values of other crates from the sheet. Each is reached only after the schema and
//! the rules have passed, so a value that does not read is a defect of this crate, reported as
//! an invalid sheet.

use crate::range::VersionRange;
use ornis_findings::{Deliverer, Module, Version};
use ornis_release_files::{Platform, ProgramName, Sha256};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

fn parsed<'de, D: Deserializer<'de>, T>(deserializer: D, parse: impl FnOnce(&str) -> Option<T>) -> Result<T, D::Error> {
    let text = String::deserialize(deserializer)?;
    parse(&text).ok_or_else(|| D::Error::custom(format!("an invalid value: {text}")))
}

fn module_of(text: &str) -> Option<Module> {
    Module::ALL.into_iter().find(|module| module.as_str() == text)
}

pub(crate) fn module<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Module, D::Error> {
    parsed(deserializer, module_of)
}

/// The top-level `module`: a module, or `ornis` for its own release (DLV-14.16).
pub(crate) fn deliverer<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Deliverer, D::Error> {
    parsed(deserializer, Deliverer::parse)
}

pub(crate) fn version<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Version, D::Error> {
    parsed(deserializer, Version::parse)
}

pub(crate) fn range<'de, D: Deserializer<'de>>(deserializer: D) -> Result<VersionRange, D::Error> {
    parsed(deserializer, VersionRange::parse)
}

pub(crate) fn platform<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Platform, D::Error> {
    parsed(deserializer, Platform::parse)
}

pub(crate) fn sha256<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Sha256, D::Error> {
    parsed(deserializer, Sha256::from_lower_hex)
}

pub(crate) fn program_name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ProgramName, D::Error> {
    parsed(deserializer, ProgramName::parse)
}

pub(crate) fn platforms<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Platform>, D::Error> {
    let texts = Vec::<String>::deserialize(deserializer)?;
    texts
        .iter()
        .map(|text| Platform::parse(text).ok_or_else(|| D::Error::custom(format!("not a platform: {text}"))))
        .collect()
}

/// `configuration.bindings.peers`: module name → key, in the order of the module names.
pub(crate) fn peers<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<crate::Peer>, D::Error> {
    let members = BTreeMap::<String, crate::ConfigurationKey>::deserialize(deserializer)?;
    members
        .into_iter()
        .map(|(name, key)| {
            let module = module_of(&name).ok_or_else(|| D::Error::custom(format!("not a module: {name}")))?;
            Ok(crate::Peer { module, key })
        })
        .collect()
}
