//! Lines, commas and values in the text of a TOML file.

use crate::keys::{Keys, Wanted};
use std::ops::Range;
use toml::Value;
use toml_edit::Key;

/// A part of the text and what takes its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Change {
    pub range: Range<usize>,
    pub text: String,
}

/// The mark that some programs of Windows write at the beginning of a text.
pub(super) const MARK: &str = "\u{feff}";

/// Where the first line begins.
pub(super) fn beginning(text: &str) -> usize {
    if text.starts_with(MARK) { MARK.len() } else { 0 }
}

/// Where the line of `position` begins.
pub(super) fn line_start(text: &str, position: usize) -> usize {
    let before = text.get(..position).unwrap_or_default();
    before.rfind('\n').map_or(beginning(text), |end| end + 1)
}

/// Where the line after that of `position` begins.
pub(super) fn line_end(text: &str, position: usize) -> usize {
    let after = text.get(position..).unwrap_or_default();
    after.find('\n').map_or(text.len(), |end| position + end + 1)
}

/// How the lines of `text` end.
fn new_line(text: &str) -> &'static str {
    let first = text.find('\n').and_then(|end| text.get(..end));
    if first.is_some_and(|line| line.ends_with('\r')) {
        "\r\n"
    } else {
        "\n"
    }
}

/// Put `lines` where a line begins, or at the end of the text, whose last line may have no end.
pub(super) fn insert_lines(text: &str, position: usize, lines: &[String]) -> Change {
    let new_line = new_line(text);
    let before = text.get(..position).unwrap_or_default();
    let is_at_a_line = position <= beginning(text) || before.ends_with('\n');
    let mut inserted = if is_at_a_line {
        String::new()
    } else {
        new_line.to_owned()
    };
    for line in lines {
        inserted.push_str(line);
        inserted.push_str(new_line);
    }
    Change {
        range: position..position,
        text: inserted,
    }
}

/// Where what is neither a space, a new line nor a comment begins, from `position` on.
fn next_sign(text: &str, mut position: usize) -> usize {
    loop {
        let after = text.get(position..).unwrap_or_default();
        let sign = after.trim_start_matches([' ', '\t', '\r', '\n']);
        position += after.len() - sign.len();
        if !sign.starts_with('#') {
            return position;
        }
        position = line_end(text, position);
    }
}

/// Where the comma after `position` ends, when the next sign is one.
fn comma_after(text: &str, position: usize) -> Option<usize> {
    let sign = next_sign(text, position);
    text.get(sign..)?.starts_with(',').then_some(sign + 1)
}

/// Put `item` as the last one inside the brackets of `outer`, whose last item ends at `last`.
pub(super) fn insert_item(text: &str, outer: &Range<usize>, last: Option<usize>, item: &str) -> Change {
    let (position, text) = match last {
        None => (outer.start + 1, format!(" {item} ")),
        Some(last) => match comma_after(text, last) {
            Some(comma) => (comma, format!(" {item}")),
            None => (last, format!(", {item}")),
        },
    };
    Change {
        range: position..position,
        text,
    }
}

/// Take the item `item` out of the brackets that begin at `outer`, with one of its commas.
pub(super) fn remove_item(text: &str, outer: usize, item: Range<usize>) -> Change {
    let range = match comma_after(text, item.end) {
        Some(comma) => item.start..comma,
        None => {
            // Only spaces are between it and the comma before, unless a comment is: then that comma stays, as TOML lets it.
            let before = text.get(outer..item.start).unwrap_or_default().trim_end();
            let start = if before.ends_with(',') {
                outer + before.len() - 1
            } else {
                item.start
            };
            start..item.end
        }
    };
    Change {
        range,
        text: String::new(),
    }
}

/// Where the item begins whose last key begins at `key`: after the bracket or the comma before it.
pub(super) fn item_start(text: &str, outer: usize, key: usize) -> usize {
    let before = text.get(outer..key).unwrap_or_default();
    let start = before.rfind(['{', ',']).map_or(outer, |sign| outer + sign + 1);
    next_sign(text, start)
}

/// The dotted key of `parts`.
pub(super) fn dotted(parts: &[&str]) -> String {
    let parts = parts.iter().map(|part| Key::new(*part).to_string());
    parts.collect::<Vec<_>>().join(".")
}

fn list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(", "))
}

fn table(items: impl Iterator<Item = String>) -> String {
    let items: Vec<_> = items.collect();
    if items.is_empty() {
        "{}".to_owned()
    } else {
        format!("{{ {} }}", items.join(", "))
    }
}

/// `value` in one line.
pub(super) fn of_value(value: &Value) -> String {
    match value {
        Value::Array(values) => list(values.iter().map(of_value)),
        Value::Table(members) => {
            let members = members.iter();
            table(members.map(|(key, value)| format!("{} = {}", dotted(&[key.as_str()]), of_value(value))))
        }
        // Whatever it holds, what TOML writes of it may stand inside braces.
        other => other.to_string(),
    }
}

/// `keys` as one table in one line.
pub(super) fn of_keys(keys: &Keys) -> String {
    table(
        keys.iter()
            .map(|(path, wanted)| format!("{} = {}", dotted(&path), of(wanted))),
    )
}

/// `wanted` in one line.
pub(super) fn of(wanted: &Wanted) -> String {
    match wanted {
        Wanted::Whole(value) => of_value(value),
        Wanted::Entries(entries) => list(entries.iter().map(of_keys)),
    }
}
