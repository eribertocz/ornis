//! The rules of DLV-4.5 on a bill of materials that was read.

use crate::reader::read_bill;
use cyclonedx_bom::models::component::{Component, Components};
use cyclonedx_bom::models::license::{LicenseChoice, LicenseIdentifier, Licenses};
use ornis_findings::{Code, Finding, JsonPointer, ReleaseFileName, Rule};
use ornis_release_files::ProgramName;

/// A component of the bill and the JSON Pointer of its place, such as `/components/2`.
struct Placed<'a> {
    tokens: Vec<String>,
    component: &'a Component,
}

/// Every component of `components`, the nested ones included, in document order.
fn placed<'a>(components: Option<&'a Components>, prefix: &[String], into: &mut Vec<Placed<'a>>) {
    let Some(components) = components else {
        return;
    };
    for (index, component) in components.0.iter().enumerate() {
        let mut tokens = prefix.to_vec();
        tokens.extend(["components".to_owned(), index.to_string()]);
        into.push(Placed {
            tokens: tokens.clone(),
            component,
        });
        placed(component.components.as_ref(), &tokens, into);
    }
}

/// Whether a licence is an SPDX expression: an `expression`, or the `id` of a licence, which is
/// an SPDX licence identifier and so an expression of its own. A licence `name` is free text.
fn is_spdx(choice: &LicenseChoice) -> bool {
    let text = match choice {
        LicenseChoice::Expression(expression) => expression.to_string(),
        LicenseChoice::License(license) => match &license.license_identifier {
            LicenseIdentifier::SpdxId(identifier) => identifier.to_string(),
            LicenseIdentifier::Name(_) => return false,
        },
    };
    spdx::Expression::parse(&text).is_ok()
}

fn has_licence(licenses: Option<&Licenses>) -> bool {
    licenses.is_some_and(|licenses| !licenses.0.is_empty() && licenses.0.iter().all(is_spdx))
}

/// Whether a component gives its name, its version and its licence as an SPDX expression.
fn is_complete(component: &Component) -> bool {
    let named = !component.name.trim().is_empty();
    let versioned = component
        .version
        .as_ref()
        .is_some_and(|version| !version.trim().is_empty());
    named && versioned && has_licence(component.licenses.as_ref())
}

/// `ORN_DLV_BOM_INVALID` (DLV-4.5) for a bill of materials: once for the file when it is not a
/// CycloneDX document of version 1.5 or later, or when a program of the archive is not one of
/// its components; and at the place of every component without its name, its version or a
/// licence as an SPDX expression. A bill that meets DLV-4.5 has no finding.
pub fn bill_findings(file: &ReleaseFileName, bytes: &[u8], programs: &[ProgramName]) -> Vec<Finding> {
    let whole = || Finding::new(Code::BomInvalid, Rule::DLV_4_5, file.clone());
    let Ok(bill) = read_bill(bytes) else {
        return vec![whole()];
    };
    let mut components = Vec::new();
    placed(bill.components.as_ref(), &[], &mut components);
    let mut findings: Vec<Finding> = components
        .iter()
        .filter(|placed| !is_complete(placed.component))
        .map(|placed| {
            let location = JsonPointer::from_tokens(&placed.tokens);
            Finding::at(Code::BomInvalid, Rule::DLV_4_5, file.clone(), location)
        })
        .collect();
    let described = |program: &ProgramName| {
        components
            .iter()
            .any(|placed| &*placed.component.name == program.as_str())
    };
    if !programs.iter().all(described) {
        findings.push(whole());
    }
    findings
}
