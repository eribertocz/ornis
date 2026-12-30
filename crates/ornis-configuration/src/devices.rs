//! Opening an installation of one computer to other devices (NET-1.6): the only key that it changes.

use crate::problem::ConfigurationError;
use crate::restored::read;
use crate::schema::Configuration;
use crate::values::Devices;
use toml_edit::{TableLike, Value};

/// Its table and its name in it.
const KEY: (&str, &str) = ("installation", "devices");

/// Whether the file `bytes` has the key: without it only this computer uses the installation.
pub fn devices_written(bytes: &[u8]) -> Result<bool, ConfigurationError> {
    let file = read(bytes)?;
    let table = file.get(KEY.0).and_then(|item| item.as_table_like());
    Ok(table.is_some_and(|table| table.contains_key(KEY.1)))
}

/// Put `value` where the key is, with its comments, or after the other keys of its table.
fn put(table: &mut dyn TableLike, value: &str) {
    let mut value = Value::from(value);
    if let Some(there) = table.get_mut(KEY.1).and_then(|item| item.as_value_mut()) {
        value.decor_mut().clone_from(there.decor());
        *there = value;
    } else {
        table.insert(KEY.1, toml_edit::value(value));
    }
}

/// The file `bytes` whose installation is for `devices`; with none it does not have the key. The rest is byte for byte as it was,
/// its comments too. A file without an installation has no address to open, and is not changed.
pub fn with_devices(bytes: &[u8], devices: Option<Devices>) -> Result<Vec<u8>, ConfigurationError> {
    let mut file = read(bytes)?;
    if let Some(table) = file.get_mut(KEY.0).and_then(|item| item.as_table_like_mut()) {
        match devices {
            Some(devices) => put(table, devices.as_str()),
            None => drop(table.remove(KEY.1)),
        }
    }
    let changed = file.to_string().into_bytes();
    Configuration::parse(&changed)?;
    Ok(changed)
}
