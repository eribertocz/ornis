//! Who signs persons in to the console (ARC-2.2): one suite, that the bundled provider and that of a company pass, and what only
//! that of a company does (ADM-1.4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restores.rs"]
mod restores;
#[path = "support/signing.rs"]
mod signing;

use ornis::console::{Bundled, Entrance, OfCompany};
use ornis::identity::CompanyAdministrators;
use ornis_access::ProductRole::{Administrator, Auditor, Reader};
use ornis_access::{ConfirmedAction, Mapping};
use ornis_clock::{Clock, ManualClock};
use ornis_configuration::HttpsAddress;
use ornis_console::{Fresh, Look, NotSignedIn, Person, Returned, SignedIn};
use ornis_durable::SimulatedDisk;
use ornis_identity::Attempt;
use ornis_identity::encoding::query_value;
use ornis_identity::exchange::{Answer, AnyProvider, LocalProvider, NoAnswer, Request};
use ornis_random::SystemRandomness;
use restores::{ISSUER, World};
use serde_json::json;
use signing::Provider;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CONSOLE: &str = "https://tejidos-admin.local:7443";
const MINUTE: Duration = Duration::from_secs(60);

/// A way to the provider that counts what renews a session, and that a test may hold.
#[derive(Clone)]
struct Counted(Provider, Arc<AtomicUsize>, Arc<Mutex<()>>);

impl Counted {
    fn new(provider: &Provider) -> Self {
        Self(provider.clone(), Arc::default(), Arc::default())
    }

    fn renewed(&self) -> usize {
        self.1.load(Ordering::SeqCst)
    }
}

impl AnyProvider for Counted {
    fn exchange(
        &self,
        address: &HttpsAddress,
        condition: &(dyn Fn(IpAddr) -> bool + Sync),
        request: &Request,
    ) -> Result<Answer, NoAnswer> {
        drop(self.2.lock().expect("no panic"));
        let renews = String::from_utf8_lossy(&request.body).contains("refresh_token");
        self.1.fetch_add(usize::from(renews), Ordering::SeqCst);
        AnyProvider::exchange(&self.0, address, condition, request)
    }
}

impl LocalProvider for Counted {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        drop(self.2.lock().expect("no panic"));
        LocalProvider::exchange(&self.0, request)
    }
}

/// An entrance with its provider, where `eva` is an administrator.
struct Door {
    /// How much each way to the provider was used.
    ways: (Counted, Counted),
    entrance: Box<dyn Entrance>,
    provider: Provider,
    clock: ManualClock,
    world: World,
}

impl Door {
    fn attempt() -> Attempt {
        Attempt::draw(&SystemRandomness).expect("random")
    }

    /// The return of `subject` from the sign-in of `attempt`.
    fn comes_back(&self, attempt: &Attempt, fresh: Option<&Person>, subject: &str) -> (String, String) {
        let address = self.entrance.begin(attempt, fresh).expect("the provider answers");
        let asks_again = query_value(address.split_once('?').expect("a query").1, "max_age");
        assert_eq!(asks_again.is_some(), fresh.is_some());
        let back = self.provider.sign_in(&address, subject);
        let query = back
            .strip_prefix(&format!("{CONSOLE}/signed-in?"))
            .expect("the console");
        let value = |name| query_value(query, name).expect("a value");
        (value("state"), value("code"))
    }

    fn signs_in(&self, fresh: Option<&Person>, subject: &str) -> Result<SignedIn, NotSignedIn> {
        let attempt = Self::attempt();
        let (state, code) = self.comes_back(&attempt, fresh, subject);
        let returned = Returned {
            state: &state,
            code: &code,
        };
        self.entrance.finish(&attempt, &returned)
    }

    fn enters(&self, subject: &str) -> Person {
        self.signs_in(None, subject).expect("signed in").person
    }

    fn looks(&self, person: &Person) -> Option<Person> {
        self.entrance.look(person, Look::Reading).expect("known")
    }
}

fn bundled(test: &str) -> Door {
    let world = World::new(&format!("entrance-{test}"));
    let clock = world.rotating.computer.clock.clone();
    let provider = Provider::new(ISSUER, ornis_identity::CONSOLE_CLIENT, Arc::new(clock.clone()));
    let people = world.start().people();
    let ways = (Counted::new(&provider), Counted::new(&provider));
    let entrance = Bundled::new(people, Arc::new(ways.0.clone()), CONSOLE, Arc::new(clock.clone()));
    Door {
        ways,
        entrance: Box::new(entrance),
        provider,
        clock,
        world,
    }
}

fn of_company(test: &str) -> Door {
    let world = World::new(&format!("entrance-company-{test}"));
    let clock = world.rotating.computer.clock.clone();
    let provider = Provider::new("https://login.example.com", "the-console", Arc::new(clock.clone()));
    provider.known().claims = [("groups".to_owned(), json!(["admins"]))].into();
    let administrators = CompanyAdministrators::open(Arc::new(SimulatedDisk::new())).expect("opened");
    let mapping = Mapping::new("admins".to_owned())
        .with(Reader, "readers".to_owned())
        .with(Auditor, "auditors".to_owned());
    let ways = (Counted::new(&provider), Counted::new(&provider));
    let entrance = OfCompany::new(
        (
            (Arc::new(ways.0.clone()), Arc::new(ways.1.clone())),
            "https://login.example.com".to_owned(),
        ),
        ("the-console".to_owned(), CONSOLE),
        (mapping, administrators),
        (Arc::new(clock.clone()), Arc::new(clock.clone())),
    );
    Door {
        ways,
        entrance: Box::new(entrance),
        provider,
        clock,
        world,
    }
}

/// What every entrance does.
fn conforms(door: &Door) {
    let eva = door.enters("eva");
    assert_eq!(
        (eva.subject.as_str(), eva.roles.as_slice()),
        ("eva", &[Administrator][..])
    );
    assert_eq!(door.looks(&eva).as_ref(), Some(&eva));
    assert_eq!(door.entrance.look(&eva, Look::Changing), Ok(Some(eva.clone())));
    // Each return is good for its own attempt, and its code for one use.
    let (mine, another) = (Door::attempt(), Door::attempt());
    let (state, code) = door.comes_back(&mine, None, "eva");
    let ends =
        |attempt: &Attempt, state: &str, code: &str| door.entrance.finish(attempt, &Returned { state, code }).err();
    assert_eq!(ends(&another, &state, &code), Some(NotSignedIn::OtherReturn));
    assert_eq!(ends(&mine, "", &code), Some(NotSignedIn::OtherReturn));
    assert_eq!(ends(&mine, &state, &code), None);
    assert_eq!(ends(&mine, &state, &code), Some(NotSignedIn::Refused));
    // A return that is refused asks the provider for nothing more than its token: its document is known.
    let (state, code) = door.comes_back(&mine, None, "eva");
    let read = door.provider.known().read;
    for _ in 0..3 {
        assert_eq!(ends(&another, &state, &code), Some(NotSignedIn::OtherReturn));
    }
    assert_eq!(ends(&mine, &state, "invented"), Some(NotSignedIn::Refused));
    assert_eq!(door.provider.known().read, read);
    // Nor at the next sign-in: such a return makes it doubt of the document once a minute, and it did so just before.
    door.enters("eva");
    assert_eq!(door.provider.known().read, read);
    // The provider goes away between both.
    let (state, code) = door.comes_back(&mine, None, "eva");
    door.provider.known().is_away = true;
    assert_eq!(ends(&mine, &state, &code), Some(NotSignedIn::Unavailable));
    assert!(door.entrance.begin(&mine, None).is_err());
    door.provider.known().is_away = false;
    // A confirmation is of the same person, and of now.
    let asked = door.clock.now();
    let signed_in = door.signs_in(Some(&eva), "eva").expect("signed in");
    let fresh = Fresh {
        sign_in: signed_in.sign_in,
        asked,
    };
    let takes = |person: &Person| {
        door.entrance
            .authorize(ConfirmedAction::RotateKeys, person, &fresh)
            .is_ok()
    };
    assert!(takes(&eva));
    let other = Person {
        subject: "lucia".to_owned(),
        ..eva.clone()
    };
    assert!(!takes(&other));
    door.clock.advance(MINUTE * 30);
    assert!(!takes(&eva), "a sign-in of half an hour ago confirms nothing");
}

#[test]
fn arc_2_2_and_adm_1_3_the_bundled_provider_conforms() {
    conforms(&bundled("conforms"));
}

#[test]
fn arc_2_2_and_idp_7_1_the_provider_of_a_company_conforms() {
    let door = of_company("conforms");
    door.provider.lives(MINUTE * 60);
    conforms(&door);
}

#[test]
fn adm_1_4_case_15_a_session_of_a_company_ends_with_its_token() {
    let door = of_company("ends");
    // As its access token says.
    door.provider.lives(MINUTE * 10);
    let eva = door.enters("eva");
    door.clock.advance(MINUTE * 10 - Duration::from_secs(1));
    assert!(door.looks(&eva).is_some());
    door.clock.advance(Duration::from_secs(1));
    assert!(door.looks(&eva).is_none());
    // As its ID token does, of 5 minutes, when the answer does not say it.
    door.provider.known().lives = None;
    let eva = door.enters("eva");
    door.clock.advance(MINUTE * 5 - Duration::from_secs(1));
    assert!(door.looks(&eva).is_some());
    door.clock.advance(Duration::from_secs(1));
    assert!(door.looks(&eva).is_none());
    assert_eq!(door.provider.known().renewed, 0);
}

#[test]
fn adm_1_4_case_15b_a_session_of_a_company_is_renewed_only_for_the_same_person() {
    let door = of_company("renews");
    door.provider.lives(MINUTE * 5);
    door.provider.known().gives_refresh = true;
    let groups = |groups: &[&str]| {
        door.provider.known().claims.insert("groups".to_owned(), json!(groups));
    };
    // It goes on, with the role read again.
    let eva = door.enters("eva");
    groups(&["readers", "auditors"]);
    door.clock.advance(MINUTE * 4);
    assert_eq!(
        door.looks(&eva).expect("goes on").roles,
        [Administrator],
        "until its token ends"
    );
    door.clock.advance(MINUTE);
    // Several requests of one page at the same time renew it once.
    let seen: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4).map(|_| scope.spawn(|| door.looks(&eva))).collect();
        threads
            .into_iter()
            .map(|thread| thread.join().expect("no panic"))
            .collect()
    });
    for person in seen {
        assert_eq!(person.expect("goes on").roles, [Reader, Auditor]);
    }
    assert_eq!(door.provider.known().renewed, 1);
    for _ in 0..3 {
        door.clock.advance(MINUTE * 5);
        assert!(door.looks(&eva).is_some());
    }
    assert_eq!(door.provider.known().renewed, 4);
    // Another subject, and another issuer.
    for (claim, other) in [("sub", "mallory"), ("iss", "https://evil.example")] {
        let eva = door.enters("eva");
        let before = door.provider.known().claims.insert(claim.to_owned(), json!(other));
        door.clock.advance(MINUTE * 5);
        assert!(door.looks(&eva).is_none(), "{claim}");
        assert!(before.is_none() && door.provider.known().claims.remove(claim).is_some());
        assert!(door.looks(&eva).is_none(), "it is over for good");
    }
    // Without an answer of the provider.
    let eva = door.enters("eva");
    door.provider.known().is_away = true;
    door.clock.advance(MINUTE * 5);
    assert!(door.looks(&eva).is_none());
    door.provider.known().is_away = false;
    assert!(door.looks(&eva).is_none());
}

#[test]
fn acs_3_5_the_clock_of_a_company_may_be_behind() {
    let door = of_company("behind");
    let signed_in = door.signs_in(None, "eva").expect("signed in");
    assert_eq!(signed_in.behind, MINUTE * 5);
}

/// Case 21 of `console.md`: leaving ends the session of the provider, each in its way.
#[test]
fn adm_2_6_case_21_leaving_ends_the_session_of_each_provider() {
    let door = bundled("leaves");
    let eva = door.enters("eva");
    let (provider, subject) = (&door.world.rotating.provider, restores::subject("eva"));
    let passkey = provider.add_passkey(&subject).expect("a passkey");
    assert!(provider.sign_in(&subject, &passkey) && provider.sign_in(&subject, &passkey));
    let before = provider.open(&subject).0;
    // `ornis` ends that one alone, and no other: the browser goes nowhere.
    let ends = |number: usize| {
        let session = Some(format!("session-{number:06}"));
        assert_eq!(door.entrance.leave(&Person { session, ..eva.clone() }), None);
        before - provider.open(&subject).0
    };
    let ended: Vec<usize> = (1..100).map(ends).collect();
    assert!(
        before >= 2 && ended.contains(&1) && ended.last() == Some(&before),
        "{ended:?}"
    );
    assert!(
        ended.windows(2).all(|two| two[1] - two[0] <= 1),
        "each ends its own: {ended:?}"
    );
    // That of a company is ended by the browser, and no token is in its address.
    let door = of_company("leaves");
    let eva = door.enters("eva");
    let address = door.entrance.leave(&eva).expect("an address");
    let (page, query) = address.split_once('?').expect("a query");
    assert_eq!(page, "https://login.example.com/end");
    let value = |name| query_value(query, name);
    assert_eq!(
        (
            value("client_id").as_deref(),
            value("post_logout_redirect_uri").as_deref()
        ),
        (Some("the-console"), Some("https://tejidos-admin.local:7443/"))
    );
    assert!(!query.contains("token") && !query.contains("eva"), "{query}");
    // Also once its token ended.
    door.clock.advance(MINUTE * 60);
    assert_eq!(door.entrance.leave(&eva).as_deref(), Some(address.as_str()));
}

/// The way of those who sign in waits, and the sessions that are open do not wait for it.
#[test]
fn adm_1_4_a_slow_sign_in_holds_no_session_of_a_company() {
    let door = of_company("two-ways");
    door.provider.lives(MINUTE * 5);
    door.provider.known().gives_refresh = true;
    assert_eq!(door.entrance.count(), None, "only the provider knows how many they are");
    let eva = door.enters("eva");
    let signs_in = door.ways.0.renewed();
    door.clock.advance(MINUTE * 5);
    assert!(door.looks(&eva).is_some());
    assert_eq!((door.ways.0.renewed(), door.ways.1.renewed()), (signs_in, 1));
}

/// Somebody waits at the way of those who sign in, which answers nothing: whoever works goes on at once (the other way).
#[test]
fn adm_1_4_whoever_works_waits_for_nobody_who_signs_in() {
    for door in [bundled("held-way"), of_company("held-way")] {
        door.provider.known().gives_refresh = true;
        let eva = door.enters("eva");
        let (attempt, entrance) = (Door::attempt(), &door.entrance);
        let (state, code) = door.comes_back(&attempt, None, "eva");
        let held = door.ways.0.2.lock().expect("no panic");
        std::thread::scope(|scope| {
            let waits = scope.spawn(|| {
                let returned = Returned {
                    state: &state,
                    code: &code,
                };
                entrance.finish(&attempt, &returned).is_ok()
            });
            // The token of the company ended: it is renewed through the other way.
            door.clock.advance(MINUTE * 5);
            let (told, heard) = std::sync::mpsc::channel();
            let eva = &eva;
            scope.spawn(move || {
                let looked = entrance.look(eva, Look::Changing);
                let _heard = told.send(looked.is_ok_and(|person| person.is_some()));
            });
            let goes_on = heard.recv_timeout(Duration::from_secs(10));
            let was_waiting = !waits.is_finished();
            drop(held);
            assert_eq!((goes_on, was_waiting), (Ok(true), true));
            waits.join().expect("no panic");
        });
    }
}

/// A provider that changes its key without another name, or that moves the address of its tokens: the second try is right, and nobody
/// makes `ornis` ask for its document more than once a minute.
#[test]
fn adm_1_3_a_provider_that_changed_is_known_again_without_another_start() {
    for door in [of_company("changes"), bundled("changes")] {
        door.enters("eva");
        type Change = fn(&Provider);
        let changes: [Change; 2] = [Provider::changes_its_key, |provider| provider.known().is_moved = true];
        for change in changes {
            change(&door.provider);
            let read = || door.provider.known().read;
            let before = read();
            assert_eq!(door.signs_in(None, "eva").err(), Some(NotSignedIn::Refused));
            door.enters("eva");
            assert_eq!(read(), before + 1);
            for _ in 0..5 {
                let attempt = Door::attempt();
                let (state, _) = door.comes_back(&attempt, None, "eva");
                let returned = Returned {
                    state: &state,
                    code: "invented",
                };
                assert_eq!(
                    door.entrance.finish(&attempt, &returned).err(),
                    Some(NotSignedIn::Refused)
                );
            }
            assert_eq!(read(), before + 1);
            door.clock.advance(MINUTE);
        }
    }
}
