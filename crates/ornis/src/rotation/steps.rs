//! The parts of a rotation as steps of the engine.

use super::pause::ModulesPause;
use ornis_durable::DiskError;
use ornis_key_rotation::{Done, KeyError, Part};
use ornis_task::{Context, Failure, ServiceName, Step};

/// The step before the pause, which holds nothing yet: it writes which modules run.
pub(super) struct Remember(pub ModulesPause);

impl Step for Remember {
    fn identifier(&self) -> &'static str {
        "remember"
    }

    fn services(&self) -> Vec<ServiceName> {
        Vec::new()
    }

    fn check(&self, _: &Context<'_>) -> Vec<Failure> {
        Vec::new()
    }

    fn apply(&self, _: &Context<'_>) -> Result<(), Failure> {
        let ModulesPause { doors, services, .. } = &self.0;
        Ok(doors.remember(&doors.running(services))?)
    }

    fn verify(&self, _: &Context<'_>) -> Result<(), Failure> {
        Ok(())
    }

    /// Who runs is asked to start again, which changes nothing.
    fn undo(&self, _: &Context<'_>) -> Result<(), Failure> {
        Ok(())
    }
}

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
