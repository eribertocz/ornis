//! What the helper does with the permission to write in the domain (NET-3.7, NET-3.8). It never trusts who asks: from the
//! permission on, `ornis` gives only a name of the installation and a value, and the record is built here.

use crate::challenges::{CHALLENGES_FILE, Challenges, Value, Written};
use crate::dns::{DnsError, DnsServer};
use crate::helper::Refusal;
use crate::kept::Kept;
use crate::permission::{Checked, KeptPermission, PERMISSION_FILE, Permission, ToldPermission};
use ornis_clock::Clock;
use ornis_random::{Randomness, TaskIdentifier};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The letters of a value: a SHA-256 in base64url (RFC 8555, 8.4).
const VALUE_LETTERS: usize = 43;
/// How long after it was written down a value is asked to be deleted from a server that does not do it (NET-3.7, 3).
const LONGEST_KEPT: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// The most values at once in one zone of a server: each service has one, and its order one more while it is made again.
const MOST_VALUES: usize = 20;
/// How often the server is asked for the record of the trial, and how long between two questions.
const TRIAL_LOOKS: u32 = 10;
const TRIAL_PAUSE: Duration = Duration::from_secs(1);

/// The permission and its records.
pub struct Domain {
    kept: Kept,
    dns: Arc<dyn DnsServer>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    clock: Arc<dyn Clock + Send + Sync>,
    trial_pause: Duration,
    /// Whether the permission was tried since this start: the file may come from a backup (PRC-7.13).
    is_tried: bool,
    /// The values of the orders that go on now: any other is a leftover.
    in_use: BTreeSet<Value>,
}

impl From<DnsError> for Refusal {
    fn from(error: DnsError) -> Self {
        Self::Dns(error)
    }
}

/// Whether `value` has the form of the answer to a challenge.
fn is_value(value: &str) -> bool {
    let is_letter = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    value.len() == VALUE_LETTERS && value.bytes().all(is_letter)
}

/// The record of the name `name` of a service, as `permission` lets it be written.
fn record_of(permission: &Checked, name: &str) -> Result<String, Refusal> {
    let challenge = permission.address.challenge(name, permission.zone.as_str());
    challenge
        .map(|challenge| challenge.record().to_owned())
        .ok_or(Refusal::Record)
}

impl Domain {
    /// What `kept` has, written through `dns`.
    pub fn new(
        kept: Kept,
        dns: Arc<dyn DnsServer>,
        randomness: Arc<dyn Randomness + Send + Sync>,
        clock: Arc<dyn Clock + Send + Sync>,
    ) -> Self {
        Self {
            kept,
            dns,
            randomness,
            clock,
            trial_pause: TRIAL_PAUSE,
            is_tried: false,
            in_use: BTreeSet::new(),
        }
    }

    /// The same with another wait between the questions of a trial, for tests.
    pub fn waiting(self, trial_pause: Duration) -> Self {
        Self { trial_pause, ..self }
    }

    fn permission(&self) -> Result<KeptPermission, Refusal> {
        Ok(self.kept.read(PERMISSION_FILE)?.unwrap_or_default())
    }

    /// Keep `kept`; without any permission in it, there is no file.
    fn keep(&self, kept: &KeptPermission) -> Result<(), Refusal> {
        if kept.permission.is_none() && kept.trying.is_none() {
            return Ok(self.kept.remove(PERMISSION_FILE)?);
        }
        Ok(self.kept.write(PERMISSION_FILE, kept)?)
    }

    /// The permission in use, with every part in its form.
    fn checked(&self) -> Result<Checked, Refusal> {
        let permission = self.permission()?.permission.ok_or(Refusal::Absent)?;
        permission.checked().ok_or(Refusal::Permission)
    }

    /// What is told of the permission in use, if there is one.
    pub fn describe(&self) -> Result<Option<ToldPermission>, Refusal> {
        Ok(self.permission()?.told())
    }

    /// Take `permission` for the task `task`: it is tried first, and one that the server refuses leaves the one before.
    pub fn permit(&mut self, task: TaskIdentifier, permission: &Permission) -> Result<(), Refusal> {
        let checked = permission.checked().ok_or(Refusal::Permission)?;
        for name in checked.address.names() {
            record_of(&checked, &name)?;
        }
        // What the one before wrote is deleted with it, when it still can.
        self.in_use.clear();
        let _left = self.sweep();
        let there = self.permission()?;
        let trying = Some(permission.clone());
        self.keep(&KeptPermission {
            trying: trying.clone(),
            ..there.clone()
        })?;
        if let Err(refusal) = self.try_out(&checked) {
            // Its key stays only while a record of its trial may be there.
            let _left = self.sweep();
            return Err(refusal);
        }
        self.keep(&KeptPermission {
            task: task.to_string(),
            permission: trying,
            before: there.permission,
            ..KeptPermission::default()
        })?;
        self.is_tried = true;
        Ok(())
    }

    /// Undo what the task `task` gave: the permission before comes back. When another task gave the one that is there,
    /// nothing changes.
    pub fn undo(&mut self, task: TaskIdentifier) -> Result<(), Refusal> {
        let kept = self.permission()?;
        if kept.task != task.to_string() {
            return Ok(());
        }
        self.is_tried = false;
        self.in_use.clear();
        self.keep(&KeptPermission {
            permission: kept.before,
            trying: kept.trying,
            ..KeptPermission::default()
        })
    }

    /// Add, read and delete a record of its own (NET-3.8).
    fn try_out(&self, permission: &Checked) -> Result<(), Refusal> {
        let record = record_of(permission, permission.address.as_str())?;
        let own = Value::new(permission, record, self.random_value()?);
        self.write_down(&own)?;
        let added = self.dns.add(permission, &own.record, &own.value);
        if added == Err(DnsError::Refused) {
            // Nothing is there, and this key could not delete it either.
            self.forget(&own)?;
            return Err(DnsError::Refused.into());
        }
        let tried = added.and_then(|()| self.appears(permission, &own));
        // Also after a failure: the answer may be all that was lost.
        let deleted = self.delete(permission, &own);
        tried?;
        deleted
    }

    /// Wait until the server answers the value of a trial.
    fn appears(&self, permission: &Checked, own: &Value) -> Result<(), DnsError> {
        for _ in 0..TRIAL_LOOKS {
            if self.dns.has(permission, &own.record, &own.value)? {
                return Ok(());
            }
            std::thread::sleep(self.trial_pause);
        }
        Err(DnsError::Unreachable)
    }

    fn random_value(&self) -> Result<String, Refusal> {
        const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut random = [0; VALUE_LETTERS];
        self.randomness.fill(&mut random).map_err(|_| Refusal::Signing)?;
        Ok(random
            .map(|byte| char::from(LETTERS[usize::from(byte % 64)]))
            .iter()
            .collect())
    }

    fn challenges(&self) -> Result<Challenges, Refusal> {
        Ok(self.kept.read(CHALLENGES_FILE)?.unwrap_or_default())
    }

    /// Have `value` on the disk before it is added, so that a cut leaves none that nobody knows. The same again begins its
    /// time again. Those of another server or zone, which may never answer, take the place of none.
    fn write_down(&self, value: &Value) -> Result<(), Refusal> {
        let mut challenges = self.challenges()?;
        challenges.values.retain(|written| written.challenge != *value);
        let of_zone = |written: &&Written| {
            let known = &written.challenge;
            (&known.server, &known.zone) == (&value.server, &value.zone)
        };
        if challenges.values.iter().filter(of_zone).count() >= MOST_VALUES {
            return Err(Refusal::TooMany);
        }
        challenges.values.push(Written {
            challenge: value.clone(),
            written: self.clock.now(),
        });
        Ok(self.kept.write(CHALLENGES_FILE, &challenges)?)
    }

    /// Delete `value` from the server, and then from the disk.
    fn delete(&self, permission: &Checked, value: &Value) -> Result<(), Refusal> {
        self.dns.remove(permission, &value.record, &value.value)?;
        self.forget(value)
    }

    fn forget(&self, value: &Value) -> Result<(), Refusal> {
        let mut challenges = self.challenges()?;
        if challenges.has(value) {
            challenges.values.retain(|written| written.challenge != *value);
            self.kept.write(CHALLENGES_FILE, &challenges)?;
        }
        Ok(())
    }

    /// The value `value` of the name `name`, when it is all that `ornis` may give.
    fn asked(permission: &Checked, name: &str, value: &str) -> Result<Value, Refusal> {
        if !is_value(value) {
            return Err(Refusal::Record);
        }
        let record = record_of(permission, name)?;
        Ok(Value::new(permission, record, value.to_owned()))
    }

    /// Add the value of a challenge to the record of `name`.
    pub fn add(&mut self, name: &str, value: &str) -> Result<(), Refusal> {
        let permission = self.checked()?;
        let value = Self::asked(&permission, name, value)?;
        if !self.is_tried {
            self.try_out(&permission)?;
            self.is_tried = true;
        }
        self.write_down(&value)?;
        self.in_use.insert(value.clone());
        self.dns.add(&permission, &value.record, &value.value)?;
        let kept = self.permission()?;
        if !kept.is_used {
            self.keep(&KeptPermission { is_used: true, ..kept })?;
        }
        self.forget_before()
    }

    /// Forget the key of before once the new one is in use, because the task that gave it ended. While a value is left that
    /// only that key deletes, it stays.
    fn forget_before(&self) -> Result<(), Refusal> {
        let kept = self.permission()?;
        let Some(before) = kept.before.as_ref().filter(|_| kept.is_used) else {
            return Ok(());
        };
        let left = self.challenges()?.values;
        let (before, now) = (before.checked(), kept.permission.as_ref().and_then(Permission::checked));
        let is_of =
            |value: &Value, permission: &Option<Checked>| permission.as_ref().is_some_and(|one| value.is_of(one));
        let is_needed = |value: &Value| is_of(value, &before) && !is_of(value, &now);
        if left.iter().any(|written| is_needed(&written.challenge)) {
            return Ok(());
        }
        self.keep(&KeptPermission { before: None, ..kept })
    }

    /// Whether the server itself answers that value.
    pub fn has(&self, name: &str, value: &str) -> Result<bool, Refusal> {
        let permission = self.checked()?;
        let value = Self::asked(&permission, name, value)?;
        Ok(self.dns.has(&permission, &value.record, &value.value)?)
    }

    /// Delete that value: its order ended.
    pub fn remove(&mut self, name: &str, value: &str) -> Result<(), Refusal> {
        let permission = self.checked()?;
        let value = Self::asked(&permission, name, value)?;
        self.in_use.remove(&value);
        // One that this program never wrote down is not of it, and stays (NET-3.7).
        if self.challenges()?.has(&value) {
            self.delete(&permission, &value)?;
        }
        Ok(())
    }

    /// The values that no order uses, with when each was written down: one of the future is of a clock that was wrong, and
    /// its time begins now.
    fn left(&self, now: SystemTime) -> Result<Vec<Written>, Refusal> {
        let mut challenges = self.challenges()?;
        let mut is_wrong = false;
        for written in &mut challenges.values {
            is_wrong |= written.written > now;
            written.written = written.written.min(now);
        }
        if is_wrong {
            self.kept.write(CHALLENGES_FILE, &challenges)?;
        }
        challenges
            .values
            .retain(|written| !self.in_use.contains(&written.challenge));
        Ok(challenges.values)
    }

    /// Delete the values that no order uses: what a cut left, or a server that did not answer then. Whether there was
    /// anything to do.
    pub fn sweep(&self) -> Result<bool, Refusal> {
        let now = self.clock.now();
        let left = self.left(now)?;
        let kept = self.permission()?;
        if left.is_empty() && kept.trying.is_none() {
            return Ok(false);
        }
        let all = [&kept.permission, &kept.trying, &kept.before].into_iter().flatten();
        let all: Vec<Checked> = all.filter_map(Permission::checked).collect();
        let (mut done, mut silent) = (Ok(()), BTreeSet::new());
        for Written { challenge, written } in &left {
            let mut swept = self.sweep_one(&all, challenge, &mut silent);
            if swept.is_err() && *written + LONGEST_KEPT <= now {
                swept = self.forget(challenge);
            }
            done = done.and(swept);
        }
        // Whatever happened to the others.
        self.forget_trying(now)?;
        self.forget_before()?;
        done.map(|()| true)
    }

    /// Forget the key of a trial that ended, once no value is left that it deletes.
    fn forget_trying(&self, now: SystemTime) -> Result<(), Refusal> {
        let kept = self.permission()?;
        let Some(trying) = &kept.trying else { return Ok(()) };
        let left = self.left(now)?;
        let trying = trying.checked();
        let is_of = |written: &Written| trying.as_ref().is_some_and(|trying| written.challenge.is_of(trying));
        if left.iter().any(is_of) {
            return Ok(());
        }
        self.keep(&KeptPermission { trying: None, ..kept })
    }

    /// Delete `value` with the first of `permissions` that can. A server that did not answer is `silent`, and is not
    /// waited for again for each value: meanwhile no order goes on.
    fn sweep_one(&self, permissions: &[Checked], value: &Value, silent: &mut BTreeSet<String>) -> Result<(), Refusal> {
        const SILENT: Result<(), Refusal> = Err(Refusal::Dns(DnsError::Unreachable));
        let mut done = None;
        for permission in permissions.iter().filter(|permission| value.is_of(permission)) {
            if silent.contains(&value.server) {
                return SILENT;
            }
            let deleted = self.delete(permission, value);
            if deleted == SILENT {
                silent.insert(value.server.clone());
            }
            done = Some(deleted);
            if deleted.is_ok() {
                break;
            }
        }
        // One that no permission reaches is out of reach for ever.
        done.unwrap_or_else(|| self.forget(value))
    }
}
