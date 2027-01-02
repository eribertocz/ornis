//! A console of the tests, asked without a connection: the same code answers one that came through one.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

pub mod listening;

use ornis_access::{FreshSignIn, ProductRole};
use ornis_clock::{Clock, FixedClock, ManualClock};
use ornis_console::{Answer, Asked, Call, Console, Files, Fresh, Given, Person, Refusal, SimulatedProgram, Site};
use ornis_random::SystemRandomness;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::SystemTime;

pub const HOST: &str = "admin.acme.example:7443";
pub const ORIGIN: &str = "https://admin.acme.example:7443";
pub const TASK: &str = "7c1f4a90b2d84e6f9a035d1c8e72b640";

/// A browser: its cookies, and the token of its session.
#[derive(Clone, Default)]
pub struct Browser {
    pub cookies: Vec<(String, String)>,
    pub token: String,
}

pub struct Bench {
    pub console: Arc<Console<SimulatedProgram>>,
    pub program: SimulatedProgram,
    pub clock: ManualClock,
}

pub fn person(subject: &str, roles: &[ProductRole]) -> Person {
    Person {
        issuer: "https://id.acme.example:8443".to_owned(),
        subject: subject.to_owned(),
        name: format!("Name of {subject}"),
        roles: roles.to_vec(),
        session: Some(format!("sid-of-{subject}")),
        held: None,
    }
}

/// A request of `method` to `target` as a page of the console makes it, without a session.
pub fn request(method: &str, target: &str) -> Asked {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut asked = Asked {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        ..Asked::default()
    };
    set(&mut asked, "host", HOST);
    if method != "GET" {
        set(&mut asked, "origin", ORIGIN);
        set(&mut asked, "sec-fetch-site", "same-origin");
    }
    asked
}

/// Put the header `name` in the place of the one that was there.
pub fn set(asked: &mut Asked, name: &str, value: &str) {
    asked.headers.retain(|(known, _)| known != name);
    asked.headers.push((name.to_owned(), value.to_owned()));
}

pub fn without(asked: &mut Asked, name: &str) {
    asked.headers.retain(|(known, _)| known != name);
}

pub fn body(answer: &Answer) -> Value {
    serde_json::from_slice(answer.body()).expect("JSON")
}

/// The code of a refusal; empty when it has none.
pub fn code(answer: &Answer) -> String {
    body(answer)["code"].as_str().unwrap_or_default().to_owned()
}

impl Browser {
    /// Take the cookies of `answer`, as a browser does.
    pub fn take(&mut self, answer: &Answer) {
        for (name, value) in &answer.headers {
            if *name != "set-cookie" {
                continue;
            }
            let (pair, rules) = value.split_once(';').expect("the rules of a cookie");
            for rule in ["Path=/", "Secure", "HttpOnly"] {
                assert!(rules.contains(rule), "{value}");
            }
            let (cookie, value) = pair.split_once('=').expect("a pair");
            assert!(cookie.starts_with("__Host-"), "{cookie}");
            self.cookies.retain(|(known, _)| known != cookie);
            if !rules.contains("Max-Age=0") {
                self.cookies.push((cookie.to_owned(), value.to_owned()));
            }
        }
    }

    /// A request with its cookies, and for a change with its token and a new order.
    pub fn asks(&self, method: &str, target: &str) -> Asked {
        let mut asked = request(method, target);
        let cookies: Vec<String> = self
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        set(&mut asked, "cookie", &cookies.join("; "));
        if method != "GET" {
            set(&mut asked, "ornis-session", &self.token);
            set(&mut asked, "ornis-order", &order());
        }
        asked
    }
}

/// A new identifier of an order.
pub fn order() -> String {
    use ornis_random::TaskIdentifier;
    TaskIdentifier::draw(&SystemRandomness).expect("random").to_string()
}

pub fn with_body(mut asked: Asked, body: &Value) -> Asked {
    set(&mut asked, "content-type", "application/json");
    asked.body = body.to_string().into_bytes();
    asked
}

pub fn task(state: &str) -> Value {
    json!({ "task": TASK, "state": state })
}

/// What the program of most tests does: a backup begins a task, and any other order is done.
pub fn does(call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    match call.operation.as_str() {
        "startBackup" | "openToDevices" => Ok(Given::task(TASK.to_owned(), task("running"))),
        name if name.starts_with("get") => Ok(Given::read(json!({ "operation": name }))),
        "giveRegistrationLink" => Ok(Given {
            body: Some(json!({ "link": "https://admin.acme.example:7443/link#one-time-secret" })),
            once: Some("link"),
            ..Given::default()
        }),
        _ => Ok(Given::default()),
    }
}

impl Bench {
    pub fn new() -> Self {
        Self::with(does)
    }

    pub fn with(answers: impl Fn(&Call, Option<&Fresh>) -> Result<Given, Refusal> + Send + Sync + 'static) -> Self {
        let program = SimulatedProgram::new(answers);
        let clock = ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now());
        let site = Site::new("admin.acme.example", 7443);
        let page = b"<!doctype html><html lang=\"en\"><title>Ornis</title><div id=\"console\"></div></html>".to_vec();
        let files = Files::of([
            ("index.html".to_owned(), page),
            ("assets/index-1.js".to_owned(), vec![b'a'; 4096]),
        ]);
        let clocks = (Arc::new(clock.clone()) as _, Arc::new(clock.clone()) as _);
        let console = Console::new(site, files, clocks, Arc::new(SystemRandomness)).expect("a document");
        console.put(Some(Arc::new(program.clone())));
        Self {
            console: Arc::new(console),
            program,
            clock,
        }
    }

    pub fn now(&self) -> SystemTime {
        Clock::now(&self.clock)
    }

    /// From now on `code` is of `person`, who signs in at this moment.
    pub fn knows(&self, code: &str, person: Person) {
        let sign_in = FreshSignIn {
            issuer: person.issuer.clone(),
            subject: person.subject.clone(),
            instant: Some(self.now()),
            methods: Some(vec!["phr".to_owned()]),
        };
        let mut state = self.program.state();
        state.codes.insert(code.to_owned(), Some((person, sign_in)));
    }

    /// The return of the sign-in that `begun` began, with `code`.
    pub fn returns(&self, browser: &Browser, begun: &Answer, code: &str) -> Asked {
        let address = begun.header("location").expect("an address");
        let state = address.split_once("state=").expect("a state").1;
        let mut asked = browser.asks("GET", &format!("/signed-in?code={code}&state={state}"));
        // A strict cookie does not come with what another site sends.
        let tied = browser
            .cookies
            .iter()
            .filter(|(name, _)| name == "__Host-ornis-sign-in");
        let tied: Vec<String> = tied.map(|(name, value)| format!("{name}={value}")).collect();
        set(&mut asked, "cookie", &tied.join("; "));
        set(&mut asked, "sec-fetch-site", "cross-site");
        asked
    }

    /// The browser of `person`, signed in.
    pub fn enter(&self, person: Person) -> Browser {
        let code = format!("enter-{}", person.subject);
        self.knows(&code, person);
        let mut browser = Browser::default();
        let begun = self.console.answer(&browser.asks("GET", "/sign-in"));
        assert_eq!(begun.status, 303);
        browser.take(&begun);
        let entered = self.console.answer(&self.returns(&browser, &begun, &code));
        assert_eq!(entered.status, 200);
        browser.take(&entered);
        browser.token = self.session(&browser)["token"].as_str().expect("a token").to_owned();
        browser
    }

    pub fn administrator(&self) -> Browser {
        self.enter(person("elena", &[ProductRole::Administrator]))
    }

    /// What `Session` says to `browser`.
    pub fn session(&self, browser: &Browser) -> Value {
        body(&self.console.answer(&browser.asks("GET", "/api/1/session")))
    }

    /// The names of the operations that were carried out.
    pub fn done(&self) -> Vec<String> {
        self.program
            .state()
            .calls
            .iter()
            .map(|call| call.operation.clone())
            .collect()
    }
}
