//! Lines, commas and values in the text of a TOML file.

use super::edit::{Change, Insertion};
use crate::keys::{Keys, Wanted};
use std::ops::Range;
use toml::Value;
use toml_edit::Key;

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

/// Put `items`, each one line or more, where a line begins, or at the end of the text, whose last line may have no end; after
/// the line `header`, when they are of a table that has none yet.
pub(super) fn insert_lines(text: &str, at: usize, header: Option<String>, items: Vec<String>) -> Change {
    let new_line = new_line(text);
    let before = text.get(..at).unwrap_or_default();
    let is_at_a_line = at <= beginning(text) || before.ends_with('\n');
    let mut lead = if is_at_a_line {
        String::new()
    } else {
        new_line.to_owned()
    };
    if let Some(header) = header {
        lead = lead + &header + new_line;
    }
    Change::Insert(Insertion {
        at,
        lead,
        items,
        separator: new_line,
        trail: new_line,
    })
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

/// Put `items` as the last ones inside the brackets of `outer`, whose last item ends at `last`.
pub(super) fn insert_items(text: &str, outer: &Range<usize>, last: Option<usize>, items: Vec<String>) -> Change {
    let (at, lead, trail) = match last {
        None => (outer.start + 1, " ", " "),
        Some(last) => match comma_after(text, last) {
            Some(comma) => (comma, " ", ""),
            None => (last, ", ", ""),
        },
    };
    Change::Insert(Insertion {
        at,
        lead: lead.to_owned(),
        items,
        separator: ", ",
        trail,
    })
}

/// The bytes of the string at the beginning of `text`, with its quotes.
fn string_length(text: &[u8]) -> usize {
    let quote = text.first().copied().unwrap_or_default();
    let is_long = text.starts_with(&[quote; 3]);
    let mut at = if is_long { 3 } else { 1 };
    while let Some(sign) = text.get(at) {
        if *sign == b'\\' && quote == b'"' {
            at += 2;
        } else if *sign != quote {
            at += 1;
        } else if !is_long {
            return at + 1;
        } else if text.get(at..at + 3) == Some(&[quote; 3]) {
            // As many as two quotes of the content may stand before the three that end it.
            let more = text.iter().skip(at + 3).take(2);
            return at + 3 + more.take_while(|sign| **sign == quote).count();
        } else {
            at += 1;
        }
    }
    text.len()
}

/// Where what separates the items of the brackets that begin at `outer` ends, the last one before `position`: a comma, or the
/// bracket itself. What is inside a string, a comment or other brackets separates nothing.
fn last_separator(text: &str, outer: usize, position: usize) -> usize {
    let mut at = outer + 1;
    let (mut found, mut depth) = (at, 0_usize);
    let bytes = text.as_bytes();
    while at < position {
        let Some(sign) = bytes.get(at) else { break };
        match sign {
            b'#' => {
                at = line_end(text, at);
                continue;
            }
            b'"' | b'\'' => {
                at += string_length(bytes.get(at..).unwrap_or_default());
                continue;
            }
            b'[' | b'{' => depth += 1,
            b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => found = at + 1,
            _ => {}
        }
        at += 1;
    }
    found
}

/// Take the item `item` out of the brackets that begin at `outer`, with one of its commas.
pub(super) fn remove_item(text: &str, outer: usize, item: Range<usize>) -> Change {
    if let Some(comma) = comma_after(text, item.end) {
        return Change::Cut(item.start..comma);
    }
    // Only spaces are between it and the comma before, unless a comment is: then that comma stays, as TOML lets it.
    let separator = last_separator(text, outer, item.start);
    let between = text.get(separator..item.start).unwrap_or_default();
    let is_after_a_comma = text.get(..separator).is_some_and(|before| before.ends_with(','));
    let start = if is_after_a_comma && between.trim().is_empty() {
        separator - 1
    } else {
        item.start
    };
    Change::Cut(start..item.end)
}

/// Where the item begins whose last key begins at `key`: after the bracket or the comma before it.
pub(super) fn item_start(text: &str, outer: usize, key: usize) -> usize {
    next_sign(text, last_separator(text, outer, key))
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
