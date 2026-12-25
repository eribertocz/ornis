//! An installation with a domain and a public authority in memory: the issuing helper with its DNS server, the authority
//! that looks at that server, and a watch that begins again after each cut.
#![allow(
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids them outside tests"
)]

use crate::domain::{Domain, Updater, address, locked};
use ornis::domain::{Acceptance, DomainWatch, KeptAccount, Orders, Parties, PublicCertificates, PublicDoors, Shown};
use ornis::network::address::Address;
use ornis::network::{Change, Look, Renewed};
use ornis::updater_call::{Operation, Secret, ask_for};
use ornis_acme::{Account, AcmeAuthority, AcmeError, OrderStep, SimulatedAuthority, Window};
use ornis_authority::Validity;
use ornis_certificates::{KnownRoots, TrustedPath, TrustedRoots};
use ornis_clock::Clock;
use ornis_configuration::{Configuration, HttpsAddress};
use ornis_durable::{Disk, SimulatedDisk};
use ornis_local_call::{CallError, Caller};
use ornis_notices::Cause;
use ornis_ports::SimulatedPorts;
use ornis_random::{SystemRandomness, TaskIdentifier};
use ornis_record::Actor;
use ornis_schedule::ASK_AGAIN;
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);
pub const HOUR: Duration = Duration::from_secs(60 * 60);
/// The services of the installation, and the name of each in the domain.
pub const SERVICES: [(&str, &str); 3] = [
    ("accipiter", "data.ornis.example.com"),
    ("ceyx", "ornis.example.com"),
    ("ornis", "admin.ornis.example.com"),
];

/// What the DNS server does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dns {
    /// What it is asked.
    #[default]
    Works,
    /// It refuses every change.
    Refuses,
    /// It does not answer.
    IsSilent,
    /// It takes the change and never shows it.
    Hides,
}

#[derive(Default)]
struct HelperState {
    permission: Option<Value>,
    before: Option<Value>,
    records: BTreeSet<(String, String)>,
    in_use: BTreeSet<(String, String)>,
    dns: Dns,
    is_down: bool,
    /// The answer of the call number `n` from now is lost, after it was done.
    lost: Option<usize>,
    kinds: Vec<String>,
}

/// The issuing helper as `ornis` sees it, with its DNS server.
#[derive(Default)]
pub struct Helper(Mutex<HelperState>);

impl Helper {
    pub fn set_dns(&self, dns: Dns) {
        locked(&self.0).dns = dns;
    }

    pub fn set_down(&self, is_down: bool) {
        locked(&self.0).is_down = is_down;
    }

    pub fn lose(&self, call: Option<usize>) {
        locked(&self.0).lost = call;
    }

    pub fn permit(&self) {
        locked(&self.0).permission = Some(json!({ "task": "0", "server": "192.0.2.53:53", "zone": "example.com",
            "address": "ornis.example.com", "key_name": "ornis-key", "algorithm": "hmac-sha256" }));
    }

    pub fn forbid(&self) {
        locked(&self.0).permission = None;
    }

    pub fn permission(&self) -> Option<Value> {
        locked(&self.0).permission.clone()
    }

    /// The program starts again: what no order uses leaves the domain.
    pub fn restart(&self) {
        let mut state = locked(&self.0);
        state.in_use.clear();
        state.records.clear();
    }

    pub fn records(&self) -> Vec<(String, String)> {
        locked(&self.0).records.iter().cloned().collect()
    }

    pub fn values_of(&self, name: &str) -> Vec<String> {
        let state = locked(&self.0);
        let is_shown = state.dns != Dns::Hides;
        let of_name = state.records.iter().filter(|(of, _)| is_shown && of == name);
        of_name.map(|(_, value)| value.clone()).collect()
    }

    /// What was asked since the last time.
    pub fn kinds(&self) -> Vec<String> {
        std::mem::take(&mut locked(&self.0).kinds)
    }

    fn act(state: &mut HelperState, message: &Value) -> Result<Value, &'static str> {
        let operation = &message["operation"];
        let text = |name: &str| operation[name].as_str().unwrap_or_default().to_owned();
        let record = (text("name"), text("value"));
        let dns = match state.dns {
            Dns::Refuses => Err("dns-refused"),
            Dns::IsSilent => Err("dns-unreachable"),
            Dns::Works | Dns::Hides => Ok(()),
        };
        match text("kind").as_str() {
            "describe-permission" => Ok(state
                .permission
                .clone()
                .map_or(json!({}), |told| json!({ "permission": told }))),
            "permit" => {
                dns?;
                let mut permission = operation["permission"].clone();
                let members = permission.as_object_mut().expect("an object");
                members.remove("key").expect("a key");
                members.insert("task".to_owned(), message["task"].clone());
                state.before = state.permission.replace(permission);
                Ok(json!({}))
            }
            "undo-permit" => {
                if state
                    .permission
                    .as_ref()
                    .is_some_and(|there| there["task"] == message["task"])
                {
                    state.permission = state.before.take();
                }
                Ok(json!({}))
            }
            "add-challenge" => {
                state.in_use.insert(record.clone());
                dns?;
                state.records.insert(record);
                Ok(json!({}))
            }
            "has-challenge" => {
                dns?;
                Ok(json!({ "is_there": state.dns == Dns::Works && state.records.contains(&record) }))
            }
            "remove-challenge" => {
                state.in_use.remove(&record);
                dns?;
                state.records.remove(&record);
                Ok(json!({}))
            }
            other => panic!("{other} is not asked here"),
        }
    }
}

impl Caller for Helper {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let mut state = locked(&self.0);
        if state.is_down {
            return Err(CallError::Absent);
        }
        let message: Value = serde_json::from_slice(message).expect("JSON");
        state
            .kinds
            .push(message["operation"]["kind"].as_str().expect("a kind").to_owned());
        let mut answer = json!({ "version": 1, "outcome": "done", "reason": null, "authority": null, "chain": null });
        match Self::act(&mut state, &message) {
            Ok(told) => answer
                .as_object_mut()
                .expect("an object")
                .extend(told.as_object().expect("an object").clone()),
            Err(reason) => {
                answer["outcome"] = json!("failed");
                answer["reason"] = json!(reason);
            }
        }
        match state.lost {
            Some(0) => {
                state.lost = None;
                return Err(CallError::Absent);
            }
            left => state.lost = left.map(|left| left - 1),
        }
        Ok(answer.to_string().into_bytes())
    }
}

/// The roots of a system that brings a public one into its store the first time that a chain needs it.
struct Brings {
    root: String,
    store: Arc<Updater>,
}

impl TrustedRoots for Brings {
    fn path(
        &self,
        leaf: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        now: SystemTime,
    ) -> std::io::Result<Option<TrustedPath>> {
        let root = CertificateDer::from_pem_slice(self.root.as_bytes()).expect("a root");
        let roots = KnownRoots::new([root.to_vec()]);
        *locked(&self.store.roots) = roots.clone();
        roots.path(leaf, others, now)
    }
}

/// The installation.
pub struct World {
    pub domain: Domain,
    pub helper: Arc<Helper>,
    pub authority: Arc<SimulatedAuthority>,
    pub state: SimulatedDisk,
    pub secrets: SimulatedDisk,
    pub shown: Shown,
    /// The public root that the system brings, in PEM: that of the authority in memory.
    pub root: String,
}

pub fn directory() -> HttpsAddress {
    HttpsAddress::parse("https://authority.example/directory").expect("an address")
}

impl World {
    /// One with a permission of its domain and an account whose terms were accepted.
    pub fn new(test: &str) -> Self {
        let world = Self::without_account(test);
        world.helper.permit();
        world.accept();
        world
    }

    pub fn without_account(test: &str) -> Self {
        let domain = Domain::new(test);
        let helper = Arc::new(Helper::default());
        let dns = helper.clone();
        let authority = SimulatedAuthority::new(Arc::new(domain.clock.clone()), move |name| dns.values_of(name));
        let authority = Arc::new(authority.expect("an authority"));
        Self {
            root: authority.root().to_owned(),
            domain,
            helper,
            authority,
            state: SimulatedDisk::new(),
            secrets: SimulatedDisk::new(),
            shown: Shown::default(),
        }
    }

    pub fn accept(&self) {
        let account = self.authority.register(None).expect("an account");
        let acceptance = Acceptance {
            terms: self.authority.terms().expect("the terms"),
            by: Actor::ORNIS,
            at: self.now(),
        };
        let kept = KeptAccount::new(&directory(), account, acceptance);
        kept.keep(&self.secrets).expect("kept");
        self.authority.take_calls();
    }

    pub fn now(&self) -> SystemTime {
        self.domain.clock.now()
    }

    pub fn doors(&self, directory: HttpsAddress, authority: Arc<dyn AcmeAuthority>) -> PublicDoors {
        PublicDoors {
            parties: Parties {
                authority,
                issuing: self.helper.clone(),
                updater: self.domain.updater.clone(),
                roots: Arc::new(Brings {
                    root: self.root.clone(),
                    store: self.domain.updater.clone(),
                }),
                clock: Arc::new(self.domain.clock.clone()),
                monotonic: Arc::new(self.domain.clock.clone()),
                randomness: Arc::new(SystemRandomness),
            },
            directory,
            secrets: Arc::new(self.secrets.clone()),
            state: Arc::new(self.state.clone()),
            clock: Arc::new(self.domain.clock.clone()),
            shown: self.shown.clone(),
        }
    }

    /// The watch as each start of the program makes it.
    pub fn watch(&self) -> DomainWatch {
        self.watch_with(self.authority.clone())
    }

    pub fn watch_with(&self, authority: Arc<dyn AcmeAuthority>) -> DomainWatch {
        self.watch_at(directory(), authority)
    }

    /// The watch of an installation whose authority is at `directory`.
    pub fn watch_at(&self, directory: HttpsAddress, authority: Arc<dyn AcmeAuthority>) -> DomainWatch {
        let configuration = Configuration::parse(
            "[installation]\nname = \"tejidos\"\ndevices = \"other_devices\"\n[address]\nkind = \"domain\"\ndomain = \
             \"ornis.example.com\"\n"
                .as_bytes(),
        );
        let configuration = configuration.expect("a configuration");
        let of_domain = Address::of_domain(&configuration).expect("an address");
        let orders = Orders::read(&self.state).expect("the orders");
        let certificates = PublicCertificates::new(self.doors(directory, authority), address(), orders);
        DomainWatch::new(
            (of_domain, address()),
            self.domain.office(),
            Arc::new(SimulatedPorts::default()),
            Arc::new(self.domain.clock.clone()),
            Arc::new(SystemRandomness),
        )
        .with_public(certificates)
    }

    /// Look until nothing is waited for, with the pauses of the watch.
    pub fn settle(&self, watch: &mut DomainWatch) -> Vec<Change> {
        let mut changes = Vec::new();
        for _ in 0..500 {
            changes.extend(watch.look());
            if watch.rest() == ASK_AGAIN {
                return changes;
            }
            self.domain.clock.advance(watch.rest());
        }
        panic!("it never ends");
    }

    /// The same, and go on until every service was surely told of its new certificate (DLV-6.6).
    pub fn settle_and_tell(&self, watch: &mut DomainWatch) -> Vec<Change> {
        let changes = self.settle(watch);
        self.domain.clock.advance(Duration::from_secs(6 * 60));
        self.settle(watch);
        changes
    }

    pub fn chain(&self, owner: &str) -> Option<String> {
        self.domain.updater.chain(owner)
    }

    pub fn validity(&self, owner: &str) -> Validity {
        let task = TaskIdentifier::draw(&SystemRandomness).expect("a task");
        let secret = Secret::InPlace {
            address: "ornis.example.com".to_owned(),
        };
        let module = owner.to_owned();
        let asked = ask_for(
            self.domain.updater.as_ref(),
            task,
            &Operation::WriteSecret { module, secret },
        );
        asked.expect("an answer").certificate.expect("a certificate").into()
    }

    pub fn has_all(&self) -> bool {
        SERVICES.iter().all(|(owner, _)| self.chain(owner).is_some())
    }

    /// How many orders the authority was asked.
    pub fn orders_asked(&self) -> usize {
        let calls = self.authority.take_calls();
        calls.iter().filter(|call| call.starts_with("order ")).count()
    }

    /// Every file of the installation that `ornis` can read or writes.
    pub fn files(&self) -> String {
        let read = |disk: &SimulatedDisk| -> String {
            let files = disk.files().expect("readable").into_iter();
            files
                .map(|(name, _)| {
                    String::from_utf8_lossy(&disk.read(&name).expect("readable").expect("a file")).into_owned()
                })
                .collect()
        };
        read(&self.state) + &read(&self.secrets)
    }
}

pub fn renewed(changes: &[Change]) -> Vec<&Renewed> {
    let mut renewed = Vec::new();
    for change in changes {
        if let Change::Renewed(service) = change {
            renewed.push(service);
        }
    }
    renewed
}

pub fn found(changes: &[Change]) -> Vec<&Cause> {
    let mut found = Vec::new();
    for change in changes {
        if let Change::Found(cause) = change {
            found.push(cause);
        }
    }
    found
}

/// How a certificate is made, instead of by the authority, from its name and the request.
type Forge = Box<dyn Fn(&str, &str) -> String + Send + Sync>;

/// The authority of the tests, which refuses a name or gives another certificate than the one that was asked.
pub struct Altered {
    pub inner: Arc<SimulatedAuthority>,
    pub refused: Option<&'static str>,
    pub forge: Option<Forge>,
    asked: Mutex<BTreeMap<String, (String, String)>>,
}

impl Altered {
    pub fn new(inner: &Arc<SimulatedAuthority>) -> Self {
        Self {
            inner: inner.clone(),
            refused: None,
            forge: None,
            asked: Mutex::default(),
        }
    }
}

impl AcmeAuthority for Altered {
    fn terms(&self) -> Result<Option<String>, AcmeError> {
        self.inner.terms()
    }

    fn register(&self, known: Option<&Account>) -> Result<Account, AcmeError> {
        self.inner.register(known)
    }

    fn order(&self, account: &Account, name: &str, replaces: Option<&str>) -> Result<String, AcmeError> {
        if self.refused == Some(name) {
            return Err(AcmeError::Refused);
        }
        let order = self.inner.order(account, name, replaces)?;
        locked(&self.asked).insert(order.clone(), (name.to_owned(), String::new()));
        Ok(order)
    }

    fn look(&self, account: &Account, order: &str) -> Result<OrderStep, AcmeError> {
        self.inner.look(account, order)
    }

    fn answer(&self, account: &Account, order: &str) -> Result<(), AcmeError> {
        self.inner.answer(account, order)
    }

    fn finalize(&self, account: &Account, order: &str, request: &str) -> Result<(), AcmeError> {
        locked(&self.asked).get_mut(order).expect("an order").1 = request.to_owned();
        self.inner.finalize(account, order, request)
    }

    fn certificate(&self, account: &Account, order: &str) -> Result<String, AcmeError> {
        let given = self.inner.certificate(account, order)?;
        let (name, request) = locked(&self.asked).get(order).expect("an order").clone();
        Ok(self.forge.as_ref().map_or(given, |forge| forge(&name, &request)))
    }

    fn window(&self, certificate: &str) -> Result<Option<Window>, AcmeError> {
        self.inner.window(certificate)
    }
}
