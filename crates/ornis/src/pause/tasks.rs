//! Pausing and resuming (PRC-3.1), as tasks: both are recorded, and a cut in the middle is finished or undone.

use super::kept::{keep, paused};
use crate::backup::{BackupDoors, Paused, Plan};
use ornis_durable::{DiskError, DocumentError};
use ornis_module::Pause;
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Actor, Target};
use ornis_task::{Assistant, Assistants, Context, Engine, Failure, Parameters, ServiceName, Step, TaskError};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The identifier of the task that pauses.
pub const PAUSE_TASK: &str = "pause";
/// The identifier of the one that resumes.
pub const RESUME_TASK: &str = "resume";
/// How long each should take.
const EXPECTED: Duration = Duration::from_secs(2 * 60);
/// The parameter with the instant of the pause.
const SINCE: &str = "since";
/// The parameter with the services that ran before the pause.
const RAN: &str = "ran";

/// Pauses and resumes this installation. Its copies are the same.
#[derive(Clone)]
pub struct Pauses {
    /// The services, the page, and what waits to start again.
    pub doors: BackupDoors,
}

/// What the steps of one task share.
struct Pausing {
    doors: BackupDoors,
    services: Vec<Paused>,
    since: SystemTime,
    ran: Vec<String>,
}

/// What a step does, or undoes.
type Act = fn(&Pausing, TaskIdentifier) -> Result<(), Failure>;

/// One step.
struct Named {
    identifier: &'static str,
    pausing: Arc<Pausing>,
    /// Whether it needs the hold. The first step does not: a cut between the hold and the journal of that step would leave stopped,
    /// and forgotten, what did not start with the computer.
    holds: bool,
    apply: Act,
    undo: Act,
}

impl Step for Named {
    fn identifier(&self) -> &'static str {
        self.identifier
    }

    /// Every service that a pause stops: none starts in the middle. Before them, the file of the pause does the same.
    fn services(&self) -> Vec<ServiceName> {
        let services = self.pausing.services.iter().filter(|_| self.holds);
        services
            .filter_map(|service| ServiceName::new(&service.module))
            .collect()
    }

    fn check(&self, _: &Context<'_>) -> Vec<Failure> {
        Vec::new()
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.apply)(&self.pausing, context.task())
    }

    /// Each part proves by itself what it did before it says that it is done.
    fn verify(&self, _: &Context<'_>) -> Result<(), Failure> {
        Ok(())
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.undo)(&self.pausing, context.task())
    }
}

impl Pausing {
    fn names(&self) -> Vec<String> {
        self.services.iter().map(|service| service.module.clone()).collect()
    }

    /// From here on no service starts, neither with the computer nor by hand (PRC-3.2).
    fn write(&self) -> Result<(), DiskError> {
        let pause = Pause::new(self.since, self.names().into_iter().collect());
        keep(self.doors.kept.state(), Some(&pause))
    }

    fn end(&self) -> Result<(), DiskError> {
        keep(self.doors.kept.state(), None)
    }

    /// Let `services` wait to start, each until it does; without any, nothing starts by itself.
    fn wait_to_start(&self, services: &[String]) -> Result<(), DiskError> {
        self.doors.kept.change(|kept| services.clone_into(&mut kept.paused))
    }
}

const fn nothing(_: &Pausing, _: TaskIdentifier) -> Result<(), Failure> {
    Ok(())
}

/// The steps of a pause. The last one is only finished: every service is stopped by then.
fn pause_steps(pausing: &Arc<Pausing>) -> Vec<Box<dyn Step>> {
    let step = |identifier, holds, apply: Act, undo: Act| {
        let pausing = pausing.clone();
        Box::new(Named {
            identifier,
            pausing,
            holds,
            apply,
            undo,
        }) as Box<dyn Step>
    };
    vec![
        step(
            "keep-pause",
            false,
            |pausing, _| Ok(pausing.write()?),
            |pausing, _| {
                // Also what the hold alone kept from starting with the computer, before any of them was stopped.
                pausing.wait_to_start(&pausing.ran)?;
                Ok(pausing.end()?)
            },
        ),
        step(
            "stop",
            true,
            |pausing, task| pausing.doors.pause(task, &pausing.services),
            nothing,
        ),
        step(
            "forget-stopped",
            true,
            |pausing, _| Ok(pausing.wait_to_start(&[])?),
            nothing,
        ),
    ]
}

/// The one step that resumes: what a cut leaves is finished.
fn resume_steps(pausing: &Arc<Pausing>) -> Vec<Box<dyn Step>> {
    vec![Box::new(Named {
        identifier: "end-pause",
        pausing: pausing.clone(),
        holds: false,
        apply: |pausing, _| {
            // Written first: whatever comes after it, every service starts again.
            pausing.wait_to_start(&pausing.names())?;
            Ok(pausing.end()?)
        },
        undo: |pausing, _| {
            pausing.write()?;
            Ok(pausing.wait_to_start(&[])?)
        },
    })]
}

impl Pauses {
    /// Since when Ornis is paused; `None` when it is not.
    pub fn since(&self) -> Result<Option<SystemTime>, DocumentError> {
        let pause = paused(self.doors.kept.state())?;
        Ok(pause.map(|pause| pause.since))
    }

    /// Pause for `actor`, an administrator who is signed in, with the tasks that `engine` runs: every service but the bundled
    /// provider stops, the last that starts first. Whether something changed: not when it is paused already.
    pub fn pause(&self, engine: &Engine, assistants: &dyn Assistants, actor: Actor) -> Result<bool, TaskError> {
        if self.is_paused()? {
            return Ok(false);
        }
        self.run(engine, assistants, self.of_pause(self.doors.clock.now(), None), actor)
    }

    /// Resume for `actor`, an administrator who is signed in: every service starts again. Whether something changed.
    pub fn resume(&self, engine: &Engine, assistants: &dyn Assistants, actor: Actor) -> Result<bool, TaskError> {
        if !self.is_paused()? {
            return Ok(false);
        }
        let since = self.since().ok().flatten().unwrap_or_else(|| self.doors.clock.now());
        self.run(engine, assistants, self.of_resume(since), actor)
    }

    fn is_paused(&self) -> Result<bool, TaskError> {
        self.since().map(|since| since.is_some()).map_err(|error| match error {
            DocumentError::Disk(error) => TaskError::Disk(error),
            DocumentError::Format => TaskError::Unknown(super::kept::PAUSE_FILE),
        })
    }

    fn run(
        &self,
        engine: &Engine,
        assistants: &dyn Assistants,
        assistant: Option<Assistant>,
        actor: Actor,
    ) -> Result<bool, TaskError> {
        // Without an installed row that can be read there is nothing to stop.
        let assistant = assistant.ok_or(TaskError::Disk(DiskError::Missing))?;
        let ran = engine.run(assistants, &assistant, actor);
        // What waits to start does it now, and the page is there or goes.
        self.doors.start_paused();
        ran.map(|_| true)
    }

    fn pausing(&self, since: SystemTime, ran: Option<Vec<String>>) -> Option<Arc<Pausing>> {
        let services = Plan::services_of(&(self.doors.installation)()?);
        Some(Arc::new(Pausing {
            ran: ran.unwrap_or_else(|| self.doors.running(&services)),
            doors: self.doors.clone(),
            services,
            since,
        }))
    }

    fn of_pause(&self, since: SystemTime, ran: Option<Vec<String>>) -> Option<Assistant> {
        let pausing = self.pausing(since, ran)?;
        let steps = pause_steps(&pausing);
        let mut parameters = since_of(since);
        parameters.insert(RAN.to_owned(), pausing.ran.join(","));
        Some(Assistant {
            identifier: PAUSE_TASK,
            parameters,
            action: Action::Paused,
            target: Target::new(),
            finish_from: steps.len() - 1,
            steps,
            room: Vec::new(),
            expected: EXPECTED,
        })
    }

    fn of_resume(&self, since: SystemTime) -> Option<Assistant> {
        Some(Assistant {
            identifier: RESUME_TASK,
            parameters: since_of(since),
            action: Action::Resumed,
            target: Target::new(),
            steps: resume_steps(&self.pausing(since, Some(Vec::new()))?),
            room: Vec::new(),
            expected: EXPECTED,
            finish_from: 0,
        })
    }
}

/// The parameter of the pause since `since`.
fn since_of(since: SystemTime) -> Parameters {
    Parameters::from([(SINCE.to_owned(), ornis_clock::instant::written(since))])
}

impl Assistants for Pauses {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        let since = || ornis_clock::instant::read(parameters.get(SINCE)?);
        match identifier {
            PAUSE_TASK => {
                let ran = parameters.get(RAN)?.split(',').filter(|name| !name.is_empty());
                self.of_pause(since()?, Some(ran.map(str::to_owned).collect()))
            }
            RESUME_TASK => self.of_resume(since()?),
            _ => None,
        }
    }
}
