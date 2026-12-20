//! The files of a published release (DLV-14.2): the list from the GitHub REST API, then every
//! listed file from its download address, following its redirect to one of the two download
//! hosts only. A failed listing, or a listed file that cannot be downloaded, is
//! `ORN_DLV_CHECK_INCOMPLETE` (DLV-14.7).

use crate::transport::{Answer, REDIRECT_HOSTS, Transport, https_host, is_allowed, path_segment};
use ornis_compatibility::{Project, identity};
use ornis_delivery_check::incomplete;
use ornis_findings::{Deliverer, Finding, ReleaseFileName, Version};
use ornis_release_files::{FileKind, NamedFile};
use serde_json::Value;
use std::fs::File;
use std::io::Write;
use std::path::Path;

/// The address of the repositories of GitHub, which every identity of CMP-6 starts with.
const GITHUB: &str = "https://github.com/";

/// What downloading a release gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Downloaded {
    /// The release was listed: the findings of the files that could not be downloaded.
    Listed(Vec<Finding>),
    /// The listing failed: `ORN_DLV_CHECK_INCOMPLETE` naming the sheet of the release.
    Unlisted(Finding),
}

/// The repository of the module, or of `ornis` (DLV-14.16), `<owner>/<name>`, as CMP-6 records it.
fn repository(module: Deliverer) -> Option<&'static str> {
    let project = match module {
        Deliverer::Ornis => Project::Ornis,
        Deliverer::Module(module) => Project::Module(module),
    };
    identity(project).repository.strip_prefix(GITHUB)
}

/// The names of the files of a release in the answer of the API: `assets[].name`, each a file
/// name and never a path.
fn asset_names(listing: &[u8]) -> Option<Vec<String>> {
    let listing: Value = serde_json::from_slice(listing).ok()?;
    let assets = listing.get("assets")?.as_array()?;
    let names = assets
        .iter()
        .filter_map(|asset| asset.get("name")?.as_str())
        .filter(|name| is_file_name(name))
        .map(str::to_owned)
        .collect();
    Some(names)
}

/// Whether a name can only be a file of the directory: no separator, not `.` or `..`.
fn is_file_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':', '\0'])
}

/// Downloads the files of the release of `module` and `version` into `directory`.
pub fn download_release(
    module: Deliverer,
    version: &Version,
    transport: &dyn Transport,
    directory: &Path,
) -> Downloaded {
    let sheet = NamedFile::new(module, version.clone(), FileKind::ReleaseSheet).name();
    let unlisted = || ReleaseFileName::new(sheet.as_str()).map(incomplete);
    let (Some(repository), Some(unlisted_finding)) = (repository(module), unlisted()) else {
        return Downloaded::Listed(Vec::new());
    };
    let tag = path_segment(&format!("v{}", version.as_str()));
    let listing_url = format!("https://api.github.com/repos/{repository}/releases/tags/{tag}");
    let mut listing = Vec::new();
    let names = match transport.get(&listing_url, &mut listing) {
        Ok(Answer { status: 200, .. }) => asset_names(&listing),
        _ => None,
    };
    let Some(names) = names else {
        return Downloaded::Unlisted(unlisted_finding);
    };
    let findings = names
        .iter()
        .filter(|name| {
            let url = format!("{GITHUB}{repository}/releases/download/{tag}/{}", path_segment(name));
            download_file(transport, &url, &directory.join(name)).is_err()
        })
        .filter_map(|name| ReleaseFileName::new(name.as_str()).map(incomplete))
        .collect();
    Downloaded::Listed(findings)
}

/// The file could not be downloaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NotDownloaded;

/// Downloads one file from its address, following at most one redirect, to a download host.
fn download_file(transport: &dyn Transport, url: &str, path: &Path) -> Result<(), NotDownloaded> {
    let result = (|| {
        let mut file = File::create(path).map_err(|_| NotDownloaded)?;
        let answer = transport.get(url, &mut file).map_err(|_| NotDownloaded)?;
        let answer = match (answer.status, answer.location) {
            (200, _) => answer_of(200),
            (301 | 302 | 303 | 307 | 308, Some(location)) if is_download_host(&location) => {
                transport.get(&location, &mut file).map_err(|_| NotDownloaded)?
            }
            _ => return Err(NotDownloaded),
        };
        if answer.status != 200 {
            return Err(NotDownloaded);
        }
        file.flush().map_err(|_| NotDownloaded)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

/// An answer of this status without a location.
const fn answer_of(status: u16) -> Answer {
    Answer { status, location: None }
}

/// Whether a redirect goes to one of the download hosts of DLV-14.2, over HTTPS.
fn is_download_host(location: &str) -> bool {
    is_allowed(location) && https_host(location).is_some_and(|host| REDIRECT_HOSTS.contains(&host))
}
