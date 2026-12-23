//! The rules of DLV-5, DLV-6.8 and DLV-9.6 that the schema cannot express, or expresses only in part,
//! checked on the sheet as JSON so that each finding has its place. A member of another type
//! than the schema gives is left to the schema.

use crate::finding::{SheetFinding, SheetRule};
use crate::parts::Placeholder;
use crate::range::VersionRange;
use ornis_findings::JsonPointer;
use serde_json::Value;

fn at(tokens: &[&str]) -> JsonPointer {
    JsonPointer::from_tokens(tokens)
}

fn elements(value: &Value) -> impl Iterator<Item = (String, &Value)> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, element)| (index.to_string(), element))
}

/// DLV-5.5: exactly one program has the role `main`.
fn one_main_program(sheet: &Value, findings: &mut Vec<SheetFinding>) {
    let Some(programs) = sheet["programs"].as_array() else {
        return;
    };
    let mains = programs.iter().filter(|program| program["role"] == "main").count();
    if mains != 1 {
        findings.push(SheetFinding::invalid(SheetRule::Dlv5_5, at(&["programs"])));
    }
}

/// DLV-5.6: `{` and `}` appear only in a whole-argument placeholder.
fn whole_placeholders(sheet: &Value, findings: &mut Vec<SheetFinding>) {
    let Some(commands) = sheet["commands"].as_object() else {
        return;
    };
    for (command, arguments) in commands {
        for (index, argument) in elements(arguments) {
            let Some(text) = argument.as_str() else { continue };
            if text.contains(['{', '}']) && Placeholder::of_argument(text).is_none() {
                let location = at(&["commands", command, &index]);
                findings.push(SheetFinding::invalid(SheetRule::Dlv5_6, location));
            }
        }
    }
}

fn range(value: &Value, location: &[&str], findings: &mut Vec<SheetFinding>) {
    if let Some(text) = value.as_str()
        && VersionRange::parse(text).is_none()
    {
        findings.push(SheetFinding::invalid(SheetRule::Dlv5_7, at(location)));
    }
}

/// DLV-5.7: every version range is one or more comparators of full versions.
fn version_ranges(sheet: &Value, findings: &mut Vec<SheetFinding>) {
    range(
        &sheet["upgrade"]["reads_state_from"],
        &["upgrade", "reads_state_from"],
        findings,
    );
    for (index, accept) in elements(&sheet["accepts"]) {
        range(&accept["versions"], &["accepts", &index, "versions"], findings);
        for (contract, entry) in elements(&accept["contracts"]) {
            let location = ["accepts", index.as_str(), "contracts", contract.as_str(), "versions"];
            range(&entry["versions"], &location, findings);
        }
    }
}

/// DLV-6.8: each place of `peer_places` is of another module than the one of the sheet.
fn places_of_other_modules(sheet: &Value, findings: &mut Vec<SheetFinding>) {
    let Some(module) = sheet["module"].as_str() else {
        return;
    };
    for (index, place) in elements(&sheet["configuration"]["bindings"]["peer_places"]) {
        if place["module"] == module {
            let location = at(&["configuration", "bindings", "peer_places", &index, "module"]);
            findings.push(SheetFinding::invalid(SheetRule::Dlv6_8, location));
        }
    }
}

/// DLV-9.6: at most one place has no configuration key, and it accepts only `directory`.
fn configuration_directory(sheet: &Value, findings: &mut Vec<SheetFinding>) {
    let without_key: Vec<(String, &Value)> = elements(&sheet["state"])
        .filter(|(_, place)| place.get("configuration_key") == Some(&Value::Null))
        .collect();
    for (index, place) in &without_key {
        if without_key.len() > 1 {
            let location = at(&["state", index, "configuration_key"]);
            findings.push(SheetFinding::invalid(SheetRule::Dlv9_6, location));
        }
        if place["places"] != serde_json::json!(["directory"]) {
            findings.push(SheetFinding::invalid(
                SheetRule::Dlv9_6,
                at(&["state", index, "places"]),
            ));
        }
    }
}

/// Every finding of the rules the schema cannot express.
pub(crate) fn findings(sheet: &Value) -> Vec<SheetFinding> {
    let mut findings = Vec::new();
    one_main_program(sheet, &mut findings);
    whole_placeholders(sheet, &mut findings);
    version_ranges(sheet, &mut findings);
    places_of_other_modules(sheet, &mut findings);
    configuration_directory(sheet, &mut findings);
    findings
}
