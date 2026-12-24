//! What the updater reads of the computer before it installs (INS-5.1), beside what the tools of the system say.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_module::Layout;
use ornis_updater::{Computer, ThisComputer};

/// What `reg` says of Smart App Control: whether it is on, or nothing where Windows has none.
#[cfg(windows)]
fn told() -> Option<bool> {
    let key = r"HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy";
    let mut command = std::process::Command::new("reg");
    let output = command
        .args(["query", key, "/v", "VerifiedAndReputablePolicyState"])
        .output();
    let output = output.expect("ran");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let state = text.split_whitespace().find(|word| word.starts_with("0x"))?;
    Some(state == "0x1")
}

/// Only Windows has it.
#[cfg(not(windows))]
const fn told() -> Option<bool> {
    None
}

#[test]
fn ins_5_1_smart_app_control_is_read_as_the_system_says_it() {
    let layout = Layout::linux(std::path::Path::new("/absent"));
    assert_eq!(ThisComputer::new(layout).has_smart_app_control(), told());
}
