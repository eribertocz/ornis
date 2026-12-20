//! The report of the delivery check (DLV-14.5): what was checked and the sorted findings.

use crate::json::JsonWriter;
use crate::{Deliverer, DeliveryContract, Finding, Version};
use std::cmp::Ordering;

/// The report of one check: the deliverer, the version and the C6 version the sheet gives, each
/// absent when the sheet does not give a valid value, and the findings sorted by file, then
/// rule, then location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    module: Option<Deliverer>,
    version: Option<Version>,
    delivery_contract: Option<DeliveryContract>,
    findings: Vec<Finding>,
}

impl Report {
    /// The report of these values; the findings are sorted in the order of DLV-14.5.
    pub fn new(
        module: Option<Deliverer>,
        version: Option<Version>,
        delivery_contract: Option<DeliveryContract>,
        mut findings: Vec<Finding>,
    ) -> Self {
        findings.sort_by(report_order);
        Self {
            module,
            version,
            delivery_contract,
            findings,
        }
    }

    /// The module the sheet gives, or `ornis` for its own release (DLV-14.16).
    pub fn module(&self) -> Option<Deliverer> {
        self.module
    }

    /// The version the sheet gives.
    pub fn version(&self) -> Option<&Version> {
        self.version.as_ref()
    }

    /// The C6 version the sheet declares.
    pub fn delivery_contract(&self) -> Option<DeliveryContract> {
        self.delivery_contract
    }

    /// The findings, in the order of DLV-14.5.
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// The report as the text of `spec/contracts/schemas/delivery-report-1.schema.json`: UTF-8,
    /// keys in the order of the schema, two-space indentation, non-ASCII characters not
    /// escaped and one final newline. The same report gives the same bytes on every platform
    /// (DLV-14.6).
    pub fn to_json(&self) -> String {
        let mut writer = JsonWriter::new();
        writer.begin_object();
        writer.key("module");
        writer.optional_string(self.module.map(Deliverer::as_str));
        writer.key("version");
        writer.optional_string(self.version.as_ref().map(Version::as_str));
        writer.key("delivery_contract");
        writer.optional_string(self.delivery_contract.map(DeliveryContract::as_str));
        writer.key("findings");
        writer.begin_array();
        for finding in &self.findings {
            write_finding(&mut writer, finding);
        }
        writer.end_array();
        writer.end_object();
        writer.finish()
    }
}

fn write_finding(writer: &mut JsonWriter, finding: &Finding) {
    writer.begin_object();
    writer.key("code");
    writer.string(finding.code().as_str());
    writer.key("rule");
    writer.string(finding.rule().as_str());
    writer.key("file");
    writer.string(finding.file());
    if let Some(location) = finding.location() {
        writer.key("location");
        writer.string(location.as_str());
    }
    writer.end_object();
}

/// File, then rule, then location, each by the bytes of its UTF-8 text; no location first.
fn report_order(left: &Finding, right: &Finding) -> Ordering {
    left.file()
        .as_bytes()
        .cmp(right.file().as_bytes())
        .then_with(|| left.rule().as_str().as_bytes().cmp(right.rule().as_str().as_bytes()))
        .then_with(|| {
            let left_location = left.location().map(|pointer| pointer.as_str().as_bytes());
            let right_location = right.location().map(|pointer| pointer.as_str().as_bytes());
            left_location.cmp(&right_location)
        })
}
