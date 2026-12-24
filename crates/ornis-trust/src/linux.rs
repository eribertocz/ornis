//! The trust of Linux: the store of the system, which each family of distributions keeps in its own folder,
//! and the policies of the browsers.

use crate::store::{Kept, Root, TrustError, TrustStore};
use crate::{browsers, files};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The folder of the authorities that an administrator adds, and the tool that takes them, of Debian and
/// Ubuntu, of Fedora and Red Hat, of SUSE and of Arch.
const STORES: [(&str, &str, &str); 4] = [
    (
        "/usr/local/share/ca-certificates",
        "/usr/sbin/update-ca-certificates",
        "update-ca-certificates",
    ),
    (
        "/etc/pki/ca-trust/source/anchors",
        "/usr/bin/update-ca-trust",
        "update-ca-trust",
    ),
    (
        "/etc/pki/trust/anchors",
        "/usr/sbin/update-ca-certificates",
        "update-ca-certificates",
    ),
    (
        "/etc/ca-certificates/trust-source/anchors",
        "/usr/bin/update-ca-trust",
        "update-ca-trust",
    ),
];

/// The trust of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinuxTrust;

/// The store of this distribution.
fn store() -> Option<(&'static Path, &'static str, &'static str)> {
    let here = |(folder, tool, _): &(&str, &str, &str)| Path::new(folder).is_dir() && Path::new(tool).exists();
    let (folder, tool, name) = STORES.into_iter().find(here)?;
    Some((Path::new(folder), tool, name))
}

/// Let the system read its folder again. After something was removed, the tool of Debian and SUSE makes
/// everything anew: otherwise it leaves the links to what is gone.
fn update(is_removed: bool) -> Result<(), TrustError> {
    let Some((_, tool, name)) = store() else {
        return Ok(());
    };
    let mut command = Command::new(tool);
    if is_removed && name == "update-ca-certificates" {
        command.arg("--fresh");
    }
    command
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin");
    command
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.status()?.success().then_some(()).ok_or(TrustError::Tool(name))
}

/// A name in `folder` that no other file has.
fn free_name(folder: &Path) -> PathBuf {
    let mut names = (1u32..).map(|number| match number {
        1 => folder.join("ornis-root.crt"),
        number => folder.join(format!("ornis-root-{number}.crt")),
    });
    names
        .find(|path| !path.exists())
        .unwrap_or_else(|| folder.join("ornis-root.crt"))
}

/// Whether `path` is in the store of a distribution.
fn is_in_a_store(path: &str) -> bool {
    STORES
        .into_iter()
        .any(|(folder, _, _)| Path::new(path).parent() == Some(Path::new(folder)))
}

/// The certificate file among `kept`.
fn certificate_file(kept: &[Kept]) -> Option<&str> {
    kept.iter().find_map(|kept| match kept {
        Kept::File { path, .. } if is_in_a_store(path) => Some(path.as_str()),
        _ => None,
    })
}

impl TrustStore for LinuxTrust {
    fn plan(&self, root: Root<'_>) -> Result<Vec<Kept>, TrustError> {
        let (folder, _, _) = store().ok_or(TrustError::NoStore)?;
        let file = free_name(folder);
        let mut plan = vec![files::plan(&file, root.pem.to_owned())?];
        for path in browsers::chromium_files() {
            // One that another program wrote with this name is left to it.
            if !path.exists() {
                plan.push(files::plan(&path, browsers::chromium_policy(root))?);
            }
        }
        let firefox = Path::new(browsers::FIREFOX);
        let own = file.display().to_string();
        // Policies of a person that cannot be read stay as they are: that browser then needs the step of the
        // console, as one that reads neither.
        if let Ok(policies) = files::read(firefox).and_then(|text| browsers::firefox_policies(text.as_deref(), &own)) {
            plan.push(files::plan(firefox, policies)?);
        }
        Ok(plan)
    }

    fn trust(&self, _root: Root<'_>, plan: &[Kept]) -> Result<(), TrustError> {
        plan.iter().try_for_each(files::apply)?;
        update(false)
    }

    fn is_trusted(&self, recorded: &[Kept]) -> Result<bool, TrustError> {
        for kept in recorded {
            let Kept::File { path, after, .. } = kept else {
                continue;
            };
            let now = files::read(Path::new(path))?;
            let is_there = match certificate_file(recorded) {
                // A person may have changed the rest of these policies.
                Some(file) if path == browsers::FIREFOX => now.is_some_and(|now| now.contains(file)),
                _ => now.as_ref() == Some(after),
            };
            if !is_there {
                return Ok(false);
            }
        }
        Ok(!recorded.is_empty())
    }

    fn forget(&self, recorded: &[Kept]) -> Result<(), TrustError> {
        if recorded.is_empty() {
            return Ok(());
        }
        let certificate = certificate_file(recorded).unwrap_or_default();
        for kept in recorded.iter().rev() {
            files::undo(kept, &|text| browsers::firefox_without(text, certificate))?;
        }
        update(true)
    }
}
