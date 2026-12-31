//! The state of each piece (ADM-2.3): `ornis` runs its probe every 30 seconds, and three failures in a row are red.

use crate::service_watch::{DownCause, Services, cause_of, known_name};
use ornis_clock::{Clock, Deadline};
use ornis_module::{Hosted, Owner};
use ornis_notices::{Board, Cause, Severity, Viewer};
use ornis_services::{Phase, read_foreign};
use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

/// How often each probe runs [Default].
const EVERY: Duration = Duration::from_secs(30);
/// How long one may take: twice what DLV-8.4 gives it.
const PROBE_TIME: Duration = Duration::from_secs(10);
/// How often its end is looked at.
const LOOK: Duration = Duration::from_millis(50);
/// The failures in a row that are red.
const FAILURES: u32 = 3;
/// The most bytes of the settings of a service.
const LONGEST_SETTINGS: u64 = 64 * 1024;

/// Asks a service whether it answers.
pub trait Probe: Send + Sync {
    /// Whether the probe of `service` ends with 0 now (DLV-8.4).
    fn answers(&self, service: &Hosted) -> bool;
}

/// The probe that the release sheet of the module gives: a command of its own program.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProgramProbe;

impl Probe for ProgramProbe {
    fn answers(&self, service: &Hosted) -> bool {
        let Some(probe) = &service.probe else {
            // One without a probe answers while it runs.
            return true;
        };
        let Some(settings) = settings_of(service) else {
            return false;
        };
        let mut command = Command::new(&service.program);
        command.envs(settings).args(probe);
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let Ok(mut child) = command.spawn() else {
            return false;
        };
        let end = Deadline::after(PROBE_TIME);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return status.success(),
                Ok(None) if end.remaining().is_some() => std::thread::sleep(LOOK),
                _late_or_lost => {
                    let _ended = child.kill().and_then(|()| child.wait());
                    return false;
                }
            }
        }
    }
}

/// The environment variables of `service`, only those that the updater allowed; `None` when they cannot be read.
fn settings_of(service: &Hosted) -> Option<BTreeMap<String, String>> {
    let Some(settings) = &service.settings else {
        return Some(BTreeMap::new());
    };
    let bytes = read_foreign(&settings.file, LONGEST_SETTINGS).ok()??;
    let given: ornis_module::ProviderSettings = serde_json::from_slice(&bytes).ok()?;
    let mut all = given.settings;
    all.retain(|name, value| settings.names.contains(name) && !value.contains('\0'));
    all.extend(settings.own.clone());
    Some(all)
}

/// A probe for tests, which fails for the modules that a test names.
#[derive(Clone, Debug, Default)]
pub struct SimulatedProbe(Arc<Mutex<Vec<String>>>);

impl SimulatedProbe {
    /// From now on only `modules` do not answer.
    pub fn fail(&self, modules: &[&str]) {
        let modules = modules.iter().map(|module| (*module).to_owned()).collect();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = modules;
    }
}

impl Probe for SimulatedProbe {
    fn answers(&self, service: &Hosted) -> bool {
        let failing = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        !service.held_as.as_ref().is_some_and(|module| failing.contains(module))
    }
}

/// What is known of one piece.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Seen {
    failures: u32,
    since: Option<SystemTime>,
    cause: Option<DownCause>,
}

/// How a piece is, as a person sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Standing {
    /// It answers.
    Works,
    /// A person stopped it with a pause (PRC-3.2).
    Paused,
    /// It failed once or twice, or a notice of attention is open for it.
    Attention,
    /// It failed three times in a row, or has a severe notice.
    Down,
}

impl Standing {
    /// The word of the document.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Works => "works",
            Self::Paused => "paused",
            Self::Attention => "attention",
            Self::Down => "down",
        }
    }
}

/// One piece.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Its stable identifier.
    pub service: String,
    /// The name that a person knows; `None` for the bundled provider.
    pub name: Option<String>,
    /// How it is.
    pub standing: Standing,
    /// Since when it does not work.
    pub since: Option<SystemTime>,
    /// Why, when it is down.
    pub cause: Option<DownCause>,
}

#[derive(Default)]
struct Known {
    checked: Option<SystemTime>,
    seen: BTreeMap<String, Seen>,
}

/// The pieces of the installation. Its copies are the same.
#[derive(Clone)]
pub struct Pieces {
    services: Services,
    probe: Arc<dyn Probe>,
    clock: Arc<dyn Clock + Send + Sync>,
    known: Arc<Mutex<Known>>,
    /// One look at a time.
    looking: Arc<Mutex<()>>,
}

impl Pieces {
    /// The pieces of `services`, that `probe` asks.
    pub fn new(services: Services, probe: Arc<dyn Probe>, clock: Arc<dyn Clock + Send + Sync>) -> Self {
        Self {
            services,
            probe,
            clock,
            known: Arc::default(),
            looking: Arc::default(),
        }
    }

    /// What the service manager knows of each module, by its name.
    pub fn hosted(&self) -> Vec<(String, Hosted)> {
        self.services.modules()
    }

    /// Whether `service` works at this moment.
    pub fn works(&self, service: &Hosted) -> bool {
        let status = self.services.manager.status(&service.service);
        status.is_ok_and(|status| status.phase == Phase::Running) && self.probe.answers(service)
    }

    /// Why `service` does not work.
    pub(super) fn cause_of(&self, service: &Hosted) -> DownCause {
        let status = self.services.manager.status(&service.service);
        status.map_or(DownCause::Unknown, |status| cause_of(service, status))
    }

    /// Run every probe once. What was known stays there until the end, so that nobody sees fewer pieces meanwhile.
    pub fn look(&self) {
        let _alone = self.looking.lock().unwrap_or_else(PoisonError::into_inner);
        let mut seen = self.known.lock().unwrap_or_else(PoisonError::into_inner).seen.clone();
        let modules = self.services.modules();
        seen.retain(|module, _| modules.iter().any(|(known, _)| known == module));
        for (module, hosted) in modules {
            let piece = seen.entry(module).or_default();
            if self.works(&hosted) {
                *piece = Seen::default();
                continue;
            }
            piece.failures = piece.failures.saturating_add(1);
            piece.since = piece.since.or_else(|| Some(self.clock.now()));
            piece.cause = Some(self.cause_of(&hosted));
        }
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        *known = Known {
            checked: Some(self.clock.now()),
            seen,
        };
    }

    /// When the last look ended, and every piece with the notices of `board` that `viewer` sees: Ceyx first, `ornis` last.
    /// `None` before the first look.
    pub fn now(&self, board: &Board, viewer: &Viewer, paused: &[String]) -> Option<(SystemTime, Vec<Piece>)> {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let checked = known.checked?;
        let notices = board.seen_by(viewer);
        let severity = |module: &str| {
            let of_it = notices.iter().filter(|notice| is_of(&notice.cause, module));
            of_it.map(|notice| notice.cause.severity()).max()
        };
        let mut pieces: Vec<Piece> = known
            .seen
            .iter()
            .map(|(module, seen)| piece_of(module, seen, severity(module), paused.contains(module)))
            .collect();
        pieces.push(piece_of(
            Owner::Ornis.as_str(),
            &Seen::default(),
            severity(Owner::Ornis.as_str()),
            false,
        ));
        pieces.sort_by_key(|piece| place_of(&piece.service));
        Some((checked, pieces))
    }

    /// Look every 30 seconds in a thread of its own, for as long as the result is kept.
    pub fn follow(self) -> std::io::Result<Following> {
        let (alive, ended) = channel::<()>();
        let go_on = move || loop {
            self.look();
            if ended.recv_timeout(EVERY) != Err(RecvTimeoutError::Timeout) {
                return;
            }
        };
        let thread = std::thread::Builder::new().name("probes".to_owned()).spawn(go_on)?;
        Ok(Following {
            _alive: alive,
            _thread: thread,
        })
    }
}

/// The looks in their thread, which end when this is dropped.
pub struct Following {
    _alive: Sender<()>,
    _thread: JoinHandle<()>,
}

/// Whether `cause` is of the service `module`.
fn is_of(cause: &Cause, module: &str) -> bool {
    match cause {
        Cause::MemoryNearLimit { service } => *service == known_name(module),
        Cause::LocalCallTaken => module == Owner::Ornis.as_str(),
        _ => false,
    }
}

/// The order in which the pieces are shown: what a person uses first.
fn place_of(service: &str) -> (usize, String) {
    let known = ["ceyx", "accipiter", "nucifraga"];
    let last = [Owner::Provider.as_str(), Owner::Ornis.as_str()];
    let place = known.iter().position(|one| *one == service);
    let from_the_end = last
        .iter()
        .position(|one| *one == service)
        .map(|place| known.len() + 1 + place);
    (place.or(from_the_end).unwrap_or(known.len()), service.to_owned())
}

fn piece_of(module: &str, seen: &Seen, severity: Option<Severity>, is_paused: bool) -> Piece {
    let standing = match (is_paused, seen.failures, severity) {
        (true, ..) => Standing::Paused,
        (_, FAILURES.., _) | (.., Some(Severity::Severe)) => Standing::Down,
        (_, 0, None) => Standing::Works,
        _ => Standing::Attention,
    };
    Piece {
        service: module.to_owned(),
        name: (module != Owner::Provider.as_str()).then(|| known_name(module)),
        since: seen.since.filter(|_| standing != Standing::Works),
        cause: seen.cause.clone().filter(|_| standing == Standing::Down),
        standing,
    }
}
