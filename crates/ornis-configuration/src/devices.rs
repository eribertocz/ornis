//! Opening an installation of one computer to other devices (NET-1.6): the only key that it changes.

use crate::problem::ConfigurationError;
use crate::values::Devices;
use crate::written::{Place, has_table, is_written, with_key};

/// Its table and its name in it.
const KEY: Place = ("installation", "devices");

/// Whether the file `bytes` has the key: without it only this computer uses the installation.
pub fn devices_written(bytes: &[u8]) -> Result<bool, ConfigurationError> {
    is_written(bytes, KEY)
}

/// The file `bytes` whose installation is for `devices`; with none it does not have the key. The rest is byte for byte as it was,
/// its comments too. A file without an installation has no address to open, and is not changed.
pub fn with_devices(bytes: &[u8], devices: Option<Devices>) -> Result<Vec<u8>, ConfigurationError> {
    if !has_table(bytes, KEY)? {
        return Ok(bytes.to_vec());
    }
    with_key(bytes, KEY, devices.map(Devices::as_str))
}
