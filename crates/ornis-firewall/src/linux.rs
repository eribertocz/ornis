//! The firewall of Linux: a table of nftables that refuses, and the rules that `ufw` and `firewalld` need
//! to let the same devices through, where a person uses one of them.

use crate::host::{FirewallError, HostFirewall, Made};
use crate::policy::{Policy, Reach, Transport};
use crate::{firewalld, nftables, others, ufw};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The firewall of this computer.
#[derive(Debug, Default)]
pub struct LinuxFirewall {
    /// The policy that this process applied last, with the table as the kernel wrote it then.
    applied: Mutex<Option<(Policy, String)>>,
}

impl LinuxFirewall {
    fn applied(&self) -> MutexGuard<'_, Option<(Policy, String)>> {
        self.applied.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The table of `ornis` as it is recorded.
fn own_table() -> Made {
    Made::Table {
        name: nftables::TABLE.to_owned(),
    }
}

/// Remove `made`: the rules that allow go before the table that refuses.
fn remove(made: &[&Made]) -> Result<(), FirewallError> {
    for rule in made {
        if let Made::Ufw { rule } = rule {
            ufw::delete(rule)?;
        }
    }
    let zones: Vec<&Made> = made
        .iter()
        .copied()
        .filter(|made| firewalld::is_of_firewalld(made))
        .collect();
    firewalld::remove(&zones)?;
    if made.contains(&&own_table()) {
        nftables::remove()?;
    }
    Ok(())
}

impl HostFirewall for LinuxFirewall {
    fn plan(&self, policy: &Policy, recorded: &[Made]) -> Result<Vec<Made>, FirewallError> {
        let table = own_table();
        if !recorded.contains(&table) && nftables::exists()? {
            return Err(FirewallError::Taken);
        }
        let mut plan = vec![table];
        plan.extend(ufw::plan_here(policy, recorded)?);
        plan.extend(firewalld::plan_here(policy, recorded)?);
        Ok(plan)
    }

    fn apply(&self, policy: &Policy, plan: &[Made], recorded: &[Made]) -> Result<(), FirewallError> {
        *self.applied() = None;
        // It refuses first, and only then anything is allowed.
        nftables::replace(policy)?;
        for made in plan {
            if let Made::Ufw { rule } = made {
                ufw::add(rule)?;
            }
        }
        firewalld::add(&plan.iter().collect::<Vec<_>>())?;
        let left: Vec<&Made> = recorded.iter().filter(|made| !plan.contains(made)).collect();
        remove(&left)?;
        let listed = nftables::listed()?.ok_or(FirewallError::Tool("nft"))?;
        *self.applied() = Some((policy.clone(), listed));
        Ok(())
    }

    fn is_in_force(&self, policy: &Policy, recorded: &[Made]) -> Result<bool, FirewallError> {
        let listed = nftables::listed()?;
        let is_table = self
            .applied()
            .as_ref()
            .is_some_and(|(applied, table)| applied == policy && listed.as_ref() == Some(table));
        if !is_table {
            return Ok(false);
        }
        let own = if ufw::is_on() { ufw::own()? } else { Vec::new() };
        let is_allowed = recorded.iter().all(|made| match made {
            Made::Ufw { rule } => own.contains(rule),
            _ => true,
        });
        Ok(is_allowed && self.plan(policy, recorded)? == recorded && firewalld::has(recorded)?)
    }

    fn others_refuse(&self, policy: &Policy) -> Result<Option<bool>, FirewallError> {
        let mut ports = policy.numbers(Transport::Tcp, Reach::Internal);
        ports.extend(policy.numbers(Transport::Tcp, Reach::Everybody));
        others::refuse(&ports).map(Some)
    }

    fn remove(&self, recorded: &[Made]) -> Result<(), FirewallError> {
        *self.applied() = None;
        remove(&recorded.iter().collect::<Vec<_>>())
    }
}
