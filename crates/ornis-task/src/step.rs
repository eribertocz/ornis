//! One step of an assistant.

use crate::failure::Failure;
use crate::hold::ServiceName;
use crate::journal::Parameters;
use ornis_catalog::{LogKey, log_message};
use ornis_clock::{Clock, instant};
use ornis_durable::{Level, Log, LogLine};
use ornis_random::TaskIdentifier;

/// What a step receives: the identifier of its task, and its log.
#[derive(Clone, Copy)]
pub struct Context<'engine> {
    pub(crate) task: TaskIdentifier,
    pub(crate) clock: &'engine dyn Clock,
    pub(crate) log: &'engine dyn Log,
}

impl Context<'_> {
    /// The identifier of the task, which a step hands to every helper it calls (ARC-4.1).
    pub const fn task(&self) -> TaskIdentifier {
        self.task
    }

    /// Write a log line with the identifier of the task.
    pub fn log(&self, level: Level, key: LogKey, values: &[(&'static str, String)]) {
        self.log.write(&LogLine {
            timestamp: instant::written(self.clock.now()),
            level,
            message: log_message(key, values),
            task: Some(self.task.to_string()),
        });
    }

    pub(crate) fn log_step(&self, level: Level, step: &str, phase: &str) {
        let values = [("step", step.to_owned()), ("phase", phase.to_owned())];
        self.log(level, LogKey::STEP, &values);
    }
}

/// One step of an assistant. `apply` and `undo` may run more than once, and after an earlier run
/// that was interrupted anywhere: both bring the same end whatever they find.
pub trait Step: Send + Sync {
    /// The identifier of the step in the log lines.
    fn identifier(&self) -> &'static str;

    /// The services whose state or programs the step touches: they are held (PRC-7.3).
    fn services(&self) -> Vec<ServiceName> {
        Vec::new()
    }

    /// Whether the services of the steps before are given back when this one begins, although the task goes on: nothing
    /// after it touches them. When a later step fails, they are held again only while the task is undone.
    fn gives_services_back(&self) -> bool {
        false
    }

    /// Whether the step is past the point where the task can be undone: what a step before it did cannot be brought back. When
    /// one fails the task waits and goes on from it, with its services held, until it ends. Every step after it is such a one
    /// too, and an interrupted task is finished from there.
    fn is_only_finished(&self) -> bool {
        false
    }

    /// Whether a step that is only finished did nothing, although it failed or was cut: the task is then undone, as one that fails
    /// before it. It is asked only then; who cannot say it for sure says no.
    fn did_nothing(&self, _context: &Context<'_>) -> bool {
        false
    }

    /// Whether the step failed only because a person has not answered yet (BKP-5.7): that is no failure. The task waits with
    /// its services held, is undone by nobody, and goes on from the step when it is asked again.
    fn waits_for_a_person(&self, _context: &Context<'_>) -> bool {
        false
    }

    /// The preconditions of the step that are not met, each with the step that fixes it
    /// (EXP-1.3). It changes nothing.
    fn check(&self, context: &Context<'_>) -> Vec<Failure>;

    /// Do the step.
    fn apply(&self, context: &Context<'_>) -> Result<(), Failure>;

    /// Prove that the step did what it says (EXP-3.4).
    fn verify(&self, context: &Context<'_>) -> Result<(), Failure>;

    /// What the steps after it, and the outcome, have to know of this step once it is done, also after a cut: the journal keeps it
    /// with the parameters of the assistant, from the write that says that the step is done. Never a secret.
    fn learned(&self) -> Parameters {
        Parameters::new()
    }

    /// Bring back what was before the step, whether it ran whole, in part or not at all.
    fn undo(&self, context: &Context<'_>) -> Result<(), Failure>;
}
