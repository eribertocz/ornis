//! A firewall in memory, for tests, that refuses and lets through as the real ones do.

use crate::host::{FirewallError, HostFirewall, Made};
use crate::policy::{Policy, Reach, Transport};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What does each change of the simulated system, or fails before or after it, as a cut of the power does
/// (ARC-4.4). It gives whether the change says that it was done.
pub type Gate = Arc<dyn Fn(&mut dyn FnMut()) -> bool + Send + Sync>;

#[derive(Debug, Default)]
struct State {
    /// The rules, each with whom it belongs to: `true` for those of `ornis`.
    rules: BTreeMap<String, bool>,
    policy: Option<Policy>,
}

/// A firewall in memory. Its copies are the same.
#[derive(Clone)]
pub struct SimulatedFirewall {
    gate: Gate,
    state: Arc<Mutex<State>>,
}

impl Default for SimulatedFirewall {
    fn default() -> Self {
        Self::new(Arc::new(|change| {
            change();
            true
        }))
    }
}

/// The name of a rule of the simulated firewall.
fn name(made: &Made) -> Option<&str> {
    match made {
        Made::Windows { rule } => Some(rule),
        _ => None,
    }
}

impl SimulatedFirewall {
    /// A firewall without rules, whose changes go through `gate`.
    pub fn new(gate: Gate) -> Self {
        Self {
            gate,
            state: Arc::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, mut change: impl FnMut(&mut State)) -> Result<(), FirewallError> {
        let is_done = (self.gate)(&mut || change(&mut self.state()));
        is_done.then_some(()).ok_or(FirewallError::Failed(ErrorKind::Other))
    }

    /// Let another program have the rule `name`.
    pub fn take(&self, name: &str) {
        self.state().rules.insert(name.to_owned(), false);
    }

    /// The names of the rules, those of other programs included.
    pub fn rules(&self) -> Vec<String> {
        self.state().rules.keys().cloned().collect()
    }

    /// Start the computer again: the rules that a firewall keeps only in memory are gone.
    pub fn start_again(&self) {
        self.state().policy = None;
    }

    /// Whether a packet of `from`, another computer, reaches `port`; `None` when `ornis` says nothing of
    /// that port.
    pub fn lets_in(&self, from: IpAddr, transport: Transport, port: u16) -> Option<bool> {
        let state = self.state();
        let policy = state.policy.as_ref()?;
        let known = policy
            .ports
            .iter()
            .find(|known| known.transport == transport && known.number == port)?;
        Some(match known.reach {
            Reach::Internal => policy.ranges.all().iter().any(|range| range.contains(from)),
            Reach::Everybody => true,
            Reach::Nobody => false,
        })
    }
}

impl HostFirewall for SimulatedFirewall {
    fn plan(&self, policy: &Policy, recorded: &[Made]) -> Result<Vec<Made>, FirewallError> {
        let state = self.state();
        let ports = policy.ports.iter();
        let planned = ports.map(|port| {
            let base = format!("Ornis-{}-{}", port.transport.as_str(), port.number);
            // Another program may have the first names: none of them is taken from it.
            let mut names = std::iter::once(base.clone()).chain((2..).map(|number| format!("{base}-{number}")));
            let is_free = |rule: &String| {
                let made = Made::Windows { rule: rule.clone() };
                recorded.contains(&made) || !state.rules.contains_key(rule)
            };
            let rule = names.find(is_free).unwrap_or(base);
            Made::Windows { rule }
        });
        Ok(planned.collect())
    }

    fn apply(&self, policy: &Policy, plan: &[Made], recorded: &[Made]) -> Result<(), FirewallError> {
        for rule in plan.iter().filter_map(name) {
            self.change(|state| {
                state.rules.insert(rule.to_owned(), true);
            })?;
        }
        self.change(|state| state.policy = Some(policy.clone()))?;
        let left: Vec<Made> = recorded.iter().filter(|made| !plan.contains(made)).cloned().collect();
        for rule in left.iter().filter_map(name) {
            self.change(|state| {
                state.rules.remove(rule);
            })?;
        }
        Ok(())
    }

    fn is_in_force(&self, policy: &Policy, recorded: &[Made]) -> Result<bool, FirewallError> {
        let state = self.state();
        let has_all = recorded
            .iter()
            .filter_map(name)
            .all(|rule| state.rules.get(rule) == Some(&true));
        Ok(has_all && state.policy.as_ref() == Some(policy))
    }

    fn remove(&self, recorded: &[Made]) -> Result<(), FirewallError> {
        self.change(|state| state.policy = None)?;
        for rule in recorded.iter().filter_map(name) {
            self.change(|state| {
                state.rules.remove(rule);
            })?;
        }
        Ok(())
    }
}
