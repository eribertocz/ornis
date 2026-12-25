//! Every answer of a public authority (NET-3.9, NET-3.10), on any bytes: the client never panics, asks only the host of its
//! directory, and waits no longer than its limit. The answers are divided by the byte 30; the first line of each has the
//! status, and a second and a third one may have the address and the wait.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_acme::{
    AcmeAuthority, AcmeClient, AcmeError, Answer, Directory, Exchanging, LONGEST_WAIT, NoAnswer, Request, Transport,
};
use ornis_clock::{Clock, FixedClock};
use ornis_configuration::HttpsAddress;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const CHAIN: &str = include_str!("../corpus/domain_certificate/chain.pem");

struct Given(Mutex<VecDeque<Answer>>);

impl Transport for Given {
    fn exchange(&self, authority: &HttpsAddress, _: Request) -> Exchanging {
        assert_eq!(authority.as_str(), "https://authority.example/directory");
        let answer = self.0.lock().expect("no panic").pop_front().ok_or(NoAnswer);
        Box::pin(async move { answer })
    }
}

fn answer(bytes: &[u8]) -> Answer {
    let mut lines = bytes.splitn(4, |byte| *byte == b'\n');
    let mut line = || String::from_utf8_lossy(lines.next().unwrap_or_default()).into_owned();
    let status = line()
        .parse()
        .ok()
        .filter(|status| (100..600).contains(status))
        .unwrap_or(200);
    let mut headers = vec![("replay-nonce".to_owned(), "bm9uY2U".to_owned())];
    for name in ["location", "retry-after"] {
        let value = line();
        // No other value of a header arrives: HTTP has no other.
        if !value.is_empty() && value.bytes().all(|byte| (0x20..0x7f).contains(&byte)) {
            headers.push((name.to_owned(), value));
        }
    }
    Answer {
        status,
        headers,
        body: lines.next().unwrap_or_default().to_vec(),
    }
}

fuzz_target!(|data: &[u8]| {
    let directory = HttpsAddress::parse("https://authority.example/directory").expect("an address");
    let _read = Directory::read(&directory, data);
    let clock = Arc::new(FixedClock::at_unix_seconds(1_800_000_000));
    let latest = clock.now() + LONGEST_WAIT;
    let client = || {
        let answers = data.split(|byte| *byte == 30).take(16).map(answer).collect();
        AcmeClient::new(directory.clone(), Arc::new(Given(Mutex::new(answers))), clock.clone())
    };
    let is_right = |error: AcmeError| !matches!(error, AcmeError::Limit(until) if until > latest);
    match client().window(CHAIN) {
        Ok(window) => assert!(window.is_none_or(|window| window.start < window.end)),
        Err(error) => assert!(is_right(error)),
    }
    let client = client();
    let account = match client.register(None) {
        Ok(account) => account,
        Err(error) => return assert!(is_right(error)),
    };
    // The letters of a host may be of either size.
    let is_own = |address: &str| HttpsAddress::parse(address).is_some_and(|own| own.host == directory.host);
    assert!(is_own(&account.address));
    let order = client.order(&account, "data.ornis.example.com", Some(CHAIN));
    let order = order.unwrap_or_else(|_| "https://authority.example/order/1".to_owned());
    assert!(is_own(&order));
    let _step = client.look(&account, &order);
    let _told = client.answer(&account, &order);
    let _chain = client.certificate(&account, &order);
});
