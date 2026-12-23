//! The fields that a minor version of C6 adds (DLV-1.3): a sheet that declares an earlier version
//! must not have them (DLV-5.2).

use crate::finding::{SheetFinding, SheetRule};
use ornis_findings::JsonPointer;
use serde_json::Value;

/// The fields that C6 1.1 adds, each by the members that lead to it (DLV-6.8, DLV-10.8).
const FIELDS_OF_1_1: [&[&str]; 4] = [
    &["configuration", "bindings", "issuer_keys", "scope_claim"],
    &["configuration", "bindings", "peer_places"],
    &["configuration", "bindings", "loopback_http"],
    &["backup", "while"],
];

/// Takes a field out of the sheet; tells whether the sheet had it.
fn take(sheet: &mut Value, field: &[&str]) -> bool {
    let Some((name, objects)) = field.split_last() else {
        return false;
    };
    let object = objects
        .iter()
        .try_fold(sheet, |object, member| object.get_mut(member))
        .and_then(Value::as_object_mut);
    object.is_some_and(|object| object.remove(*name).is_some())
}

/// Takes out of a sheet of C6 1.0 the fields that only 1.1 defines, with one finding for each. The
/// rest of the sheet is then checked as if 1.1 did not exist, so that no other finding speaks of
/// a field that 1.0 does not define.
pub(crate) fn take_fields_of_1_1(sheet: &mut Value) -> Vec<SheetFinding> {
    FIELDS_OF_1_1
        .into_iter()
        .filter(|field| take(sheet, field))
        .map(|field| SheetFinding::invalid(SheetRule::Dlv5_2, JsonPointer::from_tokens(field)))
        .collect()
}
