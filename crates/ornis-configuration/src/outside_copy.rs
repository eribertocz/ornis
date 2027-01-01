//! "Not wanted" for the outside copy, and its undo (ADM-1.12): the only key that they change.

use crate::problem::ConfigurationError;
use crate::values::OutsideCopy;
use crate::written::{Place, with_key, with_keys};
use std::path::Path;
use toml_edit::Value;

const KEY: Place = ("seals", "outside_copy");
const FOLDER: Place = ("seals", "folder");

/// The file `bytes` whose outside copy is `chosen`; with none it does not have the key. The rest is byte for byte as it was, its
/// comments too.
pub fn with_outside_copy(bytes: &[u8], chosen: Option<OutsideCopy>) -> Result<Vec<u8>, ConfigurationError> {
    with_key(bytes, KEY, chosen.map(OutsideCopy::as_str))
}

/// The file `bytes` whose outside copy goes to `folder` (BKP-4.2).
pub fn with_seals_folder(bytes: &[u8], folder: &Path) -> Result<Vec<u8>, ConfigurationError> {
    let folder = Value::from(folder.display().to_string());
    let chosen = Value::from(OutsideCopy::Folder.as_str());
    with_keys(bytes, vec![(KEY, Some(chosen)), (FOLDER, Some(folder))])
}
