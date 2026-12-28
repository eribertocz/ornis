//! The parts of a rotation as steps of the engine.

use ornis_durable::DiskError;
use ornis_key_rotation::{Done, KeyError, Part};
use ornis_task::{Context, Failure, ServiceName, Step};

/// One part, as a step.
pub(super) struct PartStep(pub Part);

fn failure(KeyError(error): KeyError) -> Failure {
    error.map_or(Failure::Disk(DiskError::Refused), Failure::Error)
}

fn done(done: Done) -> Result<(), Failure> {
    done.map_err(failure)
}

impl Step for PartStep {
    fn identifier(&self) -> &'static str {
        self.0.identifier()
    }

    fn services(&self) -> Vec<ServiceName> {
        self.0.held().iter().filter_map(|name| ServiceName::new(name)).collect()
    }

    fn gives_services_back(&self) -> bool {
        self.0.gives_back()
    }

    fn is_only_finished(&self) -> bool {
        self.0.is_only_finished()
    }

    fn did_nothing(&self, context: &Context<'_>) -> bool {
        self.0.did_nothing(context.task())
    }

    fn check(&self, context: &Context<'_>) -> Vec<Failure> {
        self.0.check(context.task()).into_iter().map(failure).collect()
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        done(self.0.apply(context.task()))
    }

    fn verify(&self, context: &Context<'_>) -> Result<(), Failure> {
        done(self.0.verify(context.task()))
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        done(self.0.undo(context.task()))
    }
}
