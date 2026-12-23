//! The release sheet of the release (DLV-5.1 to DLV-5.3, DLV-14.3): read with
//! `ornis-release-sheet`, the values the report repeats, and the agreement of its module,
//! version and tag with the name of the sheet.

use ornis_findings::{Code, Deliverer, DeliveryContract, Finding, JsonPointer, ReleaseFileName, Rule, Version};
use ornis_release_sheet::{ReleaseSheet, SheetFinding, SheetReader, SheetRule};
use serde_json::Value;

/// The values of the sheet the report repeats, each `None` when the sheet does not give a
/// valid value (DLV-14.5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Header {
    /// `module`: a module, or `ornis` (DLV-14.16).
    pub module: Option<Deliverer>,
    /// `version`.
    pub version: Option<Version>,
    /// `delivery_contract`, when this check knows it.
    pub delivery_contract: Option<DeliveryContract>,
}

/// What reading the sheet gave.
pub(crate) enum SheetState {
    /// A valid sheet.
    Valid(Box<ReleaseSheet>),
    /// A sheet that breaks a rule of DLV-5: its findings, and the C6 version its rules are
    /// checked for: the one it declares, or 1.0 when it declares none.
    Invalid(Vec<Finding>, DeliveryContract),
    /// A sheet that declares a C6 version the check does not know: nothing else is checked
    /// (DLV-14.3).
    ContractUnknown(Finding),
}

/// The values of the sheet the report repeats, from its JSON text as far as it is one.
pub(crate) fn header(bytes: &[u8]) -> Header {
    let Ok(sheet) = serde_json::from_slice::<Value>(bytes) else {
        return Header::default();
    };
    let text = |key: &str| sheet.get(key).and_then(Value::as_str);
    Header {
        module: text("module").and_then(Deliverer::parse),
        version: text("version").and_then(Version::parse),
        delivery_contract: text("delivery_contract").and_then(DeliveryContract::parse),
    }
}

/// The rule of a finding of the sheet.
fn rule(rule: SheetRule) -> Rule {
    match rule {
        SheetRule::Dlv5_1 => Rule::DLV_5_1,
        SheetRule::Dlv5_2 => Rule::DLV_5_2,
        SheetRule::Dlv5_5 => Rule::DLV_5_5,
        SheetRule::Dlv5_6 => Rule::DLV_5_6,
        SheetRule::Dlv5_7 => Rule::DLV_5_7,
        SheetRule::Dlv6_8 => Rule::DLV_6_8,
        SheetRule::Dlv9_6 => Rule::DLV_9_6,
        SheetRule::Dlv14_3 => Rule::DLV_14_3,
    }
}

/// The finding of the report for a finding of the sheet, at its location in the sheet.
fn finding(sheet: &ReleaseFileName, found: &SheetFinding) -> Finding {
    Finding::at(
        found.code(),
        rule(found.rule()),
        sheet.clone(),
        found.location().clone(),
    )
}

/// Reads the sheet with the reader.
pub(crate) fn read(reader: &SheetReader, name: &ReleaseFileName, bytes: &[u8]) -> SheetState {
    match reader.read(bytes) {
        Ok(sheet) => SheetState::Valid(Box::new(sheet)),
        Err(found) => {
            if let Some(unknown) = found.iter().find(|found| found.code() == Code::ContractUnknown) {
                return SheetState::ContractUnknown(finding(name, unknown));
            }
            let findings = found.iter().map(|found| finding(name, found)).collect();
            let declared = header(bytes).delivery_contract;
            SheetState::Invalid(findings, declared.unwrap_or(DeliveryContract::V1_0))
        }
    }
}

/// `ORN_DLV_VERSION_MISMATCH` (DLV-5.3) at `/module`, `/version` and `/source/tag` of a valid
/// sheet whose module, version or tag `v<version>` is not that of the name of the sheet.
pub(crate) fn mismatch_findings(
    name: &ReleaseFileName,
    sheet: &ReleaseSheet,
    module: Deliverer,
    version: &Version,
) -> Vec<Finding> {
    let tag = format!("v{}", version.as_str());
    let disagreements: [(bool, &[&str]); 3] = [
        (sheet.module() != module, &["module"]),
        (sheet.version() != version, &["version"]),
        (sheet.source().tag.as_str() != tag, &["source", "tag"]),
    ];
    disagreements
        .into_iter()
        .filter(|(disagrees, _)| *disagrees)
        .map(|(_, tokens)| {
            Finding::at(
                Code::VersionMismatch,
                Rule::DLV_5_3,
                name.clone(),
                JsonPointer::from_tokens(tokens),
            )
        })
        .collect()
}
