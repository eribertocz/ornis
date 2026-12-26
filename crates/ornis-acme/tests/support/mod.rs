//! An authority of the tests that speaks ACME, behind the way of the client: it reads what the client signs and answers
//! as RFC 8555 says, or as a hostile one does.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use aws_lc_rs::digest::{SHA256, digest};
use ornis_acme::{Answer, Exchanging, NoAnswer, Request, SimulatedAuthority, Transport, mark_of};
use ornis_clock::{Clock, FixedClock};
use ornis_configuration::HttpsAddress;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The moment of the tests: 15 January 2027.
pub const NOW: u64 = 1_800_000_000;
pub const HOST: &str = "https://authority.example";

pub fn clock() -> Arc<dyn Clock + Send + Sync> {
    Arc::new(FixedClock::at_unix_seconds(NOW))
}

pub fn directory() -> HttpsAddress {
    HttpsAddress::parse(&format!("{HOST}/directory")).expect("an address")
}

/// The records of the names, which both authorities of the suite look at.
#[derive(Clone, Default)]
pub struct Records(Arc<Mutex<BTreeMap<String, Vec<String>>>>);

impl Records {
    pub fn add(&self, name: &str, value: &str) {
        let mut records = self.0.lock().expect("records");
        records.entry(name.to_owned()).or_default().push(value.to_owned());
    }

    pub fn of(&self, name: &str) -> Vec<String> {
        self.0.lock().expect("records").get(name).cloned().unwrap_or_default()
    }
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn encode(bytes: &[u8]) -> String {
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let padded = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let group = u32::from_be_bytes([0, padded[0], padded[1], padded[2]]);
        for place in 0..=chunk.len() {
            let index = (group >> (18 - 6 * place)) & 63;
            text.push(char::from(ALPHABET[index as usize]));
        }
    }
    text
}

pub fn decode(text: &str) -> Vec<u8> {
    let (mut held, mut bits, mut bytes) = (0u32, 0, Vec::new());
    for letter in text.bytes() {
        let place = ALPHABET.iter().position(|known| *known == letter).expect("base64url");
        (held, bits) = ((held << 6) | u32::try_from(place).expect("a place"), bits + 6);
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from((held >> bits) & 255).expect("a byte"));
        }
    }
    bytes
}

/// What the server does that an authority does not.
#[derive(Clone, Default)]
pub struct Hostile {
    /// Instead of an answer to a path that begins so, these answers, the last one for ever.
    pub instead: Vec<(String, Answer)>,
    /// What replaces a member of the directory, or of its `meta`.
    pub directory: Vec<(String, Value)>,
    /// The address of each new order, instead of its own.
    pub order_address: Option<String>,
    /// Its answer to an order that says which certificate it replaces.
    pub replacing: Option<Answer>,
    /// It ends each connection.
    pub is_silent: bool,
}

#[derive(Default)]
struct Order {
    name: String,
    status: &'static str,
    replaces: Option<String>,
    chain: String,
}

#[derive(Default)]
struct State {
    hostile: Hostile,
    thumbprint: String,
    orders: Vec<Order>,
    asked: Vec<String>,
    payloads: Vec<Value>,
}

/// The server.
pub struct Server {
    records: Records,
    signer: SimulatedAuthority,
    state: Arc<Mutex<State>>,
}

fn plain(status: u16, body: &Value) -> Answer {
    Answer {
        status,
        headers: vec![("replay-nonce".to_owned(), "bm9uY2U".to_owned())],
        body: body.to_string().into_bytes(),
    }
}

pub fn problem(status: u16, kind: &str) -> Answer {
    plain(
        status,
        &json!({"type": format!("urn:ietf:params:acme:error:{kind}"), "detail": "no", "status": status}),
    )
}

pub fn with_header(mut answer: Answer, name: &str, value: &str) -> Answer {
    answer.headers.push((name.to_owned(), value.to_owned()));
    answer
}

impl Server {
    pub fn new(records: Records) -> Self {
        let signer = SimulatedAuthority::new(clock(), |_| Vec::new()).expect("an authority");
        Self {
            records,
            signer,
            state: Arc::default(),
        }
    }

    pub fn set(&self, hostile: Hostile) {
        self.state.lock().expect("state").hostile = hostile;
    }

    /// What was asked of it: the method and the path.
    pub fn take_asked(&self) -> Vec<String> {
        std::mem::take(&mut self.state.lock().expect("state").asked)
    }

    /// What the client signed.
    pub fn payloads(&self) -> Vec<Value> {
        self.state.lock().expect("state").payloads.clone()
    }

    fn directory(state: &State) -> Answer {
        let mut members = json!({"meta": {"termsOfService": "https://pages.example/terms/1"}});
        let names = [
            ("newNonce", "nonce"),
            ("newAccount", "account"),
            ("newOrder", "order"),
            ("revokeCert", "revoke"),
            ("keyChange", "key"),
            ("renewalInfo", "renewal"),
        ];
        for (name, path) in names {
            members[name] = json!(format!("{HOST}/{path}"));
        }
        for (name, value) in &state.hostile.directory {
            members[name] = value.clone();
        }
        plain(200, &members)
    }

    fn order(state: &State, number: usize) -> Value {
        let order = &state.orders[number];
        let mut document = json!({
            "status": order.status,
            "identifiers": [{"type": "dns", "value": order.name}],
            "authorizations": [format!("{HOST}/authorization/{number}")],
            "finalize": format!("{HOST}/finalize/{number}"),
        });
        if order.status == "valid" {
            document["certificate"] = json!(format!("{HOST}/certificate/{number}"));
        }
        if let Some(replaces) = &order.replaces {
            document["replaces"] = json!(replaces);
        }
        document
    }

    fn new_order(state: &mut State, payload: &Value) -> Answer {
        let order = Order {
            name: payload["identifiers"][0]["value"].as_str().expect("a name").to_owned(),
            status: "pending",
            replaces: payload["replaces"].as_str().map(str::to_owned),
            chain: String::new(),
        };
        if let Some(answer) = state.hostile.replacing.clone().filter(|_| order.replaces.is_some()) {
            return answer;
        }
        state.orders.push(order);
        let number = state.orders.len() - 1;
        let own = format!("{HOST}/order/{number}");
        let address = state.hostile.order_address.clone().unwrap_or(own);
        with_header(plain(201, &Self::order(state, number)), "location", &address)
    }

    fn look(state: &mut State, number: usize) -> Answer {
        if number >= state.orders.len() {
            return problem(404, "malformed");
        }
        let answer = plain(200, &Self::order(state, number));
        let order = &mut state.orders[number];
        order.status = match order.status {
            "processing" => "valid",
            status => status,
        };
        answer
    }

    fn challenge(&self, state: &mut State, number: usize, is_answer: bool) -> Value {
        let token = format!("token-of-the-order-{number}-that-is-long");
        let order = &mut state.orders[number];
        if is_answer {
            let expected = encode(digest(&SHA256, format!("{token}.{}", state.thumbprint).as_bytes()).as_ref());
            let is_there = self.records.of(&order.name).contains(&expected);
            order.status = if is_there { "ready" } else { "invalid" };
        }
        let status = match order.status {
            "pending" => "pending",
            "invalid" => "invalid",
            _ => "valid",
        };
        let address = format!("{HOST}/challenge/{number}");
        json!({"type": "dns-01", "url": address, "token": token, "status": status})
    }

    fn finalize(&self, state: &mut State, number: usize, payload: &Value) -> Answer {
        let der = decode(payload["csr"].as_str().expect("a request"));
        let request = pem_of(&der);
        let name = state.orders[number].name.clone();
        let order = &mut state.orders[number];
        order.chain = self.signer.sign(&name, &request).expect("a request of a certificate");
        order.status = "processing";
        plain(200, &Self::order(state, number))
    }

    fn keep_account(state: &mut State, body: &Value) {
        let protected = decode(body["protected"].as_str().expect("a header"));
        let protected: Value = serde_json::from_slice(&protected).expect("a header");
        let key = &protected["jwk"];
        let canonical = format!(
            r#"{{"crv":"{}","kty":"{}","x":"{}","y":"{}"}}"#,
            key["crv"].as_str().expect("crv"),
            key["kty"].as_str().expect("kty"),
            key["x"].as_str().expect("x"),
            key["y"].as_str().expect("y")
        );
        state.thumbprint = encode(digest(&SHA256, canonical.as_bytes()).as_ref());
    }

    fn respond(&self, request: &Request) -> Result<Answer, NoAnswer> {
        let mut state = self.state.lock().expect("state");
        state.asked.push(format!("{} {}", request.method, request.target));
        if state.hostile.is_silent {
            return Err(NoAnswer);
        }
        let instead = state
            .hostile
            .instead
            .iter()
            .position(|(path, _)| request.target.starts_with(path));
        if let Some(place) = instead {
            let path = state.hostile.instead[place].0.clone();
            let is_last = state.hostile.instead.iter().filter(|(other, _)| *other == path).count() == 1;
            let answer = state.hostile.instead[place].1.clone();
            if !is_last {
                state.hostile.instead.remove(place);
            }
            return Ok(answer);
        }
        let body: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        let payload = body["payload"].as_str().map(decode).unwrap_or_default();
        let payload: Value = serde_json::from_slice(&payload).unwrap_or_default();
        state.payloads.push(payload.clone());
        let mut parts = request.target.trim_start_matches('/').split('/');
        let (kind, rest) = (parts.next().unwrap_or_default(), parts.next());
        let number = rest.and_then(|rest| rest.parse().ok());
        Ok(match (kind, number) {
            ("directory", _) => Self::directory(&state),
            ("nonce" | "number", _) => plain(200, &json!({})),
            ("account", _) => {
                Self::keep_account(&mut state, &body);
                with_header(
                    plain(201, &json!({"status": "valid"})),
                    "location",
                    &format!("{HOST}/account/1"),
                )
            }
            ("order" | "other", None) => Self::new_order(&mut state, &payload),
            ("order", Some(number)) => Self::look(&mut state, number),
            ("authorization", Some(number)) => {
                let challenge = self.challenge(&mut state, number, false);
                let name = state.orders[number].name.clone();
                let others =
                    json!({"type": "http-01", "url": format!("{HOST}/other"), "token": "t", "status": "pending"});
                plain(
                    200,
                    &json!({"identifier": {"type": "dns", "value": name}, "status": challenge["status"],
                        "challenges": [others, challenge]}),
                )
            }
            ("challenge", Some(number)) => plain(200, &self.challenge(&mut state, number, true)),
            ("finalize", Some(number)) => self.finalize(&mut state, number, &payload),
            ("certificate", Some(number)) => Answer {
                body: state.orders[number].chain.clone().into_bytes(),
                ..plain(200, &json!({}))
            },
            _ => problem(404, "malformed"),
        })
    }
}

/// The request `der` in PEM.
fn pem_of(der: &[u8]) -> String {
    let standard = encode(der).replace('-', "+").replace('_', "/");
    let padding = "=".repeat((4 - standard.len() % 4) % 4);
    let lines = format!("{standard}{padding}").into_bytes();
    let lines: Vec<_> = lines.chunks(64).map(String::from_utf8_lossy).collect();
    format!(
        "-----BEGIN CERTIFICATE REQUEST-----\n{}\n-----END CERTIFICATE REQUEST-----\n",
        lines.join("\n")
    )
}

/// The way of the client to a server that the test keeps.
pub struct Way(pub Arc<Server>);

impl Transport for Way {
    fn exchange(&self, authority: &HttpsAddress, request: Request) -> Exchanging {
        assert_eq!(authority.as_str(), directory().as_str(), "the one host that is asked");
        let answer = self.0.respond(&request);
        Box::pin(async move { answer })
    }
}

/// A chain whose leaf says who signed it.
pub fn chain(name: &str) -> String {
    let signer = SimulatedAuthority::new(clock(), |_| Vec::new()).expect("an authority");
    let made = signer.sign(name, &request(name)).expect("a certificate");
    assert!(mark_of(&made).is_some());
    made
}

/// A request for `name` with a new key.
pub fn request(name: &str) -> String {
    let key = rcgen::KeyPair::generate().expect("a key");
    let params = rcgen::CertificateParams::new(vec![name.to_owned()]).expect("a name");
    params.serialize_request(&key).expect("a request").pem().expect("PEM")
}
