//! The service of the page of a pause (NET-4.7), and what it is told.

use crate::layout::{Layout, System};
use crate::memory::most_processes;
use crate::name::{Owner, ServiceName};
use crate::role::{Role, Service};
use crate::secrets::{SecretKind, SecretPlace, secret_places};
use crate::service::HostedSettings;
use crate::services::Installation;
use ornis_findings::Module;
use ornis_release_sheet::ReleaseSheet;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The name of its program, without `.exe`.
const PROGRAM: &str = "ornis-pause-page";
/// Whose name and certificate it has.
const OWNER: Owner = Owner::Module(Module::Ceyx);
/// The most bytes of its logs, which are those of a command.
const LOG_BYTES: u64 = 5_000_000;
/// The most memory that it may use: a fixed number of connections needs far less.
const MEMORY_BYTES: u64 = 64 << 20;

/// The names of its settings, which the program reads from its environment.
pub mod page_setting {
    /// Where it listens.
    pub const LISTEN: &str = "ORNIS_PAUSE_LISTEN";
    /// The file of the certificate, which only the updater gives.
    pub const CERTIFICATE: &str = "ORNIS_PAUSE_CERTIFICATE";
    /// The file of its key, which only the updater gives.
    pub const KEY: &str = "ORNIS_PAUSE_KEY";
    /// The language of the installation.
    pub const LANGUAGE: &str = "ORNIS_PAUSE_LANGUAGE";
    /// The host of the console.
    pub const CONSOLE: &str = "ORNIS_PAUSE_CONSOLE";
    /// The hour until which a task lasts.
    pub const UNTIL: &str = "ORNIS_PAUSE_UNTIL";
    /// The zone of that hour.
    pub const ZONE: &str = "ORNIS_PAUSE_ZONE";
    /// Those that `ornis` gives: with any other the page does not start.
    pub const GIVEN: [&str; 5] = [CONSOLE, LANGUAGE, LISTEN, UNTIL, ZONE];
}

impl Layout {
    /// The file with the settings of the page of a pause.
    pub fn pause_page_settings(&self) -> PathBuf {
        self.configuration(OWNER).join("pause-page.json")
    }
}

impl ServiceName {
    /// The service of the page of a pause.
    pub fn pause_page() -> Self {
        OWNER.command("pause-page")
    }
}

/// The certificate of `sheet` and its key, when it has both.
fn certificate(sheet: &ReleaseSheet, layout: &Layout) -> Option<[SecretPlace; 2]> {
    let places = secret_places(sheet, OWNER, layout);
    let of = |kind| places.iter().find(|place| place.kind == kind).cloned();
    Some([of(SecretKind::Certificate)?, of(SecretKind::CertificateKey)?])
}

impl Installation {
    /// The files of Ceyx that the page of a pause reads: its certificate and its key. None without Ceyx.
    pub fn pause_page_certificate(&self) -> Vec<SecretPlace> {
        let certificate = self
            .sheet(Module::Ceyx)
            .and_then(|sheet| certificate(sheet, self.layout()));
        certificate.into_iter().flatten().collect()
    }

    /// The service of the page, where `sheet` is that of Ceyx. Without a certificate there is no page.
    pub(crate) fn pause_page(&self, sheet: &ReleaseSheet) -> Option<Service> {
        let layout = self.layout();
        let [certificate, key] = certificate(sheet, layout)?.map(|place| place.path);
        let mut hosted = self.hosted(
            OWNER,
            ServiceName::pause_page(),
            layout.program(Owner::Ornis, PROGRAM),
            Vec::new(),
        );
        let own = [(page_setting::CERTIFICATE, &certificate), (page_setting::KEY, &key)];
        let own = own.map(|(name, path)| (name.to_owned(), path.display().to_string()));
        let file = layout.pause_page_settings();
        hosted.settings = Some(HostedSettings {
            file: file.clone(),
            names: page_setting::GIVEN.map(str::to_owned).into(),
            own: BTreeMap::from(own),
        });
        hosted.log_bytes = LOG_BYTES;
        hosted.memory_bytes = Some(MEMORY_BYTES);
        hosted.most_processes = Some(most_processes(layout.system()));
        Some(Service {
            name: hosted.service.clone(),
            role: Role::PausePage,
            owner: OWNER,
            hosted,
            // It writes nothing, not even a log: what it says is lost, and its state is what the manager tells.
            writes: Vec::new(),
            groups: Vec::new(),
            is_read: false,
            has_low_port: layout.system() == System::Linux,
            only_reads: vec![certificate, key, file],
            longest_seconds: None,
        })
    }
}
