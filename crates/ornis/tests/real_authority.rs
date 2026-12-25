//! The certificates of an installation from Pebble, a real ACME authority: the first ones, and their renewal in the window
//! that it gives (NET-3.9, NET-3.10; `tests/acme/`). It runs in a computer of its own, only on Linux x86-64 and with the
//! rights of an administrator: `just acme`. The records of the domain are written in BIND 9 by the tests of
//! `ornis-issuing-helper`; here the helper is one in memory and Pebble takes every name as proved.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../../tests/network/computers.rs"]
mod computers;
#[path = "support/domain.rs"]
mod domain;
#[path = "../../../tests/acme/programs.rs"]
mod programs;
#[path = "support/public.rs"]
mod public;

use domain::address;
use ornis::domain::{Acceptance, DomainWatch, KeptAccount, Orders};
use ornis::network::Look;
use ornis_acme::{AcmeAuthority, AcmeClient};
use ornis_clock::{Clock, SystemClock, Zone};
use ornis_record::Actor;
use ornis_schedule::ASK_AGAIN;
use programs::Pebble;
use public::{DAY, SERVICES, World, found, renewed};
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject;
use std::sync::Arc;
use std::time::Duration;

/// How many days in a row every certificate is renewed: what goes wrong only now and then is seen here.
const ROUNDS: u32 = 20;

/// Look until nothing is waited for: how many services have a new certificate. Nothing may fail meanwhile.
fn settle(world: &World, watch: &mut DomainWatch, pebble: &Pebble) -> usize {
    let mut given = 0;
    for _ in 0..300 {
        let changes = watch.look();
        given += renewed(&changes).len();
        let errors = world.shown.errors(&address(), &Zone::named("UTC").expect("a zone"));
        let is_well = errors.is_empty() && found(&changes).is_empty();
        assert!(is_well, "{errors:?} {changes:?}\n{}", pebble.running.said());
        if watch.rest() == ASK_AGAIN {
            return given;
        }
        // Pebble works in the time of this computer, and the installation in that of the test.
        std::thread::sleep(Duration::from_millis(200));
        world.domain.clock.advance(Duration::from_secs(1));
    }
    given
}

#[test]
#[ignore = "needs Pebble and the rights of an administrator: just acme"]
fn real_program_net_3_9_net_3_10_pebble_gives_every_certificate_and_renews_it_in_its_window() {
    let test = "real_program_net_3_9_net_3_10_pebble_gives_every_certificate_and_renews_it_in_its_window";
    let Some(_computers) = computers::alone(test) else {
        return;
    };
    let pebble = programs::pebble(&programs::folder("renewal"), None);
    let world = World::without_account("pebble");
    // A minute later: Pebble gives certificates that begin at the moment when it makes them.
    world
        .domain
        .clock
        .move_system_clock(SystemClock.now() + Duration::from_secs(60));
    let root = pebble.root();
    world
        .domain
        .trust(&CertificateDer::from_pem_slice(root.as_bytes()).expect("a root"));
    world.helper.permit();

    let clock = Arc::new(world.domain.clock.clone());
    let client = Arc::new(AcmeClient::new(programs::directory(), Arc::new(pebble.way()), clock));
    let account = client.register(None).expect("an account");
    let acceptance = Acceptance {
        terms: client.terms().expect("the terms"),
        by: Actor::ORNIS,
        at: world.now(),
    };
    let kept = KeptAccount::new(&programs::directory(), account, acceptance);
    kept.keep(&world.secrets).expect("kept");

    let mut watch = world.watch_at(programs::directory(), client);
    let given = settle(&world, &mut watch, &pebble);
    assert_eq!(given, SERVICES.len());
    assert!(world.has_all());
    let first = SERVICES.map(|(owner, _)| world.chain(owner));

    // They have a window, inside their life. Pebble does not know a certificate again when the DER of its serial number begins
    // with a zero, 1 in 256 of its own: that one has no window, and its order is made without saying what it replaces.
    settle(&world, &mut watch, &pebble);
    let orders = Orders::read(&world.state).expect("the orders");
    let renewals = SERVICES.map(|(_, name)| orders.of(name).renewal.expect("a renewal"));
    assert!(renewals.iter().any(|renewal| renewal.window.is_some()), "{renewals:?}");
    let last = renewals.iter().map(|renewal| renewal.at).max().expect("an instant");
    let wait = last.duration_since(world.now()).expect("later");
    world.domain.clock.advance(wait + Duration::from_secs(60));
    assert_eq!(settle(&world, &mut watch, &pebble), SERVICES.len());
    for ((owner, _), first) in SERVICES.into_iter().zip(first) {
        assert_ne!(world.chain(owner), first, "{owner} has a new one");
    }
    // Pebble gives certificates by the time of this computer: here their windows are past, and each day has its renewal.
    let mut given = 0;
    for _ in 0..ROUNDS {
        world.domain.clock.advance(DAY + Duration::from_secs(60));
        given += settle(&world, &mut watch, &pebble);
    }
    assert!(given > SERVICES.len() * (ROUNDS as usize - 5), "{given}");
    assert!(world.helper.records().is_empty());
}
