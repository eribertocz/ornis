//! The leaves of the services (NET-2.7): renewed at two thirds of their life, without a person. The updater
//! makes the key and writes both files (PRC-5.7); here is only when to ask.

use crate::network::{Change, Renewed};
use crate::updater_call::{Operation, Secret, UpdaterError, ask_for};
use ornis_authority::{RENEWAL_RETRY, RenewalFailure, Validity, renewal_due};
use ornis_local_call::{CallError, Caller};
use ornis_names::{InstallationName, Service, ServiceName};
use ornis_notices::{Cause, CertificateLevel};
use ornis_random::TaskIdentifier;
use std::collections::BTreeMap;
use std::time::SystemTime;

/// What is known of one leaf.
#[derive(Clone, Copy, Debug)]
struct Known {
    validity: Option<Validity>,
    next: SystemTime,
}

/// The leaves between two looks.
#[derive(Debug, Default)]
pub struct Leaves {
    known: BTreeMap<String, Known>,
}

impl Leaves {
    /// Look at the leaf of each of `owners`, at `now`: ask the updater for those whose renewal is due, and once
    /// for each after a start. The notices that change.
    pub fn look(
        &mut self,
        updater: &dyn Caller,
        task: &mut dyn FnMut() -> Option<TaskIdentifier>,
        installation: &InstallationName,
        owners: &[String],
        now: SystemTime,
    ) -> Vec<Change> {
        let mut changes = Vec::new();
        for owner in owners {
            let Some(service) = Service::of_owner(owner) else {
                continue;
            };
            let known = self.known.get(owner).copied();
            // A clock that went back may put the next moment far away: never later than one retry after the
            // renewal is due.
            if known.is_some_and(|known| now < known.next && known.next <= latest(known, now)) {
                continue;
            }
            let Some(task) = task() else { continue };
            let operation = Operation::WriteSecret {
                module: owner.clone(),
                secret: Secret::Leaf { again: false },
            };
            let answer = ask_for(updater, task, &operation);
            match &answer {
                // Another program that answers in the place of the updater (ARC-1.4).
                Err(UpdaterError::Call(CallError::Taken)) => changes.push(Change::Found(Cause::LocalCallTaken)),
                Ok(_) | Err(UpdaterError::Refused(_)) => changes.push(Change::Solved(Cause::LocalCallTaken)),
                Err(UpdaterError::Call(_) | UpdaterError::Answer) => {}
            }
            let name = ServiceName::new(installation, service).host();
            let period = answer
                .as_ref()
                .ok()
                .and_then(|answer| answer.certificate)
                .map(Validity::from);
            changes.extend(answer.as_ref().ok().filter(|answer| answer.is_new).map(|answer| {
                Change::Renewed(Renewed {
                    owner: owner.clone(),
                    before: answer.before.map(|before| Validity::from(before).not_after),
                })
            }));
            let validity = period.or(known.and_then(|known| known.validity));
            let (next, change) = after(name, period, validity, now);
            changes.extend(change);
            self.known.insert(owner.clone(), Known { validity, next });
        }
        changes
    }
}

/// When to ask again for the leaf of `name`, asked at `now`, and the notice that changes: `period` is what the
/// updater answered, and `validity` what is known of the leaf that is there.
fn after(
    name: String,
    period: Option<Validity>,
    validity: Option<Validity>,
    now: SystemTime,
) -> (SystemTime, Option<Change>) {
    let ending = Cause::Certificate {
        name,
        level: CertificateLevel::Ending,
    };
    if let Some(period) = period.filter(|period| now < renewal_due(*period)) {
        return (renewal_due(period), Some(Change::Solved(ending)));
    }
    validity.map_or((now + RENEWAL_RETRY, None), |validity| {
        let failure = RenewalFailure::at(now, validity);
        (failure.next_attempt, failure.severe.then_some(Change::Found(ending)))
    })
}

/// The latest moment that the next look at a leaf may have, seen at `now`.
fn latest(known: Known, now: SystemTime) -> SystemTime {
    let due = known.validity.map_or(now, renewal_due);
    due.max(now) + RENEWAL_RETRY
}
