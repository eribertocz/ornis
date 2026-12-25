//! Invented people.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program"
)]

use ornis_access::{Assignment, Invited, ObservedPasskey, People, Subject};
use std::time::{Duration, SystemTime};

pub const ISSUER: &str = "https://office-id.local:8443";

pub fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + seconds)
}

pub fn subject(text: &str) -> Subject {
    Subject::try_from(text.to_owned()).expect("a subject")
}

pub fn passkey(identifier: &str, created: SystemTime) -> ObservedPasskey {
    ObservedPasskey {
        identifier: identifier.to_owned(),
        created,
    }
}

pub fn invited(name: &str, role: Assignment) -> Invited {
    Invited {
        subject: subject(name),
        name: name.to_owned(),
        user_name: name.to_owned(),
        mail: None,
        role,
    }
}

/// Register the passkey `<name>-key` of `name`.
pub fn register(people: &mut People, name: &str, now: SystemTime) {
    people
        .open_registration(&subject(name), now, now + Duration::from_secs(300))
        .expect("its link");
    let seen = people.passkeys_seen(&subject(name), &[passkey(&format!("{name}-key"), now)], now);
    assert!(seen.was_admitted, "{name}");
    settle(people);
}

/// The provider was told everything.
pub fn settle(people: &mut People) {
    let owed: Vec<_> = people.unsettled().cloned().collect();
    for person in owed {
        people.settled(&person);
    }
}

/// Active administrators and other people, each with one passkey.
pub fn installation(administrators: &[&str], others: &[(&str, Assignment)]) -> People {
    let mut people = People::at(ISSUER);
    for name in administrators {
        people
            .add_administrator(invited(name, Assignment::Administrator), at(0))
            .expect("an administrator");
        register(&mut people, name, at(1));
        // The first one keeps its role alone; the others are named by hand here.
    }
    for (name, role) in others {
        people.invite(invited(name, *role), at(0)).expect("an invitation");
        register(&mut people, name, at(1));
    }
    people
}
