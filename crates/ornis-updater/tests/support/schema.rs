//! A check of the parts of JSON Schema that the contracts between the programs of `ornis` use: the
//! library of schemas is only for the delivery check (TEC-2).

use serde_json::Value;

/// Whether `value` is valid against `schema`. A keyword that this check does not know is a failed test.
pub fn is_valid(schema: &Value, value: &Value) -> bool {
    let members = schema.as_object().expect("a schema is an object");
    members.iter().all(|(keyword, rule)| match keyword.as_str() {
        "$schema" | "title" | "description" => true,
        "const" => value == rule,
        "enum" => rule.as_array().expect("a list").contains(value),
        "type" => match rule {
            Value::Array(types) => types.iter().any(|of| is_of(of, value)),
            of => is_of(of, value),
        },
        "oneOf" => {
            let schemas = rule.as_array().expect("a list");
            schemas.iter().filter(|schema| is_valid(schema, value)).count() == 1
        }
        "items" => value
            .as_array()
            .is_none_or(|items| items.iter().all(|item| is_valid(rule, item))),
        "required" => value.as_object().is_none_or(|object| {
            let names = rule.as_array().expect("a list").iter();
            names
                .map(|name| name.as_str().expect("a name"))
                .all(|name| object.contains_key(name))
        }),
        "properties" => value.as_object().is_none_or(|object| {
            let known = rule.as_object().expect("an object");
            object
                .iter()
                .all(|(name, member)| known.get(name).is_none_or(|schema| is_valid(schema, member)))
        }),
        "additionalProperties" => {
            let known = members.get("properties");
            let is_known = |name: &str| known.is_some_and(|known| known.get(name).is_some());
            // Closed, or a map whose members are all of one schema.
            let is_right = |member: &Value| match rule {
                Value::Bool(open) => {
                    assert!(!open, "only closed objects");
                    false
                }
                schema => is_valid(schema, member),
            };
            value.as_object().is_none_or(|object| {
                let others = object.iter().filter(|(name, _)| !is_known(name));
                others.map(|(_, member)| member).all(is_right)
            })
        }
        "minLength" => value
            .as_str()
            .is_none_or(|text| text.len() as u64 >= rule.as_u64().expect("a number")),
        "maxLength" => value
            .as_str()
            .is_none_or(|text| text.len() as u64 <= rule.as_u64().expect("a number")),
        "minimum" => value
            .as_i64()
            .is_none_or(|number| number >= rule.as_i64().expect("a number")),
        "maximum" => value
            .as_i64()
            .is_none_or(|number| number <= rule.as_i64().expect("a number")),
        "pattern" => value
            .as_str()
            .is_none_or(|text| matches_pattern(rule.as_str().expect("a text"), text)),
        other => unreachable!("the keyword {other} is not known here"),
    })
}

fn is_of(kind: &Value, value: &Value) -> bool {
    match kind.as_str().expect("a type") {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        other => unreachable!("the type {other} is not known here"),
    }
}

/// The forms of pattern in use: an instant in seconds, the identifier of a task, a checksum, a signature, and the value of a challenge.
fn matches_pattern(pattern: &str, text: &str) -> bool {
    let form = match pattern {
        "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$" => Some("dddd-dd-ddTdd:dd:ddZ"),
        "^\\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}:\\d{2}\\.\\d{3}Z$" => Some("dddd-dd-ddTdd:dd:dd.dddZ"),
        "^[a-z][a-z0-9-]*$" => {
            let is_name = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
            return text.starts_with(|first: char| first.is_ascii_lowercase()) && text.bytes().all(is_name);
        }
        _ => None,
    };
    if let Some(form) = form {
        let form = form.bytes();
        let is_it = |(form, byte): (u8, u8)| {
            if form == b'd' {
                byte.is_ascii_digit()
            } else {
                byte == form
            }
        };
        return text.len() == form.len() && form.zip(text.bytes()).all(is_it);
    }
    let (length, is_letter): (usize, fn(u8) -> bool) = match pattern {
        "^[0-9a-f]{32}$" => (32, |byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
        "^[0-9a-f]{64}$" => (64, |byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
        "^[0-9a-f]{128}$" => (128, |byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
        "^[A-Za-z0-9_-]{43}$" => (43, |byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')),
        other => unreachable!("the pattern {other} is not known here"),
    };
    text.len() == length && text.bytes().all(is_letter)
}
