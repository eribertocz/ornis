//! A program for tests, whose persons, answers and failures a test decides.

use crate::problem::Refusal;
use crate::program::{
    Begun, Call, Facts, Fresh, Given, Look, NotSignedIn, Person, Program, Returned, SignedIn, Unavailable,
};
use crate::sessions::SessionKey;
use ornis_access::ProductRole;
use ornis_catalog::Language;
use ornis_random::TaskIdentifier;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, SystemTime};

/// What answers an operation.
type Answers = Arc<dyn Fn(&Call, Option<&Fresh>) -> Result<Given, Refusal> + Send + Sync>;

/// What a test decides and reads.
#[derive(Default)]
pub struct Simulated {
    /// Who signs in with each code.
    pub codes: BTreeMap<String, Option<SignedInAs>>,
    /// The roles of each subject now; none for one whose session ends.
    pub roles: BTreeMap<String, Option<Vec<ProductRole>>>,
    /// While a test holds it to write, the provider does not answer a sign-in that begins or that comes back yet.
    pub slow: Arc<RwLock<()>>,
    /// How many returns the provider was asked about.
    pub finished: usize,
    /// How far the clock of the provider may be behind; one second when it is nothing.
    pub behind: Duration,
    /// When its tokens were given; the instant of the sign-in when it is nothing.
    pub issued: Option<SystemTime>,
    /// The refusal of every change, while a task goes on that nothing may follow.
    pub busy: Option<Refusal>,
    /// Whether the provider answers.
    pub is_away: bool,
    /// The operations that need a fresh sign-in.
    pub confirmed: Vec<String>,
    /// The tasks that are known.
    pub tasks: BTreeMap<String, Value>,
    /// Every call that was carried out.
    pub calls: Vec<Call>,
    /// The sessions of the provider that ended.
    pub ended: Vec<Option<String>>,
    /// The lines of the log.
    pub lines: Vec<String>,
    /// How many times the roles were asked of the provider.
    pub looks: usize,
    begun: usize,
}

/// A person and its sign-in.
pub type SignedInAs = (Person, ornis_access::FreshSignIn);

/// The program. Its copies are the same.
#[derive(Clone)]
pub struct SimulatedProgram {
    state: Arc<Mutex<Simulated>>,
    answers: Answers,
}

impl SimulatedProgram {
    /// One where `answers` does each operation.
    pub fn new(answers: impl Fn(&Call, Option<&Fresh>) -> Result<Given, Refusal> + Send + Sync + 'static) -> Self {
        Self {
            state: Arc::default(),
            answers: Arc::new(answers),
        }
    }

    /// What it is now.
    pub fn state(&self) -> MutexGuard<'_, Simulated> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Program for SimulatedProgram {
    type Attempt = String;

    fn begin(&self, fresh: Option<&Person>) -> Result<Begun<String>, Unavailable> {
        let slow = self.state().slow.clone();
        drop(slow.read().unwrap_or_else(PoisonError::into_inner));
        let mut state = self.state();
        if state.is_away {
            return Err(Unavailable);
        }
        if let Some(person) = fresh {
            state.ended.push(person.session.clone());
        }
        state.begun += 1;
        let attempt = format!("state-{}", state.begun);
        Ok(Begun {
            address: format!("https://id.example/authorize?state={attempt}"),
            state: attempt.clone(),
            attempt,
        })
    }

    fn finish(&self, attempt: String, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn> {
        let slow = self.state().slow.clone();
        drop(slow.read().unwrap_or_else(PoisonError::into_inner));
        let mut state = self.state();
        state.finished += 1;
        if returned.state != attempt {
            return Err(NotSignedIn::OtherReturn);
        }
        if state.is_away {
            return Err(NotSignedIn::Unavailable);
        }
        let known = state.codes.get(returned.code).cloned().flatten();
        let (person, sign_in) = known.ok_or(NotSignedIn::Refused)?;
        let issued = state.issued.or(sign_in.instant).unwrap_or(SystemTime::UNIX_EPOCH);
        Ok(SignedIn {
            person,
            issued,
            sign_in,
            behind: state.behind.max(Duration::from_secs(1)),
        })
    }

    fn look(&self, person: &Person, why: Look) -> Result<Option<Person>, Unavailable> {
        let mut state = self.state();
        if why == Look::Changing {
            state.looks += 1;
            if state.is_away {
                return Err(Unavailable);
            }
        }
        let known = state.roles.get(&person.subject).cloned();
        let roles = known.unwrap_or_else(|| Some(person.roles.clone()));
        Ok(roles.map(|roles| Person {
            roles,
            ..person.clone()
        }))
    }

    fn busy(&self) -> Option<Refusal> {
        self.state().busy.clone()
    }

    fn leave(&self, person: &Person) -> Option<String> {
        self.state().ended.push(person.session.clone());
        Some("https://id.example/end".to_owned())
    }

    fn facts(&self) -> Facts {
        Facts {
            organization: "Cooperativa Andina".to_owned(),
            network: None,
            dashboards: "https://acme.example".to_owned(),
        }
    }

    fn language(&self) -> Language {
        Language::of_code("es").unwrap_or(Language::ENGLISH)
    }

    fn needs_confirmation(&self, call: &Call) -> Result<bool, Refusal> {
        Ok(self.state().confirmed.contains(&call.operation))
    }

    fn answer(&self, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
        self.state().calls.push(call.clone());
        (self.answers)(call, fresh)
    }

    fn task(&self, task: &str, _: (&Person, SessionKey)) -> Option<Value> {
        self.state().tasks.get(task).cloned()
    }

    fn log(&self, identifier: TaskIdentifier, operation: &str, outcome: &str) {
        let line = format!("{identifier} {operation} {outcome}");
        self.state().lines.push(line);
    }
}
