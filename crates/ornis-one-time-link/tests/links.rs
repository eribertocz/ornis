//! The one-time links (IDP-8): used once, ended by two clocks, and never written.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_clock::{Clock, ManualClock};
use ornis_durable::{Disk, Fault, FileName, SimulatedDisk};
use ornis_findings::Code;
use ornis_one_time_link::{HEADERS, LINKS_FILE, Link, LinkError, Links, MOST_ATTEMPTS, Phase, Purpose, Used, posted};
use ornis_random::{CountingRandomness, FailingRandomness, SystemRandomness};
use serde_json::Value;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

const HOUR: Duration = Duration::from_secs(3_600);
const DAY: Duration = Duration::from_secs(86_400);

struct World {
    disk: SimulatedDisk,
    clock: ManualClock,
}

impl World {
    fn new() -> Self {
        Self {
            disk: SimulatedDisk::new(),
            clock: ManualClock::at(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)),
        }
    }

    /// A start of `ornis`: a new monotonic clock, that begins at zero as after a restart of the computer.
    fn start(&self) -> Links {
        let restarted = ManualClock::at(self.clock.now());
        self.start_with(&restarted)
    }

    fn start_with(&self, clock: &ManualClock) -> Links {
        let randomness = Arc::new(SystemRandomness);
        let (system, monotonic) = (Arc::new(clock.clone()), Arc::new(clock.clone()));
        Links::open(Arc::new(self.disk.clone()), system, monotonic, randomness).expect("the links")
    }
}

fn from(address: &str) -> IpAddr {
    address.parse().expect("an address")
}

fn redeem(links: &mut Links, link: &Link) -> Result<Used, LinkError> {
    links.redeem(link.expose(), from("192.0.2.7"))
}

#[test]
fn idp_8_1_a_link_has_128_random_bits_in_the_fragment() {
    let world = World::new();
    let mut links = world.start();
    let link = links.make(Purpose::Invitation, Some("ana")).expect("a link");
    assert_eq!(link.expose().len(), 32);
    let address = link.address("https://office-ornis.local:8444");
    let (before, fragment) = address.split_once('#').expect("a fragment");
    assert_eq!(
        (before, fragment),
        ("https://office-ornis.local:8444/link", link.expose())
    );
    let other = links.make(Purpose::Invitation, Some("leo")).expect("a link");
    assert_ne!(link, other);
    assert_eq!(
        HEADERS,
        [("referrer-policy", "no-referrer"), ("cache-control", "no-store")]
    );
    assert_eq!(format!("{link:?}"), "Token(..)");
}

/// Case 11, and every other place where a link may not be.
#[test]
fn idp_8_1_case_11_a_link_in_the_address_is_refused() {
    let body = br#"{"link":"0123456789abcdef0123456789abcdef"}"#;
    assert_eq!(
        posted("POST", None, body).expect("a link").as_str(),
        "0123456789abcdef0123456789abcdef"
    );
    for (method, query, body) in [
        ("GET", None, &body[..]),
        ("POST", Some("link=0123456789abcdef0123456789abcdef"), b""),
        ("POST", Some(""), body),
        ("POST", None, b"link=0123456789abcdef0123456789abcdef"),
        ("POST", None, br#"{"link":"x","more":1}"#),
        ("POST", None, br#"{"link":7}"#),
        ("POST", None, &[b' '; 300]),
    ] {
        assert_eq!(
            posted(method, query, body).expect_err("refused"),
            LinkError::Misplaced,
            "{method} {query:?}"
        );
    }
}

/// Case 10c: a program that opens a link to look at it asks for the page, which holds nothing of the link: only what
/// the button sends uses it.
#[test]
fn idp_8_6_case_10c_looking_at_the_page_uses_nothing() {
    let world = World::new();
    let mut links = world.start();
    let link = links.make(Purpose::Invitation, Some("ana")).expect("a link");
    let body = format!("{{\"link\":\"{}\"}}", link.expose());
    for _ in 0..10 {
        // A browser never sends the fragment, and a program that opens an address sends no body.
        assert!(posted("GET", None, b"").is_err() && posted("HEAD", None, b"").is_err());
        assert!(posted("GET", None, body.as_bytes()).is_err());
    }
    let sent = posted("POST", None, body.as_bytes()).expect("the button");
    links.redeem(&sent, from("192.0.2.1")).expect("it still works");
}

/// Case 10: opened twice, and by two at the same instant.
#[test]
fn idp_8_2_case_10_a_link_is_used_once() {
    let world = World::new();
    let mut links = world.start();
    let link = links.make(Purpose::Invitation, Some("ana")).expect("a link");
    let used = redeem(&mut links, &link).expect("the first use");
    assert_eq!(
        (used.link.purpose, used.link.subject.as_deref()),
        (Purpose::Invitation, Some("ana"))
    );
    assert_eq!(redeem(&mut links, &link).expect_err("again"), LinkError::Used);
    assert_eq!(LinkError::Used.code(), Some(Code::LinkUsed));
    // Also after a restart, and once what it was for is done.
    let mut links = world.start();
    assert_eq!(redeem(&mut links, &link).expect_err("again"), LinkError::Used);
    links.finish(&used.link.digest).expect("done");
    assert_eq!(redeem(&mut links, &link).expect_err("again"), LinkError::Used);

    let link = links.make(Purpose::Invitation, Some("leo")).expect("a link");
    let links = Mutex::new(links);
    let uses = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| redeem(&mut links.lock().expect("no panic"), &link).is_ok()))
            .collect();
        threads
            .into_iter()
            .filter(|_| true)
            .map(|thread| thread.join().expect("no panic"))
            .filter(|used| *used)
            .count()
    });
    assert_eq!(uses, 1);
}

/// Case 14: a restart and a sleep never lengthen it, and a clock set back voids it.
#[test]
fn idp_8_2_case_14_a_link_ends_by_whichever_clock_comes_first() {
    let world = World::new();
    let mut links = world.start_with(&world.clock);
    let link = links.make(Purpose::Registration, Some("ana")).expect("a link");
    world.clock.advance(23 * HOUR);
    assert_eq!(links.look(), Ok(Vec::new()));
    // A restart, after which the monotonic clock begins again.
    let after = ManualClock::at(world.clock.now());
    let mut links = world.start_with(&after);
    after.advance(HOUR - Duration::from_secs(1));
    assert_eq!(links.look(), Ok(Vec::new()));
    after.advance(Duration::from_secs(1));
    let ended = links.look().expect("a look");
    assert_eq!(ended.len(), 1);
    assert_eq!(redeem(&mut links, &link).expect_err("ended"), LinkError::Expired);
    assert_eq!(LinkError::Expired.code(), Some(Code::LinkExpired));

    // The system clock stands still, or goes back a little each time: the other one ends it.
    let world = World::new();
    let mut links = world.start_with(&world.clock);
    let link = links.make(Purpose::Registration, Some("ana")).expect("a link");
    let begun = world.clock.now();
    for _ in 0..24 * 60 {
        world.clock.advance(Duration::from_secs(60));
        world.clock.move_system_clock(begun);
        links.look().expect("a look");
    }
    assert_eq!(redeem(&mut links, &link).expect_err("ended"), LinkError::Expired);

    // The clock set back one day, while it runs and while it is off.
    for is_off in [false, true] {
        let world = World::new();
        let mut links = world.start_with(&world.clock);
        let link = links.make(Purpose::Registration, Some("ana")).expect("a link");
        let back = world.clock.now() - DAY;
        world.clock.move_system_clock(back);
        if is_off {
            links = world.start();
        }
        assert_eq!(
            redeem(&mut links, &link).expect_err("void"),
            LinkError::Expired,
            "{is_off}"
        );
        world.clock.advance(DAY);
        assert_eq!(
            redeem(&mut links, &link).expect_err("still void"),
            LinkError::Expired,
            "{is_off}"
        );
    }
}

#[test]
fn idp_8_2_a_clock_that_goes_back_five_minutes_voids_nothing() {
    let world = World::new();
    let mut links = world.start_with(&world.clock);
    let link = links.make(Purpose::Rescue, None).expect("a link");
    world
        .clock
        .move_system_clock(world.clock.now() - Duration::from_secs(300));
    assert!(redeem(&mut links, &link).is_ok());
    let link = links.make(Purpose::Rescue, None).expect("a link");
    world
        .clock
        .move_system_clock(world.clock.now() - Duration::from_secs(301));
    assert_eq!(redeem(&mut links, &link).expect_err("void"), LinkError::Expired);
}

#[test]
fn idp_8_2_a_newer_link_voids_the_one_before_for_the_same_person_alone() {
    let world = World::new();
    let mut links = world.start();
    let (first, other) = (
        links.make(Purpose::Invitation, Some("ana")).expect("a link"),
        links.make(Purpose::Invitation, Some("leo")).expect("a link"),
    );
    let second = links.make(Purpose::Registration, Some("ana")).expect("a link");
    assert_eq!(redeem(&mut links, &first).expect_err("void"), LinkError::Expired);
    assert!(redeem(&mut links, &other).is_ok());
    // A newer one also ends the browser of the one that was used.
    let used = redeem(&mut links, &second).expect("used");
    assert!(links.of_browser(used.cookie.expose()).is_ok());
    links.make(Purpose::Registration, Some("ana")).expect("a link");
    assert_eq!(
        links.of_browser(used.cookie.expose()).expect_err("void"),
        LinkError::Expired
    );
    let first = links.make(Purpose::FirstStart, None).expect("a link");
    let rescue = links.make(Purpose::Rescue, None).expect("a link");
    links.make(Purpose::FirstStart, None).expect("a link");
    assert_eq!(redeem(&mut links, &first).expect_err("void"), LinkError::Expired);
    assert!(redeem(&mut links, &rescue).is_ok());
}

/// Case 12: the eleventh of a minute, of one source, and not of another.
#[test]
fn idp_8_3_case_12_the_eleventh_attempt_in_a_minute_is_refused() {
    let world = World::new();
    let mut links = world.start_with(&world.clock);
    let link = links.make(Purpose::Invitation, Some("ana")).expect("a link");
    let guess = "0".repeat(32);
    for _ in 0..MOST_ATTEMPTS {
        assert_eq!(
            links.redeem(&guess, from("192.0.2.7")).expect_err("a guess"),
            LinkError::Expired
        );
    }
    assert_eq!(redeem(&mut links, &link).expect_err("the eleventh"), LinkError::TooMany);
    // The same device by the other form of its address, and any other address of its network of IPv6.
    let mapped = links.redeem(&guess, from("::ffff:192.0.2.7"));
    assert_eq!(mapped.expect_err("the same"), LinkError::TooMany);
    for number in 0..MOST_ATTEMPTS {
        let source = from(&format!("2001:db8:0:1::{number:x}"));
        assert_eq!(links.redeem(&guess, source).expect_err("a guess"), LinkError::Expired);
    }
    assert_eq!(
        links.redeem(&guess, from("2001:db8:0:1::ffff")).expect_err("one more"),
        LinkError::TooMany
    );
    world.clock.advance(Duration::from_secs(60));
    assert!(redeem(&mut links, &link).is_ok(), "a minute later");
}

/// Case 10b: the browser that used it may ask again, and no other may.
#[test]
fn idp_8_5_case_10b_only_the_browser_that_used_a_link_goes_on() {
    let world = World::new();
    let mut links = world.start_with(&world.clock);
    let link = links.make(Purpose::Invitation, Some("ana")).expect("a link");
    let used = redeem(&mut links, &link).expect("used");
    world.clock.advance(Duration::from_secs(6 * 60));
    let found = links.of_browser(used.cookie.expose()).expect("the same browser");
    assert_eq!(found.subject.as_deref(), Some("ana"));
    for other in ["", "x", &"0".repeat(32), link.expose()] {
        assert_eq!(links.of_browser(other).expect_err("another"), LinkError::Expired);
    }
    links.finish(&found.digest).expect("the passkey exists");
    assert_eq!(
        links.of_browser(used.cookie.expose()).expect_err("done"),
        LinkError::Expired
    );
}

#[test]
fn acs_6_2_case_17f_a_pending_invitation_is_cancelled_and_shows_nothing() {
    let world = World::new();
    let mut links = world.start();
    let link = links.make(Purpose::Invitation, Some("ana")).expect("a link");
    assert_eq!(links.of("ana").expect("pending").purpose, Purpose::Invitation);
    links.void("ana").expect("cancelled");
    assert!(links.of("ana").is_none());
    assert_eq!(redeem(&mut links, &link).expect_err("cancelled"), LinkError::Expired);
}

#[test]
fn idp_8_2_the_lengths_are_those_of_the_rules() {
    let minutes = |purpose: Purpose| purpose.length().as_secs() / 60;
    assert_eq!(minutes(Purpose::FirstStart), 60);
    assert_eq!(minutes(Purpose::Invitation), 7 * 24 * 60);
    assert_eq!(minutes(Purpose::Registration), 24 * 60);
    assert_eq!(minutes(Purpose::Rescue), 15);
}

fn file() -> FileName {
    FileName::new(LINKS_FILE).expect("a name")
}

/// A power cut or a failure at every write: a link never works twice, and nobody receives one that the disk does
/// not have.
#[test]
fn arc_4_4_idp_8_2_a_cut_at_any_write_never_lets_a_link_be_used_twice() {
    let (mut refused, mut given) = (0, 0);
    for fault in [
        Fault::Fail,
        Fault::FillAfter(40),
        Fault::RefuseAfter(40),
        Fault::CutAfter(40),
    ] {
        for call in 0..8 {
            let world = World::new();
            let mut links = world.start();
            let link = links.make(Purpose::Invitation, Some("ana")).expect("a link");
            world.disk.fault_at(call, fault);
            let first = redeem(&mut links, &link).is_ok();
            let again = redeem(&mut links, &link).is_ok();
            let made = links.make(Purpose::Invitation, Some("leo"));
            world.disk.make_room();
            world.disk.start_again();
            let later = redeem(&mut links, &link).is_ok();
            let restarted = redeem(&mut world.start(), &link).is_ok();
            let uses = [first, again, later, restarted]
                .into_iter()
                .filter(|used| *used)
                .count();
            assert!(uses <= 1, "{fault:?} at {call}: {uses}");
            match made {
                Ok(made) => {
                    given += 1;
                    assert!(redeem(&mut world.start(), &made).is_ok(), "{fault:?} at {call}");
                }
                Err(error) => {
                    refused += 1;
                    assert!(matches!(error, LinkError::Disk(_)), "{error}");
                }
            }
        }
    }
    assert!(refused > 4 && given > 4, "{refused} {given}");
}

/// IDP-8.4: neither the link nor the cookie is on the disk or in a form that is written.
#[test]
fn idp_8_4_no_link_and_no_cookie_is_kept() {
    let world = World::new();
    let mut links = world.start();
    let link = links.make(Purpose::Invitation, Some("ana")).expect("a link");
    let used = redeem(&mut links, &link).expect("used");
    let shown = format!("{used:?} {:?} {:?}", links.all(), LinkError::Used);
    let mut texts = vec![shown];
    for (name, _) in world.disk.files().expect("the files") {
        let bytes = world.disk.read(&name).expect("readable").expect("a file");
        texts.push(String::from_utf8(bytes).expect("a text"));
    }
    assert!(texts.len() > 1);
    for text in texts {
        assert!(!text.contains(link.expose()) && !text.contains(used.cookie.expose()));
    }
}

#[test]
fn idp_8_1_without_randomness_there_is_no_link() {
    let world = World::new();
    let clock = Arc::new(world.clock.clone());
    let disk = Arc::new(world.disk.clone());
    let failing = Arc::new(FailingRandomness);
    let mut links = Links::open(disk.clone(), clock.clone(), clock.clone(), failing).expect("the links");
    assert_eq!(
        links.make(Purpose::Rescue, None).expect_err("none"),
        LinkError::Randomness
    );
    let same = Arc::new(CountingRandomness::starting_at(0));
    let mut links = Links::open(disk, clock.clone(), clock, same).expect("the links");
    let link = links.make(Purpose::Rescue, None).expect("a link");
    assert_eq!(
        link.expose(),
        "000102030405060708090a0b0c0d0e0f",
        "the same randomness gives the same link (ENG-1.7)"
    );
}

/// Case 10g: neither a link that never was nor one that is forgotten says more than an expired one.
#[test]
fn idp_8_9_case_10g_a_link_is_remembered_for_thirty_days() {
    let world = World::new();
    let mut links = world.start_with(&world.clock);
    let link = links.make(Purpose::Registration, Some("ana")).expect("a link");
    links.redeem(link.expose(), from("192.0.2.1")).expect("used");
    world.clock.advance(DAY * 29);
    links.look().expect("a look");
    assert_eq!(links.all().len(), 1);
    world.clock.advance(DAY * 2);
    let never = "0123456789abcdef0123456789abcdef";
    for text in [link.expose(), never] {
        assert_eq!(
            links.redeem(text, from("192.0.2.1")).expect_err("no"),
            LinkError::Expired
        );
    }
    assert!(links.all().is_empty());
}

/// The document is a contract (ARC-2.5): the example is read, and what is written has the members of the schema.
#[test]
fn arc_2_5_the_document_is_that_of_its_schema() {
    let world = World::new();
    let example = include_bytes!("../contract/examples/links-1.json");
    world.disk.write(&file(), example).expect("written");
    let mut links = world.start();
    assert_eq!(links.all().len(), 2);
    assert!(matches!(links.all()[1].phase, Phase::Used { .. }));
    links.look().expect("a look");
    let schema: Value = serde_json::from_str(include_str!("../contract/links-1.schema.json")).expect("JSON");
    let written = world.disk.read(&file()).expect("readable").expect("a file");
    let written: Value = serde_json::from_slice(&written).expect("JSON");
    let members = |value: &Value| {
        let mut names: Vec<String> = value.as_object().expect("an object").keys().cloned().collect();
        names.sort();
        names
    };
    assert_eq!(members(&written), members(&schema["properties"]));
    let item = &schema["properties"]["links"]["items"]["properties"];
    assert_eq!(members(&written["links"][0]), members(item));
    assert_eq!(
        members(&written["links"][1]["phase"]),
        members(&item["phase"]["properties"])
    );
}
