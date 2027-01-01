//! Which folder a person may choose for the backups or the seals, by its path alone (PRC-5.2, operation 8).

use ornis_module::{Layout, System};
use std::path::{Component, Path, PathBuf};

/// The folders of Linux that are of the system, with everything in them.
const LINUX: [&str; 19] = [
    "/bin",
    "/boot",
    "/dev",
    "/etc",
    "/lib",
    "/lib32",
    "/lib64",
    "/libx32",
    "/lost+found",
    "/opt",
    "/proc",
    "/root",
    "/run",
    "/sbin",
    "/snap",
    "/sys",
    "/tmp",
    "/usr",
    "/var",
];

/// The folders where no backup goes: those of the system and of the installation.
fn closed(layout: &Layout, system: &[PathBuf]) -> Vec<PathBuf> {
    let own = [
        layout.programs_parent(),
        layout.configurations().to_owned(),
        layout.data().to_owned(),
    ];
    let linux = LINUX
        .iter()
        .filter(|_| layout.system() == System::Linux)
        .map(PathBuf::from);
    linux
        .chain(own)
        .chain([layout.all_logs().to_owned()])
        .chain(system.iter().cloned())
        .collect()
}

/// `path` with every letter in the lower case, as Windows compares names; as it is on Linux.
fn compared(path: &Path, system: System) -> PathBuf {
    match system {
        System::Linux => path.to_owned(),
        System::Windows => PathBuf::from(path.to_string_lossy().to_lowercase()),
    }
}

/// Whether the text `folder` begins with the letter of a disk, and names nothing but folders in it: no
/// other computer, no device and no pipe. Windows would open those as soon as it looks at them.
pub fn is_in_a_disk(folder: &str) -> bool {
    let mut letters = folder.chars();
    let has_a_disk = letters.next().is_some_and(|letter| letter.is_ascii_alphabetic());
    let begins = has_a_disk && letters.next() == Some(':') && matches!(letters.next(), Some('\\' | '/'));
    begins && !letters.as_str().contains(':')
}

/// Whether `folder` is a plain path of a disk where backups may go: it is whole, it has no `..`, it is
/// not the start of a disk of the system, and it is neither inside nor around a closed folder. This
/// looks only at the text: it is asked again for the path that the system gives once the folder is open.
pub fn may_be_chosen(folder: &Path, layout: &Layout, system: &[PathBuf]) -> bool {
    let plain = |part: Component<'_>| !matches!(part, Component::CurDir | Component::ParentDir);
    let Some(text) = folder.to_str().filter(|text| !text.chars().any(char::is_control)) else {
        return false;
    };
    let is_whole = cfg!(unix) || is_in_a_disk(text);
    if !folder.is_absolute() || !is_whole || !folder.components().all(plain) {
        return false;
    }
    let folder = compared(folder, layout.system());
    // The start of the system disk holds the closed folders, so it is around them.
    closed(layout, system).iter().all(|closed| {
        let closed = compared(closed, layout.system());
        !folder.starts_with(&closed) && !closed.starts_with(&folder)
    })
}

/// Whether `name` is that of a backup or of an archive (BKP-2.1, BKP-5.2), such as `ornis-backup-20261226T023000Z.age`.
#[cfg(any(target_os = "linux", windows, test))]
pub(crate) fn is_a_backup(name: &str) -> bool {
    let rest = ["ornis-backup-", "ornis-archive-"]
        .iter()
        .find_map(|start| name.strip_prefix(start));
    let Some(instant) = rest.and_then(|rest| rest.strip_suffix(".age")) else {
        return false;
    };
    let is_right = |(place, letter): (usize, u8)| match place {
        8 => letter == b'T',
        15 => letter == b'Z',
        _ => letter.is_ascii_digit(),
    };
    instant.len() == 16 && instant.bytes().enumerate().all(is_right)
}

/// The folders of Windows itself, which it states.
#[cfg(windows)]
pub fn system_folders() -> Vec<PathBuf> {
    let stated = [
        ornis_windows::programs_folder(),
        ornis_windows::data_folder(),
        ornis_windows::windows_folder(),
    ];
    stated.into_iter().flatten().collect()
}

/// The folders of the system that this one states: Linux has none besides those that are known.
#[cfg(unix)]
pub const fn system_folders() -> Vec<PathBuf> {
    Vec::new()
}

/// The folders that the unit of `ornis` does not see as they are on Linux.
const HIDDEN: [&str; 3] = ["/home", "/root", "/run/user"];

/// Whether `folder` is in one of them: a disk that comes there after the start of `ornis` never comes to its unit, as it does
/// anywhere else.
pub fn is_hidden_from_ornis(folder: &Path) -> bool {
    HIDDEN.iter().any(|hidden| folder.starts_with(hidden))
}

#[cfg(test)]
mod tests {
    use super::is_a_backup;

    #[test]
    fn prc_5_2_case_29d_only_the_exact_name_of_a_backup_is_one() {
        for right in [
            "ornis-backup-20261226T023000Z.age",
            "ornis-archive-20261226T023000Z.age",
        ] {
            assert!(is_a_backup(right), "{right}");
        }
        for wrong in [
            "",
            "ornis-folder.json",
            "ornis-backup-.age",
            "ornis-backup-20261226T023000Z",
            "ornis-backup-20261226T023000Z.age.txt",
            "ornis-backup-2026122T0230000Z.age",
            "ornis-backup-../../20261226T0.age",
            "other-20261226T023000Z.age",
        ] {
            assert!(!is_a_backup(wrong), "{wrong}");
        }
    }
}
