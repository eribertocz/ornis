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
    /// The task that waits to go on, none in a new engine.
    pub waiting: Waiting,
}

impl Engine {
    /// Whether a task is left that did not end. What cannot be known counts as one.
    pub fn has_a_task(&self) -> bool {
        !matches!(self.read_journal(), Ok(None))
    }

    /// Run `assistant` for `actor`: check every precondition, then do and verify each step. When
    /// it returns an error other than [`TaskError::Unsettled`], the installation is as before. A
    /// task that waits ends first (PRC-8.5): `assistants` builds it again.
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
        self.nothing_waits()?;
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

    /// The lock of the installation (ADM-7.1), or the task that holds it, when it has a name.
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
        Err(TaskError::Held)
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
            // The hold comes first (PRC-7.3): without it the step does not begin, and it is not undone
            // over what its services write, unless a run before this one began it.
            let began = task.journal.progress.is_of(step.identifier());
            let held = self.hold_for(assistant, task, step.as_ref());
            let to_undo = position + usize::from(held.is_ok() || began);
            let done = held.map_err(Failure::from);
            if let Err(failure) = done.and_then(|()| self.do_step(task, step.as_ref())) {
                let context = self.context(task.journal.task);
                // A person is only waited for once the journal says that the task is at this step.
                let is_waiting = task.journal.progress.is_of(step.identifier()) && step.waits_for_a_person(&context);
                if is_waiting || (step.is_only_finished() && !step.did_nothing(&context)) {
                    return Err(self.wait(task));
                }
                self.undo(assistant, task, to_undo)?;
                return Err(TaskError::Undone(failure));
            }
        }
        let outcome = if task.journal.interrupted {
            Outcome::Finished
        } else {
            Outcome::Done
        };
        if let Err(error) = self.write_journal(task, Progress::Settling { outcome }) {
            if assistant.steps.iter().any(|step| step.is_only_finished()) {
                return Err(self.wait(task));
            }
            self.undo(assistant, task, assistant.steps.len())?;
            return Err(TaskError::Undone(error.into()));
        }
        self.settle_or_leave(task)
    }

    /// Hold the services of the task, when `step` touches any.
    fn hold_for(&self, assistant: &Assistant, task: &mut Task, step: &dyn Step) -> Result<(), DiskError> {
        if step.services().is_empty() {
            return Ok(());
        }
        self.hold(assistant, task)
    }

    fn do_step(&self, task: &mut Task, step: &dyn Step) -> Result<(), Failure> {
        let context = self.context(task.journal.task);
        let applying = Progress::Applying {
            step: step.identifier().to_owned(),
        };
        self.write_journal(task, applying)?;
        if step.gives_services_back() {
            self.remove(HOLD_FILE)?;
            task.held = false;
        }
        let applied = step.apply(&context);
        context.log_step(level_of(&applied), step.identifier(), "apply");
        applied?;
        let verified = step.verify(&context);
        context.log_step(level_of(&verified), step.identifier(), "verify");
        verified?;
        task.journal.parameters.extend(step.learned());
        Ok(())
    }

    /// Undo the first `count` steps, the last of them first, then settle the task.
    pub(crate) fn undo(&self, assistant: &Assistant, task: &mut Task, count: usize) -> Result<(), TaskError> {
        task.to_undo = assistant.steps.len().min(count);
        self.undo_left(assistant, task)
    }

    /// Undo the steps that are left to undo, then settle the task. One that must stop keeps its
    /// services held; when the disk is the cause, or it already waited, the task waits (PRC-8.5).
    pub(crate) fn undo_left(&self, assistant: &Assistant, task: &mut Task) -> Result<(), TaskError> {
        while let Some(step) = task.to_undo.checked_sub(1).and_then(|last| assistant.steps.get(last)) {
            if let Err(failure) = self.undo_step(assistant, task, step.as_ref()) {
                if !assistant.services().is_empty() {
                    let _held = self.with_reserve(|| self.hold(assistant, task));
                }
                if failure.is_of_disk() || !self.waiting.is_empty() {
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
        // The file still names a step, which a start would undo again over what the services wrote
        // since. So the hold stays until the file is gone, and it goes only after its entry.
        let ended = self
            .record(&task.journal, outcome)
            .and_then(|()| self.remove(JOURNAL_FILE))
            .and_then(|()| self.remove(HOLD_FILE));
        ended.map_err(|_| self.leave(task))?;
        self.waiting.clear();
        Ok(())
    }

    /// Leave a task that can only be finished, or that waits for a person, to be gone on with from where it is.
    fn wait(&self, task: &Task) -> TaskError {
        self.waiting.put(task);
        TaskError::Unfinished {
            assistant: task.journal.assistant.clone(),
        }
    }

    /// Leave the task to be gone on with later (PRC-8.5): the error of one that is not settled.
    fn leave(&self, task: &Task) -> TaskError {
        self.waiting.put(task);
        task.unsettled()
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
        self.with_reserve(|| self.hold_for(assistant, task, step))?;
        let context = self.context(task.journal.task);
        let undone = step.undo(&context);
        context.log_step(level_of(&undone), step.identifier(), "undo");
        undone
    }

    /// Settle the task. If its entry cannot be written now, the journal keeps it until it can:
    /// what the task did stands. Services that could not be given back stay held, and the task is
    /// not settled.
    pub(crate) fn settle_or_leave(&self, task: &Task) -> Result<(), TaskError> {
        self.remove(HOLD_FILE).map_err(|_| self.leave(task))?;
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
        self.waiting.clear();
        let level = if outcome == Outcome::Undone {
            Level::Warn
        } else {
            Level::Info
        };
        let values = [("outcome", outcome.as_str().to_owned())];
        self.context(journal.task).log(level, LogKey::TASK_ENDED, &values);
        Ok(())
    }

    /// Settle a task that has nothing left to do or to undo; whether it is finished. When the
    /// disk fails, the task waits (PRC-8.5); without room for its entry, that is no error.
    pub(crate) fn end(&self, task: &mut Task, outcome: Outcome) -> Result<bool, TaskError> {
        task.journal.progress = Progress::Settling { outcome };
        if let Err(error) = self.settle(&task.journal) {
            self.waiting.put(task);
            if error != DiskError::Full {
                return Err(error.into());
            }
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
