//! Where the tables of a file are in its text.

use super::text::{beginning, line_end};
use std::ops::Range;
use toml_edit::{InlineTable, Item, Table, TableLike, Value};

/// What holds the text of the keys of a table.
#[derive(Clone, Copy)]
pub(super) enum Holder<'file> {
    /// The lines under a header, or before the first one.
    Lines(&'file Table),
    /// The braces of a value.
    Braces(&'file InlineTable),
    /// Nothing yet: only tables inside it have a header.
    Nothing(&'file Table),
}

/// A table of the file.
#[derive(Clone)]
pub(super) struct Place<'file> {
    /// Its keys.
    pub table: &'file dyn TableLike,
    pub holder: Holder<'file>,
    /// Its name from the holder on.
    pub under: Vec<&'file str>,
    /// Its name from the beginning of the file on.
    pub name: Vec<&'file str>,
}

impl<'file> Place<'file> {
    /// The keys that are in no table.
    pub fn root(table: &'file Table) -> Self {
        Self {
            table,
            holder: Holder::Lines(table),
            under: Vec::new(),
            name: Vec::new(),
        }
    }

    /// One table of the list `list` of tables with a header, or in brackets.
    pub fn entry(name: Vec<&'file str>, holder: Holder<'file>) -> Self {
        let table: &dyn TableLike = match holder {
            Holder::Lines(table) | Holder::Nothing(table) => table,
            Holder::Braces(table) => table,
        };
        Self {
            table,
            holder,
            under: Vec::new(),
            name,
        }
    }

    /// The table `key` of this one, or `None` when it is something else.
    pub fn inner(&self, key: &'file str, item: &'file Item) -> Option<Self> {
        let under = || [&self.under[..], &[key]].concat();
        let (table, holder, under): (&dyn TableLike, _, _) = match item {
            Item::Table(table) if table.is_dotted() => (table, self.holder, under()),
            Item::Table(table) if table.is_implicit() => (table, Holder::Nothing(table), Vec::new()),
            Item::Table(table) => (table, Holder::Lines(table), Vec::new()),
            Item::Value(Value::InlineTable(table)) if table.is_dotted() => (table, self.holder, under()),
            Item::Value(Value::InlineTable(table)) => (table, Holder::Braces(table), Vec::new()),
            _ => return None,
        };
        let name = [&self.name[..], &[key]].concat();
        Some(Self {
            table,
            holder,
            under,
            name,
        })
    }
}

/// The end of the last value whose key is written in the holder of `table` itself, and not under another header.
pub(super) fn last_value(table: &dyn TableLike) -> Option<usize> {
    let ends = table.iter().filter_map(|(_, item)| match item {
        Item::Table(inner) if inner.is_dotted() => last_value(inner),
        Item::Value(Value::InlineTable(inner)) if inner.is_dotted() => last_value(inner),
        Item::Value(value) => value.span().map(|span| span.end),
        Item::None | Item::Table(_) | Item::ArrayOfTables(_) => None,
    });
    ends.max()
}

/// Where the next line under the header of `table` goes.
pub(super) fn end_of_lines(text: &str, table: &Table) -> usize {
    let header = table.span().filter(|header| !header.is_empty());
    let last = last_value(table).or(header.map(|header| header.end));
    last.map_or(beginning(text), |last| line_end(text, last))
}

/// The lines of `table` itself, its header the first.
pub(super) fn lines_of(text: &str, table: &Table) -> Option<Range<usize>> {
    let header = table.span()?;
    Some(super::text::line_start(text, header.start)..end_of_lines(text, table))
}

/// The tables with a header inside `table`, each before those inside it.
pub(super) fn headers<'file>(table: &'file Table, found: &mut Vec<&'file Table>) {
    if !table.is_implicit() && !table.is_dotted() {
        found.push(table);
    }
    for (_, item) in table.iter() {
        match item {
            Item::Table(inner) => headers(inner, found),
            Item::ArrayOfTables(list) => list.iter().for_each(|inner| headers(inner, found)),
            Item::None | Item::Value(_) => {}
        }
    }
}

/// Where the lines of `tables`, and of every table inside them, end.
pub(super) fn end_of_all<'file>(text: &str, tables: impl Iterator<Item = &'file Table>) -> usize {
    let mut found = Vec::new();
    tables.for_each(|table| headers(table, &mut found));
    let ends = found.into_iter().map(|table| end_of_lines(text, table));
    ends.max().unwrap_or(text.len())
}
