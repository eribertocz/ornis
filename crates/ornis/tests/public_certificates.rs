//! The orders of the certificates of a public authority, from the first one to each service (NET-3.1, NET-3.2, NET-3.7,
//! NET-3.9).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-certificates/tests/support/mod.rs"]
mod company;
#[path = "support/domain.rs"]
mod domain;
#[path = "support/public.rs"]
mod public;

use company::Authority;
use domain::{address, locked};
use ornis::domain::{KeptAccount, Terms};
use ornis::network::{Change, Look};
use ornis_acme::{AcmeError, SimulatedAuthority, SimulatedFault};
use ornis_catalog::{Catalogs, Language};
use ornis_certificates::KnownRoots;
use ornis_clock::{FixedZone, Zone};
use ornis_durable::{Fault, MemoryLog, SimulatedDisk};
use ornis_notices::Cause;
use ornis_random::SystemRandomness;
use ornis_record::{Actor, Record};
use ornis_task::{Assistant, Assistants, Engine, Parameters, Waiting};
use public::{Altered, DAY, Dns, HOUR, SERVICES, World, directory, found, renewed};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FIRST: &str = "data.ornis.example.com";

fn errors(world: &World) -> Vec<(String, String)> {
    let zone = Zone::named("America/Bogota").expect("a zone");
    let errors = world.shown.errors(&address(), &zone).into_iter();
    let catalogs = Catalogs::read().expect("the catalogs");
    let catalog = catalogs.of(Language::ENGLISH).expect("a catalog");
    errors
        .map(|(name, error)| {
            let text = catalog.render_error(&error);
            (
                name,
                format!("{} | {} {}", text.code.unwrap_or_default(), text.happened, text.next),
            )
        })
        .collect()
}

#[test]
fn net_3_1_net_3_2_every_service_gets_a_certificate_of_its_own_name_and_the_domain_is_left_as_it_was() {
    let world = World::new("first");
    let changes = world.settle(&mut world.watch());
    assert!(world.has_all());
    let owners: Vec<_> = renewed(&changes)
        .into_iter()
        .map(|renewed| renewed.owner.as_str())
        .collect();
    assert_eq!(owners.len(), 3);
    assert!(found(&changes).is_empty(), "{changes:?}");
    assert_eq!(world.helper.records(), []);
    let calls = world.authority.take_calls();
    let mut orders: Vec<_> = calls.iter().filter_map(|call| call.strip_prefix("order ")).collect();
    orders.sort_unstable();
    let mut names = SERVICES.map(|(_, name)| name);
    names.sort_unstable();
    assert_eq!(orders, names, "one order for each name");
    // Nothing more is asked while they serve.
    world.helper.kinds();
    let _later = world.settle(&mut world.watch());
    world.domain.clock.advance(HOUR);
    let _later = world.settle(&mut world.watch());
    assert_eq!(world.orders_asked(), 0);
}

#[test]
fn arc_1_2_the_root_of_the_authority_is_brought_by_ornis_before_the_updater_decides() {
    let world = World::new("brought");
    // The updater, which only looks at what the store has, trusts nobody yet.
    let store = locked(&world.domain.updater.roots).clone();
    assert_eq!(format!("{store:?}"), format!("{:?}", KnownRoots::default()));
    world.settle(&mut world.watch());
    assert!(world.has_all(), "{:?}", errors(&world));
}

#[test]
fn net_3_3_with_a_public_authority_a_name_is_proved_only_in_the_dns_and_port_80_stays_closed() {
    let world = World::new("closed");
    let mut watch = world.watch();
    world.helper.set_dns(Dns::Hides);
    watch.look();
    // The order goes on, and its proof is a record and nothing that this computer serves.
    assert_eq!(world.helper.records().len(), 1);
    let operations = world.domain.updater.operations();
    let prepared: Vec<_> = operations
        .iter()
        .filter(|operation| operation["kind"] == "prepare-address")
        .collect();
    assert_eq!(prepared.len(), 1, "{prepared:?}");
    assert_eq!(prepared[0]["ports"], json!([443, 8443, 9443, 10443, 7443]));
    assert_eq!(
        (&prepared[0]["root"], &prepared[0]["exposed"]),
        (&json!(null), &json!(false))
    );
}

#[test]
fn net_3_9_1_without_an_accepted_account_or_a_permission_the_authority_is_asked_for_nothing() {
    let world = World::without_account("bare");
    world.settle(&mut world.watch());
    assert_eq!(world.authority.take_calls(), Vec::<String>::new());
    assert!(errors(&world).iter().all(|(_, error)| error.contains("new terms")));
    world.accept();
    world.settle(&mut world.watch());
    assert_eq!(world.orders_asked(), 0);
    assert!(errors(&world)[0].1.starts_with("ORN_NET_DNS_NOT_UPDATED"));
    world.helper.permit();
    world.domain.clock.advance(HOUR);
    world.settle(&mut world.watch());
    assert!(world.has_all());
}

#[test]
fn net_3_7_2_a_dns_server_that_refuses_is_silent_or_hides_the_record_tells_the_authority_nothing() {
    for (dns, text) in [
        (Dns::Refuses, "did not accept the change"),
        (Dns::IsSilent, "does not appear in your domain"),
        (Dns::Hides, "does not appear in your domain"),
    ] {
        let world = World::new("dns");
        world.helper.set_dns(dns);
        let mut watch = world.watch();
        let begun = world.now();
        while errors(&world).is_empty() {
            watch.look();
            world.domain.clock.advance(watch.rest().min(Duration::from_secs(5)));
        }
        let lasted = world.now().duration_since(begun).expect("later");
        assert!(lasted <= Duration::from_secs(125), "{dns:?}: {lasted:?}");
        assert!(errors(&world)[0].1.starts_with("ORN_NET_DNS_NOT_UPDATED"), "{dns:?}");
        assert!(errors(&world)[0].1.contains(text), "{dns:?}: {:?}", errors(&world));
        world.settle(&mut watch);
        let calls = world.authority.take_calls();
        assert!(!calls.contains(&"answer".to_owned()), "{dns:?}: {calls:?}");
        // The order is still alive: the next attempt goes on with it, and with no other.
        world.helper.set_dns(Dns::Works);
        world.domain.clock.advance(HOUR + Duration::from_secs(600));
        world.settle(&mut world.watch());
        assert!(world.has_all(), "{dns:?}");
        assert_eq!(world.orders_asked(), 0, "{dns:?}");
        assert_eq!(world.helper.records(), [], "{dns:?}");
    }
}

/// Go on after a cut, until every service has its certificate: how many orders were asked in all.
fn end(world: &World, when: &str) -> usize {
    world.state.work_again();
    world.state.make_room();
    world.state.start_again();
    world.authority.set_fault(None);
    world.helper.lose(None);
    world.helper.restart();
    let before = world.orders_asked();
    for _ in 0..4 {
        world.settle(&mut world.watch());
        world.domain.clock.advance(2 * HOUR);
    }
    assert!(world.has_all(), "{when}");
    assert_eq!(world.helper.records(), [], "{when}");
    before + world.orders_asked()
}

#[test]
fn arc_2_3_net_3_9_3_after_a_cut_at_every_call_to_the_helper_the_same_order_ends_and_no_value_is_left() {
    for call in 0.. {
        assert!(call < 200, "it never ends");
        let world = World::new("cut");
        world.helper.lose(Some(call));
        world.settle(&mut world.watch());
        let is_reached = world.helper.kinds().len() > call;
        assert_eq!(end(&world, &format!("call {call} of the helper")), 3, "call {call}");
        if !is_reached {
            break;
        }
    }
}

#[test]
fn arc_2_3_net_3_9_3_a_program_that_starts_again_at_every_look_ends_the_same_orders() {
    let world = World::new("restarts");
    for _ in 0..40 {
        world.helper.restart();
        world.watch().look();
        world.domain.clock.advance(Duration::from_secs(5));
    }
    assert!(world.has_all());
    assert_eq!(world.orders_asked(), 3);
    assert_eq!(world.helper.records(), []);
}

#[test]
fn arc_4_4_net_3_9_3_an_answer_of_the_authority_that_is_lost_asks_for_at_most_one_order_more() {
    for call in 0..40 {
        let world = World::new("lost");
        world.authority.set_fault(Some(SimulatedFault::Lost(call)));
        world.settle(&mut world.watch());
        let asked = end(&world, &format!("answer {call} of the authority"));
        assert!((3..=4).contains(&asked), "answer {call}: {asked} orders");
    }
}

#[test]
fn arc_4_4_prc_7_13_a_state_folder_that_fails_at_every_write_loses_no_order() {
    for fault in [
        Fault::Fail,
        Fault::FillAfter(0),
        Fault::RefuseAfter(3),
        Fault::CutAfter(0),
        Fault::CutAfter(40),
    ] {
        for call in 0.. {
            assert!(call < 400, "it never ends");
            let world = World::new("disk");
            let before = world.state.calls();
            world.state.fault_at(call, fault);
            world.settle(&mut world.watch());
            let is_reached = world.state.calls() - before > call;
            let when = format!("{fault:?} at {call}");
            let asked = end(&world, &when);
            // Only the order whose address was not written can be asked again.
            assert!((3..=4).contains(&asked), "{when}: {asked} orders");
            if !is_reached {
                break;
            }
        }
    }
}

#[test]
fn net_3_9_4_a_failure_waits_1_hour_and_then_twice_as_long_at_most_a_day() {
    let world = World::new("backoff");
    world
        .authority
        .set_fault(Some(SimulatedFault::Every(AcmeError::Unreachable)));
    let mut watch = world.watch();
    watch.look();
    world.authority.take_calls();
    for hours in [1, 2, 4, 8, 16, 24, 24] {
        world.domain.clock.advance(HOUR * hours - Duration::from_secs(1));
        watch.look();
        assert_eq!(
            world.authority.take_calls(),
            Vec::<String>::new(),
            "before {hours} hours"
        );
        world.domain.clock.advance(Duration::from_secs(1));
        watch.look();
        assert!(!world.authority.take_calls().is_empty(), "after {hours} hours");
    }
    let (name, error) = &errors(&world)[0];
    assert!(SERVICES.iter().any(|(_, service)| service == name));
    assert!(error.starts_with("ORN_NET_ACME_UNREACHABLE"), "{error}");
}

#[test]
fn net_3_9_4_try_again_asks_at_once_and_at_most_3_times_in_an_hour() {
    let world = World::new("again");
    world
        .authority
        .set_fault(Some(SimulatedFault::Every(AcmeError::Unreachable)));
    let mut watch = world.watch();
    watch.look();
    for number in 0..5 {
        world.authority.take_calls();
        let is_taken = world.shown.try_again(world.now(), None);
        assert_eq!(is_taken, number < 3, "{number}");
        watch.look();
        assert_eq!(!world.authority.take_calls().is_empty(), is_taken, "{number}");
        world.domain.clock.advance(Duration::from_secs(60));
    }
    world.domain.clock.advance(HOUR);
    assert!(world.shown.try_again(world.now(), None));
}

#[test]
fn net_3_9_4_nothing_is_asked_before_the_instant_that_the_authority_says_whoever_asks() {
    let world = World::new("limit");
    let until = world.now() + 30 * HOUR;
    world
        .authority
        .set_fault(Some(SimulatedFault::Every(AcmeError::Limit(until))));
    let mut watch = world.watch();
    watch.look();
    assert!(
        errors(&world)[0].1.starts_with("ORN_NET_ACME_LIMIT"),
        "{:?}",
        errors(&world)
    );
    world.authority.set_fault(None);
    world.authority.take_calls();
    assert!(world.shown.try_again(world.now(), None));
    watch.look();
    // Neither after a new start.
    world.domain.clock.advance(29 * HOUR);
    world.settle(&mut world.watch());
    assert_eq!(world.authority.take_calls(), Vec::<String>::new());
    world.domain.clock.advance(HOUR);
    world.settle(&mut watch);
    assert!(world.has_all());
}

#[test]
fn net_3_7_3_a_service_that_is_uninstalled_during_its_order_leaves_no_value() {
    let world = World::new("gone");
    world.helper.set_dns(Dns::Hides);
    let mut watch = world.watch();
    watch.look();
    assert_eq!(world.helper.records().len(), 1);
    world.helper.set_dns(Dns::Works);
    let names: Vec<_> = world.helper.records().into_iter().map(|(name, _)| name).collect();
    let owner = SERVICES
        .iter()
        .find(|(_, name)| names[0] == *name)
        .expect("a service")
        .0;
    world.domain.uninstall(owner);
    world.settle(&mut watch);
    assert_eq!(world.helper.records(), []);
    assert_eq!(world.chain(owner), None);
}

#[test]
fn net_3_9_1_new_terms_wait_for_a_person_with_a_notice_and_the_certificates_in_use_stay() {
    let world = World::new("terms");
    let mut watch = world.watch();
    world.settle(&mut watch);
    let chains: Vec<_> = SERVICES.iter().map(|(owner, _)| world.chain(owner)).collect();
    world.authority.set_terms(Some("https://authority.example/terms/2"));
    world.domain.clock.advance(61 * DAY);
    world.authority.take_calls();
    let changes = world.settle(&mut watch);
    assert!(found(&changes).contains(&&Cause::CertificateTerms), "{changes:?}");
    assert_eq!(world.orders_asked(), 0);
    assert!(
        errors(&world)[0].1.starts_with("ORN_NET_ACME_REFUSED"),
        "{:?}",
        errors(&world)
    );
    assert_eq!(
        chains,
        SERVICES.iter().map(|(owner, _)| world.chain(owner)).collect::<Vec<_>>()
    );
    world.accept();
    let changes = world.settle(&mut watch);
    assert!(
        changes.contains(&Change::Solved(Cause::CertificateTerms)),
        "{changes:?}"
    );
    assert_eq!(renewed(&changes).len(), 3);
    assert!(errors(&world).is_empty());
}

#[test]
fn net_3_9_1_case_6m_an_authority_that_forgets_the_account_waits_for_a_person_and_the_account_keeps_its_key() {
    let world = World::new("forgotten");
    let mut watch = world.watch();
    world.settle_and_tell(&mut watch);
    world.domain.clock.advance(61 * DAY);
    // Its directory answers as before, and an order says that the account does not exist.
    world.authority.forget_accounts();
    for hour in 0..5 {
        let changes = world.settle(&mut watch);
        assert!(
            hour > 0 || found(&changes).contains(&&Cause::CertificateTerms),
            "{changes:?}"
        );
        // The notice does not close while nobody accepted the terms again.
        let solved = Change::Solved(Cause::CertificateTerms);
        assert!(!changes.contains(&solved), "hour {hour}: {changes:?}");
        world.domain.clock.advance(HOUR + Duration::from_secs(1));
    }
    let kept = || KeptAccount::read(&world.secrets, &directory()).expect("readable");
    let key = kept().expect("an account").account().key;
    let zone = Arc::new(FixedZone(Zone::named("UTC").expect("a zone")));
    let terms = Terms {
        authority: world.authority.clone(),
        directory: directory(),
        address: Some(address()),
        secrets: Arc::new(world.secrets.clone()),
        clock: Arc::new(world.domain.clock.clone()),
        zone,
    };
    world.domain.clock.advance(Duration::from_secs(1));
    let today = terms.of_today().expect("the terms");
    accept(&terms, today);
    assert_eq!(kept().expect("an account").account().key, key);
    assert_eq!(renewed(&world.settle(&mut watch)).len(), 3);
}

/// The task with which an administrator accepts `today`.
fn accept(terms: &Terms, today: Option<String>) {
    struct Nobody;
    impl Assistants for Nobody {
        fn build(&self, _: &str, _: &Parameters) -> Option<Assistant> {
            None
        }
    }
    let disk = Arc::new(SimulatedDisk::new());
    let (record, _) = Record::open(disk.clone()).expect("a record");
    let engine = Engine {
        disk,
        clock: terms.clock.clone(),
        randomness: Arc::new(SystemRandomness),
        log: Arc::new(MemoryLog::default()),
        record: Arc::new(Mutex::new(record)),
        waiting: Waiting::default(),
    };
    let assistant = terms.assistant(today, Actor::ORNIS);
    engine.run(&Nobody, &assistant, Actor::ORNIS).expect("accepted");
}

#[test]
fn net_3_9_a_name_that_is_refused_says_which_and_the_others_go_on() {
    let world = World::new("picky");
    let mut authority = Altered::new(&world.authority);
    authority.refused = Some(FIRST);
    world.settle(&mut world.watch_with(Arc::new(authority)));
    let errors = errors(&world);
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0].1.starts_with("ORN_NET_ACME_REFUSED") && errors[0].1.contains(FIRST),
        "{errors:?}"
    );
    assert!(world.chain("ceyx").is_some() && world.chain("accipiter").is_none());
}

#[test]
fn net_3_9_2_a_certificate_that_is_not_of_the_request_is_refused_and_the_one_in_use_stays() {
    let other = |world: &World| SimulatedAuthority::new(Arc::new(world.domain.clock.clone()), |_| Vec::new());
    for (case, text) in [
        ("key", "not the one of this certificate"),
        ("name", "does not include the address"),
        ("root", "prove who issued it"),
        ("ended", "valid only from"),
        ("garbage", "cannot be read"),
    ] {
        let world = World::new("forged");
        world.settle_and_tell(&mut world.watch());
        let before: Vec<_> = SERVICES.iter().map(|(owner, _)| world.chain(owner)).collect();
        world.domain.clock.advance(61 * DAY);
        let (signer, stranger) = (world.authority.clone(), other(&world).expect("an authority"));
        if case == "ended" {
            // It begins an hour before now.
            signer.set_lifetime(Duration::from_secs(60));
        }
        let mut authority = Altered::new(&world.authority);
        authority.forge = Some(Box::new(move |name, request| {
            let another = Authority::root("x").leaf(&[name]).0;
            let signed = match case {
                "key" => Some(of_another_key(&signer, name)),
                "name" => signer.sign("other.example.com", request),
                "root" => stranger.sign(name, request),
                "ended" => signer.sign(name, request),
                _ => Some(another.replace("CERTIFICATE", "NOTHING")),
            };
            signed.expect("a certificate")
        }));
        let changes = world.settle(&mut world.watch_with(Arc::new(authority)));
        assert!(renewed(&changes).is_empty(), "{case}");
        let after: Vec<_> = SERVICES.iter().map(|(owner, _)| world.chain(owner)).collect();
        assert_eq!(before, after, "{case}");
        let errors = errors(&world);
        assert_eq!(errors.len(), 3, "{case}");
        assert!(
            errors[0].1.starts_with("ORN_NET_CERTIFICATE_INVALID"),
            "{case}: {errors:?}"
        );
        assert!(errors[0].1.contains(text), "{case}: {errors:?}");
        assert_eq!(world.helper.records(), [], "{case}");
    }
}

/// A certificate for `name` whose key nobody asked for.
fn of_another_key(signer: &SimulatedAuthority, name: &str) -> String {
    let key = rcgen::KeyPair::generate().expect("a key");
    let params = rcgen::CertificateParams::new(vec![name.to_owned()]).expect("a name");
    let request = params.serialize_request(&key).expect("a request").pem().expect("PEM");
    signer.sign(name, &request).expect("a certificate")
}
