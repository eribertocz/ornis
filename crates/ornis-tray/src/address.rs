//! The address of the console, in the one file of an installation that a person without rights reads.

use serde::Deserialize;
use std::io::Read;
use std::path::Path;

/// The most bytes of the file.
const LONGEST: u64 = 1024;

/// The document of the file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Console {
    version: u32,
    host: String,
}

/// The host of the console that `file` gives; none before the installation has an address.
pub fn console_in(file: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(file).ok()?;
    file.take(LONGEST).read_to_end(&mut bytes).ok()?;
    let console: Console = serde_json::from_slice(&bytes).ok()?;
    (console.version == 1).then_some(console.host)
}
