//! Running the bundled provider (IDP-4.7): its settings at each start, the port that it opens for itself, the
//! one renewal of its folder after an end by force, and the wait until it answers.

use crate::identity::provider_host::{ProviderHost, ProviderPhase};
use crate::office::OfficeError;
use ornis_clock::Deadline;
use ornis_identity::exchange::{LocalProvider, Request};
use ornis_identity::{ProviderError, Settings};
use ornis_module::{Layout, PROVIDER_SETTINGS, ProviderPlace, provider_secret};
use ornis_random::{Randomness, RandomnessError, TaskIdentifier};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How long it may take to answer: then it is down (IDP-4.7) [Default].
pub const LONGEST_START: Duration = Duration::from_secs(180);
/// The time between two looks while it starts.
const LOOK: Duration = Duration::from_millis(500);
/// How often it is started with another port of its own before it counts as down.
const TRIES: usize = 4;
/// Where the port of its own is drawn: below those that Linux and Windows give to any program that connects.
const OWN_PORTS: std::ops::Range<u16> = 20_000..32_768;
/// Its setting that is there only in a preparation.
const PREPARATION_KEY: &str = "STATIC_API_KEY_FILE";
/// Its setting with that port.
const OWN_PORT: &str = "CLUSTER_PORT";

/// Why the provider does not answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// The updater or the system did not do its part.
    Office(OfficeError),
    /// It did not answer in its time.
    Silent,
    /// It answered, and not what it should.
    Provider(ProviderError),
    /// The source of randomness failed.
    Randomness,
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Office(error) => write!(formatter, "the service of the provider did not do it: {error:?}"),
            Self::Silent => formatter.write_str("the provider does not answer"),
            Self::Provider(error) => error.fmt(formatter),
            Self::Randomness => formatter.write_str("the source of randomness failed"),
        }
    }
}

impl std::error::Error for RunError {}

impl From<OfficeError> for RunError {
    fn from(error: OfficeError) -> Self {
        Self::Office(error)
    }
}

impl From<ProviderError> for RunError {
    fn from(error: ProviderError) -> Self {
        Self::Provider(error)
    }
}

impl From<RandomnessError> for RunError {
    fn from(_: RandomnessError) -> Self {
        Self::Randomness
    }
}

/// What the installation decides for its provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderAddress {
    /// Its address, without a final `/`: its issuer (IDP-6.4).
    pub issuer: String,
    /// The port of that address.
    pub port: u16,
    /// Where it listens while it works (NET-4.3).
    pub listens_on: Ipv4Addr,
    /// The hosts that receive its sign-out notices (IDP-7.8).
    pub notified: BTreeSet<String>,
    /// Whether the certificates of the installation are of its own authority, which it then trusts.
    pub has_own_authority: bool,
}

/// Runs the provider.
pub struct ProviderRun {
    host: Arc<dyn ProviderHost>,
    way: Arc<dyn LocalProvider>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    layout: Layout,
    address: ProviderAddress,
    look: Duration,
    /// Who starts it now: a task, or the look of every minute.
    turn: Mutex<()>,
    /// Whether its folder was renewed since this program started: it is, at most once.
    was_renewed: AtomicBool,
}

impl ProviderRun {
    /// The provider of `address`, which `host` runs and `way` reaches.
    pub const fn new(
        host: Arc<dyn ProviderHost>,
        way: Arc<dyn LocalProvider>,
        randomness: Arc<dyn Randomness + Send + Sync>,
        layout: Layout,
        address: ProviderAddress,
    ) -> Self {
        Self {
            host,
            way,
            randomness,
            layout,
            address,
            look: LOOK,
            turn: Mutex::new(()),
            was_renewed: AtomicBool::new(false),
        }
    }

    /// The same, that looks again after `look` while the provider starts.
    #[must_use]
    pub const fn looking(mut self, look: Duration) -> Self {
        self.look = look;
        self
    }

    /// The service.
    pub fn host(&self) -> &dyn ProviderHost {
        self.host.as_ref()
    }

    /// The settings of a start (IDP-4.7): in a preparation it answers only this computer, and has its
    /// administration key (IDP-4.4).
    fn settings(&self, in_preparation: bool, own_port: u16) -> BTreeMap<String, String> {
        let secret = |name| self.layout.provider_secret(name);
        let (state, key) = (
            self.layout.provider_place(ProviderPlace::Current),
            secret(provider_secret::PREPARATION_KEY),
        );
        let authorities = secret(provider_secret::AUTHORITIES);
        let listens_on = if in_preparation {
            Ipv4Addr::LOCALHOST
        } else {
            self.address.listens_on
        };
        let settings = Settings {
            address: &self.address.issuer,
            listens_on: IpAddr::V4(listens_on),
            port: self.address.port,
            own_port,
            notified: self.address.notified.clone(),
            state: &state,
            encryption_key: &secret(provider_secret::ENCRYPTION_KEY),
            certificate: &secret(provider_secret::CERTIFICATE),
            certificate_key: &secret(provider_secret::CERTIFICATE_KEY),
            roots: self.address.has_own_authority.then_some(authorities.as_path()),
            preparation_key: in_preparation.then_some(key.as_path()),
        };
        let mut settings = settings.environment();
        // The updater gives the others, whatever is written here.
        settings.retain(|name, _| PROVIDER_SETTINGS.contains(&name.as_str()));
        settings
    }

    fn draw_port(&self) -> Result<u16, RandomnessError> {
        let mut bytes = [0; 2];
        self.randomness.fill(&mut bytes)?;
        let count = OWN_PORTS.end - OWN_PORTS.start;
        Ok(OWN_PORTS.start + u16::from_be_bytes(bytes) % count)
    }

    /// Start it again with its settings, and wait until it answers. In a preparation nobody else reaches it.
    pub fn restart(&self, task: TaskIdentifier, in_preparation: bool) -> Result<(), RunError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.start_again(task, in_preparation)
    }

    fn start_again(&self, task: TaskIdentifier, in_preparation: bool) -> Result<(), RunError> {
        let end = Deadline::after(LONGEST_START);
        for _ in 0..TRIES {
            // Another program may have the port of its own: each try has another (IDP-4.7, case 5p).
            let own_port = self.draw_port()?;
            self.host.stop(task)?;
            self.host.configure(self.settings(in_preparation, own_port))?;
            self.host.start(task)?;
            if self.wait(task, &end)? {
                return Ok(());
            }
        }
        Err(RunError::Silent)
    }

    /// Wait until it answers; `false` when it ended before that.
    fn wait(&self, task: TaskIdentifier, end: &Deadline) -> Result<bool, RunError> {
        while end.remaining().is_some() {
            match self.host.phase() {
                ProviderPhase::Ready if self.answers() => return Ok(true),
                ProviderPhase::Locked if !self.renew(task)? => return Err(RunError::Silent),
                ProviderPhase::Off | ProviderPhase::Stopped => return Ok(false),
                _ => std::thread::sleep(self.look),
            }
        }
        Err(RunError::Silent)
    }

    /// Whether it answers at its address, with a certificate of its name.
    fn answers(&self) -> bool {
        let request = Request {
            method: "GET".to_owned(),
            target: "/healthz".to_owned(),
            ..Request::default()
        };
        let answer = self.way.exchange(&request);
        answer.is_ok_and(|answer| (200..300).contains(&answer.status))
    }

    /// Give it a new folder, unless that was already done since this program started.
    fn renew(&self, task: TaskIdentifier) -> Result<bool, RunError> {
        if self.was_renewed.swap(true, Ordering::SeqCst) {
            return Ok(false);
        }
        self.host.stop(task)?;
        self.host.renew(task)?;
        Ok(true)
    }

    /// Look at it once, and do what brings it back. Whether it answers. One that a task starts, or that a
    /// preparation left with its key, is let alone: its page of the first administrator may be open (IDP-4.10).
    pub fn look(&self, task: TaskIdentifier) -> Result<bool, RunError> {
        let Ok(_turn) = self.turn.try_lock() else {
            return Ok(false);
        };
        let settings = self.host.settings();
        if settings.is_none_or(|settings| settings.contains_key(PREPARATION_KEY)) {
            return Ok(false);
        }
        match self.host.phase() {
            ProviderPhase::Ready => {
                if !self.is_current() {
                    // Another release of `ornis`, or another module, changed them (IDP-3.2, IDP-7.8).
                    self.start_again(task, false)?;
                }
                Ok(self.answers())
            }
            ProviderPhase::Locked => Ok(self.renew(task)? && self.answers()),
            // The service manager gave up: another port of its own may be all that it needs.
            ProviderPhase::Stopped => self.start_again(task, false).map(|()| true),
            ProviderPhase::Off | ProviderPhase::Starting => Ok(false),
        }
    }

    /// Whether it runs with the settings that this program gives.
    fn is_current(&self) -> bool {
        let Some(found) = self.host.settings() else {
            return false;
        };
        let own_port = found.get(OWN_PORT).and_then(|port| port.parse().ok());
        own_port.is_some_and(|own_port| found == self.settings(false, own_port))
    }
}
