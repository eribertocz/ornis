//! An installation of invented modules that makes backups: its services, its disks and the other ends of its calls are in
//! memory, and the backup helper is one of the tests, which makes real files.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "keys.rs"]
pub mod keys;

use keys::Keys;
use ornis::backup::{BackupDoors, Backups, BackupsFile, SimulatedVolumes};
use ornis::office::Office;
use ornis::pause::{Page, SimulatedPage};
use ornis::service_watch::Services;
use ornis_backup::{
    About, BackupInstant, BackupWriter, Kept, Method, Opener, Recipient, RecoveryKey, Signer, read_backup,
};
use ornis_clock::{Clock, FixedClock, FixedZone, ManualClock, Zone};
use ornis_durable::{Disk, DocumentError, FileName, MemoryLog, Room, SimulatedDisk, SimulatedRoom};
use ornis_findings::Version;
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_module::{Hold, Installation, Layout, Pause, Role, ServiceName, may_start};
use ornis_random::CountingRandomness;
use ornis_record::Record;
use ornis_release_files::Platform;
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use ornis_services::{Phase, Power, ServiceManager, SimulatedServices, Status};
use ornis_task::{Engine, Waiting};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const SERVICE: &str = include_str!("../../../../spec/contracts/examples/release-sheet-1/service-1-1.json");
/// The folder that the person chose.
pub const CHOSEN: &str = "/mnt/disk";
/// 2026-12-26T07:30:00Z, half past two in Bogota.
pub const NOW: u64 = 1_798_270_200;
pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);
pub const PLENTY: Room = Room {
    free: 100_000_000_000,
    total: 200_000_000_000,
};
/// Another disk than that of the folder.
pub const OF_THE_STATE: Room = Room {
    free: 90_000_000_000,
    total: 100_000_000_000,
};

/// The sheet of an invented service with this `backup`.
pub fn sheet(module: &str, backup: Value) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", module)).expect("JSON");
    if backup["method"] != "commands" {
        for command in ["backup", "restore"] {
            sheet["commands"].as_object_mut().expect("commands").remove(command);
        }
    }
    sheet["configuration"]["bindings"]["peer_places"] = json!([]);
    sheet["backup"] = backup;
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    let reader = SheetReader::new().expect("a schema");
    reader.read(&bytes).expect("a valid sheet")
}

/// `commands` that work in this state of the service.
pub fn commands(when: &str) -> Value {
    json!({ "method": "commands", "while": when })
}

fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the modules, the updater and the helper did, in order, and what they do next.
#[derive(Default)]
pub struct Computer {
    pub done: Vec<String>,
    /// The exchange folders that have a copy.
    pub exchange: BTreeSet<String>,
    /// The commands that end with a failure.
    pub failing: BTreeSet<String>,
    /// The calls to the helper that fail, by their name.
    pub refused: BTreeMap<String, Value>,
    /// The call to the helper, counted from now, that fails alone.
    pub fails_at: Option<usize>,
    pub calls: usize,
    pub is_unconfirmed: bool,
    /// The helper ends in the middle of its stream.
    pub is_cut: bool,
    pub bytes: u64,
    /// The ports that the firewall lets other devices reach.
    pub ports: Vec<u64>,
    /// Whether a rule that a person wrote refuses them.
    pub refuses_devices: bool,
    /// How the updater answers a chosen folder.
    pub folder: Option<Value>,
}

/// The computer, that both ends share.
#[derive(Clone)]
pub struct Shared {
    pub computer: Arc<Mutex<Computer>>,
    manager: SimulatedServices,
    page: SimulatedPage,
    power: Power,
}

impl Shared {
    fn say(&self, what: String) {
        locked(&self.computer).done.push(what);
    }

    /// Do `action` of the service `name`, as the updater does.
    fn act(&self, name: &str, action: &str) -> Result<(), ornis_services::SystemError> {
        let service = ServiceName::try_from(name.to_owned()).expect("a name");
        let installed = self.manager.installed();
        let role = installed
            .iter()
            .find(|known| known.name == service)
            .map(|known| known.role);
        if action == "stop" {
            self.manager.stop(&service)?;
            self.say(format!("stop {name}"));
            return Ok(());
        }
        // Both have one port (NET-4.7).
        assert!(name != "ornis-ceyx" || !self.page.is_shown(), "the page is still there");
        if role == Some(Role::Command) {
            let fails = locked(&self.computer).failing.contains(name);
            self.manager.fail(&service, fails);
        }
        self.manager.start(&service)?;
        marks::renew(&self.manager.installed(), &service);
        self.say(format!("start {name}"));
        let mut computer = locked(&self.computer);
        let written = name
            .strip_prefix("ornis-")
            .and_then(|name| name.strip_suffix("-backup").or_else(|| name.strip_suffix("-export")));
        if let Some(module) = written.filter(|_| !computer.failing.contains(name)) {
            computer.exchange.insert(module.to_owned());
        }
        Ok(())
    }
}

/// The updater of the tests.
pub struct Updater(pub Shared);

impl Caller for Updater {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let message: Value = serde_json::from_slice(message).expect("JSON");
        let operation = &message["operation"];
        let mut answer = json!({ "version": 1, "outcome": "done", "reason": null, "code": null, "address": null, "certificate": null, "refused_by_others": null });
        match operation["kind"].as_str().expect("a kind") {
            "service" => {
                let (name, action) = (operation["service"].as_str(), operation["action"].as_str());
                let done = self.0.act(name.expect("a name"), action.expect("an action"));
                if done.is_err() {
                    answer["outcome"] = json!("failed");
                }
            }
            "prepare-address" => {
                let ports = operation["ports"].as_array().expect("a list").iter();
                let ports: Vec<u64> = ports.map(|port| port.as_u64().expect("a port")).collect();
                let done = self.0.power.change(|| {
                    let mut computer = locked(&self.0.computer);
                    answer["refused_by_others"] = json!(computer.refuses_devices && !ports.is_empty());
                    computer.done.push(format!("open {} ports", ports.len()));
                    computer.ports = ports;
                    Ok(())
                });
                if done.is_err() {
                    answer["outcome"] = json!("failed");
                }
            }
            "open-for-ornis" => self.0.say(format!("open {}", operation["services"])),
            "allow-folder" => {
                let verb = ["allow", "let read"][usize::from(operation["usage"] == "read-backups")];
                self.0.say(format!("{verb} {}", operation["folder"]));
                if let Some(folder) = &locked(&self.0.computer).folder {
                    for (key, value) in folder.as_object().expect("an object") {
                        answer[key] = value.clone();
                    }
                }
            }
            other => unreachable!("{other}"),
        }
        Ok(answer.to_string().into_bytes())
    }

    fn call_with(&self, message: &[u8], _: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        self.call(message)
    }
}

/// The backup helper of the tests: what it gives is a real backup.
pub struct Helper {
    pub shared: Shared,
    pub messages: Mutex<Vec<Value>>,
    clock: ManualClock,
    pub modules: Vec<(String, Method)>,
    pub keys: Mutex<Keys>,
    /// The first recovery key.
    pub recovery: RecoveryKey,
}

impl Helper {
    fn backup(&self, content: u64) -> Vec<u8> {
        let version = || Version::parse("0.3.0").expect("a version");
        let about = About {
            installation: "acme".into(),
            instant: BackupInstant::of(self.clock.now()),
            row: version(),
            platform: Platform::LinuxX64,
        };
        let keys = locked(&self.keys);
        let ((installation, signing), _) = keys.next();
        let recovery = Recipient::parse(&keys.recipient).expect("a recipient");
        let recipients = [&installation.recipient(), &recovery];
        let mut writer = BackupWriter::begin(Vec::new(), recipients, about).expect("begun");
        for part in ["ornis", "record", "authority", "secrets", "provider"] {
            writer.part(part, version(), Method::None).expect("a part");
        }
        for (module, method) in &self.modules {
            writer.part(module, version(), *method).expect("a part");
            if *method != Method::None {
                writer
                    .file("state", content, &mut std::io::repeat(7).take(content))
                    .expect("a file");
            }
        }
        writer.finish(signing).expect("finished").1
    }

    /// The names of the modules of the backup that `pieces` gives.
    fn check(&self, recovery: &Value, pieces: &mut dyn Pieces) -> Result<Value, Value> {
        let mut bytes = Vec::new();
        loop {
            let piece = pieces.give().map_err(|_| json!({ "reason": "system" }))?;
            if piece.is_empty() {
                break;
            }
            bytes.extend(piece);
        }
        let typed = recovery.as_str().map(RecoveryKey::parse).transpose();
        let wrong = || json!({ "outcome": "refused", "reason": "key", "code": "ORN_BKP_KEY_WRONG" });
        let typed = typed.map_err(|_| wrong())?;
        let mut keys = locked(&self.keys);
        let (installations, signings) = keys.all();
        let openers: Vec<Opener<'_>> = match &typed {
            Some(typed) => vec![Opener::Recovery(typed)],
            None => installations.into_iter().map(Opener::Installation).collect(),
        };
        let signers: Vec<Signer> = signings.iter().map(|key| key.signer()).collect();
        let checked = read_backup(&bytes[..], &openers, &signers).map_err(|error| match error {
            ornis_backup::BackupError::Key => wrong(),
            _ => json!({ "outcome": "failed", "reason": "format", "code": "ORN_BKP_INCOMPLETE" }),
        })?;
        let opened_by = typed.is_none().then_some(checked.opened_by());
        keys.prove(
            &checked.manifest().instant.written(),
            [opened_by, Some(checked.signed_by())],
        );
        let manifest = checked.manifest();
        let modules = manifest.parts.iter().filter(|part| part.method != Method::None);
        let modules: Vec<&str> = modules.map(|part| part.name.as_str()).collect();
        Ok(json!({ "bytes": manifest.bytes(), "instant": manifest.instant.written(), "modules": modules }))
    }

    fn answer(&self, task: &str, operation: &Value, pieces: &mut dyn Pieces) -> Result<Value, Value> {
        if operation["kind"] == "describe" && locked(&self.shared.computer).is_unconfirmed {
            return Ok(json!({ "is_confirmed": false, "fingerprint": "00" }));
        }
        let of_keys = locked(&self.keys).answer(task, operation);
        if let Some(answer) = of_keys {
            return answer;
        }
        let module = || operation["module"].as_str().expect("a module").to_owned();
        let computer = || locked(&self.shared.computer);
        match operation["kind"].as_str().expect("a kind") {
            "measure" => Ok(json!({ "bytes": computer().bytes })),
            "empty" => {
                computer().exchange.remove(&module());
                Ok(json!({}))
            }
            "copy" => {
                computer().exchange.insert(module());
                Ok(json!({}))
            }
            "clear" => {
                computer().exchange.clear();
                Ok(json!({}))
            }
            "backup" => {
                let missing = self
                    .modules
                    .iter()
                    .find(|(name, method)| *method != Method::None && !computer().exchange.contains(name));
                if let Some((name, _)) = missing {
                    return Err(json!({ "reason": "content", "code": "ORN_BKP_INCOMPLETE", "item": name }));
                }
                let bytes = self.backup(computer().bytes);
                let (fingerprint, recipient) = {
                    let keys = locked(&self.keys);
                    let ((_, signing), _) = keys.next();
                    (signing.signer().fingerprint().to_hex(), keys.recipient.clone())
                };
                let is_cut = computer().is_cut;
                let given = if is_cut { bytes.len() / 2 } else { bytes.len() };
                for piece in bytes[..given].chunks(1000).chain((!is_cut).then_some(&[][..])) {
                    pieces.take(piece).map_err(|_| json!({ "reason": "system" }))?;
                }
                let instant = BackupInstant::of(self.clock.now()).written();
                Ok(json!({
                    "bytes": computer().bytes,
                    "instant": instant,
                    "fingerprint": fingerprint,
                    "recipient": recipient,
                }))
            }
            "check" => self.check(&operation["recovery"], pieces),
            "open" => {
                let checked = self.check(&operation["recovery"], pieces)?;
                for module in checked["modules"].as_array().expect("a list") {
                    computer().exchange.insert(module.as_str().expect("a name").to_owned());
                }
                Ok(json!({}))
            }
            other => unreachable!("{other}"),
        }
    }
}

impl Caller for Helper {
    fn call(&self, _: &[u8]) -> Result<Vec<u8>, CallError> {
        unreachable!("the helper serves with a stream")
    }

    fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        let message: Value = serde_json::from_slice(message).expect("JSON");
        locked(&self.messages).push(message.clone());
        let operation = &message["operation"];
        let kind = operation["kind"].as_str().expect("a kind").to_owned();
        let refused = {
            let mut computer = locked(&self.shared.computer);
            let module = operation["module"].as_str().map(|module| format!(" {module}"));
            computer.done.push(format!("{kind}{}", module.unwrap_or_default()));
            let call = computer.calls;
            computer.calls += 1;
            if computer.fails_at == Some(call) {
                return Err(CallError::Closed);
            }
            computer.refused.get(&kind).cloned()
        };
        let task = message["task"].as_str().expect("a task");
        let told = refused.map_or_else(|| self.answer(task, operation, pieces), Err);
        let (outcome, told) = told.map_or_else(|told| ("failed", told), |told| ("done", told));
        let mut answer = json!({ "version": 1, "outcome": outcome, "reason": null, "code": null, "item": null });
        for (key, value) in told.as_object().expect("an object") {
            answer[key] = value.clone();
        }
        Ok(answer.to_string().into_bytes())
    }
}

/// The installation.
pub struct World {
    pub state: SimulatedDisk,
    pub disk: SimulatedDisk,
    pub volumes: SimulatedVolumes,
    pub room: SimulatedRoom,
    pub exchange: SimulatedRoom,
    pub clock: ManualClock,
    pub power: Power,
    pub manager: SimulatedServices,
    pub shared: Shared,
    pub helper: Arc<Helper>,
    pub installation: Installation,
    pub root: PathBuf,
    /// The one that the last engine writes.
    pub record: Mutex<Arc<Mutex<Record>>>,
    pub own_exchange: SimulatedDisk,
    pub page: SimulatedPage,
}

impl World {
    /// One with a folder in use, whose modules are those of `sheets`; every service runs.
    pub fn new(test: &str, sheets: Vec<ReleaseSheet>) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("backups").join(test);
        let _absent = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a folder");
        let installation = Installation::new(Layout::linux(&root), sheets, 1).with_provider(Some(true));
        let power = Power::default();
        let manager = SimulatedServices::new(power.clone());
        manager.install(&installation.services()).expect("installed");
        manager.start_again();
        let clock = ManualClock::at(FixedClock::at_unix_seconds(NOW).now());
        let shared = Shared {
            computer: Arc::new(Mutex::new(Computer {
                bytes: 5000,
                ..Computer::default()
            })),
            manager: manager.clone(),
            page: SimulatedPage::default(),
            power: power.clone(),
        };
        let modules = installation.modules().iter().map(|(module, sheet)| {
            use ornis_release_sheet::BackupMethod;
            let method = match sheet.backup() {
                BackupMethod::None => Method::None,
                BackupMethod::Commands => Method::Commands,
                BackupMethod::StoppedCopy => Method::StoppedCopy,
            };
            (module.as_str().to_owned(), method)
        });
        let recovery = RecoveryKey::generate();
        let helper = Arc::new(Helper {
            shared: shared.clone(),
            messages: Mutex::default(),
            clock: clock.clone(),
            modules: modules.collect(),
            keys: Mutex::new(Keys::new(&recovery)),
            recovery,
        });
        let state = SimulatedDisk::new();
        let (record, _) = Record::open(Arc::new(state.clone())).expect("a record");
        let world = Self {
            record: Mutex::new(Arc::new(Mutex::new(record))),
            own_exchange: SimulatedDisk::new(),
            page: shared.page.clone(),
            state,
            disk: SimulatedDisk::new(),
            volumes: SimulatedVolumes::default(),
            room: SimulatedRoom::new(PLENTY),
            exchange: SimulatedRoom::new(OF_THE_STATE),
            clock,
            power,
            manager,
            shared,
            helper,
            installation,
            root,
        };
        world.volumes.connect(CHOSEN, world.disk.clone(), world.room.clone());
        // The folder is one that `ornis` already used (PRC-7.11).
        put(&world.state, "run.lock", b"");
        world.choose(CHOSEN, "00112233445566778899aabbccddeeff");
        world
    }

    /// Let the folder in use be this one, as `ornis` leaves it.
    pub fn choose(&self, chosen: &str, identifier: &str) {
        let marker = json!({ "version": 1, "identifier": identifier });
        put(&self.disk, "ornis-folder.json", marker.to_string().as_bytes());
        let mut kept = self.kept();
        kept["folder"] = json!({ "path": chosen, "identifier": identifier });
        put(&self.state, "backups.json", kept.to_string().as_bytes());
    }

    /// What `backups.json` says.
    pub fn kept(&self) -> Value {
        read(&self.state, "backups.json").map_or_else(
            || json!({ "version": 1, "folder": null, "backups": [], "tested": null, "offered": null, "paused": [] }),
            |bytes| serde_json::from_slice(&bytes).expect("JSON"),
        )
    }

    /// The backups of a new start of `ornis`.
    pub fn backups(&self) -> Backups {
        self.backups_keeping(7, 4)
    }

    pub fn backups_keeping(&self, daily: usize, weekly: usize) -> Backups {
        let (layout, installation) = (self.installation.layout().clone(), self.installation.clone());
        let manager = Arc::new(self.manager.clone());
        Backups {
            keep: Kept { daily, weekly }.into(),
            doors: BackupDoors {
                office: Office {
                    services: Services { layout, manager },
                    updater: Arc::new(Updater(self.shared.clone())),
                },
                helper: self.helper.clone(),
                page: Arc::new(self.page.clone()),
                volumes: Arc::new(self.volumes.clone()),
                kept: BackupsFile::open(Arc::new(self.state.clone())).expect("read"),
                installation: Arc::new(move || Some(installation.clone())),
                exchange: Arc::new(self.exchange.clone()),
                record: locked(&self.record).clone(),
                own_exchange: Arc::new(self.own_exchange.clone()),
                has_copies: Arc::new(AtomicBool::new(true)),
                clock: Arc::new(self.clock.clone()),
                monotonic: Arc::new(self.clock.clone()),
                zone: Arc::new(FixedZone(Zone::named("America/Bogota").expect("a zone"))),
                randomness: Arc::new(CountingRandomness::starting_at(0)),
                stopped: Default::default(),
            },
        }
    }

    pub fn engine(&self) -> Engine {
        let state: Arc<dyn Disk> = Arc::new(self.state.clone());
        let (record, _) = Record::open(state.clone()).expect("a record");
        let record = Arc::new(Mutex::new(record));
        *locked(&self.record) = record.clone();
        Engine {
            disk: state,
            clock: Arc::new(self.clock.clone()),
            randomness: Arc::new(CountingRandomness::starting_at(1)),
            log: Arc::new(MemoryLog::default()),
            record,
            waiting: Waiting::default(),
        }
    }

    pub fn computer(&self) -> MutexGuard<'_, Computer> {
        locked(&self.shared.computer)
    }

    /// What was done since the last time.
    pub fn done(&self) -> Vec<String> {
        std::mem::take(&mut self.computer().done)
    }

    /// The files of the folder of the backups, without the one that says which it is.
    pub fn files(&self) -> Vec<String> {
        let files = self.disk.files().expect("read").into_iter();
        files
            .map(|(name, _)| name.as_str().to_owned())
            .filter(|name| name != "ornis-folder.json")
            .collect()
    }

    /// Start the computer again: each service that starts with it looks at the hold and at the pause, as the service host does.
    pub fn restart_the_computer(&self) {
        self.manager.start_again();
        let document = |name| read(&self.state, name);
        let hold = document("hold.json")
            .map(|bytes| serde_json::from_slice::<Hold>(&bytes).map_err(|_| DocumentError::Format));
        let pause = document(ornis::pause::PAUSE_FILE)
            .map(|bytes| serde_json::from_slice::<Pause>(&bytes).map_err(|_| DocumentError::Format));
        let (hold, pause) = (hold.transpose(), pause.transpose());
        for service in self
            .manager
            .installed()
            .iter()
            .filter(|service| service.role == Role::Module)
        {
            let name = service.hosted.held_as.as_deref().unwrap_or_default();
            if !may_start(name, &hold, &Ok(None), &pause) {
                let status = Status {
                    phase: Phase::Stopped,
                    exit: None,
                };
                self.manager.becomes(&service.name, status);
            }
        }
    }

    /// The services that do not run, of those that start with the computer.
    pub fn stopped(&self) -> Vec<String> {
        let services = self.manager.installed().into_iter();
        let services = services.filter(|service| !service.role.is_on_demand());
        let stopped = services.filter(|service| {
            let status = self.manager.status(&service.name);
            !status.is_ok_and(|status| status.phase == Phase::Running)
        });
        stopped.map(|service| service.name.to_string()).collect()
    }
}

/// The content of the file `name` of `disk`.
pub fn read(disk: &SimulatedDisk, name: &str) -> Option<Vec<u8>> {
    disk.read(&FileName::new(name).expect("a name")).expect("read")
}

pub fn put(disk: &SimulatedDisk, name: &str, bytes: &[u8]) {
    disk.write(&FileName::new(name).expect("a name"), bytes)
        .expect("written");
}

#[path = "marks.rs"]
mod marks;

pub const FIRST: &str = "ornis-backup-20261226T073000Z.age";

/// A module of each form that needs a pause, and one that works while it runs.
pub fn every_form(test: &str) -> World {
    let sheets = vec![
        sheet("accipiter", commands("running")),
        sheet("ceyx", json!({ "method": "stopped_copy" })),
        sheet("nucifraga", json!({ "method": "commands" })),
    ];
    World::new(test, sheets)
}
