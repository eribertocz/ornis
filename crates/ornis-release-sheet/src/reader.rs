//! Reading a release sheet: bytes, then JSON, then the C6 version it declares, then its schema
//! and the rules the schema cannot express, then the typed sheet (DLV-5.1, DLV-14.3).

use crate::finding::{SheetFinding, SheetRule};
use crate::model::{RawSheet, ReleaseSheet};
use crate::{rules, schema, versions};
use jsonschema::Validator;
use ornis_findings::{DeliveryContract, JsonPointer};
use serde_json::Value;
use std::fmt;

/// The schema of the release sheet for C6 1.x, embedded at build time.
const RELEASE_SHEET_1: &str = include_str!("../../../spec/contracts/schemas/release-sheet-1.schema.json");
/// The byte order mark of UTF-8, which the sheet must not start with (DLV-5.1).
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

/// The embedded schema of the release sheet could not be compiled: a defect of this crate.
#[derive(Debug)]
pub struct SchemaError(String);

impl fmt::Display for SchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the embedded schema of the release sheet does not compile: {}",
            self.0
        )
    }
}

impl std::error::Error for SchemaError {}

/// The embedded schema of the release sheet of a C6 major version, as text.
pub fn schema_for(contract: DeliveryContract) -> &'static str {
    match contract {
        DeliveryContract::V1_0 | DeliveryContract::V1_1 => RELEASE_SHEET_1,
    }
}

/// What the sheet says of its C6 version.
enum Declared {
    /// A version this crate knows.
    Known(DeliveryContract),
    /// A version `MAJOR.MINOR` this crate does not know (DLV-14.3).
    Unknown,
    /// No version of that form: the schema reports it.
    Absent,
}

fn declared(sheet: &Value) -> Declared {
    let Some(text) = sheet.get("delivery_contract").and_then(Value::as_str) else {
        return Declared::Absent;
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if let Some(contract) = DeliveryContract::parse(text) {
        return Declared::Known(contract);
    }
    match text.split_once('.') {
        Some((major, minor)) if digits(major) && digits(minor) => Declared::Unknown,
        _ => Declared::Absent,
    }
}

/// The reader of release sheets, holding the compiled schema of C6 1.x.
pub struct SheetReader {
    version_1: Validator,
}

impl SheetReader {
    /// The reader, with the embedded schemas compiled.
    pub fn new() -> Result<Self, SchemaError> {
        let schema: Value = serde_json::from_str(RELEASE_SHEET_1).map_err(|error| SchemaError(error.to_string()))?;
        let version_1 = jsonschema::validator_for(&schema).map_err(|error| SchemaError(error.to_string()))?;
        Ok(Self { version_1 })
    }

    /// The typed sheet of these bytes, or every finding of the sheet, sorted by location, then
    /// rule. A sheet declaring a C6 version this reader does not know gives only
    /// `ORN_DLV_CONTRACT_UNKNOWN`.
    pub fn read(&self, bytes: &[u8]) -> Result<ReleaseSheet, Vec<SheetFinding>> {
        let whole = || vec![SheetFinding::invalid(SheetRule::Dlv5_1, JsonPointer::root())];
        if bytes.starts_with(BYTE_ORDER_MARK) {
            return Err(whole());
        }
        let text = std::str::from_utf8(bytes).map_err(|_| whole())?;
        let mut sheet: Value = serde_json::from_str(text).map_err(|_| whole())?;
        let contract = match declared(&sheet) {
            Declared::Unknown => return Err(vec![SheetFinding::contract_unknown()]),
            Declared::Known(contract) => contract,
            Declared::Absent => DeliveryContract::V1_0,
        };
        let mut findings = if contract == DeliveryContract::V1_0 {
            versions::take_fields_of_1_1(&mut sheet)
        } else {
            Vec::new()
        };
        findings.extend(schema::findings(&self.version_1, &sheet));
        findings.extend(rules::findings(&sheet));
        findings.sort();
        findings.dedup();
        if !findings.is_empty() {
            return Err(findings);
        }
        let raw: RawSheet = serde_json::from_value(sheet).map_err(|_| whole())?;
        Ok(ReleaseSheet::new(contract, raw))
    }
}
