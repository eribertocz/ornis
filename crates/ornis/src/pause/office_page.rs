//! The page of a pause in the office door: a service of Ceyx, whose settings `ornis` writes (NET-4.7).

use super::page::{NotShown, Page, Shown};
use crate::language;
use crate::network::address::Address;
use crate::office::Office;
use crate::updater_call::Action;
use ornis_clock::ZoneSource;
use ornis_configuration::Configuration;
use ornis_durable::{SystemDisk, Version};
use ornis_findings::Module;
use ornis_module::{Owner, ProviderSettings, ServiceName, page_setting};
use ornis_names::Service;
use ornis_random::TaskIdentifier;
use ornis_services::{FOREIGN_LIMIT, Phase, SharedFolder, SystemError};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Whose name the page has.
const CEYX: Owner = Owner::Module(Module::Ceyx);
/// The unit of the hour: a time in the middle of a minute is told as its end.
const MINUTE: Duration = Duration::from_secs(60);

/// The page of this computer.
#[derive(Clone)]
pub struct OfficePage {
    /// The services, and the way to the updater.
    pub office: Office,
    /// The zone of the hours that it says (PRC-4.3).
    pub zone: Arc<dyn ZoneSource + Send + Sync>,
}

/// `instant`, or the end of its minute.
fn whole_minute(instant: SystemTime) -> SystemTime {
    let since = instant.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    let over = Duration::new(since.as_secs() % MINUTE.as_secs(), since.subsec_nanos());
    if over.is_zero() {
        instant
    } else {
        instant + (MINUTE - over)
    }
}

/// Let the page read the certificate of Ceyx again, when it is shown: nobody sees one that ended.
pub(crate) fn renew_page(office: &Office, task: TaskIdentifier) {
    let page = ServiceName::pause_page();
    let status = office.services.manager.status(&page);
    if status.is_ok_and(|status| status.phase == Phase::Running) {
        // One that does not start is started at the next look.
        let _started = office.act(task, &page, Action::Restart);
    }
}

impl OfficePage {
    /// What the page is told, from the configuration as it is now. Nothing of it is a secret.
    fn settings(&self, shown: Shown) -> Option<ProviderSettings> {
        let folder = SystemDisk::of_a_person(self.office.layout().configuration(Owner::Ornis));
        let configuration = Configuration::of_folder(&folder).ok()?;
        let address = Address::of(&configuration).or_else(|| Address::of_domain(&configuration))?;
        let language = configuration.language.unwrap_or_else(language::of_system);
        let mut settings = BTreeMap::from([
            (page_setting::CONSOLE, address.host_of(Service::Console)),
            (page_setting::LANGUAGE, language.code().to_owned()),
            (
                page_setting::LISTEN,
                SocketAddr::new(address.listen().into(), Service::Ceyx.port()).to_string(),
            ),
        ]);
        if let Shown::Maintenance { until } = shown {
            let (zone, until) = (self.zone.zone(), whole_minute(until));
            settings.insert(page_setting::UNTIL, zone.local(until).1.to_string());
            settings.insert(page_setting::ZONE, zone.identifier(until));
        }
        Some(ProviderSettings {
            version: Version,
            settings: settings
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
        })
    }

    /// Write `document`; whether it is another than the one that is there. The module may write in that folder too, so no
    /// link is followed.
    fn write(&self, document: &[u8]) -> std::io::Result<bool> {
        let file = self.office.layout().pause_page_settings();
        let wrong = || std::io::Error::from(ErrorKind::InvalidInput);
        let (folder, name) = file.parent().zip(file.file_name()).ok_or_else(wrong)?;
        let (folder, name) = (SharedFolder::open(folder)?, name.to_str().ok_or_else(wrong)?);
        if folder
            .read(name, FOREIGN_LIMIT)
            .is_ok_and(|there| there.as_deref() == Some(document))
        {
            return Ok(false);
        }
        folder.replace(name, document)?;
        // The page has an account of its own there, which reads nothing else of Ceyx.
        #[cfg(windows)]
        ornis_windows::let_services_read(&file)?;
        Ok(true)
    }

    fn phase(&self) -> Result<Phase, NotShown> {
        match self.office.services.manager.status(&ServiceName::pause_page()) {
            Err(SystemError::Unknown) => Err(NotShown::NoPage),
            status => Ok(status?.phase),
        }
    }
}

impl Page for OfficePage {
    fn show(&self, task: TaskIdentifier, shown: Shown) -> Result<(), NotShown> {
        let phase = self.phase()?;
        if !self.office.services.manager.has_ended(&CEYX.service())? {
            return Err(NotShown::Busy);
        }
        let settings = self.settings(shown).ok_or(NotShown::NoPage)?;
        let is_new = self.write(&serde_json::to_vec(&settings).map_err(std::io::Error::from)?)?;
        if is_new || !matches!(phase, Phase::Running | Phase::Starting) {
            // It reads what it says only when it starts.
            self.office.act(task, &ServiceName::pause_page(), Action::Restart)?;
        }
        Ok(())
    }

    fn hide(&self, task: TaskIdentifier) -> Result<(), NotShown> {
        match self.phase() {
            Err(NotShown::NoPage) => return Ok(()),
            Ok(Phase::Stopped) => {}
            // One that failed may be about to start again.
            Ok(_) => self.office.act(task, &ServiceName::pause_page(), Action::Stop)?,
            Err(error) => return Err(error),
        }
        // Without its settings it does not start, whoever asks for it.
        match std::fs::remove_file(self.office.layout().pause_page_settings()) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    fn is_shown(&self) -> bool {
        matches!(self.phase(), Ok(Phase::Running | Phase::Starting))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adm_3_1_the_hour_is_that_of_a_whole_minute_and_never_before_the_end() {
        let at = |seconds: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        assert_eq!(whole_minute(at(1_800_000_000)), at(1_800_000_000));
        assert_eq!(whole_minute(at(1_800_000_001)), at(1_800_000_060));
        assert_eq!(
            whole_minute(at(1_800_000_000) + Duration::from_millis(1)),
            at(1_800_000_060)
        );
    }
}
