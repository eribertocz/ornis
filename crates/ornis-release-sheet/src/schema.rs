//! The findings of the schema of the sheet (DLV-5.1, DLV-5.2), each with the rule its failing
//! keyword verifies: an unknown field is DLV-5.2, a placeholder that is not a whole argument
//! DLV-5.6, a version range of another form DLV-5.7, and every other break of the schema
//! DLV-5.1.

use crate::finding::{SheetFinding, SheetRule};
use jsonschema::error::ValidationErrorKind;
use jsonschema::{ValidationError, Validator};
use ornis_findings::JsonPointer;
use serde_json::Value;

/// The keyword of the schema that writes DLV-5.6: `arguments`, whole-argument placeholders.
const ARGUMENTS_PATTERN: &str = "/$defs/arguments/items/pattern";
/// The keyword of the schema that writes DLV-5.7: `range`, the form of a version range.
const RANGE_PATTERN: &str = "/$defs/range/pattern";

/// The tokens of a JSON Pointer written as text.
fn tokens(pointer: &str) -> Vec<String> {
    pointer
        .split('/')
        .skip(1)
        .map(|token| token.replace("~1", "/").replace("~0", "~"))
        .collect()
}

fn pointer(location: &str, member: Option<&str>) -> JsonPointer {
    let mut tokens = tokens(location);
    tokens.extend(member.map(str::to_owned));
    JsonPointer::from_tokens(&tokens)
}

fn rule_of(schema_path: &str) -> SheetRule {
    if schema_path.ends_with(ARGUMENTS_PATTERN) {
        SheetRule::Dlv5_6
    } else if schema_path.ends_with(RANGE_PATTERN) {
        SheetRule::Dlv5_7
    } else {
        SheetRule::Dlv5_1
    }
}

/// Whether a branch of `oneOf` or `anyOf` fails only because the value is of another type than
/// the branch takes, such as the `null` branch of a member that is an object: that branch says
/// nothing about what is wrong.
fn is_other_type(branch: &[ValidationError<'_>], location: &str) -> bool {
    matches!(branch, [only] if only.instance_path().as_str() == location
        && matches!(only.kind(), ValidationErrorKind::Type { .. }))
}

fn collect(error: &ValidationError<'_>, findings: &mut Vec<SheetFinding>) {
    let location = error.instance_path().as_str();
    match error.kind() {
        ValidationErrorKind::AdditionalProperties { unexpected } => {
            for member in unexpected {
                findings.push(SheetFinding::invalid(
                    SheetRule::Dlv5_2,
                    pointer(location, Some(member)),
                ));
            }
        }
        ValidationErrorKind::OneOfNotValid { context } | ValidationErrorKind::AnyOf { context } => {
            let branches: Vec<_> = context
                .iter()
                .filter(|branch| !is_other_type(branch, location))
                .collect();
            if branches.is_empty() {
                findings.push(SheetFinding::invalid(SheetRule::Dlv5_1, pointer(location, None)));
            }
            for error in branches.into_iter().flatten() {
                collect(error, findings);
            }
        }
        _ => {
            let rule = rule_of(error.schema_path().as_str());
            findings.push(SheetFinding::invalid(rule, pointer(location, None)));
        }
    }
}

/// Every finding of the schema for the sheet.
pub(crate) fn findings(validator: &Validator, sheet: &Value) -> Vec<SheetFinding> {
    let mut findings = Vec::new();
    for error in validator.iter_errors(sheet) {
        collect(&error, &mut findings);
    }
    findings
}
