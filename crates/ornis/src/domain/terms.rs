//! The assistant that accepts the terms of the public authority (NET-3.9, 1): an administrator read the page at their
//! address, and the account of the installation is made, or goes on, with them.

use crate::domain::account::{Acceptance, KeptAccount};
use crate::domain::trouble::Trouble;
use ornis_acme::{AcmeAuthority, AcmeError};
use ornis_certificates::Address;
use ornis_clock::{Clock, ZoneSource};
use ornis_configuration::HttpsAddress;
use ornis_durable::{Disk, DiskError};
use ornis_record::{Action, Actor, Target, TargetMember};
use ornis_task::{Assistant, Context, Failure, Parameters, Step};
use std::sync::Arc;
use std::time::Duration;

/// The identifier of the task in its journal.
pub const TERMS_TASK: &str = "accept-terms";
/// The time that it should take.
const EXPECTED: Duration = Duration::from_secs(10);
const TERMS: &str = "terms";
const DIRECTORY: &str = "directory";
/// What was accepted before, which comes back when the task is undone.
const BEFORE: &str = "before";

/// What accepts the terms of the authority of a directory.
#[derive(Clone)]
pub struct Terms {
    /// The authority.
    pub authority: Arc<dyn AcmeAuthority>,
    /// Its directory.
    pub directory: HttpsAddress,
    /// The address of the installation, which a refusal names.
    pub address: Option<Address>,
    /// The secret folder of `ornis`.
    pub secrets: Arc<dyn Disk>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The zone of the times that a person reads.
    pub zone: Arc<dyn ZoneSource + Send + Sync>,
}

impl Terms {
    /// The address of the terms that the authority has now, to be shown before they are accepted; `None` when it has
    /// none.
    pub fn of_today(&self) -> Result<Option<String>, Failure> {
        self.authority.terms().map_err(|error| self.told(error))
    }

    /// The assistant with which `by` accepts the terms at the address `terms`, that was shown.
    pub fn assistant(&self, terms: Option<String>, by: Actor) -> Assistant {
        // A file that cannot be read has none.
        let before = self.kept().ok().flatten().map(|kept| kept.acceptance());
        self.with(terms, before, Some(by))
    }

    /// The assistant of a task that a cut stopped, with the `parameters` of its journal.
    pub fn again(&self, parameters: &Parameters) -> Option<Assistant> {
        // The configuration may name another authority by now.
        let directory = HttpsAddress::parse(parameters.get(DIRECTORY)?)?;
        let before = parameters.get(BEFORE).map(|before| serde_json::from_str(before));
        let there = Self {
            directory,
            ..self.clone()
        };
        Some(there.with(parameters.get(TERMS).cloned(), before.transpose().ok()?, None))
    }

    fn with(&self, terms: Option<String>, before: Option<Acceptance>, by: Option<Actor>) -> Assistant {
        let item = terms.clone().unwrap_or_else(|| self.directory.as_str().to_owned());
        let written = before.as_ref().and_then(|before| serde_json::to_string(before).ok());
        let parameters = [
            (DIRECTORY, Some(self.directory.as_str().to_owned())),
            (TERMS, terms.clone()),
            (BEFORE, written),
        ];
        let parameters = parameters.into_iter();
        Assistant {
            identifier: TERMS_TASK,
            parameters: parameters
                .filter_map(|(name, value)| Some((name.to_owned(), value?)))
                .collect(),
            action: Action::TermsAccepted,
            target: Target::new().with(TargetMember::Item, item),
            steps: vec![Box::new(Accept {
                door: self.clone(),
                terms,
                before,
                by,
            })],
            room: Vec::new(),
            expected: EXPECTED,
            finish_from: 0,
        }
    }

    fn told(&self, error: AcmeError) -> Failure {
        let zone = self.zone.zone();
        let message = |address: &Address| Trouble::Authority(error).message(address.as_str(), address, &zone);
        self.address.as_ref().and_then(message).map_or(FAILED, Failure::Error)
    }

    fn kept(&self) -> Result<Option<KeptAccount>, Failure> {
        KeptAccount::read(self.secrets.as_ref(), &self.directory).map_err(|_| FAILED)
    }
}

/// The failure of something that a person cannot correct.
const FAILED: Failure = Failure::Disk(DiskError::Refused);

/// The one step: the account is made and kept, in one write.
struct Accept {
    door: Terms,
    terms: Option<String>,
    before: Option<Acceptance>,
    /// Who accepts; none after a cut, which only looks whether it was done.
    by: Option<Actor>,
}

impl Step for Accept {
    fn identifier(&self) -> &'static str {
        "accept"
    }

    /// The terms are still those that the person read.
    fn check(&self, _: &Context<'_>) -> Vec<Failure> {
        if self.by.is_none() {
            return Vec::new();
        }
        let failure = match self.door.authority.terms() {
            Ok(terms) if terms == self.terms => None,
            Ok(_) => Some(self.door.told(AcmeError::Terms)),
            Err(error) => Some(self.door.told(error)),
        };
        failure.into_iter().collect()
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        let Some(by) = self.by.clone() else {
            return self.verify(context);
        };
        // The same account goes on, because the domain may name it as the only one that asks for its certificates.
        // A file that cannot be read has none.
        let known = self.door.kept().ok().flatten().map(|known| known.account());
        let account = self.door.authority.register(known.as_ref());
        let account = account.map_err(|error| self.door.told(error))?;
        let acceptance = Acceptance {
            terms: self.terms.clone(),
            by,
            at: self.door.clock.now(),
        };
        let kept = KeptAccount::new(&self.door.directory, account, acceptance);
        let written = kept.keep(self.door.secrets.as_ref());
        // The answer of the updater may be all that was lost.
        written.or_else(|_| self.verify(context))
    }

    fn verify(&self, _: &Context<'_>) -> Result<(), Failure> {
        let kept = self.door.kept()?;
        let is_done = kept.is_some_and(|kept| kept.terms() == self.terms.as_deref());
        is_done.then_some(()).ok_or(FAILED)
    }

    /// The account stays the same: only what was accepted comes back.
    fn undo(&self, _: &Context<'_>) -> Result<(), Failure> {
        let Some(kept) = self.door.kept()? else { return Ok(()) };
        let secrets = self.door.secrets.as_ref();
        let undone = match &self.before {
            Some(before) if kept.acceptance() == *before => return Ok(()),
            Some(before) => KeptAccount::new(&self.door.directory, kept.account(), before.clone()).keep(secrets),
            None => KeptAccount::forget(secrets),
        };
        undone.map_err(|_| FAILED)
    }
}
