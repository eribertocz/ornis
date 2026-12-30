//! An invented row, its files, and a computer in memory whose power can be cut at any call.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

pub mod ceyx;
pub mod linux;
pub mod network;
#[path = "../../../ornis-row-files/tests/support/mod.rs"]
pub mod row;
pub mod schema;
pub mod staging;
pub mod windows;

use ornis_certificates::KnownRoots;
use ornis_durable::{Disk, DiskError, FileName, Lock, MemoryLog, SimulatedDisk, Sync};
use ornis_findings::Module;
use ornis_local_call::{CallError, Caller, CallerKind, Pieces, Stream};
use ornis_module::{Layout, Owner};
use ornis_random::{CountingRandomness, TaskIdentifier};
use ornis_release_sheet::SheetReader;
use ornis_services::{Part, Power, RowFiles, SimulatedGround, SimulatedRows, SimulatedServices, SystemError};
use ornis_test_fixtures::ReleaseFiles;
use ornis_updater::{Kept, Refusal, RowSource, SimulatedComputer, Updater, VerifiedRow};
use serde_json::{Value, json};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use row::{ROW, TestVerifier, files, table, version};

/// The message that asks for the uninstallation.
pub fn uninstallation() -> String {
    json!({ "version": 1, "task": TASK, "operation": { "kind": "uninstall" } }).to_string()
}

/// The task of the tests.
pub const TASK: &str = "000102030405060708090a0b0c0d0e0f";

pub fn task() -> TaskIdentifier {
    TaskIdentifier::parse(TASK).expect("an identifier")
}

/// The folder of the updater in the computer of `power`: every change is one call that may fail or be
/// the last before a cut.
#[derive(Clone)]
pub struct PoweredDisk {
    pub disk: SimulatedDisk,
    power: Power,
}

impl PoweredDisk {
    fn change(&self, change: impl FnOnce() -> Result<(), DiskError>) -> Result<(), DiskError> {
        let changed = self.power.change(|| change().map_err(|_| SystemError::Unknown));
        changed.map_err(|_| DiskError::Failed(ErrorKind::Other))
    }
}

impl Disk for PoweredDisk {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        if self.power.is_off() {
            return Err(DiskError::Failed(ErrorKind::Other));
        }
        self.disk.reader(name)
    }
    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        self.change(|| self.disk.write(name, bytes))
    }
    fn append(&self, name: &FileName, bytes: &[u8], sync: Sync) -> Result<(), DiskError> {
        self.change(|| self.disk.append(name, bytes, sync))
    }
    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        self.change(|| self.disk.truncate(name, length))
    }
    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        self.change(|| self.disk.rename(from, to))
    }
    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        self.change(|| self.disk.remove(name))
    }
    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        self.disk.files()
    }
    fn is_empty(&self) -> Result<bool, DiskError> {
        self.disk.is_empty()
    }
    fn keep_private(&self, files: &[FileName]) -> Result<(), DiskError> {
        self.disk.keep_private(files)
    }
    fn lock(&self, name: &FileName) -> Result<Option<Lock>, DiskError> {
        self.disk.lock(name)
    }
}

/// The verified row, without files on a disk.
#[derive(Clone)]
pub struct FixedSource(pub Result<VerifiedRow, Refusal>);

impl FixedSource {
    pub fn new() -> Self {
        let files = files();
        let reader = SheetReader::new().expect("a schema");
        let part = |files: &ReleaseFiles| {
            let sheet_bytes = files.get(&files.sheet_name()).expect("a sheet").to_vec();
            let module = Module::ALL.into_iter().find(|module| module.as_str() == files.module());
            Part {
                owner: module.map_or(Owner::Ornis, Owner::Module),
                archive: PathBuf::new(),
                sheet: reader.read(&sheet_bytes).expect("a valid sheet"),
                sheet_bytes,
            }
        };
        Self(Ok(VerifiedRow {
            version: version(ROW),
            files: RowFiles {
                table: table(&files, |_| {}),
                parts: files.iter().map(part).collect(),
                provider: None,
            },
        }))
    }
}

impl RowSource for FixedSource {
    fn verified(&self) -> Result<VerifiedRow, Refusal> {
        self.0.clone()
    }
    fn clear(&self) -> Result<(), Refusal> {
        Ok(())
    }
}

/// The stream of a call: what the caller gives, in pieces; one that is cut ends without its empty piece.
#[derive(Default)]
pub struct Given {
    pub bytes: Vec<u8>,
    pub is_cut: bool,
}

/// A call without any large content.
struct NoPieces;

impl Pieces for NoPieces {
    fn take(&mut self, _: &[u8]) -> std::io::Result<()> {
        Err(ErrorKind::InvalidData.into())
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        Err(ErrorKind::InvalidData.into())
    }
}

/// The answer to `message` at the other end of `caller`: the updater, which answers with a stream, or another program.
pub fn ask(caller: &dyn Caller, is_updater: bool, message: &[u8]) -> Result<Vec<u8>, CallError> {
    if is_updater {
        caller.call_with(message, &mut NoPieces)
    } else {
        caller.call(message)
    }
}

impl Stream for Given {
    fn send(&mut self, _: &[u8]) -> std::io::Result<()> {
        unreachable!("the updater gives no large content")
    }

    fn receive(&mut self) -> std::io::Result<Vec<u8>> {
        if self.bytes.is_empty() && self.is_cut {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        let rest = self.bytes.split_off(self.bytes.len().min(100));
        Ok(std::mem::replace(&mut self.bytes, rest))
    }
}

/// A computer in memory.
pub struct World {
    pub power: Power,
    pub disk: PoweredDisk,
    pub manager: SimulatedServices,
    pub ground: SimulatedGround,
    pub rows: SimulatedRows,
    pub network: network::Network,
    /// The roots that the computer trusts, besides that of the installation.
    pub roots: KnownRoots,
    pub computer: Arc<SimulatedComputer>,
    pub log: MemoryLog,
    /// The root of the folders: only the hold of `ornis` is really there.
    pub root: PathBuf,
}

impl World {
    pub fn new(test: &str) -> Self {
        let power = Power::default();
        let root = std::env::temp_dir().join(format!("ornis-updater-{}-{test}", std::process::id()));
        let state = Layout::linux(&root).state(Owner::Ornis);
        std::fs::create_dir_all(state).expect("a folder");
        Self {
            disk: PoweredDisk {
                disk: SimulatedDisk::new(),
                power: power.clone(),
            },
            manager: SimulatedServices::new(power.clone()),
            ground: SimulatedGround::new(power.clone()),
            rows: SimulatedRows::new(power.clone()),
            network: network::Network::new(&power),
            roots: KnownRoots::default(),
            computer: Arc::default(),
            log: MemoryLog::default(),
            power,
            root,
        }
    }

    /// One with the row installed.
    pub fn installed(test: &str) -> Self {
        let world = Self::new(test);
        world.updater().install(task(), &FixedSource::new()).expect("installed");
        world
    }

    pub fn layout(&self) -> Layout {
        Layout::linux(&self.root)
    }

    /// The updater, as each start of its program makes it.
    pub fn updater(&self) -> Updater {
        Updater {
            layout: self.layout(),
            kept: Kept::new(Arc::new(self.disk.clone())),
            manager: Arc::new(self.manager.clone()),
            ground: Arc::new(self.ground.clone()),
            rows: Arc::new(self.rows.clone()),
            network: self.network.doors(),
            computer: self.computer.clone(),
            issuer: Arc::new(self.network.clone()),
            roots: Arc::new(self.roots.clone()),
            randomness: Arc::new(CountingRandomness::starting_at(0)),
            clock: Arc::new(self.network.clock.clone()),
            log: Arc::new(self.log.clone()),
            computer_bytes: 8 << 30,
        }
    }

    /// The answer to `operation`.
    pub fn ask(&self, operation: &Value) -> Value {
        self.ask_in(TASK, operation)
    }

    /// The answer to `operation` for the task `task`.
    pub fn ask_in(&self, task: &str, operation: &Value) -> Value {
        let request = json!({ "version": 1, "task": task, "operation": operation });
        self.ask_raw(request.to_string().as_bytes())
    }

    /// The answer to `message` when `ornis` sends it.
    pub fn ask_raw(&self, message: &[u8]) -> Value {
        self.ask_raw_as(CallerKind::Account, message)
    }

    pub fn ask_raw_as(&self, caller: CallerKind, message: &[u8]) -> Value {
        serde_json::from_slice(&self.updater().answer(caller, message, &mut Given::default())).expect("a JSON answer")
    }

    /// The answer to `operation` with `manifest` as its stream.
    pub fn ask_with(&self, caller: CallerKind, operation: &Value, manifest: Given) -> Value {
        let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
        let mut manifest = manifest;
        serde_json::from_slice(&self.updater().answer(caller, request.as_bytes(), &mut manifest)).expect("an answer")
    }

    /// The answer to the uninstallation that an administrator of the computer asks for.
    pub fn uninstall(&self) -> Value {
        self.ask_raw_as(CallerKind::Administrator, uninstallation().as_bytes())
    }

    /// The content of a file of the updater.
    pub fn kept(&self, name: &str) -> Option<Value> {
        let name = FileName::new(name).expect("a name");
        let bytes = self.disk.disk.read(&name).expect("readable")?;
        Some(serde_json::from_slice(&bytes).expect("JSON"))
    }

    /// The names of the files of the updater.
    pub fn kept_files(&self) -> Vec<String> {
        let files = self.disk.disk.files().expect("readable");
        files.into_iter().map(|(name, _)| name.as_str().to_owned()).collect()
    }

    /// Let `ornis` hold `services`, or nothing.
    pub fn hold(&self, services: &[&str]) {
        let file = self.layout().state(Owner::Ornis).join("hold.json");
        if services.is_empty() {
            let _none = std::fs::remove_file(file);
        } else {
            let hold = json!({ "version": 1, "task": TASK, "services": services });
            std::fs::write(file, hold.to_string()).expect("written");
        }
    }

    /// Whether nothing is left of an installation: at most, after a cut in the first or the last call,
    /// the two empty folders of the system that hold what the updater keeps.
    pub fn is_bare(&self) -> bool {
        let own = [self.layout().data().to_owned(), self.layout().updater()];
        self.manager.installed().is_empty()
            && self.ground.folders().iter().all(|folder| own.contains(folder))
            && self.ground.secrets().is_empty()
            && self.rows.rows().is_empty()
            && self.rows.current().is_none()
            && self.network.is_bare()
            // A copy that a cut left unfinished is no file of the updater: the next write replaces it.
            && self.kept_files().iter().all(|name| name.ends_with(".new"))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.root);
    }
}

/// Whether `text` is anywhere in the files under `folder`.
pub fn is_in(folder: &Path, text: &[u8]) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        let bytes = std::fs::read(&path).unwrap_or_default();
        is_in(&path, text) || bytes.windows(text.len()).any(|window| window == text)
    })
}
