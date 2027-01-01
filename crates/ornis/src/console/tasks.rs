//! The long tasks as a person follows them (ARC-3.3): the one that goes on, by its journal, and those that ended, by what the
//! program remembers of them and by the record.

use super::backing::told;
use super::moment::{clock, moment};
use super::steps::{Along, kind_of, steps_of};
use crate::backup::Work;
use ornis_clock::{Clock, Zone};
use ornis_console::Refusal;
use ornis_durable::{Disk, FileName};
use ornis_random::{Randomness, RandomnessError, TaskIdentifier};
use ornis_record::{Actor, Entry, Outcome, RECORD_FILE};
use ornis_task::{Engine, JOURNAL_FILE};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::Read;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// How many of the tasks of the console are remembered.
const REMEMBERED: usize = 64;

/// What the journal says of the task that goes on (`task.json`, PRC-7.4). A member that is not read here is of the engine.
#[derive(Clone, Debug, Deserialize)]
struct Journal {
    task: String,
    assistant: String,
    actor: Actor,
    #[serde(with = "ornis_clock::instant")]
    expected_end: SystemTime,
    interrupted: bool,
    progress: Progress,
}

#[derive(Clone, Debug, Deserialize)]
struct Progress {
    phase: String,
    step: Option<String>,
}

/// How a task ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ended {
    /// Well; `backup` is what a backup made.
    Finished { backup: Option<Value> },
    /// A step failed: why. Everything is as it was.
    Failed(Box<Refusal>),
}

/// A task that the console began.
#[derive(Clone, Debug)]
struct Begun {
    task: String,
    kind: &'static str,
    started: SystemTime,
    /// When it ends at the latest, when that is known.
    end: Option<SystemTime>,
    by: Actor,
    /// The last step of the engine that somebody saw: between its end and that of what follows it, the task is still there.
    step: Option<String>,
    ended: Option<(SystemTime, Ended)>,
}

/// Every task. Its copies are the same.
#[derive(Clone)]
pub struct Tasks {
    disk: Arc<dyn Disk>,
    clock: Arc<dyn Clock + Send + Sync>,
    begun: BegunTasks,
}

/// Those that the console began. They outlive one run of what is behind it, as the sessions do.
#[derive(Clone, Default)]
pub struct BegunTasks(Arc<Mutex<VecDeque<Begun>>>);

/// How persons are named, for one who looks.
pub(crate) type Named<'a> = &'a dyn Fn(&Actor) -> Value;

/// Everything of a task that its page shows.
struct Shown<'a> {
    task: &'a str,
    kind: &'a str,
    state: &'static str,
    is_interrupted: bool,
    /// When it began, when somebody knows it.
    started: Option<SystemTime>,
    by: &'a Actor,
    along: Along<'a>,
    left: Option<SystemTime>,
    ended: Option<SystemTime>,
    backup: Option<Value>,
    problem: Option<Value>,
}

/// Gives an engine the identifier `task`, which its console already told, and then what `inner` draws.
struct Told {
    task: Mutex<Option<[u8; 16]>>,
    inner: Arc<dyn Randomness + Send + Sync>,
}

impl Randomness for Told {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomnessError> {
        let mut task = self.task.lock().unwrap_or_else(PoisonError::into_inner);
        match task.take() {
            Some(task) if task.len() == bytes.len() => bytes.copy_from_slice(&task),
            other => {
                *task = other;
                self.inner.fill(bytes)?;
            }
        }
        Ok(())
    }
}

/// `engine`, whose next task has the identifier `task`.
pub(crate) fn engine_of(engine: &Engine, task: TaskIdentifier) -> Engine {
    let task = u128::from_str_radix(&task.to_string(), 16).ok().map(u128::to_be_bytes);
    Engine {
        randomness: Arc::new(Told {
            task: Mutex::new(task),
            inner: engine.randomness.clone(),
        }),
        ..engine.clone()
    }
}

impl Tasks {
    /// Those of the state folder `disk`, whose record says how each one ended, with those that were `begun` before.
    pub fn new(disk: Arc<dyn Disk>, clock: Arc<dyn Clock + Send + Sync>, begun: BegunTasks) -> Self {
        Self { disk, clock, begun }
    }

    fn begun(&self) -> MutexGuard<'_, VecDeque<Begun>> {
        self.begun.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn journal(&self) -> Option<Journal> {
        let bytes = self.disk.read(&FileName::new(JOURNAL_FILE)?).ok()??;
        serde_json::from_slice(&bytes).ok()
    }

    /// The console begins `task` for `by`, which ends at `end` at the latest, when that is known.
    pub(crate) fn begin(&self, (task, kind): (TaskIdentifier, &'static str), by: Actor, end: Option<SystemTime>) {
        let mut begun = self.begun();
        if begun.len() == REMEMBERED {
            begun.pop_front();
        }
        begun.push_back(Begun {
            task: task.to_string(),
            kind,
            started: self.clock.now(),
            end,
            by,
            step: None,
            ended: None,
        });
    }

    /// `task` ended.
    pub(crate) fn end(&self, task: TaskIdentifier, ended: Ended) {
        let (task, now) = (task.to_string(), self.clock.now());
        if let Some(begun) = self.begun().iter_mut().find(|begun| begun.task == task) {
            begun.ended = Some((now, ended));
        }
    }

    /// Whether one that the console began goes on, also before it has the lock or its journal.
    pub(crate) fn has_begun(&self) -> bool {
        self.begun().iter().any(|begun| begun.ended.is_none())
    }

    /// The task of one of `kinds` that goes on now.
    pub(crate) fn running_of(&self, kinds: &[&str]) -> Option<String> {
        let begun = self.begun().iter().rev().find(|begun| begun.ended.is_none()).cloned();
        let of_console = begun.map(|begun| (begun.task, begun.kind));
        let of_journal = || {
            let journal = self.journal()?;
            let kind = kind_of(&journal.assistant);
            Some((journal.task, kind))
        };
        let running = of_console.or_else(of_journal).filter(|(_, kind)| kinds.contains(kind));
        running.map(|(task, _)| task)
    }

    /// The task that goes on now: the one that has the journal, or one that the console began and that has none yet.
    pub(crate) fn running(&self) -> Option<String> {
        let of_console = || {
            let begun = self.begun();
            let running = begun.iter().rev().find(|begun| begun.ended.is_none());
            running.map(|begun| begun.task.clone())
        };
        self.journal().map(|journal| journal.task).or_else(of_console)
    }

    /// `BusyTask` of the document: the task that holds the lock, and not `own`, that did not begin because of it.
    pub(crate) fn busy(&self, zone: &Zone, own: Option<TaskIdentifier>) -> Option<Value> {
        let own = own.map(|own| own.to_string());
        if let Some(journal) = self.journal() {
            let end = Some(journal.expected_end);
            let begun = self.begun();
            let begun = begun.iter().find(|begun| begun.task == journal.task);
            let kind = begun.map_or_else(|| kind_of(&journal.assistant), |begun| begun.kind);
            return Some(self.held(&journal.task, kind, end, zone));
        }
        let begun = self.begun();
        let mut running = begun.iter().rev().filter(|begun| begun.ended.is_none());
        let running = running.find(|begun| Some(&begun.task) != own.as_ref());
        running.map(|begun| self.held(&begun.task, begun.kind, begun.end, zone))
    }

    /// The same for one that the schedule began, of which there is no more.
    pub(crate) fn written_busy(&self, (task, kind): (TaskIdentifier, &str), zone: &Zone) -> Value {
        self.held(&task.to_string(), kind, None, zone)
    }

    fn held(&self, task: &str, kind: &str, end: Option<SystemTime>, zone: &Zone) -> Value {
        let now = self.clock.now();
        let end = end.filter(|end| *end > now).map(|end| moment(end, zone));
        json!({ "task": task, "kind": kind, "expected_end": end, "zone": zone.identifier(now) })
    }

    /// `task` never began: another one was before it.
    pub(crate) fn forget(&self, task: TaskIdentifier) {
        let task = task.to_string();
        self.begun().retain(|begun| begun.task != task);
    }

    /// `Task` of the document, for who sees the persons as `named`; `None` when nobody knows `task`.
    pub(crate) fn state(&self, task: &str, zone: &Zone, named: Named<'_>) -> Option<Value> {
        let journal = self.journal().filter(|journal| journal.task == task);
        let begun = self.seen(task, journal.as_ref());
        if let Some(journal) = &journal {
            return Some(self.of_journal(journal, begun.as_ref(), zone, named));
        }
        if let Some(begun) = &begun {
            return Some(self.of_console(begun, zone, named));
        }
        self.entry_of(task).map(|entry| self.of_entry(&entry, zone, named))
    }

    /// The same for `work`, which the thread of the backups does or did the last, and has no journal: the test of the week.
    pub(crate) fn state_of_work(&self, work: &Work, zone: &Zone, named: Named<'_>) -> Value {
        let ended = work.ended.as_ref().map(|(at, failure)| {
            let ended = failure.as_ref().map_or(Ended::Finished { backup: None }, |failure| {
                Ended::Failed(Box::new(told(failure)))
            });
            (*at, ended)
        });
        let begun = Begun {
            task: work.task.to_string(),
            kind: work.kind,
            started: work.started,
            end: None,
            by: work.by.clone(),
            step: None,
            ended,
        };
        self.of_console(&begun, zone, named)
    }

    /// The task `task` when the console began it, with the step at which its `journal` has it.
    fn seen(&self, task: &str, journal: Option<&Journal>) -> Option<Begun> {
        let mut all = self.begun();
        let begun = all.iter_mut().find(|begun| begun.task == task)?;
        if let Some(step) = journal.and_then(|journal| journal.progress.step.clone()) {
            begun.step = Some(step);
        }
        Some(begun.clone())
    }

    fn of_journal(&self, journal: &Journal, begun: Option<&Begun>, zone: &Zone, named: Named<'_>) -> Value {
        let now = self.clock.now();
        let along = match (journal.progress.phase.as_str(), &journal.progress.step) {
            ("applying", Some(step)) => Along::At(step),
            ("undoing", Some(step)) => Along::Back(step),
            ("settling", _) => Along::Done,
            _ => Along::Before,
        };
        let shown = Shown {
            task: &journal.task,
            // The console knows what its person calls it: an uninstalling begins as a backup.
            kind: begun.map_or_else(|| kind_of(&journal.assistant), |begun| begun.kind),
            state: "running",
            is_interrupted: journal.interrupted,
            // The journal does not say when it began: only the console knows it, of its own.
            started: begun.map(|begun| begun.started),
            by: &journal.actor,
            along,
            left: Some(journal.expected_end),
            ended: None,
            backup: None,
            problem: None,
        };
        written(&shown, now, zone, named)
    }

    fn of_console(&self, begun: &Begun, zone: &Zone, named: Named<'_>) -> Value {
        let (state, backup, problem) = match &begun.ended {
            None => ("running", None, None),
            Some((_, Ended::Finished { backup })) => ("finished", backup.clone(), None),
            Some((_, Ended::Failed(refusal))) => {
                let identifier = TaskIdentifier::parse(&begun.task);
                let refusal = refusal.as_ref().clone();
                let problem = identifier.map(|identifier| ornis_console::Problem { refusal, identifier }.written());
                ("failed", None, problem)
            }
        };
        let along = match (state, &begun.step) {
            ("finished", _) => Along::Done,
            ("running", None) => Along::Before,
            ("running", Some(step)) => Along::At(step),
            (_, Some(step)) => Along::Back(step),
            (_, None) => Along::Failed,
        };
        let shown = Shown {
            task: &begun.task,
            kind: begun.kind,
            state,
            is_interrupted: false,
            started: Some(begun.started),
            by: &begun.by,
            along,
            left: None,
            ended: begun.ended.as_ref().map(|(at, _)| *at),
            backup,
            problem,
        };
        written(&shown, self.clock.now(), zone, named)
    }

    fn of_entry(&self, entry: &Entry, zone: &Zone, named: Named<'_>) -> Value {
        let outcome = entry.target.known.outcome();
        let is_undone = outcome == Some(Outcome::Undone);
        let task = entry.task.to_string();
        let action = entry.action.to_string();
        let shown = Shown {
            task: &task,
            kind: kind_of(&action),
            state: if is_undone { "undone" } else { "finished" },
            is_interrupted: outcome != Some(Outcome::Done),
            // The record says only when it ended.
            started: None,
            by: &entry.actor,
            along: if is_undone { Along::Failed } else { Along::Done },
            left: None,
            ended: Some(entry.instant),
            backup: None,
            problem: None,
        };
        written(&shown, self.clock.now(), zone, named)
    }

    /// The entry of the record that says how `task` ended.
    fn entry_of(&self, task: &str) -> Option<Entry> {
        let task = TaskIdentifier::parse(task)?;
        let mut bytes = Vec::new();
        let mut reader = self.disk.reader(&FileName::new(RECORD_FILE)?).ok()??;
        reader.read_to_end(&mut bytes).ok()?;
        // One line for each entry; the last one may be being written.
        let entries = bytes.split(|byte| *byte == b'\n');
        let entries: Vec<Entry> = entries.filter_map(|line| serde_json::from_slice(line).ok()).collect();
        let is_it = |entry: &Entry| entry.task == task && entry.target.known.outcome().is_some();
        entries.into_iter().rev().find(is_it)
    }
}

fn written(shown: &Shown<'_>, now: SystemTime, zone: &Zone, named: Named<'_>) -> Value {
    let is_running = shown.state == "running";
    let left = shown
        .left
        .and_then(|end| end.duration_since(now).ok())
        .filter(|_| is_running);
    json!({
        "task": shown.task,
        "kind": shown.kind,
        "clock": clock(now, zone),
        "state": shown.state,
        "interrupted": shown.is_interrupted,
        "started": shown.started.map(|started| moment(started, zone)),
        "started_by": named(shown.by),
        "steps": steps_of(shown.kind, &shown.along),
        "seconds_left": left.map(|left| left.as_secs()),
        "pauses": is_running && shown.along.pauses(shown.kind),
        "ended": shown.ended.map(|ended| moment(ended, zone)),
        "backup": shown.backup,
        "problem": shown.problem,
        "wait": is_running && shown.along.waits(shown.kind),
        "question": null,
    })
}
