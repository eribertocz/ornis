//! An invented installation with people: the real rules, tasks and files over a disk, a clock and a provider in
//! memory.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program"
)]

use ornis::identity::{
    Asker, Codes, Confirmed, Invitation, News, PeopleAssistants, PeopleFile, PeopleService, PeopleWatch, Registering,
    Shared, tell,
};
use ornis_access::{Assignment, ConfirmedAction, FreshSignIn, Invited, Person, Scope, Subject, written};
use ornis_clock::{Clock, ManualClock};
use ornis_durable::{MemoryLog, SimulatedDisk};
use ornis_identity::{Client, IdentityProvider, Plan, Preparation, Secret, SimulatedProvider, console_client};
use ornis_notices::Board;
use ornis_one_time_link::Links;
use ornis_random::SystemRandomness;
use ornis_record::Record;
use ornis_task::{Engine, TaskError, Waiting};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub const ISSUER: &str = "https://office-id.local:8443";
pub const SOURCE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, 7));

pub struct World {
    pub state: SimulatedDisk,
    pub secrets: SimulatedDisk,
    pub clock: ManualClock,
    pub provider: SimulatedProvider,
    pub log: MemoryLog,
    pub plan: Plan,
}

/// `ornis` while it runs in a [`World`].
pub struct Running {
    pub people: Arc<PeopleService>,
    pub watch: PeopleWatch,
    pub board: Board,
    pub engine: Engine,
    /// What was told since the start.
    pub news: Vec<News>,
    clock: ManualClock,
}

pub fn subject(text: &str) -> Subject {
    Subject::try_from(text.to_owned()).expect("a subject")
}

/// What the tokens of `role` carry in a client that asks for everything.
pub fn every_scope(role: Assignment) -> String {
    written(&role.scopes())
}

impl World {
    /// An installation prepared, with nobody.
    pub fn new() -> Self {
        let clock = ManualClock::at(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000));
        let provider = SimulatedProvider::new(Arc::new(clock.clone()));
        let console = console_client("https://office-ornis.local:8444");
        let ceyx = Client {
            identifier: "ceyx".to_owned(),
            // It asks for everything, so that each change of a role is seen in its tokens.
            scopes: Scope::ALL.to_vec(),
            ..console.clone()
        };
        let plan = Plan {
            administration_secret: Secret::new("an-invented-secret"),
            token_minutes: 5,
            interfaces: Vec::new(),
            clients: vec![ceyx, console],
        };
        provider.prepare(&plan).expect("prepared");
        Self {
            state: SimulatedDisk::new(),
            secrets: SimulatedDisk::new(),
            clock,
            provider,
            log: MemoryLog::default(),
            plan,
        }
    }

    /// Start `ornis`: it settles what a cut left, as `ornis run` does before anything else.
    pub fn start(&self) -> Running {
        let disk = Arc::new(self.state.clone());
        let clock = Arc::new(self.clock.clone());
        let randomness = Arc::new(SystemRandomness);
        let (record, _) = Record::open(disk.clone()).expect("the record");
        let shared = Shared {
            file: PeopleFile::open(disk.clone(), ISSUER).expect("the people"),
            codes: Arc::new(Mutex::new(
                Codes::open(Arc::new(self.secrets.clone())).expect("the codes"),
            )),
            provider: Arc::new(self.provider.clone()),
            clients: Arc::new(self.plan.asked()),
            clock: clock.clone(),
        };
        let engine = Engine {
            disk: disk.clone(),
            clock: clock.clone(),
            randomness: randomness.clone(),
            log: Arc::new(self.log.clone()),
            record: Arc::new(Mutex::new(record)),
            waiting: Waiting::default(),
        };
        let settled = engine.recover(&PeopleAssistants(shared.clone()));
        assert!(!matches!(settled, Err(TaskError::Unsettled { .. })), "{settled:?}");
        let links = Links::open(disk, clock.clone(), clock.clone(), randomness.clone()).expect("the links");
        let people = Arc::new(PeopleService::new(shared, links, engine.clone(), randomness));
        let watch = PeopleWatch::new(people.clone(), clock).without_pause();
        Running {
            people,
            watch,
            board: Board::default(),
            engine,
            news: Vec::new(),
            clock: self.clock.clone(),
        }
    }

    /// An installation with these administrators and `others`, each with one passkey, and started.
    pub fn with(administrators: &[&str], others: &[(&str, Assignment)]) -> (Self, Running) {
        let world = Self::new();
        let disk = Arc::new(world.state.clone());
        let file = PeopleFile::open(disk, ISSUER).expect("the people");
        for (name, role) in administrators
            .iter()
            .map(|name| (*name, Assignment::Administrator))
            .chain(others.iter().copied())
        {
            let invited = Invited {
                subject: subject(name),
                name: name.to_owned(),
                user_name: name.to_owned(),
                mail: None,
                role,
            };
            let now = world.clock.now();
            file.change(|people| match role {
                Assignment::Administrator => people.add_administrator(invited, now),
                _ => people.invite(invited, now),
            })
            .expect("written")
            .expect("added");
        }
        let mut running = world.start();
        running.look();
        for name in administrators.iter().chain(others.iter().map(|(name, _)| name)) {
            world.register(&running, &subject(name));
        }
        running.look();
        world.clock.advance(Duration::from_secs(600));
        running.look();
        (world, running)
    }

    /// Give `person` a passkey through a page of its own, as its link does.
    fn register(&self, running: &Running, person: &Subject) {
        let now = self.clock.now();
        let shared = running.people.shared();
        shared
            .file
            .change(|people| people.open_registration(person, now, now + Duration::from_secs(300)))
            .expect("written")
            .expect("opened");
        let code = self
            .provider
            .login_code(person, Duration::from_secs(300))
            .expect("a code");
        assert!(self.provider.use_code(&code));
        self.provider.add_passkey(person).expect("a passkey");
        let observed = self.provider.passkeys(person).expect("its passkeys");
        shared
            .file
            .change(|people| people.passkeys_seen(person, &observed, now))
            .expect("written");
        shared.tell(person).expect("told");
    }

    /// What the browser of `registering` opens: the code of the page of the provider.
    pub fn code(registering: &Registering) -> Secret {
        let page = registering.page.as_ref().expect("a page").as_ref().expect("a page");
        code_of(page.expose())
    }

    /// The scopes that `person` has now in the module that asks for all of them.
    pub fn scopes(&self, person: &str) -> Option<String> {
        self.provider.history(&subject(person)).last().cloned().flatten()
    }

    /// Everything that is written on the disks and in the log but the secret folder.
    pub fn written(&self) -> String {
        use ornis_durable::Disk;
        let mut text = String::new();
        for (name, _) in self.state.files().expect("the files") {
            let bytes = self.state.read(&name).expect("readable").expect("a file");
            text.push_str(&String::from_utf8_lossy(&bytes));
        }
        text + &format!("{:?}", self.log.lines())
    }
}

/// The code of a page of the provider.
pub fn code_of(page: &str) -> Secret {
    Secret::new(page.strip_prefix(&format!("{ISSUER}/lc/")).expect("the page of a code"))
}

impl Running {
    /// One look of the watch, whose notices come to the board.
    pub fn look(&mut self) {
        for change in self.watch.look() {
            change.apply(&mut self.board, self.clock.now());
        }
        // What the record says, as `ornis run` tells it.
        let people = self.people.people();
        self.news
            .extend(tell(&mut self.board, &self.engine.record, &people, self.clock.now()));
    }

    pub fn person(&self, name: &str) -> Person {
        self.people.people().person(&subject(name)).expect("a person").clone()
    }

    /// `name`, signed in.
    pub fn signed_in(name: &str) -> Asker {
        Asker::SignedIn(subject(name))
    }

    /// `name`, who confirms `action` on `on` with its passkey now.
    pub fn confirmed(&self, name: &str, action: ConfirmedAction, on: &str) -> Asker {
        Asker::Confirmed(self.confirmation(name, action, on).expect("confirmed"))
    }

    pub fn confirmation(
        &self,
        name: &str,
        action: ConfirmedAction,
        on: &str,
    ) -> Result<Confirmed, ornis::identity::PeopleError> {
        let now = self.clock.now();
        let sign_in = FreshSignIn {
            issuer: ISSUER.to_owned(),
            subject: name.to_owned(),
            instant: Some(now),
            methods: Some(vec!["phr".to_owned()]),
        };
        self.people
            .confirm((action, Some(&subject(on))), &subject(name), &sign_in, now)
    }

    /// The page of the second passkey of `name`, which confirmed it.
    pub fn second_passkey(&self, name: &str) -> String {
        let confirmed = self
            .confirmation(name, ConfirmedAction::AddPasskey, name)
            .expect("confirmed");
        self.people.second_passkey(&confirmed).expect("its page")
    }

    pub fn invite(&self, name: &str, role: Assignment) -> Invitation {
        let invitation = self.people.invite(&Self::signed_in("ana"), name, None, role);
        invitation.expect("an invitation")
    }
}
