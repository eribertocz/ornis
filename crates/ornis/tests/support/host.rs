//! The service of the provider in memory: what it is asked, in order, and what happens when it starts.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program"
)]

#[path = "faults.rs"]
pub mod faults;

use faults::Faults;
use ornis::identity::{ProviderAddress, ProviderHost, ProviderPhase, ProviderRun};
use ornis::office::OfficeError;
use ornis_identity::exchange::{Answer, LocalProvider, NoAnswer, Request};
use ornis_identity::{Answered, ProviderError, Secret};
use ornis_module::Layout;
use ornis_random::{SystemRandomness, TaskIdentifier};
use ornis_services::SystemError;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Default)]
struct State {
    is_on: bool,
    key: Option<String>,
    settings: Option<BTreeMap<String, String>>,
    phase: Option<ProviderPhase>,
    /// What each next start ends as; then it is ready.
    starts: VecDeque<ProviderPhase>,
    asked: Vec<String>,
    fails: Option<&'static str>,
    signing_key: u32,
    /// Whether the command that changes it changes it, although it fails.
    command: Option<bool>,
    /// Whether it does not start any more once that command ran.
    is_dead: bool,
    faults: Faults,
    /// Whether the images of its pages are those of an earlier release, and whether it reads any.
    has_old_images: bool,
    reads_no_image: bool,
}

/// A service in memory. Its copies are the same.
#[derive(Clone, Default)]
pub struct SimulatedHost(Arc<Mutex<State>>);

impl SimulatedHost {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Let the next starts end so.
    pub fn starts(&self, phases: impl IntoIterator<Item = ProviderPhase>) {
        self.state().starts = phases.into_iter().collect();
    }

    /// Let it be so now.
    pub fn becomes(&self, phase: ProviderPhase) {
        self.state().phase = Some(phase);
    }

    /// Let every call `name` fail, or none.
    pub fn fail(&self, name: Option<&'static str>) {
        self.state().fails = name;
    }

    /// Let the images of its pages be those of an earlier release.
    pub fn has_old_images(&self) {
        self.state().has_old_images = true;
    }

    /// Let it not read any image from now on: it does not start with one.
    pub fn reads_no_image(&self) {
        self.state().reads_no_image = true;
    }

    /// What it was asked since the last time.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.state().asked)
    }

    pub fn is_on(&self) -> bool {
        self.state().is_on
    }

    /// The key that it has now.
    pub fn key(&self) -> Option<String> {
        self.state().key.clone()
    }

    pub fn is_ready(&self) -> bool {
        self.phase() == ProviderPhase::Ready
    }

    /// Every time from now on, the command of the key fails: `with` says whether it changes the key.
    pub fn break_the_command(&self, with: Option<bool>) {
        self.state().command = with;
    }

    /// From now on it does not start any more after that command, or it does again.
    pub fn is_dead_after_the_command(&self, is_dead: bool) {
        self.state().is_dead = is_dead;
    }

    /// How many keys signed its tokens before this one.
    pub fn signing_key(&self) -> u32 {
        self.state().signing_key
    }

    /// Its folder is another one, with the key that signed after so many others.
    pub fn set_signing_key(&self, signing_key: u32) {
        self.state().signing_key = signing_key;
    }

    pub fn setting(&self, name: &str) -> Option<String> {
        self.state().settings.as_ref()?.get(name).cloned()
    }

    /// The same service, whose calls `faults` counts and breaks.
    pub fn with(faults: Faults) -> Self {
        let host = Self::default();
        host.state().faults = faults;
        host
    }

    /// One call to the provider itself, counted with those of its service.
    pub fn counted<T>(&self, done: impl FnOnce() -> Answered<T>) -> Answered<T> {
        let faults = self.state().faults.clone();
        faults.call(|| Err(ProviderError::Unreachable), done)
    }

    fn call(&self, name: &str, change: impl FnOnce(&mut State)) -> Result<(), OfficeError> {
        let faults = self.state().faults.clone();
        let broken = || Err(OfficeError::System(SystemError::Failed(ErrorKind::Other, None)));
        faults.call(broken, || self.do_it(name, change))
    }

    fn do_it(&self, name: &str, change: impl FnOnce(&mut State)) -> Result<(), OfficeError> {
        let mut state = self.state();
        state.asked.push(name.to_owned());
        if state.fails == Some(name) {
            return Err(OfficeError::System(SystemError::Failed(ErrorKind::Other, None)));
        }
        change(&mut state);
        Ok(())
    }
}

impl ProviderHost for SimulatedHost {
    fn turn(&self, _: TaskIdentifier, on: bool) -> Result<(), OfficeError> {
        self.call(if on { "on" } else { "off" }, |state| {
            state.is_on = on;
            if !on {
                (state.settings, state.key, state.phase) = (None, None, None);
            }
        })
    }

    fn give_leaf(&self, _: TaskIdentifier) -> Result<(), OfficeError> {
        self.call("leaf", |_| ())
    }

    fn give_key(&self, _: TaskIdentifier, key: Option<&Secret>) -> Result<(), OfficeError> {
        let key = key.map(|key| key.expose().to_owned());
        self.call(if key.is_some() { "key" } else { "no key" }, |state| state.key = key)
    }

    fn settings(&self) -> Option<BTreeMap<String, String>> {
        self.state().settings.clone()
    }

    fn configure(&self, settings: BTreeMap<String, String>) -> Result<(), OfficeError> {
        self.call("configure", |state| state.settings = Some(settings))
    }

    fn give_images(&self) -> bool {
        self.state().has_old_images = false;
        true
    }

    fn has_images(&self) -> bool {
        !self.state().has_old_images
    }

    fn start(&self, _: TaskIdentifier) -> Result<(), OfficeError> {
        self.call("start", |state| {
            let is_dead = state.is_dead && state.signing_key > 0;
            let has_image = state
                .settings
                .as_ref()
                .is_some_and(|settings| settings.contains_key("LOGO_LIGHT_PATH"));
            let usual = if is_dead || (has_image && state.reads_no_image) {
                ProviderPhase::Stopped
            } else {
                ProviderPhase::Ready
            };
            state.phase = Some(state.starts.pop_front().unwrap_or(usual));
        })
    }

    fn stop(&self, _: TaskIdentifier) -> Result<(), OfficeError> {
        self.call("stop", |state| state.phase = Some(ProviderPhase::Stopped))
    }

    fn rotate_key(&self, _: TaskIdentifier) -> Result<(), OfficeError> {
        // The real one refuses while the provider runs.
        let is_stopped = self.phase() == ProviderPhase::Stopped;
        let broken = self.state().command;
        let does = is_stopped && broken != Some(false);
        self.call("rotate key", |state| state.signing_key += u32::from(does))?;
        let fails = OfficeError::Running;
        (is_stopped && broken.is_none()).then_some(()).ok_or(fails)
    }

    fn renew(&self, _: TaskIdentifier) -> Result<(), OfficeError> {
        self.call("renew", |state| {
            state.phase = Some(state.starts.pop_front().unwrap_or(ProviderPhase::Ready));
        })
    }

    fn phase(&self) -> ProviderPhase {
        let state = self.state();
        match (&state.settings, state.phase) {
            (Some(_), Some(phase)) => phase,
            _ => ProviderPhase::Off,
        }
    }
}

/// The way to it: it answers while it is ready.
impl LocalProvider for SimulatedHost {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        assert_eq!(request.method, "GET");
        let is_ready = self.phase() == ProviderPhase::Ready;
        let mut answer = Answer {
            status: 204,
            ..Answer::default()
        };
        if request.target == "/.well-known/jwks.json" {
            answer.body = format!(r#"{{"keys":[{{"kid":"{}"}}]}}"#, self.signing_key()).into_bytes();
            answer.status = 200;
        } else {
            assert_eq!(request.target, "/healthz");
        }
        is_ready.then_some(answer).ok_or(NoAnswer::Silent)
    }
}

pub fn address() -> ProviderAddress {
    ProviderAddress {
        issuer: "https://office-id.local:8443".to_owned(),
        port: 8443,
        listens_on: Ipv4Addr::UNSPECIFIED,
        notified: BTreeSet::from(["office.local".to_owned()]),
        has_own_authority: true,
    }
}

/// `ornis` as it runs the provider of `host`.
pub fn run(host: &SimulatedHost, address: ProviderAddress) -> ProviderRun {
    let layout = Layout::linux(Path::new("/"));
    let way = Arc::new(host.clone());
    let run = ProviderRun::new(way.clone(), way, Arc::new(SystemRandomness), layout, address);
    run.looking(Duration::from_millis(1))
}
