//! What the bundled provider answers to `ornis` (IDP-4.4), on any bytes: no answer makes a call panic, and only one
//! of its own form is one.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_access::Subject;
use ornis_clock::SystemMonotonic;
use ornis_identity::exchange::{Answer, LocalProvider, NoAnswer, Request};
use ornis_identity::{EventKind, IdentityProvider, PocketId, Secret, Way};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// It gives a token when it is asked for one, and then the bytes of the fuzzer.
struct Hostile {
    status: u16,
    body: Vec<u8>,
}

impl LocalProvider for Hostile {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        assert!(request.target.starts_with('/') && !request.target.contains(['\r', '\n', ' ']));
        let is_token = request.target == "/api/oidc/token";
        Ok(Answer {
            status: if is_token { 200 } else { self.status },
            headers: vec![(
                "set-cookie".to_owned(),
                String::from_utf8_lossy(&self.body).into_owned(),
            )],
            body: if is_token {
                br#"{"access_token":"a","expires_in":300}"#.to_vec()
            } else {
                self.body.clone()
            },
        })
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((first, body)) = data.split_first() else {
        return;
    };
    let statuses = [200, 201, 204, 302, 400, 401, 403, 404];
    let server = Hostile {
        status: statuses[usize::from(*first) % statuses.len()],
        body: body.to_vec(),
    };
    let way = Way::new(Arc::new(server), "https://id.example.com").waiting(Duration::ZERO);
    let provider = PocketId::new(way, Secret::new("a"), Arc::new(SystemMonotonic::new()));
    let subject = Subject::try_from("s".to_owned()).expect("a subject");
    let _any = provider.is_closed();
    let _any = provider.accounts();
    let _any = provider.account(&subject);
    let _any = provider.passkeys(&subject);
    let _any = provider.scopes(&subject, "ornis-console");
    let _any = provider.groups();
    let _any = provider.login_code(&subject, Duration::from_secs(300));
    let _any = provider.void_code(&Secret::new("ABCDEF"));
    let _any = provider.events(EventKind::PasskeyAdded, SystemTime::UNIX_EPOCH);
});
