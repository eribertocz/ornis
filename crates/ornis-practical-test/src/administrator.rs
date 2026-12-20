//! Whether the program runs with administrator rights (PRT-2.6): root, or an elevated
//! administrator on Windows.

/// Whether the effective user of the process is root, as `/proc/self/status` gives it: its line
/// `Uid:` holds the real, effective, saved and file system user, in this order.
pub fn effective_user_is_root(status: &str) -> bool {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .and_then(|users| users.split_whitespace().nth(1))
        .is_some_and(|effective| effective == "0")
}

/// Whether this process runs with administrator rights.
pub fn is_administrator() -> bool {
    #[cfg(windows)]
    {
        ornis_windows::is_elevated_administrator()
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/self/status").is_ok_and(|status| effective_user_is_root(&status))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        std::process::Command::new("id")
            .arg("-u")
            .output()
            .is_ok_and(|output| output.status.success() && output.stdout.trim_ascii() == b"0")
    }
}
