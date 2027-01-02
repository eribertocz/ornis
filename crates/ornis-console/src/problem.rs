//! Why something was not done, as the document writes it (`Problem`, EXP-4.1).

use ornis_random::TaskIdentifier;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Why a request was refused, or failed. Nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The status of HTTP.
    pub status: u16,
    /// The code of the registry, when it has one.
    pub code: Option<&'static str>,
    /// The key of its text, without `.happened` and `.next`.
    pub text: Option<&'static str>,
    /// The key of its step, when it has one of its own in the place of that of `text`.
    pub next: Option<&'static str>,
    /// The words of that text. Never a secret.
    pub parameters: BTreeMap<String, String>,
    /// Why there is no session, only with the status 401.
    pub session: Option<&'static str>,
    /// The task that holds the lock (`BusyTask`), only with `ORN_ADM_BUSY`.
    pub task: Option<Box<Value>>,
}

impl Refusal {
    /// One with the status `status` and nothing to say.
    pub const fn new(status: u16) -> Self {
        Self {
            status,
            code: None,
            text: None,
            next: None,
            parameters: BTreeMap::new(),
            session: None,
            task: None,
        }
    }

    /// The same with the code `code`.
    #[must_use]
    pub const fn with_code(mut self, code: &'static str) -> Self {
        self.code = Some(code);
        self
    }

    /// The same with the text `text`.
    #[must_use]
    pub const fn with_text(mut self, text: &'static str) -> Self {
        self.text = Some(text);
        self
    }

    /// The same with the step `next`, of its own.
    #[must_use]
    pub const fn with_step(mut self, next: &'static str) -> Self {
        self.next = Some(next);
        self
    }

    /// The same with the word `name` of its text.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        self.parameters.insert(name.to_owned(), value.into());
        self
    }

    /// The person has no session, for this `reason`.
    pub(crate) const fn signed_out(reason: &'static str) -> Self {
        let mut refusal = Self::new(401);
        refusal.session = Some(reason);
        refusal
    }

    /// No role of the person reaches it.
    pub const fn not_allowed() -> Self {
        Self::new(403)
    }

    /// It came from another place than the console (ADM-1.4).
    pub(crate) const fn of_another_origin() -> Self {
        Self::new(403).with_code("ORN_ADM_ORIGIN_REFUSED")
    }

    /// The identifier of the order was used before (ADM-1.7), or it is of something that changed since (ADM-6.6).
    pub const fn order_refused() -> Self {
        Self::new(409).with_code("ORN_ADM_ORDER_REFUSED")
    }

    /// It needs a fresh sign-in (ACS-3.5).
    pub const fn unconfirmed() -> Self {
        Self::new(403).with_code("ORN_ACS_CONFIRMATION_REQUIRED")
    }

    /// Another task holds the lock (ADM-7.1): `task`, as `BusyTask` writes it.
    pub fn busy(task: Option<Value>) -> Self {
        let mut refusal = Self::new(409).with_code("ORN_ADM_BUSY").with_text("error.busy");
        refusal.task = task.map(Box::new);
        refusal
    }

    /// What the address names does not exist.
    pub const fn absent() -> Self {
        Self::new(404)
    }

    /// The request is not one that the console makes.
    pub const fn malformed() -> Self {
        Self::new(400)
    }

    /// `ornis` could not do it.
    pub const fn failed() -> Self {
        Self::new(500)
    }
}

/// A refusal as it is answered: with the identifier of the request that caused it (ARC-4.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Why.
    pub refusal: Refusal,
    /// The identifier of the request.
    pub identifier: TaskIdentifier,
}

impl Problem {
    /// The schema `Problem` of the document.
    pub fn written(&self) -> Value {
        let refusal = &self.refusal;
        let mut problem = Map::new();
        problem.insert("status".into(), refusal.status.into());
        problem.insert("code".into(), json!(refusal.code));
        problem.insert("text".into(), json!(refusal.text));
        problem.insert("parameters".into(), json!(refusal.parameters));
        problem.insert("identifier".into(), self.identifier.to_string().into());
        problem.extend(refusal.next.map(|next| ("next".to_owned(), next.into())));
        problem.extend(refusal.session.map(|reason| ("session".to_owned(), reason.into())));
        problem.extend(refusal.task.clone().map(|task| ("task".to_owned(), *task)));
        problem.into()
    }
}
