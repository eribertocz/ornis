//! Reading a CycloneDX bill of materials in JSON, specification version 1.5 or later.

use cyclonedx_bom::models::bom::{Bom, SpecVersion};
use serde_json::Value;
use std::str::FromStr;

/// The oldest CycloneDX version DLV-4.5 accepts.
const OLDEST: SpecVersion = SpecVersion::V1_5;

/// Why a bill of materials could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillError {
    /// The file is not JSON, or not a CycloneDX document.
    NotCycloneDx,
    /// The document declares a CycloneDX version older than 1.5, or one this reader does not
    /// know.
    SpecVersion,
    /// The document does not match the CycloneDX version it declares.
    Invalid,
}

/// The bill of materials of these bytes: a JSON CycloneDX document whose `specVersion` is 1.5 or
/// later, read as that version describes it.
pub fn read_bill(bytes: &[u8]) -> Result<Bom, BillError> {
    let document: Value = serde_json::from_slice(bytes).map_err(|_| BillError::NotCycloneDx)?;
    if document.get("bomFormat").and_then(Value::as_str) != Some("CycloneDX") {
        return Err(BillError::NotCycloneDx);
    }
    let declared = document
        .get("specVersion")
        .and_then(Value::as_str)
        .ok_or(BillError::SpecVersion)?;
    let version = SpecVersion::from_str(declared).map_err(|_| BillError::SpecVersion)?;
    if version < OLDEST {
        return Err(BillError::SpecVersion);
    }
    Bom::parse_json_value_with_version(document, version).map_err(|_| BillError::Invalid)
}
