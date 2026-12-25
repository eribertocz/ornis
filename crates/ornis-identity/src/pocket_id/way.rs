//! The calls of the interface of Pocket ID: one at a time, each made again while the provider is busy (IDP-4.4).

use crate::door::{Answered, ProviderError};
use crate::exchange::{Answer, LocalProvider, NoAnswer, Request};
use crate::secret::Secret;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How often a call is made while the provider is busy, and how long `ornis` waits before the second time:
/// its database answers 500 when two writes meet, and 429 stands for too many calls.
const ATTEMPTS: u32 = 4;
const PAUSE: Duration = Duration::from_millis(250);
/// The entries of one page of a list.
pub const PAGE: usize = 100;
/// The most pages of a list that are read: more than any installation has.
const MOST_PAGES: usize = 1_000;

/// The way to the provider of this computer.
pub struct Way {
    provider: Arc<dyn LocalProvider>,
    issuer: String,
    pause: Duration,
    /// One call at a time: it writes in one database.
    turn: Mutex<()>,
}

/// What names who makes a call.
#[derive(Clone, Copy)]
pub enum Caller<'a> {
    /// Nobody.
    Nobody,
    /// The administration key of a preparation.
    Key(&'a Secret),
    /// An access token.
    Token(&'a Secret),
    /// The cookies of a session.
    Session(&'a Secret),
}

impl Way {
    /// The way to `provider`, whose issuer is `issuer`: its address (IDP-6.4).
    pub fn new(provider: Arc<dyn LocalProvider>, issuer: impl Into<String>) -> Self {
        Self {
            provider,
            issuer: issuer.into(),
            pause: PAUSE,
            turn: Mutex::new(()),
        }
    }

    /// The same, that waits `pause` for a provider that is busy.
    #[must_use]
    pub const fn waiting(mut self, pause: Duration) -> Self {
        self.pause = pause;
        self
    }

    /// The issuer of the provider.
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Send `request` until the provider is not busy. Any other answer is given, whatever its status.
    pub(super) fn send(&self, request: &Request) -> Answered<Answer> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        for attempt in 1..=ATTEMPTS {
            match self.provider.exchange(request) {
                Ok(answer) if !is_busy(answer.status) => return Ok(answer),
                Ok(_) if attempt < ATTEMPTS => std::thread::sleep(self.pause * attempt),
                Err(NoAnswer::TooLong) => return Err(ProviderError::Unintelligible),
                Ok(_) | Err(NoAnswer::AddressRefused | NoAnswer::Silent) => break,
            }
        }
        Err(ProviderError::Unreachable)
    }

    /// Make one call of the interface with `body` as JSON; only an answer of success is one.
    pub(super) fn call(
        &self,
        caller: Caller<'_>,
        method: &str,
        target: &str,
        body: Option<&Value>,
    ) -> Answered<Answer> {
        let answer = self.send(&request(caller, method, target, body))?;
        match answer.status {
            200..=299 => Ok(answer),
            404 => Err(ProviderError::Missing),
            status => Err(ProviderError::Refused(status)),
        }
    }
}

/// Whether the provider could not look at the call: it did not do it.
const fn is_busy(status: u16) -> bool {
    matches!(status, 429 | 500 | 502 | 503)
}

/// The request of a call.
pub fn request(caller: Caller<'_>, method: &str, target: &str, body: Option<&Value>) -> Request {
    let mut sent = Request {
        method: method.to_owned(),
        target: target.to_owned(),
        ..Request::default()
    }
    .header("accept", "application/json");
    sent = match caller {
        Caller::Nobody => sent,
        Caller::Key(key) => sent.header("x-api-key", key.expose()),
        Caller::Token(token) => sent.header("authorization", &format!("Bearer {}", token.expose())),
        Caller::Session(cookies) => sent.header("cookie", cookies.expose()),
    };
    if let Some(body) = body {
        let kind = if method == "PATCH" {
            "application/merge-patch+json"
        } else {
            "application/json"
        };
        sent = sent.header("content-type", kind);
        sent.body = body.to_string().into_bytes();
    }
    sent
}

/// The JSON of an answer.
pub fn read<T: DeserializeOwned>(answer: &Answer) -> Answered<T> {
    serde_json::from_slice(&answer.body).map_err(|_| ProviderError::Unintelligible)
}

/// One page of a list.
#[derive(serde::Deserialize)]
struct Page<T> {
    data: Vec<T>,
    pagination: Pages,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pages {
    total_pages: usize,
}

/// Every entry of the list `path`, whose query is `query`, page after page as `ask` gives them, until
/// `is_enough` says so of a page.
pub fn every_page<T: DeserializeOwned>(
    path: &str,
    query: &str,
    ask: impl Fn(&str) -> Answered<Answer>,
    is_enough: impl Fn(&[T]) -> bool,
) -> Answered<Vec<T>> {
    let mut entries = Vec::new();
    for number in 1..=MOST_PAGES {
        let answer = ask(&format!(
            "{path}?pagination[limit]={PAGE}&pagination[page]={number}{query}"
        ))?;
        let page: Page<T> = read(&answer)?;
        let ends = page.data.is_empty() || number >= page.pagination.total_pages || is_enough(&page.data);
        entries.extend(page.data);
        if ends {
            return Ok(entries);
        }
    }
    // A list without end is not one.
    Err(ProviderError::Unintelligible)
}
