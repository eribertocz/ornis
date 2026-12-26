//! The parts of the text that have to change so that every key has its value.

use super::edit::{Change, Changes};
use super::place::{Holder, Place, end_of_all, end_of_lines, headers, last_value, lines_of};
use super::text::{dotted, insert_items, insert_lines, item_start, line_end, line_start, of, of_keys, remove_item};
use crate::keys::{ENTRY, Keys, Wanted};
use toml::Value as Plain;
use toml_edit::{Array, ArrayOfTables, Item, Table, Value};

/// Find what has to change in `text`, whose content is `root`: nothing when all of `keys` have their values.
pub(super) fn find(text: &str, root: &Table, keys: &Keys, changes: &mut Changes) {
    in_table(text, &Place::root(root), keys, changes);
}

/// The changes in the table of `place`, that has `keys` and maybe others.
fn in_table(text: &str, place: &Place<'_>, keys: &Keys, changes: &mut Changes) {
    for (path, wanted) in keys.iter() {
        of_key(text, place, &path, wanted, changes);
    }
}

/// The changes so that the key `path` of `place` has `wanted`.
fn of_key(text: &str, place: &Place<'_>, path: &[&str], wanted: &Wanted, changes: &mut Changes) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    let Some((key, item)) = place.table.get_key_value(first) else {
        changes.add(|| Some(insert(text, place, path, wanted)));
        return;
    };
    if rest.is_empty() {
        of_item(text, place, (key.get(), item), wanted, changes);
        return;
    }
    match place.inner(key.get(), item) {
        Some(inner) => of_key(text, &inner, rest, wanted, changes),
        // The module put something else there.
        None => remove(text, place, key.get(), item, changes),
    }
}

/// The changes so that `item`, which is there, is `wanted`.
fn of_item<'file>(
    text: &str,
    place: &Place<'file>,
    (key, item): (&'file str, &'file Item),
    wanted: &Wanted,
    changes: &mut Changes,
) {
    match (wanted, item) {
        (Wanted::Whole(Plain::Table(members)), _) => match place.inner(key, item) {
            Some(inner) => of_members(text, &inner, members, changes),
            None => replace(text, place, (key, item), wanted, changes),
        },
        (Wanted::Whole(value), Item::Value(found)) if is_same(found, value) => {}
        (Wanted::Entries(entries), Item::ArrayOfTables(list)) => {
            let name = [&place.name[..], &[key]].concat();
            of_headers(text, (name, list), entries, changes);
        }
        (Wanted::Entries(entries), Item::Value(Value::Array(list))) => of_list(text, list, entries, changes),
        _ => replace(text, place, (key, item), wanted, changes),
    }
}

/// The changes so that the table of `place` has `members` and no other.
fn of_members(text: &str, place: &Place<'_>, members: &toml::Table, changes: &mut Changes) {
    for (key, value) in members {
        of_key(text, place, &[key], &Wanted::Whole(value.clone()), changes);
    }
    for (key, item) in place.table.iter().filter(|(key, _)| !members.contains_key(*key)) {
        if changes.is_full() {
            return;
        }
        remove(text, place, key, item, changes);
    }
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

/// Those of `entries` that are not in `seen`.
fn missing<'keys>(entries: &'keys [Keys], seen: &[&str]) -> Vec<&'keys Keys> {
    let is_missing = |entry: &&Keys| entry.identifier().is_none_or(|identifier| !seen.contains(&identifier));
    entries.iter().filter(is_missing).collect()
}

/// The changes so that the tables with a header `[[name]]` are `entries` and no other.
fn of_headers(text: &str, (name, list): (Vec<&str>, &ArrayOfTables), entries: &[Keys], changes: &mut Changes) {
    let mut seen = Vec::new();
    for table in list.iter() {
        match entry_of(table, entries, &mut seen) {
            Some(entry) => in_table(text, &Place::entry(name.clone(), Holder::Lines(table)), entry, changes),
            None => remove_table(text, table, changes),
        }
    }
    let header = format!("[[{}]]", dotted(&name));
    let keys_of = |entry: &Keys| {
        let keys = entry.iter();
        keys.map(|(path, wanted)| format!("{} = {}", dotted(&path), of(wanted)))
            .collect::<Vec<_>>()
    };
    let mut missing = missing(entries, &seen).into_iter();
    let Some(first) = missing.next() else { return };
    // Each other one with its own header among the lines.
    let others = missing.flat_map(|entry| std::iter::once(header.clone()).chain(keys_of(entry)));
    let lines = keys_of(first).into_iter().chain(others).collect();
    changes.add(|| Some(insert_lines(text, end_of_all(text, list.iter()), Some(header), lines)));
}

/// The changes so that the tables in the brackets of `list` are `entries` and no other.
fn of_list(text: &str, list: &Array, entries: &[Keys], changes: &mut Changes) {
    let Some(outer) = list.span() else {
        changes.add(|| None);
        return;
    };
    let mut seen = Vec::new();
    for value in list.iter() {
        let table = value.as_inline_table();
        let entry = table.and_then(|table| Some((table, entry_of(table, entries, &mut seen)?)));
        match entry {
            Some((table, entry)) => in_table(text, &Place::entry(Vec::new(), Holder::Braces(table)), entry, changes),
            None => changes.add(|| Some(remove_item(text, outer.start, value.span()?))),
        }
    }
    let items: Vec<_> = missing(entries, &seen).into_iter().map(of_keys).collect();
    if !items.is_empty() {
        let last = list.iter().last().and_then(Value::span).map(|span| span.end);
        changes.add(|| Some(insert_items(text, &outer, last, items)));
    }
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
        Holder::Lines(table) => insert_lines(text, end_of_lines(text, table), None, vec![item]),
        Holder::Braces(table) => {
            let outer = table.span().unwrap_or_default();
            insert_items(text, &outer, last_value(table), vec![item])
        }
        Holder::Nothing(table) => {
            let end = end_of_all(text, std::iter::once(table));
            insert_lines(text, end, Some(format!("[{}]", dotted(&place.name))), vec![item])
        }
    }
}

/// Give the key `key` its value where it is; one that is no single value goes first.
fn replace(text: &str, place: &Place<'_>, (key, item): (&str, &Item), wanted: &Wanted, changes: &mut Changes) {
    let value = item.as_value();
    let value = value.filter(|value| !value.as_inline_table().is_some_and(toml_edit::InlineTable::is_dotted));
    match value.and_then(Value::span) {
        Some(range) => changes.add(|| Some(Change::Put(range, of(wanted)))),
        None => remove(text, place, key, item, changes),
    }
}

/// Take away the key `key` of `place`, with each of its parts when it is written in several.
fn remove(text: &str, place: &Place<'_>, key: &str, item: &Item, changes: &mut Changes) {
    let is_dotted = match item {
        Item::Table(table) => table.is_dotted(),
        Item::Value(Value::InlineTable(table)) => table.is_dotted(),
        _ => false,
    };
    if is_dotted && let Some((key, _)) = place.table.get_key_value(key) {
        let Some(inner) = place.inner(key.get(), item) else {
            return;
        };
        for (key, item) in inner.table.iter() {
            remove(text, &inner, key, item, changes);
        }
        return;
    }
    match item {
        Item::Table(table) => remove_table(text, table, changes),
        Item::ArrayOfTables(list) => list.iter().for_each(|table| remove_table(text, table, changes)),
        Item::Value(value) => changes.add(|| remove_value(text, place, key, value)),
        Item::None => changes.add(|| None),
    }
}

/// Take away the key `key` of `place` with its value: its lines, or its part of the braces.
fn remove_value(text: &str, place: &Place<'_>, key: &str, value: &Value) -> Option<Change> {
    let (key, value) = (place.table.get_key_value(key)?.0.span()?, value.span()?);
    Some(match place.holder {
        Holder::Lines(_) | Holder::Nothing(_) => Change::Cut(line_start(text, key.start)..line_end(text, value.end)),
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

/// Take away the lines of `table` and those of the tables inside it.
fn remove_table(text: &str, table: &Table, changes: &mut Changes) {
    let mut found = Vec::new();
    headers(table, &mut found);
    for table in found {
        changes.add(|| lines_of(text, table).map(Change::Cut));
    }
}
