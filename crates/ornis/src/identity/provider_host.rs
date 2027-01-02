//! The bundled provider as a service of this computer: what `ornis` asks of the updater, of the service manager
//! and of its own files (IDP-4.7).

use crate::office::{Office, OfficeError, replace_shared};
use crate::updater_call::{Action, Operation, Secret as Given, ask};
use ornis_durable::Version;
use ornis_identity::{IMAGES, Image, Secret};
use ornis_module::{Hosted, Owner, ProviderSettings, ROTATE_KEY, provider_secret};
use ornis_random::TaskIdentifier;
use ornis_services::{Phase, SystemError};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// What the provider writes when it does not start because it was ended by force (IDP-4.7).
const LOCKED: &str = "already one instance of Pocket ID running";
/// What it writes at each start, before that.
const STARTS: &str = "Server listening";
/// How much of the end of its log is read.
const TAIL: u64 = 64 * 1024;

/// What the provider is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderPhase {
    /// It was never turned on, or it is off.
    Off,
    /// It runs and its probe ended well.
    Ready,
    /// It is starting.
    Starting,
    /// It does not start until the time of its last run has passed: only a new folder ends that.
    Locked,
    /// It does not run.
    Stopped,
}

/// The service of the provider, for the task that asks.
pub trait ProviderHost: Send + Sync {
    /// Turn it on or off (PRC-5.2, operation 9).
    fn turn(&self, task: TaskIdentifier, on: bool) -> Result<(), OfficeError>;

    /// Give it a certificate of its name (NET-2.7).
    fn give_leaf(&self, task: TaskIdentifier) -> Result<(), OfficeError>;

    /// Give it the administration key of a preparation, or take it away (IDP-4.4).
    fn give_key(&self, task: TaskIdentifier, key: Option<&Secret>) -> Result<(), OfficeError>;

    /// The settings that it has, when it is on and has some.
    fn settings(&self) -> Option<BTreeMap<String, String>>;

    /// Write its settings, for its next start.
    fn configure(&self, settings: BTreeMap<String, String>) -> Result<(), OfficeError>;

    /// Write the images of its pages that it does not have as this release has them (IDP-3.2). Whether it has them all.
    fn give_images(&self) -> bool;

    /// Whether it has them all.
    fn has_images(&self) -> bool;

    /// Ask for its start, without waiting.
    fn start(&self, task: TaskIdentifier) -> Result<(), OfficeError>;

    /// Stop it, and wait until it has ended.
    fn stop(&self, task: TaskIdentifier) -> Result<(), OfficeError>;

    /// Make another key in the place of the one that signs its tokens, while it is stopped (SEC-5.1). When it fails, the key
    /// is the one of before.
    fn rotate_key(&self, task: TaskIdentifier) -> Result<(), OfficeError>;

    /// Give it a new folder and start it (PRC-5.2, operation 11).
    fn renew(&self, task: TaskIdentifier) -> Result<(), OfficeError>;

    /// What it is doing.
    fn phase(&self) -> ProviderPhase;
}

/// The one of this computer.
#[derive(Clone)]
pub struct OfficeProvider {
    office: Office,
}

impl OfficeProvider {
    /// The provider of `office`.
    pub const fn new(office: Office) -> Self {
        Self { office }
    }

    fn ask(&self, task: TaskIdentifier, operation: &Operation) -> Result<(), OfficeError> {
        ask(self.office.updater.as_ref(), task, operation).map_err(OfficeError::Updater)
    }

    fn write(&self, task: TaskIdentifier, secret: Given) -> Result<(), OfficeError> {
        let module = Owner::Provider.as_str().to_owned();
        self.ask(task, &Operation::WriteSecret { module, secret })
    }

    fn file(&self) -> PathBuf {
        self.office.layout().provider_settings()
    }

    /// Whether its last start ended because it was ended by force before.
    fn is_locked(&self) -> bool {
        let folder = self.office.layout().logs(Owner::Provider);
        let service = Owner::Provider.service().to_string();
        let newest = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let newest = newest.map(|entry| entry.path()).filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            // The logs of its commands begin with the same name.
            let number = name.strip_prefix(&service).and_then(|rest| rest.strip_suffix(".jsonl"));
            number.is_some_and(|number| {
                number
                    .strip_prefix('-')
                    .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
            })
        });
        let Some(end) = newest.max().and_then(|path| end_of(&path).ok()) else {
            return false;
        };
        let last = |text| end.rfind(text);
        last(LOCKED).is_some_and(|locked| last(STARTS).is_none_or(|starts| starts < locked))
    }
}

/// Whether `file` has `image`.
fn is_it(file: &Path, image: &Image) -> bool {
    std::fs::read(file).is_ok_and(|content| content == image.content)
}

/// The last [`TAIL`] bytes of the file `path`.
fn end_of(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(TAIL)))?;
    let mut bytes = Vec::new();
    file.take(TAIL).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

impl ProviderHost for OfficeProvider {
    fn turn(&self, task: TaskIdentifier, on: bool) -> Result<(), OfficeError> {
        self.ask(task, &Operation::Provider { on })
    }

    fn give_leaf(&self, task: TaskIdentifier) -> Result<(), OfficeError> {
        self.write(task, Given::Leaf { again: false })
    }

    fn give_key(&self, task: TaskIdentifier, key: Option<&Secret>) -> Result<(), OfficeError> {
        let secret = Given::Given {
            key: provider_secret::PREPARATION_KEY.to_owned(),
            value: key.map(|key| key.expose().to_owned()),
        };
        self.write(task, secret)
    }

    fn settings(&self) -> Option<BTreeMap<String, String>> {
        let read: ProviderSettings = serde_json::from_slice(&std::fs::read(self.file()).ok()?).ok()?;
        Some(read.settings)
    }

    fn configure(&self, settings: BTreeMap<String, String>) -> Result<(), OfficeError> {
        let document = ProviderSettings {
            version: Version,
            settings,
        };
        let bytes = serde_json::to_vec(&document).map_err(|_| SystemError::Failed(ErrorKind::InvalidData, None))?;
        Ok(replace_shared(&self.file(), &bytes)?)
    }

    fn give_images(&self) -> bool {
        // The provider reads them where it reads its settings.
        let give = |image: &Image| {
            let file = self.file().with_file_name(image.file);
            is_it(&file, image) || replace_shared(&file, image.content).is_ok()
        };
        IMAGES.iter().all(give)
    }

    fn has_images(&self) -> bool {
        IMAGES
            .iter()
            .all(|image| is_it(&self.file().with_file_name(image.file), image))
    }

    fn start(&self, task: TaskIdentifier) -> Result<(), OfficeError> {
        self.office.act(task, &Owner::Provider.service(), Action::Start)
    }

    fn stop(&self, task: TaskIdentifier) -> Result<(), OfficeError> {
        self.office.act(task, &Owner::Provider.service(), Action::Stop)
    }

    fn rotate_key(&self, task: TaskIdentifier) -> Result<(), OfficeError> {
        self.office.run(task, &Owner::Provider.command(ROTATE_KEY))
    }

    fn renew(&self, task: TaskIdentifier) -> Result<(), OfficeError> {
        self.ask(task, &Operation::RenewProvider {})
    }

    fn phase(&self) -> ProviderPhase {
        if !self.file().exists() {
            return ProviderPhase::Off;
        }
        let file = self.office.layout().hosted(&Owner::Provider.service());
        let hosted = std::fs::read(file).ok();
        let hosted: Option<Hosted> = hosted.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let manager = &self.office.services.manager;
        let status = hosted.as_ref().map(|hosted| manager.status(&hosted.service));
        match (hosted, status) {
            (Some(hosted), Some(Ok(_))) if manager.is_ready(&hosted) => ProviderPhase::Ready,
            _ if self.is_locked() => ProviderPhase::Locked,
            (_, Some(Ok(status))) if matches!(status.phase, Phase::Starting | Phase::Running) => {
                ProviderPhase::Starting
            }
            _ => ProviderPhase::Stopped,
        }
    }
}
