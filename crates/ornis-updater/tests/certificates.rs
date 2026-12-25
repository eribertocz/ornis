//! The certificates that `ornis` brings (PRC-5.7, NET-3.6, NET-3.9), from one that may have been taken over, and with
//! a failure and a cut at every call.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-certificates/tests/support/mod.rs"]
mod company;
mod support;

use company::{Authority, Requested};
use ornis_certificates::KnownRoots;
use ornis_module::Owner;
use ornis_services::SystemFault;
use serde_json::{Value, json};
use support::{FixedSource, World};

const ADDRESS: &str = "ornis.example.com";
const BOTH: [&str; 2] = [ADDRESS, "*.ornis.example.com"];
/// A second load is another task: each brings back what was there before it.
const OTHER_TASK: &str = "123456789abcdef0123456789abcdef0";
const NAME: &str = "data.ornis.example.com";

const FAULTS: [SystemFault; 4] = [
    SystemFault::Fail,
    SystemFault::FailAfter,
    SystemFault::CutBefore,
    SystemFault::CutAfter,
];

fn write(module: &str, secret: Value) -> Value {
    json!({ "kind": "write-secret", "module": module, "secret": secret })
}

fn loaded((certificate, key): &(String, String)) -> Value {
    let secret = json!({ "kind": "certificate", "address": ADDRESS, "certificate": certificate, "key": key });
    write("ornis", secret)
}

fn of_address(module: &str, kind: &str) -> Value {
    write(module, json!({ "kind": kind, "address": ADDRESS }))
}

fn issued(certificate: &str) -> Value {
    let secret = json!({ "kind": "issued", "address": ADDRESS, "certificate": certificate });
    write("accipiter", secret)
}

/// An installed computer that trusts `root`.
fn world(test: &str, root: &Authority) -> World {
    let mut world = World::installed(test);
    world.roots = KnownRoots::new([root.der.clone()]);
    world
}

fn refused(reason: &str, code: Option<&str>) -> [Value; 3] {
    [json!("refused"), json!(reason), json!(code)]
}

fn told(world: &World, operation: &Value) -> [Value; 3] {
    let answer = world.ask(operation);
    ["outcome", "reason", "code"].map(|name| answer[name].clone())
}

/// The content of the secret `name` of `owner`.
fn content(world: &World, owner: Owner, name: &str) -> Option<String> {
    let place = world.layout().secrets(owner).join(name);
    let bytes = world.ground.secrets().get(&place)?.1.clone();
    Some(String::from_utf8(bytes).expect("text"))
}

const ACCIPITER: Owner = Owner::Module(ornis_findings::Module::Accipiter);

/// The certificate and the key of Accipiter and of the console.
fn pairs(world: &World) -> [(Option<String>, Option<String>); 2] {
    [
        (ACCIPITER, "server.tls.certificate", "server.tls.key"),
        (Owner::Ornis, "console.tls.certificate", "console.tls.key"),
    ]
    .map(|(owner, certificate, key)| (content(world, owner, certificate), content(world, owner, key)))
}

#[test]
fn net_3_6_and_prc_5_7_one_certificate_of_the_company_serves_every_service() {
    let root = Authority::root("Example root");
    let world = world("company", &root);
    let first = root.leaf(&BOTH);
    // Before it is loaded no service has one to take.
    let nothing = told(&world, &of_address("accipiter", "same-certificate"));
    assert_eq!(
        nothing,
        refused("certificate-unreadable", Some("ORN_NET_CERTIFICATE_INVALID"))
    );
    let answer = world.ask(&loaded(&first));
    assert_eq!(
        (&answer["outcome"], &answer["chain"]),
        (&json!("done"), &json!(first.0))
    );
    assert_eq!(
        world.ask(&of_address("accipiter", "same-certificate"))["outcome"],
        "done"
    );
    let pair = (Some(first.0.clone()), Some(first.1.clone()));
    assert_eq!(pairs(&world), [pair.clone(), pair.clone()]);
    // The service trusts the root of the others.
    let secrets = world.ground.secrets();
    let trusts = |(_, bytes): &(Owner, Vec<u8>)| bytes == root.pem.as_bytes();
    assert!(secrets.values().any(trusts));
    // Undone, the one before comes back; undone for another one, nothing changes.
    let undo = |loaded: &str| {
        let secret = json!({ "kind": "previous-certificate", "address": ADDRESS, "loaded": loaded });
        world.ask_in(OTHER_TASK, &write("ornis", secret))["outcome"].clone()
    };
    let second = root.leaf(&BOTH);
    world.ask_in(OTHER_TASK, &loaded(&second));
    let mark = ornis_certificates::fingerprint(&second.0).expect("a certificate");
    assert_eq!(
        (undo("00"), pairs(&world)[1].0.clone()),
        (json!("done"), Some(second.0))
    );
    assert_eq!((undo(&mark), pairs(&world)[1].clone()), (json!("done"), pair.clone()));
    // A new one is checked before it takes the place of the one in use, and what does not serve changes nothing.
    let stranger = Authority::root("Another").leaf(&BOTH);
    let short = root.leaf(&[ADDRESS]);
    let crossed = (first.0.clone(), short.1.clone());
    for (wrong, reason) in [
        (&stranger, "certificate-chain"),
        (&short, "certificate-name-missing"),
        (&crossed, "certificate-other-key"),
    ] {
        let expected = refused(reason, Some("ORN_NET_CERTIFICATE_INVALID"));
        assert_eq!(told(&world, &loaded(wrong)), expected);
    }
    assert_eq!(pairs(&world), [pair.clone(), pair]);
    let there = world.ask(&of_address("accipiter", "in-place"));
    assert_eq!(
        (&there["chain"], &there["certificate"]),
        (&json!(first.0), &answer["certificate"])
    );
}

#[test]
fn prc_5_7_an_ornis_that_was_taken_over_gets_no_key_and_no_other_place() {
    let root = Authority::root("Example root");
    let world = world("company-hostile", &root);
    let pair = root.leaf(&BOTH);
    world.ask(&loaded(&pair));
    let secrets = world.ground.secrets();
    let unknown = refused("unknown", None);
    let mut elsewhere = loaded(&pair);
    elsewhere["module"] = json!("accipiter");
    let mut other = of_address("accipiter", "request");
    other["secret"]["address"] = json!("../../etc");
    for wrong in [
        elsewhere,
        other,
        of_address("ornis", "same-certificate"),
        of_address("ceyx", "request"),
        of_address("menura", "request"),
        of_address("../accipiter", "request"),
        of_address("provider", "in-place"),
    ] {
        // The bundled provider is not in this row, and has a place all the same: nothing is there.
        let found = told(&world, &wrong);
        assert!(found == unknown || wrong["module"] == "provider", "{wrong}: {found:?}");
    }
    assert_eq!(world.ground.secrets(), secrets);
    let request = world.ask(&of_address("accipiter", "request"));
    let key = content(&world, ACCIPITER, "server.tls.key.asked").expect("the key of the request");
    let log: String = world.log.lines().iter().map(|line| line.written()).collect();
    for secret in [&key, &pair.1] {
        let inside = secret.lines().nth(1).expect("a line");
        let answers = [
            request.to_string(),
            world.ask(&of_address("ornis", "in-place")).to_string(),
        ];
        assert!(!answers.concat().contains(inside) && !log.contains(inside));
    }
}

#[test]
fn net_3_9_case_6h_and_prc_5_7_only_the_answer_to_its_own_request_takes_the_place() {
    let root = Authority::root("Example root");
    let world = world("issued", &root);
    let request = || {
        let answer = world.ask(&of_address("accipiter", "request"));
        answer["request"].as_str().expect("a request").to_owned()
    };
    let asked = request();
    assert_eq!(
        Requested::of(&asked),
        Requested::of(&request()),
        "the same until it is answered"
    );
    let of = |root: &Authority, names: &[&str]| root.sign(names, &Requested::of(&asked));
    let code = Some("ORN_NET_CERTIFICATE_INVALID");
    for (wrong, reason) in [
        (root.leaf(&[NAME]).0, "certificate-other-key"),
        (of(&root, &["id.ornis.example.com"]), "certificate-name-missing"),
        (of(&root, &BOTH), "certificate-name-missing"),
        (of(&Authority::root("Another"), &[NAME]), "certificate-chain"),
        ("nothing".to_owned(), "certificate-unreadable"),
    ] {
        assert_eq!(told(&world, &issued(&wrong)), refused(reason, code));
    }
    assert_eq!(world.ask(&of_address("accipiter", "in-place"))["chain"], Value::Null);
    let good = of(&root, &[NAME]);
    let answer = world.ask(&issued(&good));
    assert_eq!((&answer["outcome"], &answer["chain"]), (&json!("done"), &json!(good)));
    assert_eq!(world.ask(&issued(&good))["outcome"], "done", "asked again after a cut");
    assert_eq!(content(&world, ACCIPITER, "server.tls.key.asked"), None);
    assert_ne!(
        Requested::of(&request()),
        Requested::of(&asked),
        "a new key for the next one"
    );
}

#[test]
fn arc_4_4_a_fault_at_every_call_leaves_the_service_with_a_pair_that_works() {
    let root = Authority::root("Example root");
    let (first, second) = (root.leaf(&BOTH), root.leaf(&BOTH));
    for fault in FAULTS {
        for call in 0.. {
            assert!(call < 40, "it never ends");
            let world = world(&format!("certificate-{fault:?}-{call}"), &root);
            assert_eq!(world.ask(&loaded(&first))["outcome"], "done");
            let before = world.power.calls();
            world.power.fault_at(call, fault);
            let answer = world.ask(&loaded(&second));
            let is_reached = world.power.calls() - before > call;
            world.power.start_again();
            // Before any service starts, its two files are a pair, whichever was in use (PRC-5.5).
            world.updater().start(&FixedSource::new()).expect("started");
            let [_, (certificate, key)] = pairs(&world);
            let (certificate, key) = (certificate.expect("a certificate"), key.expect("a key"));
            let both = [&first, &second];
            assert!(
                both.iter().any(|pair| pair.0 == certificate && pair.1 == key),
                "{fault:?} {call}"
            );
            let there = world.ask(&of_address("ornis", "in-place"));
            let chain = there["chain"].as_str().expect("a pair that works");
            assert!(chain == first.0 || chain == second.0, "{fault:?} {call}");
            assert_eq!(world.ask(&loaded(&second))["outcome"], "done");
            if !is_reached {
                assert_eq!(answer["outcome"], "done");
                break;
            }
        }
    }
}
