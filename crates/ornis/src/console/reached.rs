//! What the console asks of the program, whether it follows the installation or does a task that nothing may follow.

use super::behind::{Behind, Reached};
use super::entering::attempt;
use super::in_flight::is_order;
use super::operations;
use ornis_catalog::{Language, LogKey, log_message};
use ornis_clock::instant;
use ornis_console::{
    Begun, Call, Facts, Fresh, Given, Look, NotSignedIn, Person, Program, Refusal, Returned, SessionKey, SignedIn,
    Unavailable,
};
use ornis_durable::{Level, LogLine};
use ornis_identity::Attempt;
use ornis_random::TaskIdentifier;
use serde_json::Value;
use std::sync::Arc;

impl Reached {
    fn asked(&self) -> Result<&Arc<Behind>, Unavailable> {
        self.whole().ok_or(Unavailable)
    }
}

impl Program for Reached {
    type Attempt = Attempt;

    fn begin(&self, fresh: Option<&Person>) -> Result<Begun<Attempt>, Unavailable> {
        let behind = self.asked()?;
        let attempt = attempt(behind.doors.randomness.as_ref())?;
        Ok(Begun {
            address: behind.entrance.begin(&attempt, fresh)?,
            state: attempt.state.expose().to_owned(),
            attempt,
        })
    }

    fn finish(&self, attempt: Attempt, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn> {
        let behind = self.asked().map_err(|_| NotSignedIn::Unavailable)?;
        behind.entrance.finish(&attempt, returned)
    }

    fn look(&self, person: &Person, why: Look) -> Result<Option<Person>, Unavailable> {
        match self {
            Self::Whole(behind) => behind.entrance.look(person, why),
            // It changes nothing now, and who follows the progress is who had its role a moment ago.
            Self::Meanwhile(_) if why == Look::Reading => Ok(Some(person.clone())),
            Self::Meanwhile(_) => Err(Unavailable),
        }
    }

    fn busy(&self) -> Option<Refusal> {
        match self {
            Self::Whole(_) => None,
            Self::Meanwhile(meanwhile) => Some(meanwhile.busy()),
        }
    }

    fn leave(&self, person: &Person) -> Option<String> {
        self.whole()?.entrance.leave(person)
    }

    fn facts(&self) -> Facts {
        let facts = match self {
            Self::Whole(behind) => &behind.facts,
            Self::Meanwhile(meanwhile) => &meanwhile.facts,
        };
        Facts {
            organization: facts.organization.clone(),
            // No door of this version asks the system for it.
            network: None,
            dashboards: facts.dashboards.clone(),
        }
    }

    fn language(&self) -> Language {
        match self {
            Self::Whole(behind) => behind.facts.language,
            Self::Meanwhile(meanwhile) => meanwhile.facts.language,
        }
    }

    fn needs_confirmation(&self, call: &Call) -> Result<bool, Refusal> {
        let behind = self.asked().map_err(|_| Refusal::failed())?;
        operations::needs_confirmation(behind, call)
    }

    fn answer(&self, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
        match self {
            Self::Whole(behind) if !is_order(&call.operation) => operations::answer(behind, call, fresh),
            Self::Whole(behind) => {
                let _in_flight = behind.shown.in_flight.begin().ok_or_else(|| behind.busy())?;
                operations::answer(behind, call, fresh)
            }
            Self::Meanwhile(meanwhile) => meanwhile.answer(call),
        }
    }

    fn is_answer(&self, operation: &str, session: SessionKey) -> bool {
        match self {
            Self::Whole(_) => false,
            Self::Meanwhile(meanwhile) => meanwhile.is_answer(operation, session),
        }
    }

    fn task(&self, task: &str, (person, session): (&Person, SessionKey)) -> Option<Value> {
        match self {
            Self::Whole(behind) => behind.state_of(task, person),
            Self::Meanwhile(meanwhile) => meanwhile.state_of(task, (person, session)),
        }
    }

    fn log(&self, identifier: TaskIdentifier, operation: &str, outcome: &str) {
        let values = [("operation", operation.to_owned()), ("outcome", outcome.to_owned())];
        let (doors, log) = match self {
            Self::Whole(behind) => (&behind.doors, &behind.engine.log),
            Self::Meanwhile(meanwhile) => (&meanwhile.doors, &meanwhile.log),
        };
        log.write(&LogLine {
            timestamp: instant::written(doors.clock.now()),
            level: Level::Info,
            message: log_message(LogKey::OPERATION, &values),
            task: Some(identifier.to_string()),
        });
    }
}
