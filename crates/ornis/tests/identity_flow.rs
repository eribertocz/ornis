//! The people of an installation from their invitation to their end, with the code of `ornis`, the real program of the
//! bundled provider and Chromium with virtual authenticators (TST-3.3), on Linux and Windows. What a person does in a
//! browser is in `tests/identity/flow/hands.mjs`.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/real_provider.rs"]
mod real_provider;

use ornis::identity::{
    Asker, CODE_LENGTH as CODE, Codes, PeopleError, PeopleFile, PeopleService, PeopleWatch, Progress, Shared,
};
use ornis_access::{Assignment, ConfirmedAction, Invited, People, Person, Scope, Subject};
use ornis_clock::{SystemClock, SystemMonotonic};
use ornis_durable::{Disk, FileName, MemoryLog, SimulatedDisk};
use ornis_identity::encoding::{code_challenge, form, from_base64url, query_value};
use ornis_identity::exchange::{LocalProvider, Request};
use ornis_identity::{
    Attempt, CONSOLE_CLIENT, Client, Identity, IdentityProvider, Interface, Plan, Preparation, RelyingParty, Secret,
    bundled, console_client,
};
use ornis_one_time_link::Links;
use ornis_random::SystemRandomness;
use ornis_record::Record;
use ornis_task::{Engine, Waiting};
use real_provider::RealProvider;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

const CONSOLE: &str = "https://office-admin.local:7443";
/// The module that takes the tokens of the persons.
const TOKENS: &str = "https://accipiter.office.local:9443";
const HOME: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));

/// The longest time of one order: the waits of `hands.mjs` end long before. A browser that hangs fails here.
const LONGEST_ORDER: Duration = Duration::from_secs(180);

/// How many times the provider is asked for a passkey that was made, and how long between two: the browser says that it is
/// made when its authenticator has it, and only then sends it to the provider.
const LOOKS: u32 = 16;
const BETWEEN_LOOKS: Duration = Duration::from_millis(250);

/// The lines of `output`, read in a thread of its own so that whoever waits for one does not wait for ever.
fn lines_of(output: ChildStdout) -> Receiver<String> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let lines = BufReader::new(output).lines().map_while(Result::ok);
        lines.for_each(|line| drop(sender.send(line)));
    });
    receiver
}

/// The browsers.
struct Hands {
    child: Child,
    asks: RefCell<ChildStdin>,
    answers: Receiver<String>,
}

impl Hands {
    fn new(provider: &RealProvider) -> Self {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/identity/flow/hands.mjs");
        let mut child = Command::new("node")
            .arg(script)
            .arg(provider.folder.join("leaf.pem"))
            .arg(provider.issuer())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("node");
        Self {
            asks: RefCell::new(child.stdin.take().expect("its input")),
            answers: lines_of(child.stdout.take().expect("its output")),
            child,
        }
    }

    /// Give one order and wait for its answer.
    fn ask(&self, order: &str, device: &str, more: &Value) -> Value {
        let mut order = json!({ "do": order, "name": device });
        for (name, value) in more.as_object().into_iter().flatten() {
            order[name] = value.clone();
        }
        writeln!(self.asks.borrow_mut(), "{order}").expect("written");
        // The order may hold a login code: only its name is told.
        let order = &order["do"];
        let line = self.answers.recv_timeout(LONGEST_ORDER);
        assert!(
            line.is_ok(),
            "the browser did not answer the order {order} of {device}: {line:?}"
        );
        let line = line.expect("just seen");
        let answer: Value = serde_json::from_str(&line).expect("JSON");
        assert!(answer.get("failed").is_none(), "the browser: {answer}");
        answer["ok"].clone()
    }

    fn has_session(&self, device: &str) -> bool {
        self.ask("signed-in", device, &Value::Null) == json!(true)
    }
}

impl Drop for Hands {
    fn drop(&mut self) {
        let _ended = self.child.kill();
        let _waited = self.child.wait();
    }
}

/// The modules where persons sign in, by their clients, and what each asks for: the first as the row states it for
/// Ceyx, the second an invented one for administering Accipiter.
fn modules() -> [Client; 2] {
    use Scope::{Admin, Audit, Discover, Operate, Query};
    let of = |name: &str, scopes: Vec<Scope>| Client {
        identifier: name.to_owned(),
        returns: vec![format!("https://{name}.office.local/back")],
        interface: Some(TOKENS.to_owned()),
        scopes,
        offline_access: true,
        ..console_client(CONSOLE)
    };
    [
        of("ceyx", vec![Discover, Query]),
        of("manager", vec![Discover, Operate, Admin, Audit]),
    ]
}

/// `ornis` with its people, over the real provider.
struct Office {
    provider: RealProvider,
    hands: Hands,
    people: Arc<PeopleService>,
    watch: RefCell<PeopleWatch>,
    log: MemoryLog,
    state: SimulatedDisk,
    secret: Secret,
}

impl Office {
    /// Prepared for `test`, with the administrator `ana` who has no passkey yet.
    fn new(test: &str) -> (Self, Subject) {
        let mut provider = RealProvider::new(test);
        let secret = Secret::draw(&SystemRandomness).expect("randomness");
        let plan = Plan {
            administration_secret: secret.clone(),
            token_minutes: 5,
            interfaces: vec![Interface {
                name: "accipiter".to_owned(),
                resource: TOKENS.to_owned(),
                scopes: Scope::ALL.to_vec(),
            }],
            clients: modules().into_iter().chain([console_client(CONSOLE)]).collect(),
        };
        provider.start(true);
        provider.preparation().prepare(&plan).expect("prepared");
        provider.stop();
        provider.start(false);
        let (state, log) = (SimulatedDisk::new(), MemoryLog::default());
        let disk = Arc::new(state.clone());
        let (clock, monotonic) = (Arc::new(SystemClock), Arc::new(SystemMonotonic::new()));
        let shared = Shared {
            file: PeopleFile::open(disk.clone(), &provider.issuer()).expect("the people"),
            codes: Arc::new(Mutex::new(
                Codes::open(Arc::new(SimulatedDisk::new())).expect("the codes"),
            )),
            provider: Arc::new(provider.door(secret.clone())),
            clients: Arc::new(plan.asked()),
            clock: clock.clone(),
        };
        let ana = Subject::try_from("00000000-0000-4000-8000-00000000000a".to_owned()).expect("a subject");
        let first = Invited {
            subject: ana.clone(),
            name: "Ana".to_owned(),
            user_name: "ana".to_owned(),
            mail: None,
            role: Assignment::Administrator,
        };
        let added = shared
            .file
            .change(|people| people.add_administrator(first, SystemTime::now()));
        added.expect("written").expect("added");
        let (record, _) = Record::open(disk.clone()).expect("a record");
        let engine = Engine {
            disk: disk.clone(),
            clock: clock.clone(),
            randomness: Arc::new(SystemRandomness),
            log: Arc::new(log.clone()),
            record: Arc::new(Mutex::new(record)),
            waiting: Waiting::default(),
        };
        let links = Links::open(disk, clock, monotonic.clone(), Arc::new(SystemRandomness)).expect("the links");
        let people = Arc::new(PeopleService::new(shared, links, engine, Arc::new(SystemRandomness)));
        let watch = PeopleWatch::new(people.clone(), monotonic);
        let office = Self {
            hands: Hands::new(&provider),
            provider,
            people,
            watch: RefCell::new(watch),
            log,
            state,
            secret,
        };
        office.watch.borrow_mut().look();
        (office, ana)
    }

    /// The person `subject` uses `link` on `device` and makes its passkey; how many buttons of the provider it
    /// pressed.
    fn register(&self, link: &str, device: &str) -> u64 {
        self.hands.ask("device", device, &Value::Null);
        let used = self.people.use_link(link, HOME).expect("used");
        let page = used.page.expect("for a person").expect("a page");
        // The page where a passkey is made is of the provider (IDP-3.1).
        assert!(page.expose().starts_with(&self.provider.issuer()));
        let enrolled = self.hands.ask("enroll", device, &json!({ "address": page.expose() }));
        assert_eq!(enrolled["made"], true, "{enrolled}");
        // The page of the link asks again until it is done, and so does this.
        let progress = || self.people.progress(used.cookie.expose());
        let mut looks = (0..LOOKS).map(|_| {
            let seen = progress();
            if seen == Ok(Progress::Waiting) {
                std::thread::sleep(BETWEEN_LOOKS);
            }
            seen
        });
        let ended = looks.find(|seen| *seen != Ok(Progress::Waiting));
        assert_eq!(ended, Some(Ok(Progress::Done)), "{}", self.provider.log());
        // The link was used: nobody else can.
        assert!(matches!(self.people.use_link(link, HOME), Err(PeopleError::Link(_))));
        enrolled["presses"].as_u64().expect("a number")
    }

    /// Sign in on the console with `device`; `None` when the provider let nobody in.
    fn sign_in(&self, device: &str, is_fresh: bool) -> Option<Identity> {
        let way = self.provider.way();
        let mut party = RelyingParty {
            provider: bundled(&way, &self.provider.issuer()).expect("recognized"),
            client: CONSOLE_CLIENT.to_owned(),
            secret: None,
            returns: format!("{CONSOLE}/signed-in"),
            groups_claim: "groups".to_owned(),
        };
        let attempt = Attempt::draw(&SystemRandomness).expect("randomness");
        let order = json!({ "address": party.address(&attempt, is_fresh), "returns": party.returns, "seconds": 8 });
        let back = self.hands.ask("sign-in", device, &order);
        let query = back.as_str()?.trim_start_matches('?').to_owned();
        let value = |name| query_value(&query, name);
        let (state, code) = (value("state")?, value("code")?);
        let send = |_: &_, request: &Request| way.exchange(request);
        let identity = party.finish(&attempt, (&state, Some(&code)), &send, SystemTime::now());
        Some(identity.expect("a right token").identity)
    }

    /// The tokens that the module `client` receives for the person of `device`, when it asks for `scopes`; `None` when the
    /// provider refuses.
    fn tokens(&self, device: &str, client: &Client, scopes: &str) -> Option<Value> {
        const VERIFIER: &str = "an-invented-verifier-of-a-module-that-has-43-letters";
        let fields = [
            ("response_type", "code"),
            ("client_id", client.identifier.as_str()),
            ("redirect_uri", &client.returns[0]),
            ("scope", &format!("openid offline_access {scopes}")),
            ("resource", TOKENS),
            ("state", "of-a-module"),
            ("code_challenge", &code_challenge(VERIFIER)),
            ("code_challenge_method", "S256"),
        ];
        let address = format!("{}/authorize?{}", self.provider.issuer(), form(&fields));
        let order = json!({ "address": address, "returns": client.returns[0], "seconds": 8 });
        let back = self.hands.ask("sign-in", device, &order);
        let code = query_value(back.as_str()?.trim_start_matches('?'), "code")?;
        let fields = [
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", &client.returns[0]),
            ("client_id", &client.identifier),
            ("code_verifier", VERIFIER),
        ];
        Some(self.ask_token(&fields))
    }

    /// The answer to `fields` at the address of the tokens.
    fn ask_token(&self, fields: &[(&str, &str)]) -> Value {
        let mut request = Request {
            method: "POST".to_owned(),
            target: "/api/oidc/token".to_owned(),
            ..Request::default()
        }
        .header("content-type", "application/x-www-form-urlencoded");
        request.body = form(fields).into_bytes();
        let answer = self.provider.way().exchange(&request).expect("an answer");
        assert_eq!(answer.status, 200, "{}", self.provider.log());
        serde_json::from_slice(&answer.body).expect("JSON")
    }

    /// The first administrator makes its passkey, as the first start asks of it.
    fn register_first(&self, ana: &Subject) {
        self.hands.ask("device", "ana", &Value::Null);
        let (shared, now) = (self.people.shared(), SystemTime::now());
        let opened = |people: &mut People| people.open_registration(ana, now, now + CODE);
        shared.file.change(opened).expect("written").expect("opened");
        shared.tell(ana).expect("told");
        let code = shared.provider.login_code(ana, CODE).expect("a code");
        let page = format!("{}/lc/{}", self.provider.issuer(), code.expose());
        let enrolled = self.hands.ask("enroll", "ana", &json!({ "address": page }));
        assert_eq!(enrolled["made"], true, "{enrolled} {}", self.provider.log());
        self.look_until("the first passkey", || self.person(ana).passkeys.len() == 1);
    }

    /// Look, as `ornis` does while it runs, until `is_seen`: what one look does not find is of the next.
    fn look_until(&self, what: &str, is_seen: impl Fn() -> bool) {
        for _ in 0..LOOKS {
            self.watch.borrow_mut().look();
            if is_seen() {
                return;
            }
            std::thread::sleep(BETWEEN_LOOKS);
        }
        assert!(is_seen(), "{what} is not seen: {}", self.provider.log());
    }

    /// The record of the installation.
    fn record(&self) -> String {
        let name = FileName::new("record.jsonl").expect("a name");
        let record = self.state.read(&name).expect("readable").expect("a record");
        String::from_utf8(record).expect("text")
    }

    /// `ana`, who signs in again to confirm `action`.
    fn confirmed(&self, ana: &Subject, action: ConfirmedAction, on: &Subject) -> Asker {
        // With this provider a confirmation is a whole new sign-in (ACS-3.5).
        self.people.shared().provider.end_sessions(ana).expect("ended");
        let asked = SystemTime::now();
        let sign_in = self.sign_in("ana", true).expect("signed in").sign_in;
        Asker::Confirmed(
            self.people
                .confirm((action, Some(on)), ana, &sign_in, asked)
                .expect("confirmed"),
        )
    }

    /// Invite `name` with `role`, who makes its passkey on the device of that name.
    fn enter(&self, asker: &Asker, name: &str, role: Assignment) -> Subject {
        let invited = self.people.invite(asker, name, None, role).expect("invited");
        self.register(invited.link.expose(), name);
        invited.subject
    }

    fn person(&self, subject: &Subject) -> Person {
        self.people.people().person(subject).expect("known").clone()
    }
}

fn groups(identity: Option<Identity>) -> Vec<String> {
    identity.expect("signed in").groups.unwrap_or_default()
}

#[test]
#[ignore = "downloads and starts the real provider and Chromium: the job identity runs it"]
fn acs_6_6_acs_4_1_acs_6_4_idp_3_1_idp_4_11_from_the_invitation_to_the_end() {
    let (office, ana) = Office::new("identity-flow");
    office.register_first(&ana);
    let signed_in = office.sign_in("ana", false).expect("signed in");
    assert_eq!(signed_in.sign_in.subject, ana.as_str());
    assert_eq!(signed_in.groups, Some(vec!["ornis-administrator".to_owned()]));

    // Invite: three buttons of the provider, besides that of `ornis` (ACS-6.6).
    let asker = Asker::SignedIn(ana.clone());
    let invited = office
        .people
        .invite(&asker, "Luis P\u{e9}rez", None, Assignment::Reader)
        .expect("invited");
    let luis = invited.subject.clone();
    assert!(office.register(invited.link.expose(), "luis") <= 3);
    assert_eq!(groups(office.sign_in("luis", false)), ["ornis-reader"]);

    // Raised, no session ends (ACS-4.3); lowered, they do (ACS-4.1).
    office
        .people
        .change_role(&asker, &luis, Assignment::Author)
        .expect("raised");
    assert!(office.hands.has_session("luis"));
    assert_eq!(groups(office.sign_in("luis", false)), ["ornis-author"]);
    office
        .people
        .change_role(&asker, &luis, Assignment::Reader)
        .expect("lowered");
    assert!(!office.hands.has_session("luis"));
    assert_eq!(groups(office.sign_in("luis", false)), ["ornis-reader"]);

    // A lost device: another link, another passkey, and the first one removed (ACS-6.4, ACS-6.5).
    let refused = office.people.registration_link(&asker, &luis);
    assert!(
        matches!(refused, Err(PeopleError::Confirmation(_))),
        "it needs a new sign-in"
    );
    let confirmed = office.confirmed(&ana, ConfirmedAction::GiveRegistrationLink, &luis);
    let link = office.people.registration_link(&confirmed, &luis).expect("a link");
    office.register(link.expose(), "luis-phone");
    let known = office.person(&luis).passkeys;
    assert_eq!(known.len(), 2);
    office
        .people
        .remove_passkey(&asker, &luis, &known[0].identifier)
        .expect("removed");
    assert!(!office.hands.has_session("luis") && !office.hands.has_session("luis-phone"));
    assert!(
        office.sign_in("luis", false).is_none(),
        "the passkey of the lost device opens nothing"
    );
    assert_eq!(groups(office.sign_in("luis-phone", false)), ["ornis-reader"]);

    // Case 5n: whoever holds the open browser makes a passkey of its own. The time of the link of that phone has
    // not ended, so nobody knows which of the two is of the person: both go.
    let page = format!("{}/signup/add-passkey", office.provider.issuer());
    let made = office
        .hands
        .ask("add-passkey", "luis-phone", &json!({ "address": page }));
    assert_eq!(made, true, "the provider lets whoever has a session make one");
    // The notices are made from the record.
    let removed = r#""action":"passkey.removed","actor":"ornis""#;
    office.look_until("the passkey that nobody asked for", || {
        office.record().contains(removed)
    });
    assert!(office.person(&luis).passkeys.is_empty());
    assert!(!office.hands.has_session("luis-phone"));
    assert!(
        office.sign_in("luis-phone", false).is_none(),
        "the passkey that nobody knew opens nothing"
    );

    // Deactivated: no session, and no sign-in.
    office.people.deactivate(&asker, &luis).expect("deactivated");
    assert!(!office.hands.has_session("luis-phone"));
    let door = office.provider.door(office.secret.clone());
    assert!(door.account(&luis).expect("an answer").expect("known").is_deactivated);

    // Nothing of a link, a code or a secret is in a log or a file of the state (ENG-1.15).
    let mut written = format!("{:?}{}", office.log.lines(), office.provider.log());
    for (name, _) in office.state.files().expect("readable") {
        let bytes = office.state.read(&name).expect("readable").unwrap_or_default();
        written.push_str(&String::from_utf8_lossy(&bytes));
    }
    for hidden in [invited.link.expose(), link.expose(), office.secret.expose()] {
        assert!(!written.contains(hidden));
    }
}

/// The claims of the token `name` of `tokens`.
fn claims(tokens: &Value, name: &str) -> Value {
    let token = tokens[name].as_str().expect("a token");
    let claims = token.split('.').nth(1).and_then(from_base64url).expect("its claims");
    serde_json::from_slice(&claims).expect("JSON")
}

/// Cases 9b, 9d, 9g and 9h of `access.md`, up to the token: what Accipiter does with it is of the joint test.
#[test]
#[ignore = "downloads and starts the real provider and Chromium: the job identity runs it"]
fn acs_1_11_idp_7_7_case_9b_case_9d_case_9g_case_9h_each_token_has_the_scopes_of_the_role_and_of_its_client() {
    let (office, ana) = Office::new("identity-scopes");
    office.register_first(&ana);
    let asker = Asker::SignedIn(ana.clone());
    let [ceyx, manager] = modules();
    let both = "accipiter:discover accipiter:query";
    let scopes = |tokens: &Value| claims(tokens, "access_token")["ornis_scopes"].clone();

    // Case 9g: the token of an administrator in Ceyx has nothing with which to administer.
    let tokens = office.tokens("ana", &ceyx, both).expect("signed in");
    assert_eq!(scopes(&tokens), both);
    let (access, identity) = (claims(&tokens, "access_token"), claims(&tokens, "id_token"));
    for token in [&access, &identity] {
        assert_eq!(token["groups"], json!(["ornis-administrator"]));
        assert!(
            !token.to_string().contains("ornis_scopes_"),
            "only the name that is read"
        );
    }
    assert_eq!(identity.get("ornis_scopes"), None);
    // Case 9h: the same person, in the client that asks for other scopes.
    let of_manager = "accipiter:discover accipiter:operate accipiter:admin accipiter:audit";
    let managing = office.tokens("ana", &manager, of_manager).expect("signed in");
    assert_eq!(
        scopes(&managing),
        "accipiter:discover accipiter:operate accipiter:admin"
    );

    // Case 9b: a Reader asks for every scope. Whatever the provider answers, no token has more than its role.
    let luis = office.enter(&asker, "luis", Assignment::Reader);
    let every: Vec<&str> = Scope::ALL.iter().map(|scope| scope.name()).collect();
    for client in [&ceyx, &manager] {
        let Some(tokens) = office.tokens("luis", client, &every.join(" ")) else {
            continue;
        };
        let expected = if client.identifier == "ceyx" {
            both
        } else {
            "accipiter:discover"
        };
        assert_eq!(scopes(&tokens), expected);
    }

    // Case 9d: each role on one open session, and then a lower one at the first renewal.
    let mut tokens = office.tokens("luis", &manager, of_manager).expect("signed in");
    for (role, expected) in [
        (Assignment::Author, "accipiter:discover"),
        (Assignment::AuthorAuditor, "accipiter:discover accipiter:audit"),
    ] {
        office.people.change_role(&asker, &luis, role).expect("raised");
        let token = tokens["refresh_token"].as_str().expect("a token").to_owned();
        tokens = office.ask_token(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", &token),
            ("client_id", "manager"),
        ]);
        assert_eq!(scopes(&tokens), expected, "{role}");
    }
    office
        .people
        .change_role(&asker, &luis, Assignment::Auditor)
        .expect("lowered");
    let tokens = office.tokens("luis", &ceyx, both).expect("signed in again");
    assert_eq!(scopes(&tokens), "accipiter:discover");
    // Nobody sees a difference: the check of each day asks for every client (ACS-1.10).
    office.look_until("no difference", || !office.person(&luis).differs);
}
