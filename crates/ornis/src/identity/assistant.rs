//! The one task of the people (ARC-2.3, ACS-3.2): a person as it was, and as it is after the change. Every
//! change of a person by an administrator is one, under the lock of the installation.

use crate::identity::service::Shared;
use ornis_access::{Person, Subject};
use ornis_durable::DiskError;
use ornis_record::{Action, Target};
use ornis_task::{Assistant, Context, Failure, Parameters, Step};
use std::time::Duration;

/// The identifier of the task in its journal.
pub const PERSON_TASK: &str = "person";
/// The time that a change should take.
const EXPECTED: Duration = Duration::from_secs(5);
const SUBJECT: &str = "subject";
const BEFORE: &str = "before";
const AFTER: &str = "after";

/// The change of one person.
#[derive(Clone)]
pub struct PersonChange {
    /// Who it is.
    pub subject: Subject,
    /// What was remembered of it; `None` when it is new.
    pub before: Option<Person>,
    /// What is remembered of it afterwards.
    pub after: Person,
}

impl PersonChange {
    /// What the journal keeps of it: identifiers and choices, and never a secret.
    fn parameters(&self) -> Option<Parameters> {
        let text = |person: &Option<Person>| serde_json::to_string(person).ok();
        Some(Parameters::from([
            (SUBJECT.to_owned(), self.subject.to_string()),
            (BEFORE.to_owned(), text(&self.before)?),
            (AFTER.to_owned(), text(&Some(self.after.clone()))?),
        ]))
    }

    /// The change that a journal keeps.
    pub fn of(parameters: &Parameters) -> Option<Self> {
        let person = |name| serde_json::from_str::<Option<Person>>(parameters.get(name)?).ok();
        Some(Self {
            subject: Subject::try_from(parameters.get(SUBJECT)?.clone()).ok()?,
            before: person(BEFORE)?,
            after: person(AFTER)??,
        })
    }

    /// The assistant that does it, and records it as `action` on `target`. One that was interrupted is
    /// finished: what an administrator asked holds, and what is left of it takes rights away before it
    /// gives others.
    pub fn assistant(self, shared: &Shared, action: Action, target: Target) -> Option<Assistant> {
        Some(Assistant {
            identifier: PERSON_TASK,
            parameters: self.parameters()?,
            action,
            target,
            steps: vec![
                Box::new(Remember {
                    shared: shared.clone(),
                    change: self.clone(),
                }),
                Box::new(Tell {
                    shared: shared.clone(),
                    subject: self.subject,
                }),
            ],
            room: Vec::new(),
            expected: EXPECTED,
            finish_from: 0,
        })
    }
}

/// Step 1: what `ornis` remembers of the person.
struct Remember {
    shared: Shared,
    change: PersonChange,
}

impl Step for Remember {
    fn identifier(&self) -> &'static str {
        "remember"
    }

    fn check(&self, _context: &Context<'_>) -> Vec<Failure> {
        // What the change was decided on is still so: the decision and the change are one (ACS-3.2).
        let is_same = self.shared.file.person(&self.change.subject) == self.change.before;
        let changed = (!is_same).then_some(DiskError::Refused.into());
        changed.into_iter().collect()
    }

    fn apply(&self, _context: &Context<'_>) -> Result<(), Failure> {
        let after = Some(self.change.after.clone());
        let change = self
            .shared
            .file
            .change(|people| people.put(&self.change.subject, after));
        change.map_err(Failure::from)
    }

    fn verify(&self, _context: &Context<'_>) -> Result<(), Failure> {
        let found = self.shared.file.person(&self.change.subject);
        let is_done = found.as_ref() == Some(&self.change.after);
        is_done.then_some(()).ok_or(Failure::Disk(DiskError::Refused))
    }

    fn undo(&self, _context: &Context<'_>) -> Result<(), Failure> {
        // The provider may have been told of the change: it is told again what was before, from the beginning.
        let before = self.change.before.clone().map(|mut person| {
            person.pending.get_or_insert_default().closes = true;
            person
        });
        // Who was new and may exist in the provider is removed there too.
        let before = before.unwrap_or_else(|| {
            let mut person = self.change.after.clone();
            person.is_removed = true;
            person
        });
        let undone = self
            .shared
            .file
            .change(|people| people.put(&self.change.subject, Some(before)));
        undone.map_err(Failure::from)
    }
}

/// Step 2: what the provider is told. When it does not answer, the task ends all the same: what it has to
/// be told stays with the person, who meanwhile cannot sign in either, and the watch tells it every minute.
struct Tell {
    shared: Shared,
    subject: Subject,
}

impl Step for Tell {
    fn identifier(&self) -> &'static str {
        "tell-provider"
    }

    fn check(&self, _context: &Context<'_>) -> Vec<Failure> {
        Vec::new()
    }

    fn apply(&self, _context: &Context<'_>) -> Result<(), Failure> {
        let _left = self.shared.tell(&self.subject);
        Ok(())
    }

    fn verify(&self, _context: &Context<'_>) -> Result<(), Failure> {
        Ok(())
    }

    fn undo(&self, _context: &Context<'_>) -> Result<(), Failure> {
        Ok(())
    }
}
