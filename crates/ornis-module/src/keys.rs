//! The keys that `ornis` writes in the configuration of a module, each with its value.

use crate::bindings::BindingError;
use toml::{Table, Value};

/// What a key has.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wanted {
    /// This value and nothing more: a table has these members alone.
    Whole(Value),
    /// A list of tables, each known by its `id` and with at least these keys.
    Entries(Vec<Keys>),
}

/// The key that names each table of [`Wanted::Entries`].
pub(crate) const ENTRY: &str = "id";

/// Dotted keys, in the order in which they are written, none of which is inside another.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Keys(Vec<(String, Wanted)>);

impl Keys {
    /// Give the dotted `key` its value.
    pub fn set(&mut self, key: &str, wanted: Wanted) -> Result<(), BindingError> {
        let is_inside = |inner: &str, outer: &str| {
            let rest = inner.strip_prefix(outer);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        let mut known = self.0.iter();
        if known.any(|(known, _)| is_inside(known, key) || is_inside(key, known)) {
            return Err(BindingError::Conflict(key.to_owned()));
        }
        self.0.push((key.to_owned(), wanted));
        Ok(())
    }

    /// Every key as its parts, and what it has.
    pub fn iter(&self) -> impl Iterator<Item = (Vec<&str>, &Wanted)> {
        self.0.iter().map(|(key, wanted)| (key.split('.').collect(), wanted))
    }

    /// The identifier of the entry whose keys these are.
    pub fn identifier(&self) -> Option<&str> {
        self.0.iter().find_map(|(key, wanted)| match wanted {
            Wanted::Whole(Value::String(identifier)) if key == ENTRY => Some(identifier.as_str()),
            _ => None,
        })
    }

    /// The same as tables, one inside another.
    pub fn table(&self) -> Table {
        let mut whole = Table::new();
        for (path, wanted) in self.iter() {
            let Some((last, parents)) = path.split_last() else {
                continue;
            };
            let mut table = &mut whole;
            for parent in parents {
                let inner = table.entry(*parent).or_insert_with(|| Value::Table(Table::new()));
                // No key is inside another, so what is there is a table that this made.
                let Value::Table(inner) = inner else { return whole };
                table = inner;
            }
            table.insert((*last).to_owned(), wanted.value());
        }
        whole
    }
}

impl Wanted {
    /// It as one value.
    pub fn value(&self) -> Value {
        match self {
            Self::Whole(value) => value.clone(),
            Self::Entries(entries) => Value::Array(entries.iter().map(|entry| Value::Table(entry.table())).collect()),
        }
    }
}
