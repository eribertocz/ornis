//! The folders of an invented installation and the parts of a program that no system gives.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis::arguments::Folders;
use ornis::network::NetworkDoors;
use ornis::office::Office;
use ornis::output::Output;
use ornis::run::{Parts, run};
use ornis::watch::WatchedFolder;
use ornis_catalog::{Catalogs, Language};
use ornis_clock::{Clock, FixedClock, FixedZone, ManualClock, Zone};
use ornis_durable::{Disk, FileName, MemoryLog, Room, SimulatedRoom, Sync, SystemDisk};
use ornis_notices::{Board, Cause, Person, Role, Viewer};
use ornis_random::CountingRandomness;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

pub const PLENTY: Room = Room {
    free: 100_000_000_000,
    total: 200_000_000_000,
};

/// Two new folders, with `configuration` as `ornis.toml` when there is one.
pub fn folders(test: &str, configuration: Option<&str>) -> Folders {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _absent = std::fs::remove_dir_all(&root);
    let folders = Folders {
        configuration: root.join("configuration"),
        state: root.join("state"),
    };
    std::fs::create_dir_all(&folders.configuration).expect("a folder");
    std::fs::create_dir_all(&folders.state).expect("a folder");
    if let Some(text) = configuration {
        std::fs::write(folders.configuration.join("ornis.toml"), text).expect("written");
    }
    folders
}

/// A program run inside the test.
pub struct Program {
    pub clock: ManualClock,
    pub room: SimulatedRoom,
    pub log: MemoryLog,
    pub office: Option<Office>,
    pub network: Option<NetworkDoors>,
    pub backup_helper: Option<Arc<dyn ornis_local_call::Caller>>,
    pub restores: ornis::restore::Desk,
    pub openings: ornis::opening::Desk,
    /// What its console showed and does, once it runs.
    pub shown: std::cell::RefCell<Option<Arc<ornis::console::Shown>>>,
    /// How the console listens: not at all, unless a test says it.
    pub listen: ornis::console::Listen,
}

impl Program {
    pub fn new() -> Self {
        Self {
            clock: ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now()),
            room: SimulatedRoom::new(PLENTY),
            log: MemoryLog::default(),
            office: None,
            network: None,
            backup_helper: None,
            restores: ornis::restore::Desk::default(),
            openings: ornis::opening::Desk::default(),
            shown: std::cell::RefCell::default(),
            listen: Arc::new(|_| Err(std::io::ErrorKind::Unsupported.into())),
        }
    }

    /// Run until `stop`: the exit code, and what a terminal shows in `language`.
    pub async fn run(&self, folders: &Folders, language: &str, stop: impl Future<Output = ()>) -> (u8, String) {
        let state = Arc::new(SystemDisk::new(&folders.state));
        self.run_on(state, folders, language, stop).await
    }

    /// The same with another state folder.
    pub async fn run_on(
        &self,
        state: Arc<dyn Disk>,
        folders: &Folders,
        language: &str,
        stop: impl Future<Output = ()>,
    ) -> (u8, String) {
        let parts = Parts {
            state,
            clock: Arc::new(self.clock.clone()),
            monotonic: Arc::new(self.clock.clone()),
            zone: Arc::new(FixedZone(Zone::named("America/Bogota").expect("a zone"))),
            randomness: Arc::new(CountingRandomness::starting_at(0)),
            watched: vec![WatchedFolder {
                folder: "/state".into(),
                disk: Arc::new(self.room.clone()),
            }],
            office: self.office.clone(),
            network: self.network.clone(),
            backup_helper: self.backup_helper.clone(),
            restores: self.restores.clone(),
            openings: self.openings.clone(),
            console: ornis::console::ConsolePart::new(
                ornis_console::Files::default(),
                self.listen.clone(),
                Arc::new(ornis::console::SimulatedProbe::default()),
            ),
        };
        *self.shown.borrow_mut() = Some(parts.console.remembered().1);
        let mut shown = Vec::new();
        let mut output = Output {
            catalogs: Catalogs::read().expect("the catalogs"),
            language: Language::of_code(language).expect("a language"),
            log: Arc::new(self.log.clone()),
            clock: Arc::new(self.clock.clone()),
            terminal: Some(&mut shown as &mut dyn Write),
        };
        let code = run(folders, &parts, &mut output, stop).await;
        (code, String::from_utf8(shown).expect("text"))
    }

    pub fn messages(&self) -> Vec<String> {
        self.log.lines().into_iter().map(|line| line.message).collect()
    }
}

/// The causes that an administrator sees.
pub fn notices(folders: &Folders) -> Vec<Cause> {
    let board = Board::read(&SystemDisk::new(&folders.state)).expect("the notices");
    let administrator = Viewer {
        person: Person {
            issuer: "https://identity.example".into(),
            subject: "person-1".into(),
        },
        roles: [Role::Administrator].into(),
    };
    let seen = board.seen_by(&administrator);
    seen.iter().map(|notice| notice.cause.clone()).collect()
}

/// Write a file of a state folder that `ornis` already used.
pub fn write_state(folders: &Folders, name: &str, content: &[u8]) {
    let file = FileName::new(name).expect("a file name");
    let disk = SystemDisk::new(&folders.state);
    disk.append(&FileName::new("run.lock").expect("a file name"), b"", Sync::Later)
        .expect("written");
    disk.write(&file, content).expect("written");
}
