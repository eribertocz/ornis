//! The keys of a TOML document, taken one by one, so that what is left is unknown.

use crate::problem::{ConfigurationError, Problem};
use std::collections::{BTreeMap, BTreeSet};
use toml::de::{DeTable, DeValue};

/// The value of a key, and the line where the key is.
struct Written<'text> {
    line: usize,
    value: DeValue<'text>,
}

/// The keys of a document that nobody took yet, by their dotted names, and the problems so far.
pub(crate) struct Keys<'text> {
    known: &'static [&'static str],
    left: BTreeMap<String, Written<'text>>,
    problems: Vec<Problem>,
}

/// The line, from 1, of the byte at `offset`.
fn line_of(bytes: &[u8], offset: usize) -> usize {
    let before = &bytes[..offset.min(bytes.len())];
    before.iter().filter(|byte| **byte == b'\n').count() + 1
}

/// A part of a key as TOML writes it: bare when it can be, otherwise quoted, so that a quoted dot
/// is never read as two parts and no control character reaches a text.
fn part(name: &str) -> String {
    let bare = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-';
    if !name.is_empty() && name.bytes().all(bare) {
        name.to_owned()
    } else {
        format!("\"{}\"", name.escape_debug())
    }
}

/// The keys of `known` that begin with the longest part of `key`, up to a dot, with which one of them begins; when there
/// is none, the first part of each. In byte order, each once (CFG-1.5).
fn near(known: &[&'static str], key: &str) -> String {
    let beginning_with = |part: &str| -> BTreeSet<&str> {
        let begins = |known: &&str| {
            let rest = known.strip_prefix(part);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        known.iter().copied().filter(begins).collect()
    };
    let found = std::iter::successors(Some(key), |part| Some(part.rsplit_once('.')?.0))
        .map(beginning_with)
        .find(|found| !found.is_empty());
    let first_parts = || known.iter().filter_map(|known| known.split('.').next()).collect();
    let near: Vec<&str> = found.unwrap_or_else(first_parts).into_iter().collect();
    near.join(", ")
}

impl<'text> Keys<'text> {
    /// The keys of the TOML document `bytes`, of which those of `known` may be taken.
    pub fn read(bytes: &'text [u8], known: &'static [&'static str]) -> Result<Self, ConfigurationError> {
        let format = |offset| ConfigurationError::Format {
            line: line_of(bytes, offset),
        };
        let text = std::str::from_utf8(bytes).map_err(|error| format(error.valid_up_to()))?;
        let table = DeTable::parse(text).map_err(|error| format(error.span().map_or(0, |span| span.start)))?;
        let mut keys = Self {
            known,
            left: BTreeMap::new(),
            problems: Vec::new(),
        };
        keys.collect(bytes, "", table.into_inner());
        Ok(keys)
    }

    /// Put each key of `table`, which is under `prefix`, among those that are left.
    fn collect(&mut self, bytes: &[u8], prefix: &str, table: DeTable<'text>) {
        for (name, value) in table {
            let line = line_of(bytes, name.span().start);
            let key = if prefix.is_empty() {
                part(name.get_ref())
            } else {
                format!("{prefix}.{}", part(name.get_ref()))
            };
            match value.into_inner() {
                DeValue::Table(table) if !table.is_empty() => self.collect(bytes, &key, table),
                value => {
                    self.left.insert(key, Written { line, value });
                }
            }
        }
    }

    /// The value of `key` as `form` reads it, or `None` when the document has no such key. One
    /// that has not its form is a problem, which says to write one of `forms` (CFG-1.5).
    pub fn take<T>(&mut self, key: &'static str, forms: &str, form: impl Fn(&DeValue<'_>) -> Option<T>) -> Option<T> {
        let Written { line, value } = self.left.remove(key)?;
        let read = form(&value);
        if read.is_none() {
            self.problems.push(Problem::ValueInvalid {
                key,
                line,
                forms: forms.to_owned(),
            });
        }
        read
    }

    /// The value of a `key` that is a text.
    pub fn text<T>(&mut self, key: &'static str, forms: &str, form: impl Fn(&str) -> Option<T>) -> Option<T> {
        self.take(key, forms, |value| form(value.as_str()?))
    }

    /// The value of a `key` that is one of `words`.
    pub fn word<T>(&mut self, key: &'static str, words: &[&str], form: impl Fn(&str) -> Option<T>) -> Option<T> {
        let forms: Vec<String> = words.iter().map(|word| format!("\"{word}\"")).collect();
        self.text(key, &forms.join(", "), form)
    }

    /// The value of a `key` that is `true` or `false`, or `default`.
    pub fn flag(&mut self, key: &'static str, default: bool) -> bool {
        self.take(key, "true, false", |value| value.as_bool())
            .unwrap_or(default)
    }

    /// The value of a `key` that is a whole number from `least` to `greatest`.
    pub fn number(&mut self, key: &'static str, forms: &str, (least, greatest): (u32, u32)) -> Option<u32> {
        self.take(key, forms, |value| {
            let written = value.as_integer()?;
            let number = i64::from_str_radix(written.as_str(), written.radix()).ok()?;
            let number = u32::try_from(number).ok()?;
            (least..=greatest).contains(&number).then_some(number)
        })
    }

    /// Every problem, with the keys that nobody took, in byte order of the keys.
    pub fn finish(mut self) -> Result<(), ConfigurationError> {
        for (key, Written { line, value }) in self.left {
            // An empty table is no key when others belong to it: `[backup]` with nothing below.
            let table = format!("{key}.");
            let is_empty = value.is_table() && self.known.iter().any(|known| known.starts_with(&table));
            if !is_empty {
                let keys = near(self.known, &key);
                self.problems.push(Problem::KeyUnknown { key, line, keys });
            }
        }
        if self.problems.is_empty() {
            return Ok(());
        }
        self.problems.sort_by(|one, other| one.key().cmp(other.key()));
        Err(ConfigurationError::Keys(self.problems))
    }
}
