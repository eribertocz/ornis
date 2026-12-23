//! The services of the installation that do not answer (PRC-2.6).

use ornis_catalog::{Catalog, ErrorKey, ErrorMessage, Key, Message};
use ornis_clock::{Clock, Monotonic, Zone};
use ornis_findings::Code;
use ornis_module::{Hosted, Layout, ServiceName};
use ornis_services::{Phase, ServiceManager, Status};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How long a service may take to become ready.
const LONGEST_START: Duration = Duration::from_secs(120);

/// The last cause that a service reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownCause {
    /// It ended with this code, which its release sheet explains in its own words.
    Ended {
        /// The exit code.
        code: i32,
        /// Its meaning in the sheet.
        meaning: String,
    },
    /// It runs and does not answer.
    Silent,
    /// Nobody knows.
    Unknown,
}

/// A service that is down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownService {
    /// The name of its module.
    pub module: String,
    /// Since when it does not answer.
    pub since: SystemTime,
    /// The last cause.
    pub cause: DownCause,
}

impl DownService {
    /// What a person reads, in the language of `catalog`, with the time in `zone`.
    pub fn message(&self, catalog: &Catalog, zone: &Zone) -> ErrorMessage {
        let cause = match &self.cause {
            DownCause::Ended { code, meaning } => Message::new(Key::SERVICE_DOWN_ENDED)
                .with("code", code.to_string())
                .with("meaning", meaning),
            DownCause::Silent => Message::new(Key::SERVICE_DOWN_SILENT),
            DownCause::Unknown => Message::new(Key::SERVICE_DOWN_UNKNOWN),
        };
        ErrorMessage::new(ErrorKey::SERVICE_DOWN, Some(Code::ServiceDown.as_str()))
            .with("service", known_name(&self.module))
            .with("time", zone.written(self.since))
            .with("cause", catalog.render(&cause))
    }
}

/// The name that a person knows, such as Ceyx.
pub(crate) fn known_name(module: &str) -> String {
    let mut letters = module.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

/// The services of this computer that a task may hold: those of the modules.
#[derive(Clone)]
pub struct Services {
    /// The folders.
    pub layout: Layout,
    /// The service manager.
    pub manager: Arc<dyn ServiceManager>,
}

/// When a service was first seen without an answer.
#[derive(Clone, Copy)]
struct Unanswered {
    since: SystemTime,
    started: Duration,
    is_told: bool,
}

/// The watch of the services between two looks.
#[derive(Default)]
pub struct ServiceWatch {
    unanswered: BTreeMap<String, Unanswered>,
    down: Vec<DownService>,
}

impl Services {
    /// What the updater wrote of the service of each module. One that cannot be read is left out.
    pub(crate) fn modules(&self) -> Vec<(String, Hosted)> {
        let folder = self.layout.hosted(&ServiceName::ornis()).with_file_name("");
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let read = entries.filter_map(|entry| {
            let hosted: Hosted = serde_json::from_slice(&std::fs::read(entry.path()).ok()?).ok()?;
            Some((hosted.held_as.clone()?, hosted))
        });
        let mut modules: Vec<(String, Hosted)> = read.collect();
        modules.sort_by(|one, two| one.0.cmp(&two.0));
        modules
    }
}

/// Whether the service of `hosted`, which is in `status`, is ready.
fn is_ready(hosted: &Hosted, status: Status) -> bool {
    status.phase == Phase::Running && (hosted.probe.is_none() || hosted.ready_mark().exists())
}

fn cause_of(hosted: &Hosted, status: Status) -> DownCause {
    match (status.phase, status.exit) {
        (Phase::Running, _) => DownCause::Silent,
        (_, Some(code)) if code != 0 => {
            let known = u8::try_from(code).ok().and_then(|code| hosted.exit_codes.get(&code));
            known.map_or(DownCause::Unknown, |meaning| DownCause::Ended {
                code,
                meaning: meaning.clone(),
            })
        }
        _ => DownCause::Unknown,
    }
}

impl ServiceWatch {
    /// The services that are down, as the last look saw them, in the order of their names.
    pub fn down(&self) -> &[DownService] {
        &self.down
    }

    /// Look at every service once: those that are down now and were not at the last look.
    pub fn look(&mut self, services: &Services, clock: &dyn Clock, monotonic: &dyn Monotonic) -> Vec<DownService> {
        let mut before = std::mem::take(&mut self.unanswered);
        self.down.clear();
        let mut new = Vec::new();
        for (module, hosted) in services.modules() {
            // A state that cannot be read says nothing.
            let Ok(status) = services.manager.status(&hosted.service) else {
                continue;
            };
            // One that nobody started, that somebody stopped or that is held is not down.
            if status.phase == Phase::Stopped || is_ready(&hosted, status) {
                continue;
            }
            let elapsed = monotonic.elapsed();
            let mut seen = before.remove(&module).unwrap_or(Unanswered {
                since: clock.now(),
                started: elapsed,
                is_told: false,
            });
            let is_late = elapsed.saturating_sub(seen.started) >= LONGEST_START;
            if status.phase == Phase::Failed || is_late {
                let down = DownService {
                    module: module.clone(),
                    since: seen.since,
                    cause: cause_of(&hosted, status),
                };
                if !seen.is_told {
                    seen.is_told = true;
                    new.push(down.clone());
                }
                self.down.push(down);
            }
            self.unanswered.insert(module, seen);
        }
        new
    }
}
