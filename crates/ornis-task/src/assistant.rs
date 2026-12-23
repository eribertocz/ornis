//! A task of an administrator or of the schedule, as an ordered list of steps.

use crate::hold::ServiceName;
use crate::journal::Parameters;
use crate::step::Step;
use ornis_durable::RoomSource;
use ornis_record::{Action, Target};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

/// The room that a task needs on one disk (PRC-8.3).
#[derive(Clone)]
pub struct RoomNeeded {
    /// The disk.
    pub disk: Arc<dyn RoomSource>,
    /// The bytes that the task writes there.
    pub bytes: u64,
    /// The code of the refusal, such as `ORN_BKP_SPACE`.
    pub code: Option<&'static str>,
}

/// An assistant ready to run.
pub struct Assistant {
    /// Its identifier, such as `backup`: stable, because the journal names it.
    pub identifier: &'static str,
    /// What it needs to be built again after an interruption: identifiers and choices, never a
    /// secret.
    pub parameters: Parameters,
    /// What the record says that it does.
    pub action: Action,
    /// What it changes.
    pub target: Target,
    /// Its steps, in order, each with an identifier that no other has.
    pub steps: Vec<Box<dyn Step>>,
    /// The room it needs, disk by disk.
    pub room: Vec<RoomNeeded>,
    /// The time it should take.
    pub expected: Duration,
    /// The position of the first step at which an interrupted task is finished instead of
    /// undone; the number of steps when it is always undone.
    pub finish_from: usize,
}

impl Assistant {
    /// The services that any of its steps touches.
    pub(crate) fn services(&self) -> BTreeSet<ServiceName> {
        self.steps.iter().flat_map(|step| step.services()).collect()
    }

    /// The position of the step `identifier`, or `None` when this version has no such step.
    pub(crate) fn position(&self, identifier: &str) -> Option<usize> {
        self.steps.iter().position(|step| step.identifier() == identifier)
    }

    /// The identifiers of its steps, in order.
    pub(crate) fn step_identifiers(&self) -> Vec<String> {
        let identifiers = self.steps.iter().map(|step| step.identifier().to_owned());
        identifiers.collect()
    }

    /// The first identifier that two of its steps have, which the journal could not tell apart
    /// (PRC-7.10).
    pub(crate) fn repeated(&self) -> Option<&'static str> {
        let mut seen = BTreeSet::new();
        let mut identifiers = self.steps.iter().map(|step| step.identifier());
        identifiers.find(|identifier| !seen.insert(*identifier))
    }

    /// Whether a task interrupted at the step `identifier` is finished instead of undone.
    pub(crate) fn finishes(&self, identifier: &str) -> bool {
        self.position(identifier)
            .is_some_and(|position| position >= self.finish_from)
    }
}

/// The assistants of a program, which the engine asks to build an interrupted task again.
pub trait Assistants {
    /// The assistant `identifier` with `parameters`, or `None` when the program has none.
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant>;
}
