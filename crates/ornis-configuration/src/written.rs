//! One key of the file that a person wrote, changed and nothing else: the rest is byte for byte as it was, its comments too.

use crate::problem::ConfigurationError;
use crate::restored::read;
use crate::schema::Configuration;
use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

/// A table and a name in it.
pub(crate) type Place = (&'static str, &'static str);

fn table_of(file: &DocumentMut, (table, _): Place) -> Option<&dyn TableLike> {
    file.get(table)?.as_table_like()
}

/// Whether the file `bytes` has the table of `place`.
pub(crate) fn has_table(bytes: &[u8], place: Place) -> Result<bool, ConfigurationError> {
    Ok(table_of(&read(bytes)?, place).is_some())
}

/// Whether the file `bytes` has the key of `place`.
pub(crate) fn is_written(bytes: &[u8], place: Place) -> Result<bool, ConfigurationError> {
    let file = read(bytes)?;
    Ok(table_of(&file, place).is_some_and(|table| table.contains_key(place.1)))
}

/// Put `value` where the key `name` is, with its comments, or after the other keys of its table.
fn put(table: &mut dyn TableLike, name: &str, mut value: Value) {
    if let Some(there) = table.get_mut(name).and_then(|item| item.as_value_mut()) {
        value.decor_mut().clone_from(there.decor());
        *there = value;
    } else {
        table.insert(name, toml_edit::value(value));
    }
}

/// The file `bytes` whose key of `place` is `value`, in a new table at its end when it has none; with none it does not have the
/// key.
pub(crate) fn with_key(bytes: &[u8], place: Place, value: Option<&str>) -> Result<Vec<u8>, ConfigurationError> {
    with_keys(bytes, vec![(place, value.map(Value::from))])
}

/// The same for several keys at once: only the file with all of them has to be valid.
pub(crate) fn with_keys(bytes: &[u8], keys: Vec<(Place, Option<Value>)>) -> Result<Vec<u8>, ConfigurationError> {
    let mut file = read(bytes)?;
    for (place, value) in keys {
        if value.is_some() && !file.contains_key(place.0) {
            file.insert(place.0, Item::Table(Table::new()));
        }
        let Some(table) = file.get_mut(place.0).and_then(|item| item.as_table_like_mut()) else {
            continue;
        };
        match value {
            Some(value) => put(table, place.1, value),
            None => drop(table.remove(place.1)),
        }
    }
    let changed = file.to_string().into_bytes();
    Configuration::parse(&changed)?;
    Ok(changed)
}
