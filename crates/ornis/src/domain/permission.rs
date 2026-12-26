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
use ornis_record::{Action, Target, TargetMember};
use ornis_task::{Assistant, Context, Failure, Parameters, Step};
use std::sync::Arc;
use std::time::Duration;

/// The identifier of the task in its journal.
pub const PERMISSION_TASK: &str = "domain-permission";
/// The time that it should take: the helper tries the key with a record of its own.
const EXPECTED: Duration = Duration::from_secs(30);
const ZONE: &str = "zone";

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

/// The one step: the helper tries the permission and keeps it.
struct Give {
    door: DomainPermission,
    /// The permission; none after a cut.
    given: Option<Permission>,
}

/// The failure of something that a person cannot correct in what it gave.
const FAILED: Failure = Failure::Disk(DiskError::Refused);

impl Give {
    fn told(&self, trouble: &Trouble) -> Failure {
        let given = self.given.as_ref();
        let address = given.and_then(|given| Address::parse(&given.address));
        let message = |address: Address| -> Option<ErrorMessage> {
            trouble.message(address.as_str(), &address, &self.door.zone.zone())
        };
        address.and_then(message).map_or(FAILED, Failure::Error)
    }

    fn refused(&self, error: &IssuingError) -> Failure {
        match error {
            IssuingError::Refused(reason) if reason == "dns-unreachable" => self.told(&Trouble::DnsAbsent),
            IssuingError::Refused(reason) if ["dns-refused", "permission", "record"].contains(&reason.as_str()) => {
                self.told(&Trouble::DnsRefused)
            }
            _ => FAILED,
        }
    }
}

impl Step for Give {
    fn identifier(&self) -> &'static str {
        "give"
    }

    fn check(&self, _: &Context<'_>) -> Vec<Failure> {
        let Some(given) = &self.given else { return Vec::new() };
        // The helper asks the same again: here a person reads it before anything is done.
        let is_right = Address::parse(&given.address).is_some_and(|address| {
            ornis_configuration::DnsName::parse(&given.zone).is_some() && delegations(&address, &given.zone).is_some()
        });
        if is_right {
            Vec::new()
        } else {
            vec![self.told(&Trouble::DnsRefused)]
        }
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        let Some(permission) = self.given.clone() else {
            return self.verify(context);
        };
        let given = ask_for(self.door.issuing.as_ref(), context.task(), &Ask::Permit { permission });
        given.map(drop).map_err(|error| self.refused(&error))
    }

    fn verify(&self, context: &Context<'_>) -> Result<(), Failure> {
        let asked = ask_for(self.door.issuing.as_ref(), context.task(), &Ask::DescribePermission {});
        let there = asked.map_err(|_| FAILED)?.permission;
        let is_of_task = there.is_some_and(|there| there.task == context.task().to_string());
        is_of_task.then_some(()).ok_or(FAILED)
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        let undone = ask_for(self.door.issuing.as_ref(), context.task(), &Ask::UndoPermit {});
        undone.map(drop).map_err(|_| FAILED)
    }
}
