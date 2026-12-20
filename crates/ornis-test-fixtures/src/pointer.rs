//! Changes of a JSON value at a JSON Pointer (RFC 6901), for the changes of the sheet.

use crate::error::FixtureError;
use serde_json::Value;

fn unescape(token: &str) -> String {
    token.replace("~1", "/").replace("~0", "~")
}

fn split(pointer: &str) -> Result<(&str, String), FixtureError> {
    let (parent, last) = pointer
        .rsplit_once('/')
        .ok_or_else(|| FixtureError::Pointer(pointer.to_owned()))?;
    Ok((parent, unescape(last)))
}

/// Sets the value at the pointer: a member of an object is added or replaced, an element of an
/// array is replaced, and `-` adds one at the end of an array.
pub(crate) fn set(document: &mut Value, pointer: &str, value: Value) -> Result<(), FixtureError> {
    let missing = || FixtureError::Pointer(pointer.to_owned());
    let (parent, last) = split(pointer)?;
    match document.pointer_mut(parent).ok_or_else(missing)? {
        Value::Object(members) => {
            members.insert(last, value);
        }
        Value::Array(elements) if last == "-" => elements.push(value),
        Value::Array(elements) => {
            let index: usize = last.parse().map_err(|_| missing())?;
            *elements.get_mut(index).ok_or_else(missing)? = value;
        }
        _ => return Err(missing()),
    }
    Ok(())
}

/// Removes the value at the pointer.
pub(crate) fn remove(document: &mut Value, pointer: &str) -> Result<(), FixtureError> {
    let missing = || FixtureError::Pointer(pointer.to_owned());
    let (parent, last) = split(pointer)?;
    let removed = match document.pointer_mut(parent).ok_or_else(missing)? {
        Value::Object(members) => members.remove(&last).is_some(),
        Value::Array(elements) => match last.parse::<usize>() {
            Ok(index) if index < elements.len() => {
                elements.remove(index);
                true
            }
            _ => false,
        },
        _ => false,
    };
    if removed { Ok(()) } else { Err(missing()) }
}
