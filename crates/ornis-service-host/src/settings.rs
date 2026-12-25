//! The settings of a service that takes them as environment variables (IDP-4.7).

use ornis_module::{Hosted, ProviderSettings};
use ornis_services::read_foreign;
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind};

/// The most bytes of the file.
const LONGEST: u64 = 64 * 1024;

/// The environment variables of `service`. The account of `ornis` writes the file, so a name that the updater did
/// not allow is refused with the whole file: one could load other code in the program.
pub fn environment(service: &Hosted) -> std::io::Result<BTreeMap<String, String>> {
    let Some(settings) = &service.settings else {
        return Ok(BTreeMap::new());
    };
    let bytes = read_foreign(&settings.file, LONGEST)?.ok_or(ErrorKind::NotFound)?;
    let given: ProviderSettings = serde_json::from_slice(&bytes)?;
    let is_allowed = |(name, value): (&String, &String)| settings.names.contains(name) && !value.contains('\0');
    if !given.settings.iter().all(is_allowed) {
        return Err(Error::from(ErrorKind::InvalidData));
    }
    let mut all = given.settings;
    all.extend(settings.own.clone());
    Ok(all)
}
