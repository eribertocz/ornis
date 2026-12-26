//! The tasks of an own domain: the permission to write in it and the terms of the authority, cut and failed at every
//! step; and the files that both leave (NET-3.8, NET-3.9, PRC-7.13).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/domain.rs"]
mod domain;
#[path = "support/public.rs"]
mod public;
#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;

use domain::{address, locked};
use ornis::domain::{
    DomainPermission, KeptAccount, ORDERS_FILE, Orders, PERMISSION_TASK, TERMS_TASK, Terms, delegations,
};
use ornis::network::issuing_call::Permission;
use ornis_acme::{AcmeAuthority, AcmeError, SimulatedFault};
use ornis_catalog::{Catalogs, Language};
use ornis_clock::{FixedZone, Zone};
use ornis_durable::{Disk, Fault, FileName, MemoryLog, SimulatedDisk};
use ornis_module::own_secret::ACME_ACCOUNT;
use ornis_random::SystemRandomness;
use ornis_record::{Action, Actor, Outcome, Record, TargetMember};
use ornis_task::{Assistant, Assistants, Engine, Failure, Parameters, TaskError, Waiting};
use public::{Dns, World, directory};
use serde_json::Value;
use std::sync::{Arc, Mutex};

/// The key of the tests, in base64.
const KEY: &str = "YW4gaW52ZW50ZWQga2V5IG9mIHRoaXMgdGVzdCE=";
const FIRST_TERMS: &str = "https://authority.example/terms/1";

struct Tasks {
    world: World,
    disk: SimulatedDisk,
    log: MemoryLog,
}

struct Own(DomainPermission, Terms);

impl Assistants for Own {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        match identifier {
            PERMISSION_TASK => self.0.again(parameters),
            TERMS_TASK => self.1.again(parameters),
            _ => None,
        }
    }
}

fn administrator() -> Actor {
    Actor::Person {
        issuer: "https://id.example.com".to_owned(),
        subject: "ana".to_owned(),
    }
}

fn permission(zone: &str) -> Permission {
    Permission {
        server: "192.0.2.53:53".to_owned(),
        zone: zone.to_owned(),
        address: "ornis.example.com".to_owned(),
        key_name: "ornis-key".to_owned(),
        algorithm: "hmac-sha256".to_owned(),
        key: KEY.to_owned().into(),
    }
}

impl Tasks {
    fn new(test: &str) -> Self {
        Self {
            world: World::without_account(test),
            disk: SimulatedDisk::new(),
            log: MemoryLog::default(),
        }
    }

    fn own(&self) -> Own {
        let zone = Arc::new(FixedZone(Zone::named("America/Bogota").expect("a zone")));
        let permission = DomainPermission {
            issuing: self.world.helper.clone(),
            zone: zone.clone(),
        };
        let terms = Terms {
            authority: self.world.authority.clone(),
            directory: directory(),
            address: Some(address()),
            secrets: Arc::new(self.world.secrets.clone()),
            clock: Arc::new(self.world.domain.clock.clone()),
            zone,
        };
        Own(permission, terms)
    }

    fn engine(&self) -> Engine {
        let (record, _) = Record::open(Arc::new(self.disk.clone())).expect("a record");
        Engine {
            disk: Arc::new(self.disk.clone()),
            clock: Arc::new(self.world.domain.clock.clone()),
            randomness: Arc::new(SystemRandomness),
            log: Arc::new(self.log.clone()),
            record: Arc::new(Mutex::new(record)),
            waiting: Waiting::default(),
        }
    }

    fn permit(&self, zone: &str) -> Result<(), TaskError> {
        let own = self.own();
        let assistant = own.0.assistant(permission(zone));
        self.engine().run(&own, &assistant, administrator()).map(drop)
    }

    fn accept(&self, terms: &str) -> Result<(), TaskError> {
        let own = self.own();
        let assistant = own.1.assistant(Some(terms.to_owned()), administrator());
        self.engine().run(&own, &assistant, administrator()).map(drop)
    }

    fn zone(&self) -> Option<String> {
        let there = self.world.helper.permission()?;
        Some(there["zone"].as_str().expect("a zone").to_owned())
    }

    fn account(&self) -> Option<KeptAccount> {
        KeptAccount::read(&self.world.secrets, &directory()).expect("readable")
    }

    /// How the tasks `action` ended, and what each was of.
    fn outcomes(&self, action: Action) -> Vec<(Option<Outcome>, String)> {
        let engine = self.engine();
        let entries = locked(&engine.record).read(1, 1_000).expect("readable");
        let of_action = entries.iter().filter(|entry| entry.action.known() == Some(action));
        of_action
            .map(|entry| {
                let target = &entry.target.known;
                let item = target.get(TargetMember::Item).expect("an item").to_owned();
                (target.outcome(), item)
            })
            .collect()
    }

    fn settle(&self) {
        self.disk.work_again();
        self.disk.make_room();
        self.disk.start_again();
        self.world.secrets.work_again();
        self.world.secrets.make_room();
        self.world.secrets.start_again();
        self.world.helper.lose(None);
        self.world.authority.set_fault(None);
        self.engine().recover(&self.own()).expect("settled");
    }

    /// Everything that `ornis` wrote: its files, its log and its record.
    fn written(&self) -> String {
        let read = |name: &FileName| self.disk.read(name).expect("readable").expect("a file");
        let files = self.disk.files().expect("readable").into_iter();
        let files: String = files
            .map(|(name, _)| String::from_utf8_lossy(&read(&name)).into_owned())
            .collect();
        let log: String = self.log.lines().iter().map(|line| line.written()).collect();
        files + &log + &self.world.files()
    }
}

fn text(error: &TaskError) -> String {
    let (TaskError::Refused(failures), catalogs) = (error, Catalogs::read().expect("the catalogs")) else {
        return format!("{error:?}");
    };
    let english = catalogs.of(Language::ENGLISH).expect("a catalog");
    let texts = failures.iter().map(|failure| match failure {
        Failure::Error(message) => english.render_error(message).line(),
        other => format!("{other:?}"),
    });
    texts.collect()
}

#[test]
fn net_3_8_the_permission_goes_to_the_helper_and_the_key_is_in_no_file_log_or_record_of_ornis() {
    let tasks = Tasks::new("permission");
    tasks.permit("example.com").expect("given");
    assert_eq!(tasks.zone().as_deref(), Some("example.com"));
    let done = (Some(Outcome::Done), "example.com".to_owned());
    assert_eq!(tasks.outcomes(Action::DomainPermission), [done]);
    tasks.accept(FIRST_TERMS).expect("accepted");
    tasks.world.settle(&mut tasks.world.watch());
    assert!(tasks.world.has_all());
    let decoded = "an invented key of this test!";
    let written = tasks.written();
    for secret in [KEY, KEY.trim_end_matches('='), decoded, "ornis-key", "hmac-sha256"] {
        assert!(!written.contains(secret), "{secret}");
    }
    assert!(!format!("{:?}", permission("example.com")).contains(KEY));
}

#[test]
fn net_3_8_a_permission_that_the_server_refuses_changes_nothing_and_says_what_to_do() {
    let tasks = Tasks::new("refused");
    tasks.permit("example.com").expect("given");
    tasks.world.helper.set_dns(Dns::Refuses);
    let refused = tasks.permit("acme.example.net").expect_err("refused");
    assert!(matches!(refused, TaskError::Undone(_)), "{refused:?}");
    assert_eq!(tasks.zone().as_deref(), Some("example.com"));
    let outcomes = tasks.outcomes(Action::DomainPermission);
    assert_eq!(outcomes[1], (Some(Outcome::Undone), "acme.example.net".to_owned()));
    // What cannot be right is said before anything is asked.
    tasks.world.helper.kinds();
    for zone in ["", "not a zone", &vec!["a".repeat(60); 4].join(".")] {
        let refused = tasks.permit(zone).expect_err("refused");
        assert!(
            text(&refused).contains("ORN_NET_DNS_NOT_UPDATED"),
            "{zone}: {}",
            text(&refused)
        );
    }
    assert_eq!(tasks.world.helper.kinds(), Vec::<String>::new());
}

#[test]
fn net_3_7_the_line_of_each_name_is_ready_to_copy_only_when_the_challenge_is_delegated() {
    assert_eq!(delegations(&address(), "example.com"), Some(Vec::new()));
    let lines = delegations(&address(), "acme.example.net").expect("records");
    assert_eq!(lines.len(), 5);
    let line = lines.iter().find(|line| line.contains("data.ornis")).expect("a line");
    assert!(
        line.contains("CNAME") && line.contains("_acme-challenge.data.ornis.example.com"),
        "{line}"
    );
    assert_eq!(delegations(&address(), &vec!["a".repeat(60); 4].join(".")), None);
}

#[test]
fn arc_2_3_arc_4_4_a_permission_cut_or_failed_at_every_step_is_wholly_given_or_wholly_undone() {
    for fault in [
        Fault::Fail,
        Fault::FillAfter(0),
        Fault::RefuseAfter(3),
        Fault::CutAfter(0),
        Fault::CutAfter(40),
    ] {
        for call in 0.. {
            assert!(call < 60, "it never ends");
            let tasks = Tasks::new("permission-faults");
            tasks.permit("example.com").expect("given");
            let before = tasks.disk.calls();
            tasks.disk.fault_at(call, fault);
            let done = tasks.permit("acme.example.net");
            let is_reached = tasks.disk.calls() - before > call;
            tasks.settle();
            let when = format!("{fault:?} at {call}: {done:?}");
            let is_new = tasks.zone().as_deref() == Some("acme.example.net");
            assert!(is_new || tasks.zone().as_deref() == Some("example.com"), "{when}");
            let outcomes = tasks.outcomes(Action::DomainPermission);
            let says_done = outcomes
                .iter()
                .skip(1)
                .any(|(outcome, _)| *outcome != Some(Outcome::Undone));
            assert_eq!(says_done, is_new, "{when}: {outcomes:?}");
            assert!(!tasks.written().contains(KEY), "{when}");
            if !is_reached {
                break;
            }
        }
    }
    // An answer of the helper that is lost.
    for call in 0..4 {
        let tasks = Tasks::new("permission-lost");
        tasks.permit("example.com").expect("given");
        tasks.world.helper.lose(Some(call));
        let done = tasks.permit("acme.example.net");
        tasks.settle();
        let is_new = tasks.zone().as_deref() == Some("acme.example.net");
        assert_eq!(done.is_ok(), is_new, "{call}: {done:?}");
    }
}

#[test]
fn net_3_9_1_the_terms_are_accepted_once_for_each_address_and_the_record_keeps_who_did() {
    let tasks = Tasks::new("terms");
    assert_eq!(tasks.own().1.of_today().ok().flatten().as_deref(), Some(FIRST_TERMS));
    tasks.accept(FIRST_TERMS).expect("accepted");
    let first = tasks.account().expect("an account");
    assert_eq!(
        (first.terms(), first.accepted()),
        (Some(FIRST_TERMS), tasks.world.now())
    );
    // Those that a person did not read are not accepted.
    let second = "https://authority.example/terms/2";
    tasks.world.authority.set_terms(Some(second));
    let refused = tasks.accept(FIRST_TERMS).expect_err("refused");
    assert!(text(&refused).contains("new terms"), "{}", text(&refused));
    tasks.accept(second).expect("accepted");
    let account = tasks.account().expect("an account");
    assert_eq!(account.terms(), Some(second));
    assert_eq!(account.account(), first.account(), "the domain may name the account");
    let done = |terms: &str| (Some(Outcome::Done), terms.to_owned());
    assert_eq!(tasks.outcomes(Action::TermsAccepted), [done(FIRST_TERMS), done(second)]);
    let kept = tasks.world.files();
    assert!(kept.contains("\"subject\":\"ana\""), "who accepted them");
    assert!(!kept.contains('@'), "no mail address");
    let key = account.account().key;
    let secret = key.lines().nth(1).expect("a line");
    let read = |name: &FileName| tasks.disk.read(name).expect("readable").expect("a file");
    for (name, _) in tasks.disk.files().expect("readable") {
        assert!(
            !String::from_utf8_lossy(&read(&name)).contains(secret),
            "{}",
            name.as_str()
        );
    }
}

#[test]
fn arc_2_3_arc_4_4_terms_cut_or_failed_at_every_step_are_wholly_accepted_or_wholly_not() {
    let second = "https://authority.example/terms/2";
    for (of_secrets, fault) in [
        (false, Fault::Fail),
        (false, Fault::FillAfter(0)),
        (false, Fault::CutAfter(0)),
        (false, Fault::CutAfter(40)),
        (true, Fault::Fail),
        (true, Fault::FillAfter(0)),
        (true, Fault::CutAfter(0)),
        (true, Fault::CutAfter(40)),
    ] {
        for call in 0.. {
            assert!(call < 60, "it never ends");
            let tasks = Tasks::new("terms-faults");
            tasks.accept(FIRST_TERMS).expect("accepted");
            tasks.world.authority.set_terms(Some(second));
            let disk = if of_secrets { &tasks.world.secrets } else { &tasks.disk };
            let before = disk.calls();
            disk.fault_at(call, fault);
            let done = tasks.accept(second);
            let is_reached = disk.calls() - before > call;
            tasks.settle();
            let when = format!("{fault:?} at {call} ({of_secrets}): {done:?}");
            let account = tasks.account().expect("an account is always there");
            let is_new = account.terms() == Some(second);
            assert!(is_new || account.terms() == Some(FIRST_TERMS), "{when}");
            let outcomes = tasks.outcomes(Action::TermsAccepted);
            let says_done = outcomes
                .iter()
                .skip(1)
                .any(|(outcome, _)| *outcome != Some(Outcome::Undone));
            assert_eq!(says_done, is_new, "{when}: {outcomes:?}");
            if !is_reached {
                break;
            }
        }
    }
    for call in 0..3 {
        let tasks = Tasks::new("terms-lost");
        tasks.world.authority.set_fault(Some(SimulatedFault::Lost(call)));
        let done = tasks.accept(FIRST_TERMS);
        tasks.settle();
        assert_eq!(done.is_ok(), tasks.account().is_some(), "{call}: {done:?}");
    }
    let tasks = Tasks::new("terms-refused");
    tasks
        .world
        .authority
        .set_fault(Some(SimulatedFault::Every(AcmeError::Unreachable)));
    let refused = tasks.accept(FIRST_TERMS).expect_err("refused");
    assert!(
        text(&refused).contains("ORN_NET_ACME_UNREACHABLE"),
        "{}",
        text(&refused)
    );
    assert!(tasks.world.authority.terms().is_err());
}

#[test]
fn prc_7_13_arc_2_5_both_files_are_written_as_their_schemas_say() {
    let read = |text: &str| -> Value { serde_json::from_str(text).expect("JSON") };
    let orders = read(include_str!("../contract/orders-1.schema.json"));
    let account = read(include_str!("../contract/acme-account-1.schema.json"));
    let examples = [
        (
            &orders,
            ORDERS_FILE,
            read(include_str!("../contract/examples/orders-1.json")),
        ),
        (
            &account,
            ACME_ACCOUNT,
            read(include_str!("../contract/examples/acme-account-1.json")),
        ),
    ];
    // Each example is read, and written again as it is.
    for (schema, file, example) in examples {
        assert!(schema::is_valid(schema, &example), "{file}");
        let disk = SimulatedDisk::new();
        let name = FileName::new(file).expect("a name");
        ornis_durable::replace(&disk, &name, example.to_string().as_bytes()).expect("written");
        if file == ORDERS_FILE {
            Orders::read(&disk).expect("the orders").keep(&disk).expect("kept");
        } else {
            let kept = KeptAccount::read(&disk, &directory())
                .expect("readable")
                .expect("an account");
            kept.keep(&disk).expect("kept");
        }
        let written: Value =
            serde_json::from_slice(&disk.read(&name).expect("readable").expect("a file")).expect("JSON");
        assert_eq!(written, example, "{file}");
    }
    let tasks = Tasks::new("schemas");
    tasks.permit("example.com").expect("given");
    tasks.accept(FIRST_TERMS).expect("accepted");
    let mut watch = tasks.world.watch();
    tasks.world.authority.set_fault(Some(SimulatedFault::Lost(3)));
    for _ in 0..20 {
        ornis::network::Look::look(&mut watch);
        let orders_now = tasks
            .world
            .state
            .read(&FileName::new(ORDERS_FILE).expect("a name"))
            .expect("readable");
        let written: Value = serde_json::from_slice(&orders_now.expect("a file")).expect("JSON");
        assert!(schema::is_valid(&orders, &written), "{written}");
    }
    let name = FileName::new(ACME_ACCOUNT).expect("a name");
    let written = tasks.world.secrets.read(&name).expect("readable").expect("a file");
    assert!(schema::is_valid(
        &account,
        &serde_json::from_slice(&written).expect("JSON")
    ));
}
