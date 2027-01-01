//! An installation with people that restores its backups: what holds everything of it is in memory.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "restoring.rs"]
pub mod restoring;
#[path = "restoring_helper.rs"]
pub mod restoring_helper;
#[path = "restoring_updater.rs"]
pub mod restoring_updater;
#[path = "rotations.rs"]
pub mod rotations;

pub use rotations::rotating;

use ornis::backup::{Backups, BackupsFile, KeptBackup, Kind};
use ornis::console::Assistance;
use ornis::identity::{Asker, Codes, PeopleFile, PeopleService, Shared};
use ornis::network::address::Address;
use ornis::pause::Pauses;
use ornis::restore::{
    Allowed, Desk, Found, NotRestored, Order, Reopened, RestoreDoors, Restored, Restores, Source, Typed,
};
use ornis::rotation::Rotations;
use ornis_access::{Assignment, ConfirmedAction, FreshSignIn, Invited, People, Subject};
use ornis_clock::Clock;
use ornis_durable::{Disk, SimulatedDisk};
use ornis_identity::IdentityProvider;
use ornis_local_call::Caller;
use ornis_one_time_link::Links;
use ornis_random::SystemRandomness;
use ornis_record::{Actor, Entry};
use ornis_task::{Assistant, Assistants, Engine, Parameters};
use restoring::{Folders, locked};
use restoring_helper::{Happens, Helping};
use restoring_updater::Updating;
use rotating::backups::{DAY, put, read};
use rotating::host::faults::CountedDisk;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const ISSUER: &str = "https://office-id.local:8443";
/// The beginning of a folder of this system: elsewhere a configuration with it has a problem.
const ROOT: &str = if cfg!(windows) { "C:" } else { "" };

/// The configuration with this quiet hour, whose backups go to `folder`.
pub fn configuration(quiet_hour: &str, folder: &str) -> String {
    format!(
        "installation.name = \"tejidos\"\nschedule.quiet_hour = \"{quiet_hour}\"\n\n[backup]\nfolder = \"{ROOT}{folder}\"\n"
    )
}

/// The installation.
pub struct World {
    pub rotating: rotating::World,
    pub folders: Folders,
    pub configuration: SimulatedDisk,
    /// How often the head of the record was copied outside.
    pub copied: Arc<Mutex<usize>>,
    /// What happens at one of its operations.
    pub happens: Arc<Mutex<Happens>>,
    /// What the helper was asked.
    pub asked: Arc<Mutex<Vec<serde_json::Value>>>,
}

/// `ornis` from one start to its end.
pub struct Running {
    pub restores: Restores,
    pub rotations: Rotations,
    pub backups: Backups,
    pub engine: Engine,
    people: Arc<dyn Fn() -> Reopened + Send + Sync>,
}

/// The tasks of this program.
struct Tasks<'running>(&'running Running);

impl Assistants for Tasks<'_> {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        let of_restores = self.0.restores.build(identifier, parameters);
        let of_rotations = || self.0.rotations.build(identifier, parameters);
        of_restores
            .or_else(of_rotations)
            .or_else(|| self.0.backups.build(identifier, parameters))
    }
}

pub fn subject(name: &str) -> Subject {
    Subject::try_from(name.to_owned()).expect("a subject")
}

/// A provider that nobody prepared.
pub fn nobody() -> ornis_identity::ProviderCopy {
    let clock = ornis_clock::FixedClock::at_unix_seconds(0);
    ornis_identity::SimulatedProvider::new(Arc::new(clock)).exported()
}

impl World {
    /// One whose administrator is Eva, with one module of each form.
    pub fn new(test: &str) -> Self {
        let rotating = rotating::World::new(&format!("restore-{test}"));
        let computer = &rotating.computer;
        let configuration = SimulatedDisk::new();
        put(
            &configuration,
            "ornis.toml",
            self::configuration("02:00", "/mnt/disk").as_bytes(),
        );
        let settings = computer.installation.layout().provider_settings();
        std::fs::create_dir_all(settings.parent().expect("a folder")).expect("made");
        std::fs::write(&settings, "{}").expect("written");
        let folders = Folders {
            things: Arc::default(),
            state: computer.state.clone(),
            configuration: configuration.clone(),
            own_exchange: computer.own_exchange.clone(),
            programs: rotating.programs.clone(),
            provider: rotating.provider.clone(),
            host: rotating.host.clone(),
            settings,
            is_over: Arc::new(Mutex::new(true)),
            unreadable: Arc::default(),
        };
        let world = Self {
            rotating,
            folders,
            configuration,
            copied: Arc::default(),
            asked: Arc::default(),
            happens: Arc::default(),
        };
        world.write("of the first day");
        world.add("eva", Assignment::Administrator);
        // The record of a first start has entries before the first backup.
        let reviewed = world
            .start()
            .people()
            .review_administrators(&Asker::SignedIn(subject("eva")));
        reviewed.expect("an entry");
        world
    }

    /// Give every module this state.
    pub fn write(&self, state: &str) {
        let modules = &self.rotating.computer.helper.modules;
        let modules = modules
            .iter()
            .map(|(name, _)| (name.clone(), format!("{name} {state}")));
        self.folders.things().modules = modules.collect();
    }

    /// What the modules have; every one of the same time.
    pub fn written(&self) -> String {
        let things = self.folders.things();
        let mut states = things
            .modules
            .iter()
            .map(|(name, state)| state.strip_prefix(&format!("{name} ")).unwrap_or_default().to_owned());
        let first = states.next().expect("a module");
        assert!(states.all(|state| state == first), "{:?}", things.modules);
        first
    }

    fn disk(&self) -> Arc<dyn Disk> {
        Arc::new(CountedDisk {
            disk: self.rotating.computer.state.clone(),
            faults: self.rotating.faults.clone(),
        })
    }

    /// Start `ornis`: nothing is settled yet.
    pub fn start(&self) -> Running {
        let mut running = self.rotating.start();
        let (faults, computer) = (&self.rotating.faults, &self.rotating.computer);
        let updater: Arc<dyn Caller> = Arc::new(Updating {
            folders: self.folders.clone(),
            rotating: rotating::Updating(self.rotating.programs.clone()),
            faults: faults.clone(),
        });
        let helper: Arc<dyn Caller> = Arc::new(Helping {
            folders: self.folders.clone(),
            helper: computer.helper.clone(),
            clock: computer.clock.clone(),
            faults: faults.clone(),
            asked: self.asked.clone(),
            happens: self.happens.clone(),
        });
        for doors in [&mut running.backups.doors, &mut running.rotations.backups] {
            doors.office.updater = updater.clone();
            doors.helper = helper.clone();
        }
        let kept = BackupsFile::open(self.disk()).expect("read");
        running.backups.doors.kept = kept.clone();
        running.rotations.backups.kept = kept;
        let people = self.people(updater.clone(), running.engine.clone());
        let keys = Arc::new(self.rotating.keys(updater));
        running.rotations.provider = Some(keys);
        let (again, copied) = (people.clone(), self.copied.clone());
        let doors = RestoreDoors {
            backups: running.backups.doors.clone(),
            issuing: running.rotations.issuing.clone(),
            configuration: Arc::new(CountedDisk {
                disk: self.configuration.clone(),
                faults: faults.clone(),
            }),
            state: self.disk(),
            reopen: Arc::new(move |configuration, _| {
                assert!(Address::of(configuration).is_some());
                Some(again())
            }),
            copy_outside: Arc::new(move |_| *locked(&copied) += 1),
        };
        Running {
            restores: Restores::new(doors, running.engine.clone()),
            rotations: running.rotations,
            backups: running.backups,
            engine: running.engine,
            people,
        }
    }

    fn people(&self, updater: Arc<dyn Caller>, engine: Engine) -> Arc<dyn Fn() -> Reopened + Send + Sync> {
        let provider = self.rotating.provider.clone();
        let (disk, secrets) = (self.disk(), self.rotating.programs.own_secrets.clone());
        let clock = Arc::new(self.rotating.computer.clock.clone());
        let host = self.rotating.host.clone();
        let keys = {
            let (provider, secrets) = (provider.clone(), secrets.clone());
            move || rotating::keys_of((&host, &provider), &secrets, updater.clone())
        };
        Arc::new(move || {
            let shared = Shared {
                file: PeopleFile::open(disk.clone(), ISSUER).expect("the people"),
                codes: Arc::new(Mutex::new(Codes::open(Arc::new(secrets.clone())).expect("the codes"))),
                provider: Arc::new(provider.clone()),
                clients: Arc::new(provider.plan().map(|plan| plan.asked()).unwrap_or_default()),
                clock: clock.clone(),
            };
            let randomness = Arc::new(SystemRandomness);
            let links = Links::open(disk.clone(), clock.clone(), clock.clone(), randomness.clone());
            Reopened {
                people: Arc::new(PeopleService::new(
                    shared,
                    links.expect("the links"),
                    engine.clone(),
                    randomness,
                )),
                keys: Arc::new(keys()),
            }
        })
    }

    /// Add the person `name` with one passkey, as its invitation does.
    pub fn add(&self, name: &str, role: Assignment) {
        let running = self.start();
        let people = running.people();
        let shared = people.shared();
        let subject = subject(name);
        let now = self.rotating.computer.clock.now();
        let invited = Invited {
            subject: subject.clone(),
            name: name.to_owned(),
            user_name: name.to_owned(),
            mail: None,
            role,
        };
        let added = shared.file.change(|people| match role {
            Assignment::Administrator => people.add_administrator(invited, now),
            _ => people.invite(invited, now),
        });
        added.expect("written").expect("added");
        shared.tell(&subject).expect("told");
        let ends = now + Duration::from_secs(300);
        let opened = shared
            .file
            .change(|people| people.open_registration(&subject, now, ends));
        opened.expect("written").expect("opened");
        let code = self.rotating.provider.login_code(&subject, Duration::from_secs(300));
        assert!(self.rotating.provider.use_code(&code.expect("a code")));
        self.rotating.provider.add_passkey(&subject).expect("a passkey");
        let observed = self.rotating.provider.passkeys(&subject).expect("its passkeys");
        shared
            .file
            .change(|people| {
                people.passkeys_seen(&subject, &observed, now);
                people.close_registration(&subject);
            })
            .expect("written");
        shared.tell(&subject).expect("told");
    }

    /// The recovery key and the check code of the sheet of now.
    pub fn sheet(&self) -> Typed {
        let keys = self.rotating.helper_keys();
        Typed {
            recovery: self.rotating.typed(),
            check_code: keys.next().0.1.signer().fingerprint().to_hex(),
        }
    }

    /// What each step did, and what both programs with more rights were asked, for a test that fails.
    pub fn story(&self) -> String {
        let steps = self.rotating.log.lines().into_iter();
        let steps = steps
            .map(|line| line.message)
            .filter(|line| line.contains("restor") || !line.is_empty());
        let asked = locked(&self.asked);
        let asked = asked.iter().map(|message| message["operation"]["kind"].to_string());
        let lines = |lines: Vec<String>| lines[lines.len().saturating_sub(24)..].join("\n");
        format!("{}\n---\n{}", lines(steps.collect()), lines(asked.collect()))
    }

    /// The file `name` of the state.
    pub fn state(&self, name: &str) -> Option<Vec<u8>> {
        read(&self.rotating.computer.state, name)
    }

    /// Let the computer work again after a fault; with `is_cut`, start it again.
    pub fn start_again(&self, is_cut: bool) {
        self.rotating.faults.start_again();
        if is_cut {
            self.rotating.computer.state.start_again();
            self.folders.start_again();
            self.rotating.computer.restart_the_computer();
        }
    }
}

/// The same, for a console that outlives who made it.
struct OwnTasks {
    restores: Restores,
    rotations: Rotations,
    backups: Backups,
    pauses: Pauses,
}

impl Assistants for OwnTasks {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        let all: [&dyn Assistants; 4] = [&self.restores, &self.rotations, &self.backups, &self.pauses];
        all.into_iter().find_map(|one| one.build(identifier, parameters))
    }
}

impl Running {
    /// What the console reaches of these tasks, with the `restores` of the program, which outlives each start.
    pub fn assistance(&self, restores: Desk) -> Assistance {
        let pauses = Pauses {
            doors: self.backups.doors.clone(),
        };
        restores.put(Some(self.restores.clone()));
        Assistance {
            all: Arc::new(OwnTasks {
                restores: self.restores.clone(),
                rotations: self.rotations.clone(),
                backups: self.backups.clone(),
                pauses: pauses.clone(),
            }),
            pauses: Some(pauses),
            rotations: Some(self.rotations.clone()),
            restores,
        }
    }

    /// The people as the disk has them.
    pub fn people(&self) -> Arc<PeopleService> {
        (self.people)().people
    }

    pub fn everybody(&self) -> People {
        self.people().people()
    }

    /// Make a backup, and give what the list says of it.
    pub fn back_up(&self) -> KeptBackup {
        self.backups.make(&self.engine, Actor::ORNIS).expect("a backup")
    }

    /// The file of `backup`.
    pub fn source(backup: &KeptBackup) -> Source {
        Source {
            folder: backup.folder.clone(),
            file: backup.file().expect("a name"),
            kind: Kind::Backup,
        }
    }

    /// Restore `backup` with what a person `typed`, after a fresh sign-in.
    pub fn restore(&self, backup: &KeptBackup, typed: Typed) -> Result<Restored, NotRestored> {
        let found = self.restores.look(&Self::source(backup), Some(&typed));
        let found = found.map_err(NotRestored::File)?;
        self.restore_found(&found, Some(typed))
    }

    pub fn restore_found(&self, found: &Found, typed: Option<Typed>) -> Result<Restored, NotRestored> {
        let allowed = Allowed::Confirmed(rotations::authorized(ConfirmedAction::Restore));
        self.restore_as(allowed, found, typed)
    }

    /// Restore with another permission.
    pub fn restore_as(&self, allowed: Allowed, found: &Found, typed: Option<Typed>) -> Result<Restored, NotRestored> {
        self.restore_without(allowed, (found, typed), &[])
    }

    /// Restore, whose archive goes without these parts.
    pub fn restore_without(
        &self,
        allowed: Allowed,
        (found, typed): (&Found, Option<Typed>),
        without: &[&str],
    ) -> Result<Restored, NotRestored> {
        let order = Order {
            told: None,
            allowed,
            found: found.clone(),
            typed,
            without: without.iter().map(|part| (*part).to_owned()).collect(),
        };
        self.restores.restore(&Tasks(self), order)
    }

    pub fn go_on(&self) -> Option<Result<Restored, NotRestored>> {
        self.restores.go_on(&Tasks(self))
    }

    pub fn confirm_people(&self) -> Option<Result<Restored, NotRestored>> {
        self.restores.confirm_people(&Tasks(self), Vec::new())
    }

    pub fn name(&self, name: &str) -> Option<Result<Restored, NotRestored>> {
        self.restores.name_administrator(&Tasks(self), &subject(name))
    }

    /// Settle what the last run left, as a start does.
    pub fn recover(&self) -> Result<Option<ornis_task::Settled>, ornis_task::TaskError> {
        let settled = self.engine.recover(&Tasks(self));
        self.backups.doors.start_paused();
        settled
    }

    /// `name`, who confirms `action` on `on` with its passkey now.
    pub fn confirmed(&self, name: &str, action: ConfirmedAction, on: &str) -> Asker {
        let people = self.people();
        let now = people.shared().clock.now();
        let sign_in = FreshSignIn {
            issuer: ISSUER.to_owned(),
            subject: name.to_owned(),
            instant: Some(now),
            methods: Some(vec!["phr".to_owned()]),
        };
        let on = subject(on);
        let confirmed = people.confirm((action, Some(&on)), &subject(name), &sign_in, now);
        Asker::Confirmed(confirmed.expect("confirmed"))
    }

    /// Whether the services run and everybody reaches the provider: no task is left.
    pub fn is_open(&self, world: &World, context: &str) {
        rotations::is_open(&world.rotating, context);
        assert!(world.folders.is_settled(), "{context}");
        assert!(self.engine.record.lock().is_ok(), "{context}");
    }

    /// Every entry of the record.
    pub fn entries(&self) -> Vec<Entry> {
        locked(&self.engine.record).read(1, usize::MAX).expect("read")
    }
}

/// Go on to the next day, on which the modules have another state.
pub fn next_day(world: &World, state: &str) {
    world.write(state);
    world.rotating.computer.clock.advance(DAY);
}

pub fn restored(world: &World, running: &Running, backup: &KeptBackup, typed: Typed) -> Restored {
    let restored = running.restore(backup, typed);
    assert!(restored.is_ok(), "{restored:?}\n{}", world.story());
    restored.expect("restored")
}
