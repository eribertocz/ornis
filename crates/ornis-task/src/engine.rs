//! The engine: the lock, the checks and the steps of a new task.

use crate::assistant::{Assistant, Assistants};
use crate::failure::{Failure, Running, TaskError};
use crate::hold::HOLD_FILE;
use crate::journal::{JOURNAL_FILE, Journal, LOCK_FILE, Progress, Task};
use crate::keeping::file;
use crate::step::{Context, Step};
use crate::waiting::Waiting;
use ornis_catalog::LogKey;
use ornis_clock::Clock;
use ornis_durable::{Disk, DiskError, Level, Lock, Log, Version};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::{Actor, Outcome, Record};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How often and for how long a refused task looks for the name of the one that holds the lock:
/// between taking the lock and writing its journal, a task has no name yet.
const NAME_PAUSE: Duration = Duration::from_millis(10);
const NAME_ATTEMPTS: usize = 200;

/// The engine of the tasks of one installation.
#[derive(Clone)]
pub struct Engine {
    /// The state folder.
    pub disk: Arc<dyn Disk>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// Where the identifiers of the tasks come from.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The log of `ornis`.
    pub log: Arc<dyn Log>,
    /// The record of `ornis`.
    pub record: Arc<Mutex<Record>>,
    /// The task that waits for room, none in a new engine.
    pub waiting: Waiting,
}

impl Engine {
    /// Run `assistant` for `actor`: check every precondition, then do and verify each step. When
    /// it returns an error other than [`TaskError::Unsettled`], the installation is as before. A
    /// task that waits for room ends first (PRC-8.5): `assistants` builds it again.
    pub fn run(
        &self,
        assistants: &dyn Assistants,
        assistant: &Assistant,
        actor: Actor,
    ) -> Result<TaskIdentifier, TaskError> {
        if let Some(step) = assistant.repeated() {
            return Err(TaskError::Repeated(step));
        }
        let _lock = self.lock()?;
        self.settle_the_last(assistants)?;
        let mut task = self.begin(assistant, actor)?;
        let unmet = self.unmet(assistant, task.journal.task);
        if !unmet.is_empty() {
            self.remove(JOURNAL_FILE)?;
            return Err(TaskError::Refused(unmet));
        }
        let ended = self.go_on(assistant, &mut task, 0);
        // Without room now, it is made before the next task.
        let _whole = self.make_reserve();
        ended.map(|()| task.journal.task)
    }

    /// Make the reserve and the journal of a new task, which without room for them is refused
    /// (PRC-8.3, PRC-8.4).
    fn begin(&self, assistant: &Assistant, actor: Actor) -> Result<Task, TaskError> {
        self.make_reserve()?;
        let task = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| TaskError::Randomness)?;
        let mut task = Task::new(Journal {
            version: Version,
            task,
            assistant: assistant.identifier.to_owned(),
            steps: assistant.step_identifiers(),
            parameters: assistant.parameters.clone(),
            actor,
            action: assistant.action,
            target: assistant.target.clone(),
            expected_end: self.clock.now() + assistant.expected,
            interrupted: false,
            progress: Progress::Checking,
        });
        self.write_journal(&mut task, Progress::Checking).map_err(not_begun)?;
        Ok(task)
    }

    /// The lock of the installation (ADM-7.1), or the task that holds it.
    pub(crate) fn lock(&self) -> Result<Lock, TaskError> {
        for _ in 0..NAME_ATTEMPTS {
            if let Some(lock) = self.disk.lock(&file(LOCK_FILE)?)? {
                return Ok(lock);
            }
            if let Ok(Some(journal)) = self.read_journal() {
                return Err(TaskError::Busy(Running {
                    assistant: journal.assistant,
                    expected_end: journal.expected_end,
                }));
            }
            std::thread::sleep(NAME_PAUSE);
        }
        Err(TaskError::Disk(DiskError::Refused))
    }

    /// End a task that waits for room, that is done or undone but not yet recorded, or that began
    /// none of its steps, as a start does. Any other journal waits for the next start, and no task
    /// runs before it.
    fn settle_the_last(&self, assistants: &dyn Assistants) -> Result<(), TaskError> {
        let Some(journal) = self.left_journal()? else {
            return Ok(self.remove(HOLD_FILE)?);
        };
        if self.resume(assistants, &journal)?.is_some() {
            return self.nothing_waits();
        }
        match journal.progress {
            Progress::Settling { .. } => self.settle(&journal).map_err(not_begun),
            Progress::Checking => {
                self.end(&mut Task::found(journal), Outcome::Undone)?;
                self.nothing_waits()
            }
            Progress::Applying { .. } | Progress::Undoing { .. } => Err(TaskError::Unsettled {
                assistant: journal.assistant,
            }),
        }
    }

    /// Refuse a new task while another still waits for room.
    fn nothing_waits(&self) -> Result<(), TaskError> {
        let ended = self.waiting.is_empty();
        ended.then_some(()).ok_or(not_begun(DiskError::Full))
    }

    /// Every precondition that is not met: the room first, then that of each step.
    fn unmet(&self, assistant: &Assistant, task: TaskIdentifier) -> Vec<Failure> {
        let mut unmet = Vec::new();
        for needed in &assistant.room {
            match needed.disk.room() {
                Ok(room) if room.free >= needed.bytes => {}
                Ok(room) => unmet.push(Failure::NoRoom {
                    code: needed.code,
                    needed: needed.bytes,
                    free: room.free,
                }),
                Err(error) => unmet.push(error.into()),
            }
        }
        let context = self.context(task);
        for step in &assistant.steps {
            context.log_step(Level::Info, step.identifier(), "check");
            unmet.extend(step.check(&context));
        }
        unmet
    }

    /// Do the steps from `first` on, then settle the task; undo it when one fails.
    pub(crate) fn go_on(&self, assistant: &Assistant, task: &mut Task, first: usize) -> Result<(), TaskError> {
        for (position, step) in assistant.steps.iter().enumerate().skip(first) {
            if let Err(failure) = self.do_step(assistant, task, step.as_ref()) {
                self.undo(assistant, task, position)?;
                return Err(TaskError::Undone(failure));
            }
        }
        let outcome = if task.journal.interrupted {
            Outcome::Finished
        } else {
            Outcome::Done
        };
        if let Err(error) = self.write_journal(task, Progress::Settling { outcome }) {
            let last = assistant.steps.len().saturating_sub(1);
            self.undo(assistant, task, last)?;
            return Err(TaskError::Undone(error.into()));
        }
        self.settle_or_leave(task)
    }

    fn do_step(&self, assistant: &Assistant, task: &mut Task, step: &dyn Step) -> Result<(), Failure> {
        let context = self.context(task.journal.task);
        let applying = Progress::Applying {
            step: step.identifier().to_owned(),
        };
        self.write_journal(task, applying)?;
        if !step.services().is_empty() {
            self.hold(assistant, task)?;
        }
        let applied = step.apply(&context);
        context.log_step(level_of(&applied), step.identifier(), "apply");
        applied?;
        let verified = step.verify(&context);
        context.log_step(level_of(&verified), step.identifier(), "verify");
        verified
    }

    /// Undo the steps from `last` back to the first, then settle the task.
    pub(crate) fn undo(&self, assistant: &Assistant, task: &mut Task, last: usize) -> Result<(), TaskError> {
        task.to_undo = assistant.steps.len().min(last + 1);
        self.undo_left(assistant, task)
    }

    /// Undo the steps that are left to undo, then settle the task. One that must stop keeps its
    /// services held; when it is for lack of room, the task waits for it (PRC-8.5).
    pub(crate) fn undo_left(&self, assistant: &Assistant, task: &mut Task) -> Result<(), TaskError> {
        while let Some(step) = task.to_undo.checked_sub(1).and_then(|last| assistant.steps.get(last)) {
            if let Err(failure) = self.undo_step(assistant, task, step.as_ref()) {
                if !assistant.services().is_empty() {
                    let _held = self.with_reserve(|| self.hold(assistant, task));
                }
                if failure.is_no_room() {
                    self.waiting.put(task);
                }
                return Err(task.unsettled());
            }
            task.to_undo -= 1;
        }
        self.end_undone(task)
    }

    /// Settle a task whose every step is undone.
    pub(crate) fn end_undone(&self, task: &mut Task) -> Result<(), TaskError> {
        let outcome = Outcome::Undone;
        if self.write_journal_of_undo(task, Progress::Settling { outcome }).is_ok() {
            return self.settle_or_leave(task);
        }
        // No file says that every step is undone, and none says that the task is done: it can
        // still end by its entry and by removing its journal. Without them the services work
        // again anyway, and the journal keeps the entry for later (PRC-8.5).
        let ended = self
            .record(&task.journal, outcome)
            .and_then(|()| self.remove(JOURNAL_FILE));
        if ended.is_err() {
            self.waiting.put(task);
        }
        self.remove(HOLD_FILE).map_err(|_| task.unsettled())
    }

    fn undo_step(&self, assistant: &Assistant, task: &mut Task, step: &dyn Step) -> Result<(), Failure> {
        let undoing = Progress::Undoing {
            step: step.identifier().to_owned(),
        };
        let written = self.write_journal_of_undo(task, undoing);
        // Without its journal the undoing goes on, because the one before also ends in undoing
        // it; but not when a start might finish the task, or take it as done (PRC-7.7).
        if task.may_be_finished(assistant) {
            written?;
        }
        if !step.services().is_empty() {
            self.with_reserve(|| self.hold(assistant, task))?;
        }
        let context = self.context(task.journal.task);
        let undone = step.undo(&context);
        context.log_step(level_of(&undone), step.identifier(), "undo");
        undone
    }

    /// Settle the task. If its entry cannot be written now, the journal keeps it until it can:
    /// what the task did stands. Services that could not be given back stay held, and the task is
    /// not settled.
    pub(crate) fn settle_or_leave(&self, task: &Task) -> Result<(), TaskError> {
        self.remove(HOLD_FILE).map_err(|_| task.unsettled())?;
        if self.settle(&task.journal).is_err() {
            self.waiting.put(task);
        }
        Ok(())
    }

    /// Give the services back, record the task and remove its journal.
    pub(crate) fn settle(&self, journal: &Journal) -> Result<(), DiskError> {
        let Progress::Settling { outcome } = journal.progress else {
            return Ok(());
        };
        self.remove(HOLD_FILE)?;
        self.record(journal, outcome)?;
        self.remove(JOURNAL_FILE)?;
        let level = if outcome == Outcome::Undone {
            Level::Warn
        } else {
            Level::Info
        };
        let values = [("outcome", outcome.as_str().to_owned())];
        self.context(journal.task).log(level, LogKey::TASK_ENDED, &values);
        Ok(())
    }

    /// Settle a task that has nothing left to do or to undo; whether it is finished. Without room
    /// for its entry, the task waits for it (PRC-8.5).
    pub(crate) fn end(&self, task: &mut Task, outcome: Outcome) -> Result<bool, TaskError> {
        task.journal.progress = Progress::Settling { outcome };
        match self.settle(&task.journal) {
            Err(DiskError::Full) => self.waiting.put(task),
            settled => settled?,
        }
        Ok(outcome != Outcome::Undone)
    }

    pub(crate) fn context(&self, task: TaskIdentifier) -> Context<'_> {
        Context {
            task,
            clock: self.clock.as_ref(),
            log: self.log.as_ref(),
        }
    }
}

/// Why a task did not begin: without room it is refused (PRC-8.3).
pub(crate) fn not_begun(error: DiskError) -> TaskError {
    match error {
        DiskError::Full => TaskError::Refused(vec![error.into()]),
        error => TaskError::Disk(error),
    }
}

const fn level_of(result: &Result<(), Failure>) -> Level {
    if result.is_ok() { Level::Info } else { Level::Error }
}
