//! The keys of a TOML document, taken one by one, so that what is left is unknown.

use crate::problem::{ConfigurationError, Problem};
use std::collections::{BTreeMap, BTreeSet};
use toml::{Table, Value};

/// The keys of a document that nobody took yet, by their dotted names, and the problems so far.
pub(crate) struct Keys {
    left: BTreeMap<String, Value>,
    taken: BTreeSet<&'static str>,
    problems: Vec<Problem>,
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

fn collect(prefix: &str, table: Table, keys: &mut BTreeMap<String, Value>) {
    for (name, value) in table {
        let key = if prefix.is_empty() {
            part(&name)
        } else {
            format!("{prefix}.{}", part(&name))
        };
        match value {
            Value::Table(table) if !table.is_empty() => collect(&key, table, keys),
            value => {
                keys.insert(key, value);
            }
        }
    }
}

impl Keys {
    /// The keys of the TOML document `bytes`.
    pub fn read(bytes: &[u8]) -> Result<Self, ConfigurationError> {
        let line = |offset: usize| {
            let before = &bytes[..offset.min(bytes.len())];
            before.iter().filter(|byte| **byte == b'\n').count() + 1
        };
        let text = std::str::from_utf8(bytes).map_err(|error| ConfigurationError::Format {
            line: line(error.valid_up_to()),
        })?;
        let table: Table = toml::from_str(text).map_err(|error| ConfigurationError::Format {
            line: line(error.span().map_or(0, |span| span.start)),
        })?;
        let mut left = BTreeMap::new();
        collect("", table, &mut left);
        Ok(Self {
            left,
            taken: BTreeSet::new(),
            problems: Vec::new(),
        })
    }

    /// The value of `key` as `form` reads it, or `None` when the document has no such key. One
    /// that has not its form is a problem.
    pub fn take<T>(&mut self, key: &'static str, form: impl Fn(&Value) -> Option<T>) -> Option<T> {
        self.taken.insert(key);
        let value = self.left.remove(key)?;
        let read = form(&value);
        if read.is_none() {
            self.problems.push(Problem::InvalidValue(key.to_owned()));
        }
        read
    }

    /// The value of a `key` that is a text.
    pub fn text<T>(&mut self, key: &'static str, form: impl Fn(&str) -> Option<T>) -> Option<T> {
        self.take(key, |value| form(value.as_str()?))
    }

    /// The value of a `key` that is `true` or `false`, or `default`.
    pub fn flag(&mut self, key: &'static str, default: bool) -> bool {
        self.take(key, Value::as_bool).unwrap_or(default)
    }

    /// The value of a `key` that is a whole number from `least` to `greatest`, or `default`.
    pub fn number(&mut self, key: &'static str, least: u32, greatest: u32, default: u32) -> u32 {
        let form = |value: &Value| {
            let number = u32::try_from(value.as_integer()?).ok()?;
            (least..=greatest).contains(&number).then_some(number)
        };
        self.take(key, form).unwrap_or(default)
    }

    /// Every problem, with the keys that nobody took, in byte order of the keys.
    pub fn finish(mut self) -> Result<(), ConfigurationError> {
        for (key, value) in self.left {
            // An empty table is no key when others belong to it: `[backup]` with nothing below.
            let table = format!("{key}.");
            let empty = matches!(value, Value::Table(_)) && self.taken.iter().any(|known| known.starts_with(&table));
            if !empty {
                self.problems.push(Problem::UnknownKey(key));
            }
        }
        if self.problems.is_empty() {
            return Ok(());
        }
        self.problems.sort_by(|one, other| one.key().cmp(other.key()));
        Err(ConfigurationError::Keys(self.problems))
    }
}
