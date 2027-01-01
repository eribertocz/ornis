//! What a request is answered.

use crate::problem::{Problem, Refusal};
use crate::sessions::SessionKey;
use bytes::Bytes;
use ornis_random::TaskIdentifier;
use serde_json::Value;
use std::fmt;

/// The body of an answer.
#[derive(Clone)]
pub enum Content {
    /// All of it.
    Whole(Bytes),
    /// The events of this task, for this session, until it ends.
    Events {
        /// The task.
        task: String,
        /// Who watches it.
        session: SessionKey,
    },
}

/// An answer, without the headers that every one has.
#[derive(Clone)]
pub struct Answer {
    /// The status of HTTP.
    pub status: u16,
    /// Its own headers.
    pub headers: Vec<(&'static str, String)>,
    /// Its body.
    pub content: Content,
}

impl fmt::Debug for Answer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A cookie or a link may be inside (PRI-6).
        write!(formatter, "Answer({})", self.status)
    }
}

/// An answer that nothing between here and the browser keeps.
const NOT_KEPT: (&str, &str) = ("cache-control", "no-store");

impl Answer {
    /// One with the status `status` and no body.
    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: vec![(NOT_KEPT.0, NOT_KEPT.1.to_owned())],
            content: Content::Whole(Bytes::new()),
        }
    }

    /// One whose body is `bytes`, of the type `kind`.
    pub fn whole(status: u16, kind: &str, bytes: impl Into<Bytes>) -> Self {
        let mut answer = Self::empty(status).with("content-type", kind);
        answer.content = Content::Whole(bytes.into());
        answer
    }

    /// The JSON `value`.
    pub fn json(status: u16, value: &Value) -> Self {
        Self::whole(status, "application/json", value.to_string())
    }

    /// The way to `address`.
    pub fn to(address: &str) -> Self {
        Self::empty(303).with("location", address)
    }

    /// Why the request `identifier` was refused.
    pub fn refused(refusal: Refusal, identifier: TaskIdentifier) -> Self {
        let status = refusal.status;
        let problem = Problem { refusal, identifier };
        Self::whole(status, "application/problem+json", problem.written().to_string())
    }

    /// The same with one more header.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    /// The value of the header `name`.
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(known, _)| *known == name);
        found.map(|(_, value)| value.as_str())
    }

    /// Its body, when it is not a stream.
    pub fn body(&self) -> &[u8] {
        match &self.content {
            Content::Whole(bytes) => bytes,
            Content::Events { .. } => &[],
        }
    }
}
