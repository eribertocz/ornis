//! The trust of Linux: the store of the system, which each family of distributions keeps in its own folder,
//! and the policies of the browsers.

use crate::store::{Kept, Root, TrustError, TrustStore};
use crate::{browsers, files, pem};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The store of one family of distributions.
struct Store {
    /// The folder of the authorities that an administrator adds.
    folder: &'static str,
    /// The tool that takes them from there, and its name.
    tool: [&'static str; 2],
    /// What the tool makes, and the programs read.
    bundle: &'static str,
}

/// Those of Debian and Ubuntu, of Fedora and Red Hat, of SUSE and of Arch.
const STORES: [Store; 4] = [
    Store {
        folder: "/usr/local/share/ca-certificates",
        tool: ["/usr/sbin/update-ca-certificates", "update-ca-certificates"],
        bundle: "/etc/ssl/certs/ca-certificates.crt",
    },
    Store {
        folder: "/etc/pki/ca-trust/source/anchors",
        tool: ["/usr/bin/update-ca-trust", "update-ca-trust"],
        bundle: "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    },
    Store {
        folder: "/etc/pki/trust/anchors",
        tool: ["/usr/sbin/update-ca-certificates", "update-ca-certificates"],
        bundle: "/var/lib/ca-certificates/ca-bundle.pem",
    },
    Store {
        folder: "/etc/ca-certificates/trust-source/anchors",
        tool: ["/usr/bin/update-ca-trust", "update-ca-trust"],
        bundle: "/etc/ca-certificates/extracted/tls-ca-bundle.pem",
    },
];

/// The trust of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinuxTrust;

/// The store of this distribution.
fn store() -> Option<Store> {
    let is_here = |store: &Store| Path::new(store.folder).is_dir() && Path::new(store.tool[0]).exists();
    STORES.into_iter().find(is_here)
}

/// Whether the programs of this computer find the certificate `pem` in the store: its files alone say nothing,
/// because the tool that reads them may have been cut (PRC-5.8).
fn is_in_the_bundle(pem: &str) -> Result<bool, TrustError> {
    let Some(store) = store() else { return Ok(false) };
    let bundle = files::read_any(Path::new(store.bundle))?.unwrap_or_default();
    Ok(pem::has(&bundle, pem))
}

/// Let the system read its folder again. After something was removed, the tool of Debian and SUSE makes
/// everything anew: otherwise it leaves the links to what is gone.
fn update(is_removed: bool) -> Result<(), TrustError> {
    let Some(Store { tool: [tool, name], .. }) = store() else {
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
        .any(|store| Path::new(path).parent() == Some(Path::new(store.folder)))
}

/// The certificate file among `kept`.
fn certificate_file(kept: &[Kept]) -> Option<(&str, &str)> {
    kept.iter().find_map(|kept| match kept {
        Kept::File { path, after, .. } if is_in_a_store(path) => Some((path.as_str(), after.as_str())),
        _ => None,
    })
}

/// The text of `path` that somebody changed, without what was added for the certificate `pem` of `file`: `None`
/// when nothing of it is there. A text where it cannot be told apart is an error, and stays recorded.
fn without_own(path: &str, text: &str, (file, pem): (&str, &str)) -> Result<Option<String>, TrustError> {
    if path == file {
        return Ok(pem::without(text, pem));
    }
    if path == browsers::FIREFOX {
        return browsers::firefox_without(text, file);
    }
    browsers::chromium_without(text, &pem::body(pem))
}

impl TrustStore for LinuxTrust {
    fn plan(&self, root: Root<'_>) -> Result<Vec<Kept>, TrustError> {
        let folder = store().ok_or(TrustError::NoStore)?.folder;
        let file = free_name(Path::new(folder));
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

    fn trust(&self, root: Root<'_>, plan: &[Kept]) -> Result<(), TrustError> {
        plan.iter().try_for_each(files::apply)?;
        update(false)?;
        // The tool may leave out a certificate and say nothing.
        is_in_the_bundle(root.pem)?
            .then_some(())
            .ok_or(TrustError::Failed(ErrorKind::InvalidData))
    }

    fn is_trusted(&self, recorded: &[Kept]) -> Result<bool, TrustError> {
        let Some((file, pem)) = certificate_file(recorded) else {
            return Ok(false);
        };
        for kept in recorded {
            let Kept::File { path, .. } = kept else {
                continue;
            };
            let now = files::read_any(Path::new(path))?;
            // A person may have changed the rest of these policies.
            let now = now.unwrap_or_default();
            let is_there = match path.as_str() {
                path if path == file => pem::has(&now, pem),
                browsers::FIREFOX => now.contains(file),
                _ => now.contains(&pem::body(pem)),
            };
            if !is_there {
                return Ok(false);
            }
        }
        is_in_the_bundle(pem)
    }

    fn forget(&self, recorded: &[Kept]) -> Result<(), TrustError> {
        if recorded.is_empty() {
            return Ok(());
        }
        let own = certificate_file(recorded).unwrap_or_default();
        // One file that cannot be put back does not keep the others trusted.
        let mut result = Ok(());
        for kept in recorded.iter().rev() {
            result = result.and(files::undo(kept, &|path, text| without_own(path, text, own)));
        }
        update(true)?;
        result
    }
}
