//! Operation 8: a folder that a person chose for the backups or the seals (PRC-5.2).

use crate::message::Usage;
use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_module::{Layout, System};
use ornis_services::SystemError;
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

/// Whether `folder` is a plain path of a disk where backups may go: it is whole, it has no `..`, it is
/// not the start of a disk of the system, and it is neither inside nor around a closed folder. A link in
/// it is refused later, when it is opened.
pub fn may_be_chosen(folder: &Path, layout: &Layout, system: &[PathBuf]) -> bool {
    let plain = |part: Component<'_>| !matches!(part, Component::CurDir | Component::ParentDir);
    let is_text = folder.to_str().is_some_and(|text| !text.chars().any(char::is_control));
    if !folder.is_absolute() || !is_text || !folder.components().all(plain) {
        return false;
    }
    let folder = compared(folder, layout.system());
    // The start of the system disk holds the closed folders, so it is around them.
    closed(layout, system).iter().all(|closed| {
        let closed = compared(closed, layout.system());
        !folder.starts_with(&closed) && !closed.starts_with(&folder)
    })
}

/// The folders of Windows itself, which it states.
#[cfg(windows)]
fn system_folders() -> Vec<PathBuf> {
    let stated = [
        ornis_windows::programs_folder(),
        ornis_windows::data_folder(),
        ornis_windows::windows_folder(),
    ];
    stated.into_iter().flatten().collect()
}

#[cfg(unix)]
const fn system_folders() -> Vec<PathBuf> {
    Vec::new()
}

impl Updater {
    /// Make the folder for `usage` inside `folder`, for the account of `ornis` alone.
    pub(crate) fn allow_folder(&self, folder: &str, usage: Usage) -> Result<(), Refusal> {
        let chosen = Path::new(folder);
        if !may_be_chosen(chosen, &self.layout, &system_folders()) {
            return Err(Refusal::FolderRefused);
        }
        self.ground
            .make_inside(chosen, usage.folder())
            .map_err(|error| match error {
                SystemError::Taken(_) => Refusal::FolderRefused,
                other => Refusal::System(other),
            })?;
        Ok(self.manager.allow_folder(usage.name(), &chosen.join(usage.folder()))?)
    }
}
