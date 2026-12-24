//! The programs of Windows that the program starts (PRT-2.4, PRT-2.10, PRT-2.12), by their full path
//! under `%SystemRoot%\System32` and never by name, so that no program found first on the search path
//! takes their place.

use std::ffi::OsString;
use std::path::PathBuf;

/// The program of the firewall rules (PRT-2.10).
pub const NETSH: &str = "netsh.exe";
/// The program that ends the `start` of `stop` (PRT-2.4).
pub const TASKKILL: &str = "taskkill.exe";

/// The program that reads the category of the network (PRT-2.12).
pub const POWERSHELL: &str = r"WindowsPowerShell\v1.0\powershell.exe";

/// The full path of `program` in the folder `System32` of `system_root`; none when `system_root`
/// is not set or is empty.
pub fn system_program_in(system_root: Option<OsString>, program: &str) -> Option<PathBuf> {
    let root = system_root.filter(|root| !root.is_empty())?;
    Some(PathBuf::from(root).join("System32").join(program))
}

/// The full path of `program` under the folder of the environment variable `SystemRoot`.
pub fn system_program(program: &str) -> Option<PathBuf> {
    system_program_in(std::env::var_os("SystemRoot"), program)
}
