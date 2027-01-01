//! "Not wanted" for the outside copy, and its undo (ADM-1.12): the only key that they change.

use crate::problem::ConfigurationError;
use crate::values::OutsideCopy;
use crate::written::{Place, with_key};

const KEY: Place = ("seals", "outside_copy");

/// The file `bytes` whose outside copy is `chosen`; with none it does not have the key. The rest is byte for byte as it was, its
/// comments too.
pub fn with_outside_copy(bytes: &[u8], chosen: Option<OutsideCopy>) -> Result<Vec<u8>, ConfigurationError> {
    with_key(bytes, KEY, chosen.map(OutsideCopy::as_str))
}
