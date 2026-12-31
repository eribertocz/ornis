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
use ornis_console::{Fresh, Look, NotSignedIn, Person, Returned, SignedIn};
use ornis_durable::SimulatedDisk;
use ornis_identity::Attempt;
use ornis_identity::encoding::query_value;
use ornis_random::SystemRandomness;
use restores::{ISSUER, World};
use serde_json::json;
use signing::Provider;
use std::sync::Arc;
use std::time::Duration;

const CONSOLE: &str = "https://tejidos-admin.local:7443";
const MINUTE: Duration = Duration::from_secs(60);

/// An entrance with its provider, where `eva` is an administrator.
struct Door {
    entrance: Box<dyn Entrance>,
    provider: Provider,
    clock: ManualClock,
    _world: World,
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
            code: Some(&code),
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
    let entrance = Bundled::new(people, Arc::new(provider.clone()), CONSOLE, Arc::new(clock.clone()));
    Door {
        entrance: Box::new(entrance),
        provider,
        clock,
        _world: world,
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
    let entrance = OfCompany::new(
        (Arc::new(provider.clone()), "https://login.example.com".to_owned()),
        ("the-console".to_owned(), CONSOLE),
        (mapping, administrators),
        (Arc::new(clock.clone()), Arc::new(clock.clone())),
    );
    Door {
        entrance: Box::new(entrance),
        provider,
        clock,
        _world: world,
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
    let ends = |attempt: &Attempt, state: &str, code: Option<&str>| {
        door.entrance.finish(attempt, &Returned { state, code }).err()
    };
    assert_eq!(ends(&another, &state, Some(&code)), Some(NotSignedIn::OtherReturn));
    assert_eq!(ends(&mine, "", None), Some(NotSignedIn::OtherReturn));
    assert_eq!(ends(&mine, &state, None), Some(NotSignedIn::Refused));
    assert_eq!(ends(&mine, &state, Some(&code)), None);
    assert_eq!(ends(&mine, &state, Some(&code)), Some(NotSignedIn::Refused));
    // The provider goes away between both.
    let (state, code) = door.comes_back(&mine, None, "eva");
    door.provider.known().is_away = true;
    assert_eq!(ends(&mine, &state, Some(&code)), Some(NotSignedIn::Unavailable));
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
