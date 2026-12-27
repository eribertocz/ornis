//! The assistant that gives the permission of the domain to the issuing helper (NET-3.8). Its key passes through `ornis`
//! once, in memory, and neither the journal nor any other file has it: a task that a cut stopped is finished when the
//! helper has the permission already, and otherwise undone.

use crate::domain::trouble::Trouble;
use crate::network::issuing_call::{Ask, IssuingError, Permission, ask_for};
use ornis_catalog::ErrorMessage;
use ornis_certificates::Address;
use ornis_clock::ZoneSource;
use ornis_durable::DiskError;
use ornis_local_call::Caller;
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Target, TargetMember};
use ornis_task::{Assistant, Context, Failure, Parameters, Step};
use std::sync::Arc;
use std::time::Duration;

/// The identifier of the task in its journal.
pub const PERMISSION_TASK: &str = "domain-permission";
/// The time that it should take: the helper tries the key with a record of its own.
const EXPECTED: Duration = Duration::from_secs(30);
const ZONE: &str = "zone";
/// The failure of something that a person cannot correct in what it gave.
const FAILED: Failure = Failure::Disk(DiskError::Refused);

/// What gives the permission of the domain.
#[derive(Clone)]
pub struct DomainPermission {
    /// The way to the issuing helper.
    pub issuing: Arc<dyn Caller>,
    /// The zone of the times that a person reads.
    pub zone: Arc<dyn ZoneSource + Send + Sync>,
}

/// The CNAME line of each name of `address` whose challenge goes to `zone`, ready to copy (NET-3.7); none when `zone` is
/// that of the domain itself. `None` when a record would have a name that is too long.
pub fn delegations(address: &Address, zone: &str) -> Option<Vec<String>> {
    let names = address.names();
    let challenges: Option<Vec<_>> = names.iter().map(|name| address.challenge(name, zone)).collect();
    Some(
        challenges?
            .iter()
            .filter_map(ornis_certificates::Challenge::delegation)
            .collect(),
    )
}

impl DomainPermission {
    /// The assistant that gives `permission`, which the helper tries before it takes the place of the one before.
    pub fn assistant(&self, permission: Permission) -> Assistant {
        self.with(permission.zone.clone(), Some(permission))
    }

    /// The assistant of a task that a cut stopped, with the `parameters` of its journal.
    pub fn again(&self, parameters: &Parameters) -> Option<Assistant> {
        Some(self.with(parameters.get(ZONE)?.clone(), None))
    }

    fn with(&self, zone: String, given: Option<Permission>) -> Assistant {
        Assistant {
            identifier: PERMISSION_TASK,
            parameters: Parameters::from([(ZONE.to_owned(), zone.clone())]),
            action: Action::DomainPermission,
            target: Target::new().with(TargetMember::Item, zone),
            steps: vec![Box::new(Give {
                door: self.clone(),
                given,
            })],
            room: Vec::new(),
            expected: EXPECTED,
            finish_from: 0,
        }
    }
}

impl DomainPermission {
    fn told(&self, given: Option<&Permission>, trouble: &Trouble) -> Failure {
        let address = given.and_then(|given| Address::parse(&given.address));
        let message = |address: Address| -> Option<ErrorMessage> {
            trouble.message(address.as_str(), &address, &self.zone.zone())
        };
        address.and_then(message).map_or(FAILED, Failure::Error)
    }

    fn refused(&self, given: &Permission, error: &IssuingError) -> Failure {
        match error {
            IssuingError::Refused(reason) if reason == "dns-unreachable" => self.told(Some(given), &Trouble::DnsAbsent),
            IssuingError::Refused(reason) if ["dns-refused", "permission", "record"].contains(&reason.as_str()) => {
                self.told(Some(given), &Trouble::DnsRefused)
            }
            _ => FAILED,
        }
    }

    /// Why `given` cannot be a permission. The helper asks the same again: here a person reads it before anything is done.
    pub fn unmet(&self, given: &Permission) -> Option<Failure> {
        let is_right = Address::parse(&given.address).is_some_and(|address| {
            ornis_configuration::DnsName::parse(&given.zone).is_some() && delegations(&address, &given.zone).is_some()
        });
        (!is_right).then(|| self.told(Some(given), &Trouble::DnsRefused))
    }

    /// Give `given` to the helper, for `task`. After a cut there is none: the helper has it already, or it did not come.
    pub fn give(&self, task: TaskIdentifier, given: Option<&Permission>) -> Result<(), Failure> {
        let Some(given) = given else { return self.is_of(task) };
        let permission = given.clone();
        let asked = ask_for(self.issuing.as_ref(), task, &Ask::Permit { permission });
        asked.map(drop).map_err(|error| self.refused(given, &error))
    }

    /// Whether the permission that is there is the one that `task` gave.
    pub fn is_of(&self, task: TaskIdentifier) -> Result<(), Failure> {
        let asked = ask_for(self.issuing.as_ref(), task, &Ask::DescribePermission {});
        let there = asked.map_err(|_| FAILED)?.permission;
        let is_of_task = there.is_some_and(|there| there.task == task.to_string());
        is_of_task.then_some(()).ok_or(FAILED)
    }

    /// Bring back the permission that `task` replaced.
    pub fn undo(&self, task: TaskIdentifier) -> Result<(), Failure> {
        let undone = ask_for(self.issuing.as_ref(), task, &Ask::UndoPermit {});
        undone.map(drop).map_err(|_| FAILED)
    }
}

/// The one step: the helper tries the permission and keeps it.
struct Give {
    door: DomainPermission,
    /// The permission; none after a cut.
    given: Option<Permission>,
}

impl Step for Give {
    fn identifier(&self) -> &'static str {
        "give"
    }

    fn check(&self, _: &Context<'_>) -> Vec<Failure> {
        let unmet = self.given.as_ref().and_then(|given| self.door.unmet(given));
        unmet.into_iter().collect()
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        self.door.give(context.task(), self.given.as_ref())
    }

    fn verify(&self, context: &Context<'_>) -> Result<(), Failure> {
        self.door.is_of(context.task())
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        self.door.undo(context.task())
    }
}
