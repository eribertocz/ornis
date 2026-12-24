//! The tools of Linux that only the system runs.

use crate::host::FirewallError;
use std::io::Write;
use std::process::{Command, Stdio};

/// Run `program`, whose name is `name`, with none of the variables of this process and `input` as its
/// standard input, and give what it writes. What it says of a failure is for nobody.
pub(crate) fn run(program: &str, name: &'static str, arguments: &[&str], input: &str) -> Result<String, FirewallError> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin");
    command.current_dir("/").stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut running = command.stderr(Stdio::null()).spawn()?;
    if let Some(mut standard_input) = running.stdin.take() {
        // A tool that ends before it reads everything says so with its code.
        let _written = standard_input.write_all(input.as_bytes());
    }
    let output = running.wait_with_output()?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(FirewallError::Tool(name))
    }
}
