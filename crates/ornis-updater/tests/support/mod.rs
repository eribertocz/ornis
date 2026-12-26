//! An invented row, its files, and a computer in memory whose power can be cut at any call.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

pub mod network;
pub mod schema;
pub mod staging;

use ornis_certificates::KnownRoots;
use ornis_compatibility::{Project, identity};
use ornis_durable::{Disk, DiskError, FileName, Lock, MemoryLog, SimulatedDisk, Sync};
use ornis_findings::{Module, Version};
use ornis_module::{Layout, Owner};
use ornis_random::{CountingRandomness, TaskIdentifier};
use ornis_release_sheet::SheetReader;
use ornis_services::{Part, Power, RowFiles, SimulatedGround, SimulatedRows, SimulatedServices, SystemError};
use ornis_sigstore::{Request, SignerPolicy, Verdict, Verifier};
use ornis_test_fixtures::{Release, ReleaseFiles, Signer};
use ornis_updater::{Kept, Refusal, RowSource, SimulatedComputer, Updater, VerifiedRow};
use serde_json::{Value, json};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The version of the invented row.
pub const ROW: &str = "0.3.0";
/// The task of the tests.
pub const TASK: &str = "000102030405060708090a0b0c0d0e0f";

pub fn version(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

pub fn task() -> TaskIdentifier {
    TaskIdentifier::parse(TASK).expect("an identifier")
}

/// The signer that CMP-6 records for `project`.
pub fn signer(project: Project) -> Signer {
    let known = identity(project);
    let workflow = known.release_workflow.expect("a workflow");
    Signer::new(
        known.repository,
        workflow,
        known.repository_identifier,
        known.owner_identifier(),
    )
}

/// The invented releases of the row: `ornis`, a service with a sheet of C6 1.1 and a tool with one of
/// C6 1.0, each different from any published one.
pub fn releases() -> [(Project, Release); 3] {
    let service: Value = serde_json::from_str(include_str!(
        "../../../../spec/contracts/examples/release-sheet-1/service-1-1.json"
    ))
    .expect("JSON");
    let program = |name: &str, role: &str| json!({ "name": name, "role": role });
    let ornis = Release::ornis().with_version(ROW).with_sheet_value(
        "/programs",
        json!([
            program("ornis", "main"),
            program("ornis-updater", "helper"),
            program("ornis-service-host", "helper")
        ]),
    );
    let mut accipiter = Release::service().with_sheet_value("/delivery_contract", json!("1.1"));
    for (pointer, value) in [
        ("/configuration/bindings", service["configuration"]["bindings"].clone()),
        ("/commands/start", json!(["serve", "--odd", "{configuration}"])),
        ("/stop_seconds", json!(7)),
    ] {
        accipiter = accipiter.with_sheet_value(pointer, value);
    }
    let menura = Release::tool().with_sheet_value("/commands/serve", json!(["--forever"]));
    [
        (Project::Ornis, ornis.signed_by(signer(Project::Ornis))),
        (
            Project::Module(Module::Accipiter),
            accipiter.signed_by(signer(Project::Module(Module::Accipiter))),
        ),
        (
            Project::Module(Module::Menura),
            menura.signed_by(signer(Project::Module(Module::Menura))),
        ),
    ]
}

/// The invented releases, built.
pub fn files() -> Vec<ReleaseFiles> {
    releases()
        .into_iter()
        .map(|(_, release)| release.build().expect("built"))
        .collect()
}

/// The table with the row, changed by `change`.
pub fn table(files: &[ReleaseFiles], change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let modules: serde_json::Map<String, Value> = files
        .iter()
        .filter(|files| files.module() != "ornis")
        .map(|files| (files.module().to_owned(), json!(files.version())))
        .collect();
    let mut table = json!({ "table": 1, "rows": [{
        "ornis": ROW, "status": "current", "delivery_contract": "1.0",
        "platforms": ["linux-x86-64", "windows-x86-64"], "modules": modules,
        "not_included": ["ceyx", "mergus", "nucifraga"], "bundled_provider": null,
        "tested_commit": "0123456789abcdef0123456789abcdef01234567",
    }]});
    change(&mut table);
    serde_json::to_vec(&table).expect("JSON")
}

/// A verifier that reads the invented bundles of the fixtures.
pub struct TestVerifier;

impl TestVerifier {
    fn verdict(request: &Request, policy: &SignerPolicy) -> Option<Verdict> {
        let bundle: Value = serde_json::from_slice(&std::fs::read(request.bundle()).ok()?).ok()?;
        let bundle = bundle.get("invented_test_bundle")?;
        let file = std::fs::read(request.file()).ok()?;
        let name = request.file().file_name()?.to_str()?;
        let subject = &bundle["subject"];
        let digest = ornis_release_files::Sha256::of(&file).to_hex();
        if subject["name"] != name || subject["sha256"] != digest {
            return Some(Verdict::SignatureInvalid);
        }
        let identifier = policy.repository_identifier().to_string();
        let signer = &bundle["signer"];
        let expected = signer["subject"].as_str() == Some(policy.subject().as_str())
            && signer["repository_identifier"].as_str() == Some(identifier.as_str());
        Some(if expected {
            Verdict::Verified
        } else {
            Verdict::SignerUnexpected
        })
    }
}

impl Verifier for TestVerifier {
    fn verify(&self, request: &Request, policy: &SignerPolicy) -> Verdict {
        Self::verdict(request, policy).unwrap_or(Verdict::SignatureInvalid)
    }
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

    pub fn ask_raw(&self, message: &[u8]) -> Value {
        serde_json::from_slice(&self.updater().answer(message)).expect("a JSON answer")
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
