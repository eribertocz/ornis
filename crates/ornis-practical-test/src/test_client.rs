//! The test client at `https://<installation>.local/` (PRT-3.4): it starts the sign-in with PKCE
//! and `max_age=0`, exchanges the code itself so that no token reaches the browser, asks the
//! introspection, shows the page of the result and drops the tokens.

use crate::connection::LocalCandidate;
use crate::http::Request;
use crate::oidc::{CLIENT_ID, authorization_address, random_text};
use crate::provider::DISCOVERY;
use crate::randomness::Randomness;
use crate::result_page::SignIn;
use crate::server::{Answering, Handler, Response, answer, redirect};
use ornis_identity::encoding::{form, query_value};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};

/// The bytes of randomness of a PKCE verifier, a state and a nonce.
const RANDOM_BYTES: usize = 32;

/// The endpoints of the candidate the test client uses, from its discovery document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoints {
    /// The authorization endpoint, the whole address the browser opens.
    pub authorization: String,
    /// The path of the token endpoint.
    pub token: String,
    /// The path of the introspection endpoint, when the candidate publishes one.
    pub introspection: Option<String>,
}

impl Endpoints {
    /// The endpoints of the discovery document `discovery` of the candidate at `origin`.
    pub fn from_discovery(discovery: &Value, origin: &str) -> Option<Self> {
        let path = |name: &str| {
            discovery[name]
                .as_str()
                .and_then(|address| address.strip_prefix(origin))
                .map(str::to_owned)
        };
        Some(Self {
            authorization: discovery["authorization_endpoint"].as_str()?.to_owned(),
            token: path("token_endpoint")?,
            introspection: path("introspection_endpoint"),
        })
    }
}

/// The test client.
pub struct TestClient {
    candidate: LocalCandidate,
    endpoints: Endpoints,
    redirect: String,
    randomness: Box<dyn Randomness + Send + Sync>,
    pending: Mutex<BTreeMap<String, String>>,
}

impl TestClient {
    /// The test client of the candidate, whose redirect address is `redirect`.
    pub fn new(
        candidate: LocalCandidate,
        redirect: String,
        randomness: Box<dyn Randomness + Send + Sync>,
    ) -> io::Result<Self> {
        let discovery = crate::connection::CandidateApi::send(&candidate, &Request::get(DISCOVERY))?;
        let document: Value = serde_json::from_slice(&discovery.body).map_err(io::Error::other)?;
        let endpoints =
            Endpoints::from_discovery(&document, &candidate.origin()).ok_or_else(|| io::Error::other("discovery"))?;
        Ok(Self {
            candidate,
            endpoints,
            redirect,
            randomness,
            pending: Mutex::new(BTreeMap::new()),
        })
    }

    /// Start a sign-in: remember its verifier under its state, and send the browser to the
    /// candidate.
    fn start(&self) -> Response {
        let texts = [0; 3].map(|_| random_text(self.randomness.as_ref(), RANDOM_BYTES));
        let [Some(state), Some(nonce), Some(verifier)] = texts else {
            return answer(500, "text/plain", Vec::new());
        };
        let address = authorization_address(&self.endpoints.authorization, &self.redirect, &state, &nonce, &verifier);
        if let Ok(mut pending) = self.pending.lock() {
            pending.insert(state, verifier);
        }
        redirect(&address)
    }

    /// The token answer of the code `code`, exchanged with its verifier.
    async fn exchange_code(&self, code: &str, verifier: &str) -> Option<Value> {
        let body = form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &self.redirect),
            ("client_id", CLIENT_ID),
            ("code_verifier", verifier),
        ]);
        let request = Request {
            method: "POST".to_owned(),
            target: self.endpoints.token.clone(),
            headers: vec![(
                "content-type".to_owned(),
                "application/x-www-form-urlencoded".to_owned(),
            )],
            body: body.into_bytes(),
        };
        let answer = self.candidate.send_async(&request).await.ok()?;
        (answer.status == 200)
            .then(|| serde_json::from_slice(&answer.body).ok())
            .flatten()
    }

    /// Whether the introspection of the candidate answers `active` for `access_token`, the client
    /// identifying itself as a public client does (M13).
    async fn introspect(&self, access_token: &str) -> bool {
        let Some(path) = &self.endpoints.introspection else {
            return false;
        };
        let request = Request {
            method: "POST".to_owned(),
            target: path.clone(),
            headers: vec![(
                "content-type".to_owned(),
                "application/x-www-form-urlencoded".to_owned(),
            )],
            body: form(&[("token", access_token), ("client_id", CLIENT_ID)]).into_bytes(),
        };
        let Ok(answer) = self.candidate.send_async(&request).await else {
            return false;
        };
        let parsed: Option<Value> = serde_json::from_slice(&answer.body).ok();
        answer.status == 200 && parsed.is_some_and(|value| value["active"] == Value::Bool(true))
    }

    /// Finish a sign-in from the query of the callback: the page of the result, the tokens
    /// dropped once it is made.
    async fn finish(&self, query: &str) -> Response {
        let state = query_value(query, "state").unwrap_or_default();
        let verifier = self.pending.lock().ok().and_then(|mut pending| pending.remove(&state));
        let (Some(code), Some(verifier)) = (query_value(query, "code"), verifier) else {
            return answer(400, "text/plain", Vec::new());
        };
        let Some(tokens) = self.exchange_code(&code, &verifier).await else {
            return answer(502, "text/plain", Vec::new());
        };
        let active = match tokens["access_token"].as_str() {
            Some(token) => self.introspect(token).await,
            None => false,
        };
        match SignIn::from_tokens(&tokens, active) {
            Some(sign_in) => answer(200, "text/html; charset=utf-8", sign_in.page()),
            None => answer(502, "text/plain", Vec::new()),
        }
    }
}

/// The handler of the test client.
pub fn client_handler(client: Arc<TestClient>) -> Handler {
    Arc::new(move |request| {
        let client = Arc::clone(&client);
        let path = request.uri().path().to_owned();
        let query = request.uri().query().unwrap_or("").to_owned();
        let method = request.method().as_str().to_owned();
        Box::pin(async move {
            match (method.as_str(), path.as_str()) {
                ("GET", "/") => client.start(),
                ("GET", "/callback") => client.finish(&query).await,
                _ => answer(404, "text/plain", Vec::new()),
            }
        }) as Answering
    })
}
