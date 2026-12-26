//! The next part of the text that has to change so that every key has its value.

use super::place::{Holder, Place, end_of_all, end_of_lines, headers, last_value, lines_of};
use super::text::{
    Change, dotted, insert_item, insert_lines, item_start, line_end, line_start, of, of_keys, remove_item,
};
use crate::keys::{ENTRY, Keys, Wanted};
use toml::Value as Plain;
use toml_edit::{Array, ArrayOfTables, Item, Table, Value};

/// The next change of `text`, whose content is `root`, or `None` when all of `keys` have their values.
pub(super) fn next(text: &str, root: &Table, keys: &Keys) -> Option<Change> {
    in_table(text, &Place::root(root), keys)
}

/// The next change in the table of `place`, that has `keys` and maybe others.
fn in_table(text: &str, place: &Place<'_>, keys: &Keys) -> Option<Change> {
    keys.iter()
        .find_map(|(path, wanted)| of_key(text, place, &path, wanted))
}

/// The next change so that the key `path` of `place` has `wanted`.
fn of_key(text: &str, place: &Place<'_>, path: &[&str], wanted: &Wanted) -> Option<Change> {
    let (first, rest) = path.split_first()?;
    let Some((key, item)) = place.table.get_key_value(first) else {
        return Some(insert(text, place, path, wanted));
    };
    if rest.is_empty() {
        return of_item(text, place, (key.get(), item), wanted);
    }
    match place.inner(key.get(), item) {
        Some(inner) => of_key(text, &inner, rest, wanted),
        // The module put something else there.
        None => Some(remove(text, place, key.get(), item)),
    }
}

/// The next change so that `item`, which is there, is `wanted`.
fn of_item<'file>(
    text: &str,
    place: &Place<'file>,
    (key, item): (&'file str, &'file Item),
    wanted: &Wanted,
) -> Option<Change> {
    match (wanted, item) {
        (Wanted::Whole(Plain::Table(members)), _) => match place.inner(key, item) {
            Some(inner) => of_members(text, &inner, members),
            None => Some(replace(text, place, (key, item), wanted)),
        },
        (Wanted::Whole(value), Item::Value(found)) if is_same(found, value) => None,
        (Wanted::Entries(entries), Item::ArrayOfTables(list)) => {
            let name = [&place.name[..], &[key]].concat();
            of_headers(text, (name, list), entries)
        }
        (Wanted::Entries(entries), Item::Value(Value::Array(list))) => of_list(text, list, entries),
        _ => Some(replace(text, place, (key, item), wanted)),
    }
}

/// The next change so that the table of `place` has `members` and no other.
fn of_members(text: &str, place: &Place<'_>, members: &toml::Table) -> Option<Change> {
    let mut wanted = members.iter();
    let missing = wanted.find_map(|(key, value)| of_key(text, place, &[key], &Wanted::Whole(value.clone())));
    missing.or_else(|| {
        let (key, item) = place.table.iter().find(|(key, _)| !members.contains_key(*key))?;
        Some(remove(text, place, key, item))
    })
}

/// The entry of `entries` that `table` is, by its identifier, when no other of `seen` was it before.
fn entry_of<'keys>(
    table: &dyn toml_edit::TableLike,
    entries: &'keys [Keys],
    seen: &mut Vec<&'keys str>,
) -> Option<&'keys Keys> {
    let identifier = table.get(ENTRY)?.as_str()?;
    let entry = entries.iter().find(|entry| entry.identifier() == Some(identifier))?;
    let identifier = entry.identifier()?;
    let is_new = !seen.contains(&identifier);
    seen.push(identifier);
    is_new.then_some(entry)
}

/// The first of `entries` that is not in `seen`.
fn missing<'keys>(entries: &'keys [Keys], seen: &[&str]) -> Option<&'keys Keys> {
    let is_missing = |entry: &&Keys| entry.identifier().is_none_or(|identifier| !seen.contains(&identifier));
    entries.iter().find(is_missing)
}

/// The next change so that the tables with a header `[[name]]` are `entries` and no other.
fn of_headers(text: &str, (name, list): (Vec<&str>, &ArrayOfTables), entries: &[Keys]) -> Option<Change> {
    let mut seen = Vec::new();
    for table in list.iter() {
        let change = match entry_of(table, entries, &mut seen) {
            Some(entry) => in_table(text, &Place::entry(name.clone(), Holder::Lines(table)), entry),
            None => Some(remove_table(text, table)),
        };
        if change.is_some() {
            return change;
        }
    }
    let entry = missing(entries, &seen)?;
    let keys = entry
        .iter()
        .map(|(path, wanted)| format!("{} = {}", dotted(&path), of(wanted)));
    let lines: Vec<_> = std::iter::once(format!("[[{}]]", dotted(&name))).chain(keys).collect();
    Some(insert_lines(text, end_of_all(text, list.iter()), &lines))
}

/// The next change so that the tables in the brackets of `list` are `entries` and no other.
fn of_list(text: &str, list: &Array, entries: &[Keys]) -> Option<Change> {
    let outer = list.span()?;
    let mut seen = Vec::new();
    for value in list.iter() {
        let table = value.as_inline_table();
        let entry = table.and_then(|table| Some((table, entry_of(table, entries, &mut seen)?)));
        let change = match entry {
            Some((table, entry)) => in_table(text, &Place::entry(Vec::new(), Holder::Braces(table)), entry),
            None => Some(remove_item(text, outer.start, value.span()?)),
        };
        if change.is_some() {
            return change;
        }
    }
    let last = list.iter().last().and_then(Value::span).map(|span| span.end);
    Some(insert_item(text, &outer, last, &of_keys(missing(entries, &seen)?)))
}

/// Whether `found` is `value`, however it is written.
fn is_same(found: &Value, value: &Plain) -> bool {
    match (found, value) {
        (Value::String(found), Plain::String(value)) => found.value() == value,
        (Value::Integer(found), Plain::Integer(value)) => found.value() == value,
        (Value::Boolean(found), Plain::Boolean(value)) => found.value() == value,
        (Value::Array(found), Plain::Array(values)) => {
            found.len() == values.len() && found.iter().zip(values).all(|(found, value)| is_same(found, value))
        }
        _ => false,
    }
}

/// Add the key `path` to the table of `place`.
fn insert(text: &str, place: &Place<'_>, path: &[&str], wanted: &Wanted) -> Change {
    let item = format!("{} = {}", dotted(&[&place.under[..], path].concat()), of(wanted));
    match place.holder {
        Holder::Lines(table) => insert_lines(text, end_of_lines(text, table), &[item]),
        Holder::Braces(table) => {
            let outer = table.span().unwrap_or_default();
            insert_item(text, &outer, last_value(table), &item)
        }
        Holder::Nothing(table) => {
            let end = end_of_all(text, std::iter::once(table));
            insert_lines(text, end, &[format!("[{}]", dotted(&place.name)), item])
        }
    }
}

/// Give the key `key` its value where it is; one that is no single value goes first.
fn replace(text: &str, place: &Place<'_>, (key, item): (&str, &Item), wanted: &Wanted) -> Change {
    let value = item.as_value();
    let value = value.filter(|value| !value.as_inline_table().is_some_and(toml_edit::InlineTable::is_dotted));
    match value.and_then(Value::span) {
        Some(range) => Change {
            range,
            text: of(wanted),
        },
        None => remove(text, place, key, item),
    }
}

/// Take away the key `key` of `place`, or one part of it when it is written in several.
fn remove(text: &str, place: &Place<'_>, key: &str, item: &Item) -> Change {
    let is_dotted = match item {
        Item::Table(table) => table.is_dotted(),
        Item::Value(Value::InlineTable(table)) => table.is_dotted(),
        _ => false,
    };
    if is_dotted && let Some((key, _)) = place.table.get_key_value(key) {
        let inner = place.inner(key.get(), item);
        let first = inner.and_then(|inner| Some((inner.table.iter().next()?, inner)));
        return first.map_or_else(impossible, |((key, item), inner)| remove(text, &inner, key, item));
    }
    match item {
        Item::Table(table) => remove_table(text, table),
        Item::ArrayOfTables(list) => {
            let last = list.iter().last();
            last.map_or_else(impossible, |table| remove_table(text, table))
        }
        Item::Value(value) => remove_value(text, place, key, value).unwrap_or_else(impossible),
        Item::None => impossible(),
    }
}

/// Take away the key `key` of `place` with its value: its lines, or its part of the braces.
fn remove_value(text: &str, place: &Place<'_>, key: &str, value: &Value) -> Option<Change> {
    let (key, value) = (place.table.get_key_value(key)?.0.span()?, value.span()?);
    Some(match place.holder {
        Holder::Lines(_) | Holder::Nothing(_) => Change {
            range: line_start(text, key.start)..line_end(text, value.end),
            text: String::new(),
        },
        Holder::Braces(table) => {
            let outer = table.span()?.start;
            let start = if place.under.is_empty() {
                key.start
            } else {
                item_start(text, outer, key.start)
            };
            remove_item(text, outer, start..value.end)
        }
    })
}

/// Take away the lines of `table`, those of the tables inside it first.
fn remove_table(text: &str, table: &Table) -> Change {
    let mut found = Vec::new();
    headers(table, &mut found);
    let lines = found.last().and_then(|table| lines_of(text, table));
    lines.map_or_else(impossible, |range| Change {
        range,
        text: String::new(),
    })
}

/// A change of no text, for a form that no file has: nothing is written.
const fn impossible() -> Change {
    Change {
        range: usize::MAX..usize::MAX,
        text: String::new(),
    }
}
