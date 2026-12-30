//! An invented installation, whose folders are in memory, and the helper that reads them.
#![allow(
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

pub mod simulated;

use ornis_backup::{Checked, Manifest, Opener, RecoveryKey, Signer, read_backup};
use ornis_backup_helper::{Authority, BeforeFolder, Helper, Kept, Parts, Places};
use ornis_clock::{Clock, FixedClock};
use ornis_durable::{Disk, FileName, MemoryLog, SimulatedDisk, Version as DocumentVersion};
use ornis_findings::{Module, Version};
use ornis_local_call::{CallerKind, MESSAGE_LIMIT, Stream};
use ornis_module::{Installation, Layout, Owner};
use ornis_random::CountingRandomness;
use ornis_release_files::Platform;
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use ornis_services::{Part, Power, RowFiles, Rows, SimulatedRows};
use ornis_test_fixtures::Release;
use ornis_updater_files::{AddressRecord, Installed};
use serde_json::{Value, json};
use simulated::{SimulatedPlaces, Thing};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::SystemTime;

/// The task of the tests.
pub const TASK: &str = "000102030405060708090a0b0c0d0e0f";
/// Another one.
pub const OTHER_TASK: &str = "f00102030405060708090a0b0c0d0e0f";
/// The instant of the tests: 2026-12-26T07:30:00Z.
pub const NOW: u64 = 1_798_270_200;

pub fn version(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

fn sheet(release: Release) -> ReleaseSheet {
    let files = release.build().expect("built");
    let bytes = files.get(&files.sheet_name()).expect("a sheet");
    SheetReader::new()
        .expect("a schema")
        .read(bytes)
        .expect("a valid sheet")
}

/// The sheets of a row: a module with commands, one that is copied while it is stopped, with a place that is the folder of
/// its configuration, and a tool without a durable place.
pub fn sheets() -> Vec<ReleaseSheet> {
    let place = |name: &str, role: &str, key: Value| json!({ "name": name, "places": ["directory"], "role": role, "configuration_key": key });
    let commands = Release::service()
        .with_version("1.2.3")
        .with_sheet_value("/backup", json!({ "method": "commands" }));
    let copied = Release::service()
        .with_module("ceyx")
        .with_version("0.9.0")
        .with_sheet_value("/backup", json!({ "method": "stopped_copy" }))
        .without_sheet_value("/commands/backup")
        .without_sheet_value("/commands/restore")
        .with_sheet_value(
            "/state",
            json!([
                place("boards", "durable", json!("storage.boards")),
                place("empty", "durable", json!("storage.empty")),
                place("cache", "cache", json!("storage.cache")),
                place("own", "durable", Value::Null),
            ]),
        );
    let without = Release::tool()
        .with_version("0.4.0")
        .with_sheet_value("/backup", json!({ "method": "none" }));
    vec![sheet(commands), sheet(copied), sheet(without)]
}

/// A row whose programs are in memory.
pub fn rows(sheets: Vec<ReleaseSheet>) -> SimulatedRows {
    let part = |sheet: ReleaseSheet| {
        let module = Module::ALL
            .into_iter()
            .find(|module| module.as_str() == sheet.module().as_str());
        Part {
            owner: module.map_or(Owner::Ornis, Owner::Module),
            archive: PathBuf::new(),
            sheet,
            sheet_bytes: Vec::new(),
        }
    };
    let rows = SimulatedRows::new(Power::default());
    let files = RowFiles {
        parts: sheets.into_iter().map(part).collect(),
        ..RowFiles::default()
    };
    rows.unpack(&version("0.3.0"), &files).expect("unpacked");
    rows
}

/// What the updater keeps of it.
pub fn updater_files() -> ornis_updater_files::Kept {
    let kept = ornis_updater_files::Kept::new(Arc::new(SimulatedDisk::new()));
    kept.write_installed(&Installed {
        version: DocumentVersion,
        row: "0.3.0".into(),
        previous: None,
        door: "system".into(),
        provider: false,
        complete: false,
        trust: None,
    })
    .expect("kept");
    let address = AddressRecord {
        installation: "acme".into(),
        ..AddressRecord::default()
    };
    kept.write_address(&address).expect("kept");
    kept
}

/// The stream of a call, both ends in the test.
#[derive(Default)]
pub struct Pipe {
    pub sent: Vec<u8>,
    pub gives: Vec<u8>,
    /// Whether the empty piece came, which ends the stream (ARC-1.3).
    pub is_over: bool,
    /// Whether what it gives is cut: the caller leaves in place of the empty piece.
    pub is_cut: bool,
    /// How many bytes the caller takes before it leaves.
    pub leaves_after: Option<usize>,
}

impl Stream for Pipe {
    fn send(&mut self, piece: &[u8]) -> std::io::Result<()> {
        assert!(!self.is_over && piece.len() <= MESSAGE_LIMIT);
        self.is_over = piece.is_empty();
        self.sent.extend_from_slice(piece);
        let has_left = self.leaves_after.is_some_and(|most| self.sent.len() > most);
        if has_left {
            Err(std::io::ErrorKind::BrokenPipe.into())
        } else {
            Ok(())
        }
    }

    fn receive(&mut self) -> std::io::Result<Vec<u8>> {
        if self.gives.is_empty() && self.is_cut {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        let rest = self.gives.split_off(self.gives.len().min(100_000));
        Ok(std::mem::replace(&mut self.gives, rest))
    }
}

/// A clock that the test moves.
#[derive(Default)]
pub struct Moved(AtomicI64);

impl Moved {
    pub fn forward(&self, seconds: i64) {
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }

    pub fn back(&self, seconds: i64) {
        self.0.fetch_sub(seconds, Ordering::SeqCst);
    }
}

impl Clock for Moved {
    fn now(&self) -> SystemTime {
        FixedClock::at_unix_seconds(NOW.saturating_add_signed(self.0.load(Ordering::SeqCst))).now()
    }
}

/// The helper with its installation.
pub struct World {
    pub clock: Arc<Moved>,

    pub layout: Layout,
    pub places: SimulatedPlaces,
    pub kept: SimulatedDisk,
    pub log: Arc<MemoryLog>,
    pub helper: Helper,
    /// Whether the files of the issuing helper are damaged.
    pub is_authority_lost: Arc<AtomicBool>,
    /// Whether the updater does not answer.
    pub is_updater_silent: Arc<AtomicBool>,
    /// What another start of the helper is made of.
    start: (Vec<ReleaseSheet>, ornis_updater_files::Kept),
}

impl World {
    pub fn new() -> Self {
        Self::with(sheets(), updater_files(), 0)
    }

    /// The helper of the row `sheets`, whose randomness counts from `first`.
    pub fn with(sheets: Vec<ReleaseSheet>, updater: ornis_updater_files::Kept, first: u8) -> Self {
        Self::through(sheets, updater, first, |places| Arc::new(places))
    }

    /// The same, whose folders the helper sees through what `door` makes of them.
    pub fn through(
        sheets: Vec<ReleaseSheet>,
        updater: ornis_updater_files::Kept,
        first: u8,
        door: impl FnOnce(SimulatedPlaces) -> Arc<dyn Places>,
    ) -> Self {
        let (places, kept) = (SimulatedPlaces::default(), SimulatedDisk::new());
        let world = Self::on((places.clone(), door(places)), kept, (sheets, updater), first);
        world.furnish();
        world
    }

    /// The helper over what `places` and `kept` have already.
    fn on(
        (places, seen): (SimulatedPlaces, Arc<dyn Places>),
        kept: SimulatedDisk,
        (sheets, updater): (Vec<ReleaseSheet>, ornis_updater_files::Kept),
        first: u8,
    ) -> Self {
        let layout = Layout::linux(Path::new("/"));
        let (clock, log) = (Arc::new(Moved::default()), Arc::new(MemoryLog::default()));
        let is_authority_lost = Arc::new(AtomicBool::new(false));
        let is_updater_silent = Arc::new(AtomicBool::new(false));
        let asked = is_authority_lost.clone();
        let helper = Helper::new(Parts {
            layout: layout.clone(),
            updater: updater.clone(),
            rows: Arc::new(rows(sheets.clone())),
            places: seen,
            kept: kept_on(&kept),
            authority: Box::new(move || {
                if asked.load(Ordering::SeqCst) {
                    let damaged = r#"{"version":1,"outcome":"failed","reason":"kept","authority":null,"chain":null}"#;
                    return Authority::read(damaged.as_bytes());
                }
                Ok(Some(Authority {
                    root: "THE ROOT".into(),
                    sealed: Some("THE SEALED KEY".into()),
                }))
            }),
            record_key: {
                let (updater, is_silent) = (updater.clone(), is_updater_silent.clone());
                Box::new(move |code| !is_silent.load(Ordering::SeqCst) && updater.record_signing_key(code).is_ok())
            },
            platform: Platform::LinuxX64,
            clock: clock.clone(),
            randomness: Arc::new(CountingRandomness::starting_at(first)),
            log: log.clone(),
        });
        Self {
            clock,
            layout,
            places,
            kept,
            log,
            helper,
            is_authority_lost,
            is_updater_silent,
            start: (sheets, updater),
        }
    }

    /// What the updater keeps.
    pub fn updater(&self) -> &ornis_updater_files::Kept {
        &self.start.1
    }

    /// The same computer after a cut: another run of the helper, which begins as a service does.
    pub fn start_again(&self) -> Self {
        let places = self.places.clone();
        let world = Self::on(
            (places.clone(), Arc::new(places)),
            self.kept.clone(),
            self.start.clone(),
            200,
        );
        world.helper.start().expect("started");
        world
    }

    /// A recovery key that nobody confirmed, which opens nothing.
    pub fn first_key_again(&self) -> String {
        RecoveryKey::generate().expose().to_string()
    }

    /// Put in every folder what a running installation has.
    fn furnish(&self) {
        let ornis = Owner::Ornis;
        let file = |folder: PathBuf, path: &str, text: &str| {
            self.places.put(&folder, path, Thing::File(text.as_bytes().to_vec()));
        };
        file(self.layout.configuration(ornis), "ornis.toml", "language = 'es'");
        for name in [
            "people.json",
            "task.json",
            "hold.json",
            "pause.json",
            "lock",
            "run.lock",
            "reserve",
            "record.jsonl",
        ] {
            file(self.layout.state(ornis), name, name);
        }
        file(self.layout.state(ornis), "record-head.json", "head");
        self.leave_the_record();
        file(self.layout.state(ornis), "people.json.new", "half");
        file(self.layout.secrets(ornis), "login-codes.json", "SECRET-OF-ORNIS");
        file(self.layout.secrets(ACCIPITER), "session.key", "SECRET-OF-ACCIPITER");
        file(
            self.layout.secrets(Owner::IssuingHelper),
            "authority.json",
            "SECRET-OF-THE-ISSUER",
        );
        file(
            self.layout.secrets(Owner::BackupHelper),
            "keys.json",
            "SECRET-OF-THE-BACKUPS",
        );
        let state = self.layout.state(CEYX);
        file(state.join("boards"), "a/b.txt", "board");
        file(state.join("boards"), "a.txt", "before the folder");
        self.places.put(&state.join("boards"), "none", Thing::EmptyFolder);
        file(state.join("cache"), "big", "not backed up");
        file(self.layout.configuration(CEYX), "ceyx.toml", "its own");
        file(self.layout.exchange(ACCIPITER), "audit.db", "what its command wrote");
    }

    pub fn ask_as(&self, task: &str, operation: &Value, pipe: &mut Pipe) -> Value {
        self.ask_of(CallerKind::Account, task, operation, pipe)
    }

    fn ask_of(&self, caller: CallerKind, task: &str, operation: &Value, pipe: &mut Pipe) -> Value {
        let request = json!({ "version": 1, "task": task, "operation": operation }).to_string();
        serde_json::from_slice(&self.helper.answer(caller, request.as_bytes(), pipe)).expect("JSON")
    }

    /// What the second call answers to an administrator of the computer.
    pub fn administrator(&self, operation: &Value) -> Value {
        self.ask_of(CallerKind::Administrator, TASK, operation, &mut Pipe::default())
    }

    pub fn ask(&self, operation: &Value) -> Value {
        self.ask_as(TASK, operation, &mut Pipe::default())
    }

    /// Make the recovery key and confirm it, as the first start does.
    pub fn first_key(&self) -> RecoveryKey {
        let made = self.ask(&json!({ "kind": "make-recovery-key", "recovery": null }));
        assert_eq!(made["outcome"], "done", "{made}");
        assert_eq!(self.ask(&json!({ "kind": "confirm-recovery-key" }))["outcome"], "done");
        RecoveryKey::parse(made["recovery_key"].as_str().expect("a key")).expect("a key")
    }

    /// A backup, once the stopped module is copied, and the answer.
    pub fn backup(&self) -> (Vec<u8>, Value) {
        assert_eq!(
            self.ask(&json!({ "kind": "copy", "module": "ceyx" }))["outcome"],
            "done"
        );
        self.backup_only()
    }

    /// The copy of its record that `ornis` makes before each backup.
    pub fn leave_the_record(&self) {
        for (name, text) in [("record.jsonl", "the copy"), ("record-head.json", "its head")] {
            let copy = Thing::File(text.as_bytes().to_vec());
            self.places.put(&self.layout.exchange(Owner::Ornis), name, copy);
        }
    }

    pub fn backup_only(&self) -> (Vec<u8>, Value) {
        self.leave_the_record();
        let mut pipe = Pipe::default();
        let answer = self.ask_as(TASK, &json!({ "kind": "backup" }), &mut pipe);
        assert_eq!(
            pipe.is_over,
            answer["outcome"] == "done",
            "only a whole one has its end"
        );
        (pipe.sent, answer)
    }

    /// Who signs for this helper.
    pub fn signer(&self) -> Signer {
        let keys = kept_on(&self.kept).keys().expect("read").expect("keys");
        keys.signings[0].signer()
    }

    pub fn read(&self, bytes: &[u8], key: &RecoveryKey) -> Checked {
        read_backup(bytes, &[Opener::Recovery(key)], &[self.signer()]).expect("a right backup")
    }

    /// The file `name` of the helper.
    pub fn kept_document(&self, name: &str) -> Value {
        let name = FileName::new(name).expect("a name");
        let bytes = self.kept.read(&name).expect("read").expect("there");
        serde_json::from_slice(&bytes).expect("JSON")
    }

    /// Everything that the helper keeps, as text.
    pub fn kept_text(&self) -> String {
        let name = FileName::new("keys.json").expect("a name");
        String::from_utf8(self.kept.read(&name).expect("read").unwrap_or_default()).expect("text")
    }
}

/// What the helper keeps on `disk`, with what a restore sets aside on it too.
pub fn kept_on(disk: &SimulatedDisk) -> Kept {
    Kept::new(Arc::new(disk.clone()), BeforeFolder::Memory(Arc::new(disk.clone())))
}

pub const ACCIPITER: Owner = Owner::Module(Module::Accipiter);
pub const CEYX: Owner = Owner::Module(Module::Ceyx);

/// The paths of the files of the part `name`.
pub fn paths<'manifest>(manifest: &'manifest Manifest, name: &str) -> Vec<&'manifest str> {
    let part = manifest.part(name).expect("a part");
    part.files.iter().map(|file| file.path.as_str()).collect()
}

/// The folders of the row of the tests.
pub fn installation(layout: &Layout) -> Installation {
    Installation::new(layout.clone(), sheets(), 0)
}
