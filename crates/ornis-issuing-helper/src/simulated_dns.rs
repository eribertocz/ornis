//! A server of DNS in memory, for tests.

use crate::dns::{DnsError, DnsServer};
use crate::permission::Checked;
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What the server does with a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsFault {
    /// It refuses it.
    Refuse,
    /// It does not answer, and did nothing.
    Silent,
    /// It does it, and its answer is lost.
    Lost,
    /// It says that it did it, and did not.
    Pretend,
}

#[derive(Default)]
struct State {
    records: BTreeSet<(String, String)>,
    key: Option<Vec<u8>>,
    faults: VecDeque<Option<DnsFault>>,
    is_silent: bool,
    calls: Vec<String>,
}

/// The server. Its copies are the same.
#[derive(Clone, Default)]
pub struct SimulatedDns(Arc<Mutex<State>>);

impl SimulatedDns {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Accept only this key.
    pub fn accept(&self, key: &[u8]) {
        self.state().key = Some(key.to_vec());
    }

    /// Make the next calls meet these faults, one each; `None` is a call that works.
    pub fn faults(&self, faults: impl IntoIterator<Item = Option<DnsFault>>) {
        self.state().faults = faults.into_iter().collect();
    }

    /// Answer nothing any more, or answer again.
    pub fn be_silent(&self, is_silent: bool) {
        self.state().is_silent = is_silent;
    }

    /// Let another program write this value.
    pub fn write(&self, record: &str, value: &str) {
        self.state().records.insert((record.to_owned(), value.to_owned()));
    }

    /// Every record and its value.
    pub fn records(&self) -> Vec<(String, String)> {
        self.state().records.iter().cloned().collect()
    }

    /// The calls since the last time: what each did, and to which record.
    pub fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.state().calls)
    }

    fn call<T>(
        &self,
        permission: &Checked,
        call: &str,
        does: impl FnOnce(&mut BTreeSet<(String, String)>) -> T,
        pretended: T,
    ) -> Result<T, DnsError> {
        let mut state = self.state();
        state.calls.push(call.to_owned());
        let fault = state.faults.pop_front().flatten();
        if state.is_silent || fault == Some(DnsFault::Silent) {
            return Err(DnsError::Unreachable);
        }
        let is_known = state.key.as_ref().is_none_or(|key| *key == *permission.key);
        match fault {
            Some(DnsFault::Refuse) => Err(DnsError::Refused),
            _ if !is_known => Err(DnsError::Refused),
            Some(DnsFault::Pretend) => Ok(pretended),
            Some(DnsFault::Lost) => {
                does(&mut state.records);
                Err(DnsError::Unreachable)
            }
            _ => Ok(does(&mut state.records)),
        }
    }
}

impl DnsServer for SimulatedDns {
    fn add(&self, permission: &Checked, record: &str, value: &str) -> Result<(), DnsError> {
        let pair = (record.to_owned(), value.to_owned());
        let add = |records: &mut BTreeSet<_>| {
            records.insert(pair);
        };
        self.call(permission, &format!("add {record}"), add, ())
    }

    fn has(&self, permission: &Checked, record: &str, value: &str) -> Result<bool, DnsError> {
        let pair = (record.to_owned(), value.to_owned());
        let has = |records: &mut BTreeSet<_>| records.contains(&pair);
        self.call(permission, &format!("has {record}"), has, false)
    }

    fn remove(&self, permission: &Checked, record: &str, value: &str) -> Result<(), DnsError> {
        let pair = (record.to_owned(), value.to_owned());
        let remove = |records: &mut BTreeSet<_>| {
            records.remove(&pair);
        };
        self.call(permission, &format!("remove {record}"), remove, ())
    }
}
