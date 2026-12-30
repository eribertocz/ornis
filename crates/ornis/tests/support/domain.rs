//! An installation with a domain in memory: an updater that keeps the certificates as the real one does, the services
//! that have them, and the folders that say which there are.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis::office::Office;
use ornis::service_watch::Services;
use ornis_certificates::{Address, Expected, Files, KnownRoots, NotPlaced, Place, SecretFolder};
use ornis_clock::{Clock, FixedClock, ManualClock, instant};
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_module::{Installation, Layout, ServiceName, folders_of};
use ornis_release_sheet::SheetReader;
use ornis_services::{Phase, ServiceManager, SimulatedServices, Status};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub const ADDRESS: &str = "ornis.example.com";
pub const BOTH: [&str; 2] = [ADDRESS, "*.ornis.example.com"];
const SERVICE: &str = include_str!("../../../../spec/contracts/examples/release-sheet-1/service-1-1.json");

pub fn address() -> Address {
    Address::parse(ADDRESS).expect("an address")
}

/// A secret folder in memory.
#[derive(Default)]
struct Folder(Mutex<BTreeMap<String, String>>);

impl SecretFolder for Folder {
    type Error = std::io::Error;

    fn read(&self, name: &str) -> std::io::Result<Option<String>> {
        Ok(self.0.lock().expect("no panic").get(name).cloned())
    }

    fn write(&self, files: &[(&str, &str)]) -> std::io::Result<()> {
        let files = files
            .iter()
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
        self.0.lock().expect("no panic").extend(files);
        Ok(())
    }

    fn remove(&self, name: &str) -> std::io::Result<()> {
        self.0.lock().expect("no panic").remove(name);
        Ok(())
    }
}

fn files() -> Files {
    Files {
        certificate: "certificate".to_owned(),
        key: "key".to_owned(),
        authorities: None,
    }
}

/// An updater in memory, which does what the real one does with a certificate and says "done" to anything else.
#[derive(Default)]
pub struct Updater {
    folders: Mutex<BTreeMap<String, Arc<Folder>>>,
    pub roots: Mutex<KnownRoots>,
    pub clock: Mutex<Option<ManualClock>>,
    pub messages: Mutex<Vec<Value>>,
    /// The kind of the secret whose answer never comes, though it was done.
    pub silent: Mutex<Option<&'static str>>,
    /// How many times it fails with a service from now on.
    pub fails: Mutex<usize>,
    /// While a test has it, nothing ends with a service.
    pub busy: Mutex<()>,
}

impl Updater {
    fn folder(&self, owner: &str) -> Arc<Folder> {
        let mut folders = self.folders.lock().expect("no panic");
        Arc::clone(folders.entry(owner.to_owned()).or_default())
    }

    /// The certificate of `owner`, when it is a pair with its key.
    pub fn chain(&self, owner: &str) -> Option<String> {
        let name = address().name_of(owner)?;
        let there = Place::new(self.folder(owner).as_ref(), files()).in_place(&address(), &name);
        there.expect("a folder").map(|there| there.chain)
    }

    /// The operations asked since the last time.
    pub fn operations(&self) -> Vec<Value> {
        let messages = std::mem::take(&mut *self.messages.lock().expect("no panic"));
        messages
            .into_iter()
            .map(|message| message["operation"].clone())
            .collect()
    }

    fn certificate(&self, task: &str, owner: &str, secret: &Value) -> Result<Value, NotPlaced<std::io::Error>> {
        let text = |name: &str| secret[name].as_str().unwrap_or_default().to_owned();
        let name = address().name_of(owner).unwrap_or_default();
        let (folder, console) = (self.folder(owner), self.folder("ornis"));
        let place = Place::new(folder.as_ref(), files());
        let clock = self.clock.lock().expect("no panic").clone();
        let now = clock.map_or(FixedClock::at_unix_seconds(1_800_000_000).now(), |clock| clock.now());
        let roots = self.roots.lock().expect("no panic").clone();
        let address = address();
        let every = Expected::EveryService(&address);
        let period = |from, until| json!({ "from": instant::written(from), "until": instant::written(until) });
        let accepted = match secret["kind"].as_str() {
            Some("certificate") => place.load((task, &text("certificate"), &text("key")), every, &roots, now)?,
            Some("same-certificate") => {
                let given = Place::new(console.as_ref(), files()).in_place(&address, address.as_str());
                let given = given.map_err(NotPlaced::Folder)?.expect("one to give");
                place.put((&given.chain, given.expose_key()), every, &roots, now)?
            }
            Some("previous-certificate") => {
                place.unload(task, &text("loaded")).map_err(NotPlaced::Folder)?;
                return Ok(json!({}));
            }
            Some("request") => {
                let request = place.request(&name).map_err(NotPlaced::Folder)?;
                return Ok(json!({ "request": request }));
            }
            Some("issued") => place.issued(&text("certificate"), &name, &roots, now)?,
            _ => {
                let there = place.in_place(&address, &name).map_err(NotPlaced::Folder)?;
                return Ok(there.map_or_else(
                    || json!({}),
                    |there| json!({ "chain": there.chain, "certificate": period(there.not_before, there.not_after) }),
                ));
            }
        };
        Ok(json!({ "chain": accepted.chain, "certificate": period(accepted.not_before, accepted.not_after) }))
    }
}

impl Caller for Updater {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let message: Value = serde_json::from_slice(message).expect("JSON");
        self.messages.lock().expect("no panic").push(message.clone());
        let operation = &message["operation"];
        let mut answer = json!({ "version": 1, "outcome": "done", "reason": null, "code": null, "address": null,
            "certificate": null, "is_new": false, "before": null, "chain": null, "request": null,
            "refused_by_others": null });
        if operation["kind"] == "write-secret" {
            let owner = operation["module"].as_str().expect("a module");
            match self.certificate(message["task"].as_str().expect("a task"), owner, &operation["secret"]) {
                Ok(told) => {
                    let told = told.as_object().expect("an object").clone();
                    answer.as_object_mut().expect("an object").extend(told);
                }
                Err(NotPlaced::Invalid(invalid)) => {
                    answer["outcome"] = json!("refused");
                    answer["reason"] = json!(invalid.word());
                }
                Err(NotPlaced::Folder(_)) => answer["outcome"] = json!("failed"),
            }
        }
        if operation["kind"] == "service" {
            drop(self.busy.lock().expect("no panic"));
            let mut fails = self.fails.lock().expect("no panic");
            if *fails > 0 {
                *fails -= 1;
                answer["outcome"] = json!("failed");
            }
        }
        let silent = *self.silent.lock().expect("no panic");
        if silent.is_some_and(|kind| operation["secret"]["kind"] == kind) {
            return Err(CallError::Absent);
        }
        Ok(answer.to_string().into_bytes())
    }

    fn call_with(&self, message: &[u8], _: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        self.call(message)
    }
}

/// Accipiter, which takes a new certificate with a signal, and Ceyx, which only takes it when it starts.
pub struct Domain {
    pub updater: Arc<Updater>,
    pub manager: SimulatedServices,
    pub clock: ManualClock,
    pub root: PathBuf,
}

impl Domain {
    pub fn new(test: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("domain-{test}"));
        let _earlier = std::fs::remove_dir_all(&root);
        let layout = Layout::linux(&root);
        let reader = SheetReader::new().expect("a schema");
        let sheet = |module: &str, reload: &str| {
            let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", module)).expect("JSON");
            sheet["configuration"]["bindings"]["tls_reload"] = json!(reload);
            reader.read(sheet.to_string().as_bytes()).expect("a sheet")
        };
        let sheets = vec![sheet("accipiter", "signal"), sheet("ceyx", "restart")];
        let installation = Installation::new(layout.clone(), sheets, 1);
        for folder in folders_of(&installation) {
            std::fs::create_dir_all(folder.path).expect("a folder");
        }
        std::fs::create_dir_all(layout.current().join("services")).expect("a folder");
        for service in installation.services() {
            let hosted = serde_json::to_vec(&service.hosted).expect("JSON");
            std::fs::write(layout.hosted(&service.name), hosted).expect("written");
        }
        let manager = SimulatedServices::default();
        manager.install(&installation.services()).expect("installed");
        let clock = ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now());
        let updater = Updater::default();
        *updater.clock.lock().expect("no panic") = Some(clock.clone());
        let domain = Self {
            updater: Arc::new(updater),
            manager,
            clock,
            root,
        };
        for service in ["ornis-accipiter", "ornis-ceyx"] {
            domain.becomes(service, Phase::Running);
        }
        domain
    }

    pub fn becomes(&self, service: &str, phase: Phase) {
        let status = Status { phase, exit: None };
        self.manager.becomes(&Self::name(service), status);
    }

    pub fn name(service: &str) -> ServiceName {
        serde_json::from_value(json!(service)).expect("a name")
    }

    /// The service of `owner` is not installed any longer.
    pub fn uninstall(&self, owner: &str) {
        let hosted = Layout::linux(&self.root).hosted(&Self::name(&format!("ornis-{owner}")));
        std::fs::remove_file(hosted).expect("it was there");
    }

    pub fn trust(&self, root: &[u8]) {
        *self.updater.roots.lock().expect("no panic") = KnownRoots::new([root.to_vec()]);
    }

    pub fn office(&self) -> Office {
        let layout = Layout::linux(&self.root);
        Office {
            services: Services {
                layout,
                manager: Arc::new(self.manager.clone()),
            },
            updater: self.updater.clone(),
        }
    }
}

impl Drop for Domain {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.root);
    }
}

/// The lock of a mutex of the tests.
pub fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("no panic")
}
