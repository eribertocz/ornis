//! What a person of the network sends to the console (ADM-1.4): on any request it never panics, answers only what the document
//! says, and does an order only for the session, the token and the origin of its own page.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_access::{FreshSignIn, ProductRole};
use ornis_clock::{Clock, FixedClock, ManualClock};
use ornis_console::{Asked, Console, Files, Given, Person, SimulatedProgram, Site};
use ornis_random::CountingRandomness;
use std::sync::{Arc, Mutex};

const ORIGIN: &str = "https://a.example:7443";

/// The request that `data` writes as HTTP does: a line, the headers, an empty line and the body.
fn read(data: &[u8]) -> Option<Asked> {
    let end = data.windows(2).position(|pair| pair == b"\n\n").unwrap_or(data.len());
    let head = std::str::from_utf8(&data[..end]).ok()?;
    let mut lines = head.split('\n');
    let (method, target) = lines.next()?.split_once(' ')?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers = lines.filter_map(|line| line.split_once(": "));
    Some(Asked {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        headers: headers.map(|(name, value)| (name.to_ascii_lowercase(), value.to_owned())).collect(),
        body: data.get(end + 2..).unwrap_or_default().to_vec(),
        from: None,
    })
}

/// A console where Eva, an administrator, signs in with the code `code`.
fn console(program: &SimulatedProgram) -> Console<SimulatedProgram> {
    let clock = ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now());
    let clocks = (Arc::new(clock.clone()) as _, Arc::new(clock.clone()) as _);
    let site = Site::new("a.example", 7443);
    let console = Console::new(site, Files::default(), clocks, Arc::new(CountingRandomness::starting_at(0)));
    let console = console.expect("a document");
    let person = Person {
        issuer: "https://id.example".to_owned(),
        subject: "eva".to_owned(),
        name: "Eva".to_owned(),
        roles: vec![ProductRole::Administrator],
        session: None,
        held: None,
    };
    let sign_in = FreshSignIn {
        issuer: person.issuer.clone(),
        subject: person.subject.clone(),
        instant: Some(Clock::now(&clock)),
        methods: None,
    };
    program.state().codes.insert("code".to_owned(), Some((person, sign_in)));
    console.put(Some(Arc::new(program.clone())));
    console
}

/// The cookie that `answer` gives with the name `name`.
fn cookie(answer: &ornis_console::Answer, name: &str) -> String {
    let mut cookies = answer.headers.iter().filter(|(header, _)| *header == "set-cookie");
    let value = cookies.find_map(|(_, cookie)| cookie.strip_prefix(name)?.strip_prefix('='));
    value.and_then(|value| value.split(';').next()).unwrap_or_default().to_owned()
}

/// Sign in: the cookie and the token of the session.
fn enter(console: &Console<SimulatedProgram>) -> (String, String) {
    let ask = |target: &str, cookie: &str| read(format!("GET {target}\nhost: a.example:7443\ncookie: {cookie}").as_bytes());
    let ask = |target: &str, cookie: &str| console.answer(&ask(target, cookie).expect("a request"));
    let begun = ask("/sign-in", "");
    let tied = cookie(&begun, "__Host-ornis-sign-in");
    let entered = ask("/signed-in?code=code&state=state-1", &format!("__Host-ornis-sign-in={tied}"));
    let session = cookie(&entered, "__Host-ornis");
    let known = ask("/api/1/session", &format!("__Host-ornis={session}"));
    let known: serde_json::Value = serde_json::from_slice(known.body()).expect("JSON");
    (session, known["token"].as_str().expect("a token").to_owned())
}

/// A console with somebody signed in, for as many requests as leave that session open.
struct Open {
    program: SimulatedProgram,
    console: Console<SimulatedProgram>,
    session: String,
    token: String,
    /// How many requests it heard.
    heard: usize,
}

/// How many requests one console hears: fewer than the orders that a session may give, over which every one is refused.
const MOST: usize = 2048;

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open() -> Open {
    let program = SimulatedProgram::new(|_, _| Ok(Given::default()));
    let console = console(&program);
    let (session, token) = enter(&console);
    Open {
        program,
        console,
        session,
        token,
        heard: 0,
    }
}

/// Whether the session `one` still is.
fn lasts(one: &Open) -> bool {
    let known = read(format!("GET /api/1/session\nhost: a.example:7443\ncookie: __Host-ornis={}", one.session).as_bytes());
    known.is_some_and(|asked| one.console.answer(&asked).status == 200)
}

fuzz_target!(|data: &[u8]| {
    let mut kept = OPEN.lock().expect("no panic");
    let _ended = kept.take_if(|one| one.heard == MOST || !lasts(one));
    let kept = kept.get_or_insert_with(open);
    let Open {
        program,
        console,
        session,
        token,
        heard,
    } = kept;
    *heard += 1;
    program.state().calls.clear();
    program.state().lines.clear();
    // The words that nobody guesses, for the requests that a page of the console makes.
    let text = String::from_utf8_lossy(data).replace("{session}", session).replace("{token}", token);
    let given = if text.contains(session.as_str()) { text.as_bytes() } else { data };
    let Some(asked) = read(given) else { return };
    let answer = console.answer(&asked);
    let known = [200, 201, 202, 204, 206, 303, 304, 400, 401, 403, 404, 405, 409, 429, 500, 503];
    assert!(known.contains(&answer.status), "{}", answer.status);
    if answer.status >= 400 {
        let said = String::from_utf8_lossy(answer.body());
        assert!(!said.contains(session.as_str()) && !said.contains(token.as_str()));
    }
    let is_mine = |name: &str, value: &str| asked.header(name) == Some(value);
    if program.state().calls.iter().any(|call| call.operation.starts_with("start")) {
        assert!(is_mine("origin", ORIGIN) && is_mine("ornis-session", token) && is_mine("host", "a.example:7443"));
    }
    if !program.state().calls.is_empty() {
        let mut cookies = asked.headers.iter().filter(|(name, _)| name == "cookie");
        assert!(cookies.any(|(_, cookies)| cookies.contains(session.as_str())));
    }
    let lines = program.state().lines.join("\n");
    assert!(!lines.contains(session.as_str()) && !lines.contains(token.as_str()));
});
