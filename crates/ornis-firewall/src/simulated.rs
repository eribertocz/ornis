//! A firewall in memory, for tests, that refuses and lets through as the real ones do.

use crate::host::{FirewallError, HostFirewall, Made};
use crate::policy::{Policy, Port, Ranges, Reach, Transport};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What does each change of the simulated system, or fails before or after it, as a cut of the power does
/// (ARC-4.4). It gives whether the change says that it was done.
pub type Gate = Arc<dyn Fn(&mut dyn FnMut()) -> bool + Send + Sync>;

/// What a rule of `ornis` does with a port.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    port: Port,
    ranges: Ranges,
}

impl Rule {
    fn lets_in(&self, from: IpAddr) -> bool {
        match self.port.reach {
            Reach::Internal => self.ranges.all().iter().any(|range| range.contains(from)),
            Reach::Everybody => true,
            Reach::Nobody => false,
        }
    }
}

/// Whom a rule belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Owner {
    /// Another program.
    Another,
    /// `ornis`, with what it does; nothing after a start that emptied the tables.
    Ornis(Option<Rule>),
}

#[derive(Debug, Default)]
struct State {
    rules: BTreeMap<String, Owner>,
    /// The ports that a rule of another program opens to everybody.
    open: BTreeSet<u16>,
    /// Whether a person refuses by hand what `ornis` lets in.
    is_refused: bool,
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
        self.state().rules.insert(name.to_owned(), Owner::Another);
    }

    /// Let another program open the port `port` to everybody.
    pub fn open(&self, port: u16) {
        self.state().open.insert(port);
    }

    /// Let a person refuse by hand what `ornis` lets in, or no more.
    pub fn refuse(&self, is_refused: bool) {
        self.state().is_refused = is_refused;
    }

    /// The names of the rules, those of other programs included.
    pub fn rules(&self) -> Vec<String> {
        self.state().rules.keys().cloned().collect()
    }

    /// Start the computer again: the rules that a firewall keeps only in memory are gone.
    pub fn start_again(&self) {
        for owner in self.state().rules.values_mut() {
            if let Owner::Ornis(rule) = owner {
                *rule = None;
            }
        }
    }

    /// Whether a packet of `from`, another computer, reaches `port`: a rule that refuses wins over every other,
    /// as in Windows. `None` when no rule says anything of that port.
    pub fn lets_in(&self, from: IpAddr, transport: Transport, port: u16) -> Option<bool> {
        let state = self.state();
        let rules = state.rules.values().filter_map(|owner| match owner {
            Owner::Ornis(Some(rule)) => Some(rule),
            _ => None,
        });
        let of_port = rules.filter(|rule| rule.port.transport == transport && rule.port.number == port);
        let mut said: Vec<bool> = of_port.map(|rule| rule.lets_in(from)).collect();
        said.extend(state.open.contains(&port).then_some(true));
        (!said.is_empty()).then(|| !said.contains(&false))
    }
}

impl HostFirewall for SimulatedFirewall {
    /// Every rule gets a name that no other has: the new one is made before the old one goes.
    fn plan(&self, policy: &Policy, _recorded: &[Made]) -> Result<Vec<Made>, FirewallError> {
        let state = self.state();
        let planned = policy.ports.iter().map(|port| {
            let base = format!("Ornis-{}-{}", port.transport.as_str(), port.number);
            let mut names = std::iter::once(base.clone()).chain((2..).map(|number| format!("{base}-{number}")));
            let rule = names.find(|rule| !state.rules.contains_key(rule)).unwrap_or(base);
            Made::Windows { rule }
        });
        Ok(planned.collect())
    }

    fn apply(&self, policy: &Policy, plan: &[Made], recorded: &[Made]) -> Result<(), FirewallError> {
        for (rule, port) in plan.iter().filter_map(name).zip(&policy.ports) {
            let made = Rule {
                port: *port,
                ranges: policy.ranges.clone(),
            };
            self.change(|state| {
                state.rules.insert(rule.to_owned(), Owner::Ornis(Some(made.clone())));
            })?;
        }
        let old: Vec<Made> = recorded.iter().filter(|made| !plan.contains(made)).cloned().collect();
        self.remove(&old)
    }

    fn is_in_force(&self, policy: &Policy, recorded: &[Made]) -> Result<bool, FirewallError> {
        let state = self.state();
        let rules = recorded
            .iter()
            .filter_map(name)
            .map(|rule| match state.rules.get(rule) {
                Some(Owner::Ornis(Some(rule))) if rule.ranges == policy.ranges => Some(rule.port),
                _ => None,
            });
        Ok(!recorded.is_empty() && rules.collect::<Option<Vec<Port>>>().as_ref() == Some(&policy.ports))
    }

    fn others_refuse(&self, _policy: &Policy) -> Result<Option<bool>, FirewallError> {
        Ok(Some(self.state().is_refused))
    }

    fn remove(&self, recorded: &[Made]) -> Result<(), FirewallError> {
        for rule in recorded.iter().filter_map(name) {
            self.change(|state| {
                state.rules.remove(rule);
            })?;
        }
        Ok(())
    }
}
