//! What is installed (`Versions`).

use super::behind::Behind;
use super::moment::{clock, moment};
use crate::service_watch::known_name;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_module::Owner;
use ornis_services::DiskRows;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::SystemTime;

/// The page of the releases, which only the browser of a person opens.
const DOWNLOAD: &str = "https://github.com/eribertocz/ornis/releases";

/// What this program is.
pub(super) const OWN: &str = env!("CARGO_PKG_VERSION");

impl Behind {
    /// Each module of the installed row with its version, then the bundled provider when it is on.
    pub(super) fn parts(&self) -> Vec<(String, String)> {
        let layout = self.office.layout();
        let sheets = DiskRows::new(layout.clone()).current_sheets().unwrap_or_default();
        let modules = sheets
            .iter()
            .map(|sheet| (sheet.module().as_str().to_owned(), sheet.version().as_str().to_owned()));
        let provider = layout.provider_settings().exists();
        let provider = provider.then(|| (Owner::Provider.as_str().to_owned(), ornis_identity::RELEASE.to_owned()));
        modules.chain(provider).collect()
    }

    /// When the installed row took its place: the updater replaces the stable path then, and nothing else does (PRC-5.8).
    fn installed(&self) -> Option<SystemTime> {
        let current = std::fs::symlink_metadata(self.office.layout().current()).ok()?;
        current.modified().ok()
    }
}

/// `getVersions`.
pub(super) fn versions(behind: &Arc<Behind>, _: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let installed = behind.installed().ok_or(Refusal::failed())?;
    let part = |(service, version): (String, String)| -> Value {
        let name = (service != Owner::Provider.as_str()).then(|| known_name(&service));
        json!({ "service": service, "name": name, "version": version })
    };
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "row": OWN,
        "installed": moment(installed, &zone),
        "parts": behind.parts().into_iter().map(part).collect::<Vec<_>>(),
        "download": DOWNLOAD,
    })))
}
