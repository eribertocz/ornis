//! Keys in memory, for the tests, whose holders fail at a chosen call or lose their power (ARC-4.4).

use crate::door::{Changed, Done, Finished, KeyError, Pause};
use ornis_random::TaskIdentifier;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What happens at the chosen call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFault {
    /// It fails and did nothing.
    Before,
    /// It is done, and nobody hears it.
    After,
}

/// A key: its value, and the one that a task replaced.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Held {
    value: u32,
    earlier: Option<(String, u32)>,
}

#[derive(Default)]
struct State {
    keys: BTreeMap<&'static str, Held>,
    calls: usize,
    fault: Option<(usize, KeyFault)>,
    is_paused: bool,
}

/// Every key of one installation. Its copies are the same.
#[derive(Clone, Default)]
pub struct SimulatedKeys(Arc<Mutex<State>>);

/// One of them, as a door.
#[derive(Clone)]
pub struct SimulatedKey {
    keys: SimulatedKeys,
    identifier: &'static str,
}

impl SimulatedKeys {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The door of the key `identifier`, whose first value is 0.
    pub fn key(&self, identifier: &'static str) -> Arc<SimulatedKey> {
        self.state().keys.entry(identifier).or_default();
        Arc::new(SimulatedKey {
            keys: self.clone(),
            identifier,
        })
    }

    /// Meet `fault` at the call number `call` from now, the next one being 0.
    pub fn fault_at(&self, call: usize, fault: KeyFault) {
        let mut state = self.state();
        state.fault = Some((state.calls + call, fault));
    }

    /// How many calls there were.
    pub fn calls(&self) -> usize {
        self.state().calls
    }

    /// The value of each key, and whether an earlier one is kept beside any.
    pub fn values(&self) -> (Vec<u32>, bool) {
        let state = self.state();
        let is_any = state.keys.values().any(|held| held.earlier.is_some());
        (state.keys.values().map(|held| held.value).collect(), is_any)
    }

    /// Whether the modules are stopped.
    pub fn is_paused(&self) -> bool {
        self.state().is_paused
    }

    fn call(&self, change: impl FnOnce(&mut State)) -> Done {
        let mut state = self.state();
        let call = state.calls;
        state.calls += 1;
        let fault = state.fault.filter(|(at, _)| *at == call).map(|(_, fault)| fault);
        if fault != Some(KeyFault::Before) {
            change(&mut state);
        }
        fault.map_or(Ok(()), |_| Err(KeyError::default()))
    }
}

impl SimulatedKey {
    fn on_it(&self, change: impl FnOnce(&mut Held)) -> Done {
        self.keys
            .call(|state| change(state.keys.entry(self.identifier).or_default()))
    }
}

impl Changed for SimulatedKey {
    fn identifier(&self) -> &'static str {
        self.identifier
    }

    fn check(&self, _: TaskIdentifier) -> Vec<KeyError> {
        Vec::new()
    }

    fn change(&self, task: TaskIdentifier) -> Done {
        self.on_it(|held| {
            let task = task.to_string();
            if held.earlier.as_ref().is_none_or(|(known, _)| *known != task) {
                held.earlier = Some((task, held.value));
                held.value += 1;
            }
        })
    }

    fn verify(&self, _: TaskIdentifier) -> Done {
        self.on_it(|_| ())
    }

    fn undo(&self, task: TaskIdentifier) -> Done {
        self.on_it(|held| {
            if let Some((_, value)) = held.earlier.take_if(|(known, _)| *known == task.to_string()) {
                held.value = value;
            }
        })
    }

    fn forget(&self, task: TaskIdentifier) -> Done {
        self.on_it(|held| drop(held.earlier.take_if(|(known, _)| *known == task.to_string())))
    }
}

impl Finished for SimulatedKey {
    fn identifier(&self) -> &'static str {
        self.identifier
    }

    fn finish(&self, _: TaskIdentifier) -> Done {
        self.on_it(|held| held.value += 1)
    }
}

impl Pause for SimulatedKeys {
    fn services(&self) -> Vec<String> {
        vec!["ceyx".to_owned()]
    }

    fn begin(&self, _: TaskIdentifier) -> Done {
        self.call(|state| state.is_paused = true)
    }

    fn end(&self, _: TaskIdentifier) -> Done {
        self.call(|state| state.is_paused = false)
    }
}
