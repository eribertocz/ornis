//! The preparation of the bundled provider (IDP-4.4): at the first start, a rotation and a restore. It answers
//! only this computer meanwhile, with a key that lives as long as the task.

use crate::identity::provider_run::{ProviderRun, RunError};
use ornis_catalog::ErrorMessage;
use ornis_durable::{Disk, DiskError, FileName, replace};
use ornis_identity::{IdentityProvider, Plan, Preparation, Secret};
use ornis_module::own_secret;
use ornis_random::{Randomness, TaskIdentifier};
use ornis_task::{Context, Failure, Step};
use std::sync::Arc;

/// The provider, with the administration key of the run.
pub type MakePreparation = Arc<dyn Fn(Secret) -> Box<dyn Preparation> + Send + Sync>;
/// What is written in the provider, with the secret of the client of `ornis`.
pub type MakePlan = Arc<dyn Fn(Secret) -> Plan + Send + Sync>;

/// What the steps share.
#[derive(Clone)]
pub struct Preparing {
    /// The provider as a service.
    pub run: Arc<ProviderRun>,
    /// The provider in the preparation.
    pub preparation: MakePreparation,
    /// The provider afterwards, as the client of `ornis`.
    pub provider: Arc<dyn IdentityProvider>,
    /// What is written.
    pub plan: MakePlan,
    /// The secret folder of `ornis`.
    pub secrets: Arc<dyn Disk>,
    /// Where the secrets come from.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// What a person reads of a provider that did not do its part.
    pub told: Arc<dyn Fn(&RunError) -> ErrorMessage + Send + Sync>,
}

/// The secret of the client of `ornis`, when it has one (IDP-4.8).
pub fn client_secret(secrets: &dyn Disk) -> Result<Option<Secret>, DiskError> {
    let name = FileName::new(own_secret::PROVIDER_CLIENT).ok_or(DiskError::Refused)?;
    let bytes = secrets.read(&name)?;
    Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()).map(Secret::new))
}

impl Preparing {
    /// Its steps, for the task that needs it. `was_off` says that nothing of the provider existed before, so that
    /// an undo leaves nothing of it. Once the last one began, the task is finished and never undone.
    pub fn steps(&self, was_off: bool) -> [Box<dyn Step>; 3] {
        [Kind::TurnOn, Kind::Prepare, Kind::Open].map(|kind| -> Box<dyn Step> {
            Box::new(PreparationStep {
                preparing: self.clone(),
                was_off,
                kind,
            })
        })
    }

    /// What a person reads of `error`: the cause is in the log of the provider.
    fn failure(&self, error: &RunError) -> Failure {
        Failure::Error((self.told)(error))
    }

    /// The secret of the client of `ornis`, kept before any client has it: a cut never leaves one whose secret
    /// nobody knows.
    fn kept_secret(&self) -> Result<Secret, Failure> {
        if let Some(secret) = client_secret(self.secrets.as_ref())? {
            return Ok(secret);
        }
        let secret = Secret::draw(self.randomness.as_ref()).map_err(|_| Failure::Disk(DiskError::Refused))?;
        let name = FileName::new(own_secret::PROVIDER_CLIENT).ok_or(DiskError::Refused)?;
        replace(self.secrets.as_ref(), &name, secret.expose().as_bytes())?;
        Ok(secret)
    }

    fn prepare(&self, task: TaskIdentifier) -> Result<(), Failure> {
        let plan = (self.plan)(self.kept_secret()?);
        let key = Secret::draw(self.randomness.as_ref()).map_err(|_| Failure::Disk(DiskError::Refused))?;
        let host = self.run.host();
        host.give_key(task, Some(&key))
            .map_err(|error| self.failure(&error.into()))?;
        self.run.restart(task, true).map_err(|error| self.failure(&error))?;
        let prepared = (self.preparation)(key).prepare(&plan);
        prepared.map_err(|error| self.failure(&error.into()))
    }

    /// Take the key away, and let the provider answer everybody once its page of the first administrator is
    /// closed (IDP-4.10).
    fn open(&self, task: TaskIdentifier) -> Result<(), Failure> {
        self.is_closed()?;
        self.run
            .host()
            .give_key(task, None)
            .map_err(|error| self.failure(&error.into()))?;
        self.run.restart(task, false).map_err(|error| self.failure(&error))
    }

    fn is_closed(&self) -> Result<(), Failure> {
        match self.provider.is_closed() {
            Ok(true) => Ok(()),
            Ok(false) => Err(self.failure(&RunError::Silent)),
            Err(error) => Err(self.failure(&error.into())),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    TurnOn,
    Prepare,
    Open,
}

struct PreparationStep {
    preparing: Preparing,
    was_off: bool,
    kind: Kind,
}

impl Step for PreparationStep {
    fn identifier(&self) -> &'static str {
        match self.kind {
            Kind::TurnOn => "turn-provider-on",
            Kind::Prepare => "prepare-provider",
            Kind::Open => "open-provider",
        }
    }

    fn check(&self, _context: &Context<'_>) -> Vec<Failure> {
        Vec::new()
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        let task = context.task();
        match self.kind {
            Kind::TurnOn => {
                let host = self.preparing.run.host();
                let turned = host.turn(task, true).and_then(|()| host.give_leaf(task));
                turned.map_err(|error| self.preparing.failure(&error.into()))
            }
            Kind::Prepare => self.preparing.prepare(task),
            Kind::Open => self.preparing.open(task),
        }
    }

    fn verify(&self, _context: &Context<'_>) -> Result<(), Failure> {
        match self.kind {
            Kind::TurnOn => Ok(()),
            Kind::Prepare => self.preparing.is_closed(),
            Kind::Open => {
                // The client of `ornis` works, with no more than it needs (IDP-4.8).
                let accounts = self.preparing.provider.accounts();
                accounts
                    .map(drop)
                    .map_err(|error| self.preparing.failure(&error.into()))
            }
        }
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        let (task, host) = (context.task(), self.preparing.run.host());
        let undone = match self.kind {
            Kind::Open => return Ok(()),
            // Whoever was there goes on with the provider as it is, closed to the key of this run.
            Kind::Prepare if !self.was_off => {
                let taken = host.give_key(task, None).map_err(RunError::from);
                taken.and_then(|()| self.preparing.run.restart(task, false))
            }
            Kind::Prepare => host.give_key(task, None).map_err(RunError::from),
            Kind::TurnOn if self.was_off => {
                let name = FileName::new(own_secret::PROVIDER_CLIENT).ok_or(DiskError::Refused)?;
                self.preparing.secrets.remove(&name)?;
                host.turn(task, false).map_err(RunError::from)
            }
            Kind::TurnOn => Ok(()),
        };
        undone.map_err(|error| self.preparing.failure(&error))
    }
}
