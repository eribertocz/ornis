//! An installation whose keys change: every holder of a key is in memory, with the rules of the real one, which its own tests
//! prove, and one count breaks each call to any of them.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "backups.rs"]
pub mod backups;
#[path = "host.rs"]
pub mod host;
#[path = "prepared.rs"]
mod prepared;

use backups::World as Computer;
use host::SimulatedHost;
use host::faults::{CountedDisk, Faults};
use ornis::backup::{Backups, BackupsFile};
use ornis::domain::DomainPermission;
use ornis::identity::{MakePreparation, ProviderRun};
use ornis::network::address::Address;
use ornis::network::issuing_call::Permission;
use ornis::rotation::{BUNDLED_ENTRY, ClientPlace, ProviderKeys, Rotations};
use ornis_backup::RecoveryKey;
use ornis_clock::{FixedZone, Zone};
use ornis_configuration::Configuration;
use ornis_durable::{Disk, MemoryLog, SimulatedDisk};
use ornis_identity::{
    ADMINISTRATION_CLIENT, Client, IdentityProvider, NewAccount, Plan, Preparation, Secret, SimulatedProvider,
    console_client,
};
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_random::{CountingRandomness, SystemRandomness};
use ornis_record::Record;
use ornis_task::{Engine, Waiting};
use prepared::Prepared;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The secret that each client has first.
const FIRST_SECRET: &str = "an-invented-first-secret";
/// The person whose session ends.
pub const PERSON: &str = "00000000-0000-4000-8000-000000000001";

fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The authority as the issuing helper keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Authority {
    pub root: u32,
    pub intermediate: u32,
    /// The public half of the recovery key that opens the sealed root key; none while it is open.
    pub sealed_to: Option<String>,
}

/// What both programs with more rights keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub authority: Authority,
    earlier: Option<(String, Authority)>,
    made: u32,
    /// The task and the key name of the permission in use, and of the one before.
    pub permission: (String, String),
    earlier_permission: Option<(String, String)>,
    /// The root that the computer trusts, and the authority that signed the leaf of each service.
    pub trusted: u32,
    pub leaves: BTreeMap<String, (u32, u32)>,
    /// The client secret of each service, and what a task replaced.
    pub secrets: BTreeMap<String, String>,
    earlier_secrets: BTreeMap<String, (String, String)>,
}

/// The other ends of the calls of `ornis`.
#[derive(Clone)]
pub struct Programs {
    pub held: Arc<Mutex<Held>>,
    pub faults: Faults,
    /// The secret folder of `ornis`, which the updater writes.
    pub own_secrets: SimulatedDisk,
    /// What each was asked.
    pub asked: Arc<Mutex<Vec<(&'static str, Value)>>>,
    pub services: Arc<backups::Updater>,
}

type Told = Result<Value, &'static str>;

fn text(value: &Value) -> String {
    value.as_str().expect("a text").to_owned()
}

impl Held {
    pub fn issue(&mut self, task: &str, operation: &Value) -> Told {
        let recipient_of = |typed: &Value| RecoveryKey::parse(typed.as_str().expect("a text")).ok();
        let is_right = |held: &Self| {
            let opened = recipient_of(&operation["recovery"]).map(|key| key.recipient().to_string());
            opened.is_some() && opened == held.authority.sealed_to
        };
        self.made += 1;
        match operation["kind"].as_str().expect("a kind") {
            "describe" => {}
            "describe-change" => {
                let earlier = self.earlier.as_ref();
                let is_new = |(_, earlier): &&(String, Authority)| {
                    let now = &self.authority;
                    now.sealed_to.is_some() && (now.root, &now.sealed_to) != (earlier.root, &earlier.sealed_to)
                };
                return Ok(earlier
                    .filter(is_new)
                    .map_or(json!({}), |(task, _)| json!({ "replaced_by": task })));
            }
            "keep-authority" => {
                if self.authority.sealed_to.is_none() {
                    return Err("not-sealed");
                }
                if self.earlier.as_ref().is_none_or(|(known, _)| known != task) {
                    self.earlier = Some((task.to_owned(), self.authority.clone()));
                }
            }
            "undo-authority" => {
                if let Some((_, earlier)) = self.earlier.take_if(|(known, _)| known == task) {
                    self.authority = earlier;
                }
            }
            "forget-authority" => drop(self.earlier.take_if(|(known, _)| known == task)),
            "renew-intermediate" if is_right(self) => self.authority.intermediate = self.made,
            "seal-again" if is_right(self) => self.authority.sealed_to = Some(text(&operation["recipient"])),
            "renew-intermediate" | "seal-again" => return Err("recovery-key"),
            "create-again" => {
                self.authority = Authority {
                    root: self.made,
                    intermediate: self.made,
                    sealed_to: None,
                };
            }
            "seal" if self.authority.sealed_to.is_some() => return Err("sealed"),
            "seal" => self.authority.sealed_to = Some(text(&operation["recipient"])),
            "permit" if operation["permission"]["key_name"] == "refused.example.com" => return Err("dns-refused"),
            "permit" => {
                let new = (task.to_owned(), text(&operation["permission"]["key_name"]));
                self.earlier_permission = Some(std::mem::replace(&mut self.permission, new));
            }
            "undo-permit" if self.permission.0 == task => {
                self.permission = self.earlier_permission.take().expect("one before");
            }
            "undo-permit" => {}
            "describe-permission" => {
                let (task, key_name) = &self.permission;
                let permission = json!({ "task": task, "server": "s", "zone": "z", "address": "a", "key_name": key_name, "algorithm": "x" });
                return Ok(json!({ "permission": permission }));
            }
            other => unreachable!("{other}"),
        }
        Ok(json!({}))
    }

    pub fn write(&mut self, task: &str, owner: &str, secret: &Value) -> Told {
        match secret["kind"].as_str().expect("a kind") {
            "leaf" => {
                let authority = &self.authority;
                // The updater gives a leaf only of the root that the computer trusts.
                if self.trusted != authority.root {
                    return Err("not-signed");
                }
                self.leaves
                    .insert(owner.to_owned(), (authority.root, authority.intermediate));
            }
            "rotated-client" => {
                assert_eq!(secret["issuer"].as_str(), (owner != "ornis").then_some(BUNDLED_ENTRY));
                let before = self.secrets.insert(owner.to_owned(), text(&secret["value"]));
                let before = (task.to_owned(), before.expect("a secret"));
                self.earlier_secrets.entry(owner.to_owned()).or_insert(before);
            }
            "undo-rotated" | "settle-rotated" => {
                let earlier = self.earlier_secrets.remove(owner);
                if let Some((known, earlier)) = earlier {
                    assert_eq!(known, task, "of the same task");
                    if secret["kind"] == "undo-rotated" {
                        self.secrets.insert(owner.to_owned(), earlier);
                    }
                }
            }
            other => unreachable!("{other}"),
        }
        Ok(json!({}))
    }

    /// Its secret folders are others now: what was kept there is not there.
    pub fn forget_earlier(&mut self) {
        self.earlier_secrets.clear();
    }

    /// Whether anything of before is kept beside what is in force.
    pub fn keeps_earlier(&self) -> bool {
        self.earlier.is_some() || !self.earlier_secrets.is_empty()
    }
}

/// The way to the issuing helper.
pub struct Issuing(pub Programs);

impl Caller for Issuing {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let message: Value = serde_json::from_slice(message).expect("JSON");
        let Programs {
            held, faults, asked, ..
        } = &self.0;
        locked(asked).push(("issuing", message.clone()));
        faults.call(
            || Err(CallError::Closed),
            || {
                let mut held = locked(held);
                let told = held.issue(&text(&message["task"]), &message["operation"]);
                let authority = &held.authority;
                let authority = json!({ "installation": "tejidos", "root": authority.root.to_string(), "sealed": authority.sealed_to });
                let mut answer = json!({ "version": 1, "outcome": "done", "reason": null, "authority": authority, "chain": null });
                match told {
                    Ok(told) => merge(&mut answer, &told),
                    Err(reason) => merge(&mut answer, &json!({ "outcome": "refused", "reason": reason, "authority": null })),
                }
                Ok(answer.to_string().into_bytes())
            },
        )
    }
}

fn merge(answer: &mut Value, told: &Value) {
    for (key, value) in told.as_object().expect("an object") {
        answer[key] = value.clone();
    }
}

/// The way to the updater.
pub struct Updating(pub Programs);

impl Caller for Updating {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let read: Value = serde_json::from_slice(message).expect("JSON");
        let programs = &self.0;
        locked(&programs.asked).push(("updater", read.clone()));
        programs
            .faults
            .call(|| Err(CallError::Closed), || self.answer(message, &read))
    }

    fn call_with(&self, message: &[u8], _: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        self.call(message)
    }
}

impl Updating {
    fn answer(&self, message: &[u8], read: &Value) -> Result<Vec<u8>, CallError> {
        let operation = &read["operation"];
        let mut held = locked(&self.0.held);
        let told = match operation["kind"].as_str().expect("a kind") {
            // Undone: nothing of the address is left (INS-6.3).
            "prepare-address" if operation["root"].is_null() => {
                assert_eq!(operation["ports"], json!([]));
                Ok(json!({}))
            }
            "prepare-address" => {
                // It asks the issuing helper which root there is.
                assert_eq!(operation["root"], held.authority.root.to_string());
                held.trusted = held.authority.root;
                Ok(json!({}))
            }
            "write-secret" => held.write(&text(&read["task"]), &text(&operation["module"]), &operation["secret"]),
            _ => {
                drop(held);
                return self.0.services.call(message);
            }
        };
        keep_own(&self.0.own_secrets, &held);
        let mut answer = json!({ "version": 1, "outcome": "done", "reason": null, "code": null, "address": null, "certificate": null, "refused_by_others": null });
        if let Err(reason) = told {
            merge(&mut answer, &json!({ "outcome": "refused", "reason": reason }));
        }
        Ok(answer.to_string().into_bytes())
    }
}

pub fn keep_own(folder: &SimulatedDisk, held: &Held) {
    backups::put(folder, "provider-client-secret", held.secrets["ornis"].as_bytes());
}

/// The way to the backup helper.
struct Keeping(Arc<backups::Helper>, Faults);

impl Caller for Keeping {
    fn call(&self, _: &[u8]) -> Result<Vec<u8>, CallError> {
        Err(CallError::Failed(std::io::ErrorKind::Unsupported))
    }

    fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        self.1
            .call(|| Err(CallError::Closed), || self.0.call_with(message, pieces))
    }
}

/// The installation.
pub struct World {
    pub computer: Computer,
    pub programs: Programs,
    pub host: SimulatedHost,
    pub provider: SimulatedProvider,
    pub faults: Faults,
    pub log: MemoryLog,
    pub with_authority: bool,
    pub is_public: bool,
    pub with_provider: bool,
}

/// `ornis` from one start to its end.
pub struct Running {
    pub rotations: Rotations,
    pub backups: Backups,
    pub engine: Engine,
}

fn client(name: &str) -> Client {
    Client {
        identifier: name.to_owned(),
        secret: Some(Secret::new(FIRST_SECRET)),
        ..console_client("https://tejidos-ornis.local:8444")
    }
}

impl World {
    /// One with a local authority and the bundled provider, where a person has a session, whose modules run.
    pub fn new(test: &str) -> Self {
        let computer = backups::every_form(&format!("rotation-{test}"));
        let faults = Faults::default();
        let recipient = locked(&computer.helper.keys).recipient.clone();
        let secrets = ["nucifraga", "ornis"].map(|owner| (owner.to_owned(), FIRST_SECRET.to_owned()));
        let held = Held {
            authority: Authority {
                root: 0,
                intermediate: 0,
                sealed_to: Some(recipient),
            },
            earlier: None,
            made: 0,
            permission: ("the-first-task".into(), "key.example.com".into()),
            earlier_permission: None,
            trusted: 0,
            leaves: ["accipiter", "ceyx", "nucifraga", "provider", "ornis"]
                .map(|owner| (owner.to_owned(), (0, 0)))
                .into(),
            secrets: secrets.into(),
            earlier_secrets: BTreeMap::new(),
        };
        let programs = Programs {
            own_secrets: SimulatedDisk::new(),
            asked: Arc::default(),
            services: Arc::new(backups::Updater(computer.shared.clone())),
            held: Arc::new(Mutex::new(held)),
            faults: faults.clone(),
        };
        keep_own(&programs.own_secrets, &locked(&programs.held));
        let provider = SimulatedProvider::new(Arc::new(computer.clock.clone()));
        let world = Self {
            host: SimulatedHost::with(faults.clone()),
            provider,
            programs,
            computer,
            faults,
            log: MemoryLog::default(),
            with_authority: true,
            is_public: false,
            with_provider: true,
        };
        world.prepare();
        world
    }

    /// The provider as a first start leaves it, with a person that is signed in.
    pub fn prepare(&self) {
        let plan = Plan {
            administration_secret: Secret::new(FIRST_SECRET),
            token_minutes: 5,
            interfaces: Vec::new(),
            clients: vec![client("nucifraga"), console_client("https://tejidos-ornis.local:8444")],
        };
        self.provider.prepare(&plan).expect("prepared");
        host::run(&self.host, host::address())
            .restart(first_task(), false)
            .expect("started");
        let subject = person();
        let account = NewAccount {
            subject: subject.clone(),
            user_name: "ana".into(),
            name: "Ana".into(),
            mail: None,
        };
        self.provider.create(&account).expect("a person");
        self.sign_in();
    }

    /// The person signs in, with a code; whether it entered.
    pub fn sign_in(&self) -> bool {
        let code = self.provider.login_code(&person(), std::time::Duration::from_secs(60));
        self.provider.use_code(&code.expect("a code"))
    }

    /// How many sessions the person has.
    pub fn sessions(&self) -> usize {
        self.provider.open(&person()).0
    }

    /// Start `ornis`: nothing is settled yet.
    pub fn start(&self) -> Running {
        let disk: Arc<dyn Disk> = Arc::new(CountedDisk {
            disk: self.computer.state.clone(),
            faults: self.faults.clone(),
        });
        let mut backups = self.computer.backups();
        let updater: Arc<dyn Caller> = Arc::new(Updating(self.programs.clone()));
        backups.doors.office.updater = updater.clone();
        backups.doors.helper = Arc::new(Keeping(self.computer.helper.clone(), self.faults.clone()));
        backups.doors.kept = BackupsFile::open(disk.clone()).expect("read");
        let (record, _) = Record::open(disk.clone()).expect("a record");
        let record = Arc::new(Mutex::new(record));
        backups.doors.record = record.clone();
        let issuing: Arc<dyn Caller> = Arc::new(Issuing(self.programs.clone()));
        let address = Configuration::parse(b"installation.name = \"tejidos\"\n").expect("a configuration");
        let rotations = Rotations {
            backups: backups.doors.clone(),
            address: Address::of(&address).filter(|_| self.with_authority),
            permission: DomainPermission {
                issuing: issuing.clone(),
                zone: Arc::new(FixedZone(Zone::named("America/Bogota").expect("a zone"))),
            },
            issuing,
            is_public: self.is_public,
            provider: self.with_provider.then(|| Arc::new(self.keys(updater))),
        };
        let engine = Engine {
            disk,
            clock: Arc::new(self.computer.clock.clone()),
            randomness: Arc::new(SystemRandomness),
            log: Arc::new(self.log.clone()),
            record,
            waiting: Waiting::default(),
        };
        Running {
            rotations,
            backups,
            engine,
        }
    }

    /// What `ornis` has of the provider.
    pub fn keys(&self, updater: Arc<dyn Caller>) -> ProviderKeys {
        keys_of((&self.host, &self.provider), &self.programs.own_secrets, updater)
    }

    pub fn held(&self) -> Held {
        locked(&self.programs.held).clone()
    }

    /// The recovery key in use at the beginning, as a person types it.
    pub fn typed(&self) -> zeroize::Zeroizing<String> {
        self.computer.helper.recovery.expose()
    }

    pub fn helper_keys(&self) -> MutexGuard<'_, backups::keys::Keys> {
        locked(&self.computer.helper.keys)
    }
}

pub fn first_task() -> ornis_random::TaskIdentifier {
    ornis_random::TaskIdentifier::draw(&CountingRandomness::starting_at(7)).expect("an identifier")
}

pub fn person() -> ornis_access::Subject {
    PERSON.to_owned().try_into().expect("a subject")
}

/// A new permission of the domain, whose key has this name.
pub fn permission(key_name: &str) -> Permission {
    Permission {
        server: "dns.example.com".into(),
        zone: "acme.example.com".into(),
        address: "ornis.example.com".into(),
        key_name: key_name.into(),
        algorithm: "hmac-sha256".into(),
        key: "aW52ZW50ZWQtaW52ZW50ZWQ=".to_owned().into(),
    }
}

/// The same, of these.
pub fn keys_of(
    (own_host, own_provider): (&SimulatedHost, &SimulatedProvider),
    own_secrets: &SimulatedDisk,
    updater: Arc<dyn Caller>,
) -> ProviderKeys {
    let (host, provider) = (own_host.clone(), own_provider.clone());
    let preparation: MakePreparation = Arc::new(move |key| {
        let (host, provider) = (host.clone(), provider.clone());
        Box::new(Prepared { host, provider, key }) as Box<dyn Preparation>
    });
    let place = |client: &str, owner: &str, entry: Option<&str>| ClientPlace {
        client: client.to_owned(),
        owner: owner.to_owned(),
        entry: entry.map(str::to_owned),
    };
    let run: ProviderRun = host::run(own_host, host::address());
    ProviderKeys {
        run: Arc::new(run),
        preparation,
        provider: Arc::new(own_provider.clone()),
        updater,
        secrets: Arc::new(own_secrets.clone()),
        randomness: Arc::new(SystemRandomness),
        clients: vec![
            place("nucifraga", "nucifraga", Some(BUNDLED_ENTRY)),
            place(ADMINISTRATION_CLIENT, "ornis", None),
        ],
        key: Mutex::default(),
    }
}
