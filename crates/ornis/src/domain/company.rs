//! The assistant that loads the certificate of a company (NET-3.6). Its key passes through `ornis` once, in memory, and
//! neither the journal nor any other file has it: a task that a cut stopped is finished when the updater has the
//! certificate already, and otherwise undone.

use crate::domain::texts::invalid_message;
use crate::updater_call::{Answer, Operation, Outcome, Secret, UpdaterError, ask_for};
use ornis_certificates::{Address, Expected, Invalid, TrustedRoots, check, fingerprint};
use ornis_clock::{Clock, ZoneSource};
use ornis_durable::DiskError;
use ornis_local_call::Caller;
use ornis_module::Owner;
use ornis_record::{Action, Target, TargetMember};
use ornis_task::{Assistant, Context, Failure, Parameters, Step};
use std::sync::Arc;
use std::time::Duration;
use zeroize::Zeroizing;

/// The identifier of the task in its journal.
pub const COMPANY_TASK: &str = "company-certificate";
/// The time that it should take.
const EXPECTED: Duration = Duration::from_secs(5);
const ADDRESS: &str = "address";
const LOADED: &str = "certificate";

/// What loads the certificate of a company.
#[derive(Clone)]
pub struct Company {
    /// The way to the updater.
    pub updater: Arc<dyn Caller>,
    /// The roots that this computer trusts.
    pub roots: Arc<dyn TrustedRoots>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The zone of the days that a person reads.
    pub zone: Arc<dyn ZoneSource + Send + Sync>,
}

impl Company {
    /// The assistant that loads `certificate`, a leaf and its intermediates in PEM, and its `key`, for `address`: what is
    /// wrong with them is told by its checks, before anything changes. The error is that of a file where there is no
    /// certificate at all.
    pub fn assistant(
        &self,
        address: &Address,
        certificate: String,
        key: Zeroizing<String>,
    ) -> Result<Assistant, Failure> {
        let unreadable = || Failure::Error(invalid_message(&Invalid::Unreadable, address, &self.zone.zone()));
        let loaded = fingerprint(&certificate).ok_or_else(unreadable)?;
        Ok(self.with(address.clone(), loaded, Some((certificate, key))))
    }

    /// The assistant of a task that a cut stopped, with the `parameters` of its journal.
    pub fn again(&self, parameters: &Parameters) -> Option<Assistant> {
        let address = Address::parse(parameters.get(ADDRESS)?)?;
        Some(self.with(address, parameters.get(LOADED)?.clone(), None))
    }

    fn with(&self, address: Address, loaded: String, given: Option<(String, Zeroizing<String>)>) -> Assistant {
        Assistant {
            identifier: COMPANY_TASK,
            parameters: Parameters::from([
                (ADDRESS.to_owned(), address.to_string()),
                (LOADED.to_owned(), loaded.clone()),
            ]),
            action: Action::CertificateLoaded,
            target: Target::new().with(TargetMember::Item, loaded.clone()),
            steps: vec![Box::new(Load {
                company: self.clone(),
                address,
                loaded,
                given,
            })],
            room: Vec::new(),
            expected: EXPECTED,
            finish_from: 0,
        }
    }
}

/// The one step: the updater puts the pair in the place of the console, from which every other service has it.
struct Load {
    company: Company,
    address: Address,
    /// The SHA-256 of the leaf.
    loaded: String,
    /// The certificate and its key; none after a cut.
    given: Option<(String, Zeroizing<String>)>,
}

/// The failure of something that a person cannot correct in what it gave.
const FAILED: Failure = Failure::Disk(DiskError::Refused);

impl Load {
    fn ask(&self, context: &Context<'_>, secret: Secret) -> Result<Answer, UpdaterError> {
        let operation = Operation::WriteSecret {
            module: Owner::Ornis.as_str().to_owned(),
            secret,
        };
        ask_for(self.company.updater.as_ref(), context.task(), &operation)
    }

    fn told(&self, invalid: &Invalid) -> Failure {
        Failure::Error(invalid_message(invalid, &self.address, &self.company.zone.zone()))
    }

    /// What is wrong with what was given. The updater asks the same again, with its own eyes.
    fn wrong(&self) -> Option<Failure> {
        let (certificate, key) = self.given.as_ref()?;
        let every = Expected::EveryService(&self.address);
        let (roots, now) = (self.company.roots.as_ref(), self.company.clock.now());
        match check(certificate, key, every, roots, now) {
            Ok(checked) => checked.err().map(|invalid| self.told(&invalid)),
            Err(_) => Some(FAILED),
        }
    }
}

impl Step for Load {
    fn identifier(&self) -> &'static str {
        "load"
    }

    fn check(&self, _: &Context<'_>) -> Vec<Failure> {
        self.wrong().into_iter().collect()
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        let Some((certificate, key)) = &self.given else {
            return self.verify(context);
        };
        let secret = Secret::Certificate {
            address: self.address.to_string(),
            certificate: certificate.clone(),
            key: key.to_string(),
        };
        match self.ask(context, secret) {
            Ok(_) => Ok(()),
            // Something changed since the check: the store of the roots, or the clock.
            Err(UpdaterError::Refused(answer)) if answer.outcome == Outcome::Refused => {
                Err(self.wrong().unwrap_or(FAILED))
            }
            Err(_) => Err(FAILED),
        }
    }

    fn verify(&self, context: &Context<'_>) -> Result<(), Failure> {
        let address = self.address.to_string();
        let there = self.ask(context, Secret::InPlace { address }).map_err(|_| FAILED)?;
        let there = there.chain.as_deref().and_then(fingerprint);
        (there.as_ref() == Some(&self.loaded)).then_some(()).ok_or(FAILED)
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        let secret = Secret::PreviousCertificate {
            address: self.address.to_string(),
            loaded: self.loaded.clone(),
        };
        self.ask(context, secret).map(drop).map_err(|_| FAILED)
    }
}
