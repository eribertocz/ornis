//! The one place where a request of an operation is checked: its origin, its session, its permission, its order and its fresh
//! sign-in, in this order (ADM-1.4, ADM-1.7, ADM-1.8). What is after it does what was asked, and checks nothing of this.

use crate::answer::{Answer, Content};
use crate::asked::Asked;
use crate::console::Console;
use crate::document::{Allowed, Form, Operation};
use crate::orders::Outcome;
use crate::problem::Refusal;
use crate::program::{Call, Look, Person, Program};
use crate::sessions::{Gone, Seen, SessionKey};
use ornis_random::TaskIdentifier;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The cookie of the session, as the document names it.
pub(crate) const COOKIE: &str = "__Host-ornis";

impl<P: Program> Console<P> {
    /// Answer a request of `operation`, and leave a line of how it ended.
    pub(crate) fn operate(
        &self,
        asked: &Asked,
        (operation, path): (&Operation, BTreeMap<String, String>),
        identifier: TaskIdentifier,
    ) -> Answer {
        let is_heard = self.sessions.works(asked.cookie(COOKIE));
        let answered = self.checked(asked, (operation, path), identifier);
        if operation.is_order() || answered.is_err() {
            let outcome = match &answered {
                Ok(answer) => answer.status.to_string(),
                Err(refusal) => refusal.code.map_or_else(|| refusal.status.to_string(), str::to_owned),
            };
            self.tell(identifier, (&operation.name, &outcome), is_heard);
        }
        answered.unwrap_or_else(|refusal| match operation.form {
            // The browser itself opened it: the console says what there is to say (ADM-1.1).
            Form::Address if refusal.status != 500 => Answer::to("/"),
            Form::Address | Form::Page => {
                let page = self.pages(asked).map(|pages| pages.not_signed_in(500, identifier));
                page.unwrap_or_else(|refusal| Answer::refused(refusal, identifier))
            }
            _ => Answer::refused(refusal, identifier),
        })
    }

    fn checked(
        &self,
        asked: &Asked,
        (operation, path): (&Operation, BTreeMap<String, String>),
        identifier: TaskIdentifier,
    ) -> Result<Answer, Refusal> {
        let is_of_the_console = if operation.is_order() {
            asked.is_of(&self.site)
        } else {
            !asked.is_from_another_page()
        };
        if operation.allowed == Allowed::Anyone {
            // It changes nothing: a link of another page may lead to it.
            return self.open_to_all(operation, asked, identifier);
        }
        if !is_of_the_console {
            return Err(Refusal::of_another_origin());
        }
        let found = self.sessions.find(asked.cookie(COOKIE));
        let (key, session) = found.map_err(|gone| Refusal::signed_out(gone.reason()))?;
        let has_token = |token: &str| session.token.is(token);
        if operation.is_order() && !asked.header("ornis-session").is_some_and(has_token) {
            return Err(Refusal::of_another_origin());
        }
        // A stream is asked by the page alone, and its request cannot say it.
        if !asked.is_background() && operation.form != Form::Events {
            self.sessions.is_used(key, asked.from);
        }
        let call = Call {
            operation: operation.name.clone(),
            query: query_of(operation, asked),
            path,
            body: body_of(operation, asked)?,
            person: session.person.clone(),
            session: key,
            language: self.language_of(asked)?.code().to_owned(),
            identifier,
        };
        if operation.is_order() {
            return self.order(asked, operation, (key, session), call);
        }
        let person = self.look(self.program()?.as_ref(), (key, &session), operation)?;
        let call = Call { person, ..call };
        match operation.name.as_str() {
            "confirm" => self.confirm(asked, key, &call),
            "openOwnPasskey" => self.open_passkey(asked, &call),
            _ => self.read(operation, (key, &session), call),
        }
    }

    /// The person of a session as it is now, when it may ask for `operation` (ADM-1.1).
    pub(crate) fn look(
        &self,
        program: &P,
        seen: (SessionKey, &Seen),
        operation: &Operation,
    ) -> Result<Person, Refusal> {
        let has_roles = matches!(operation.allowed, Allowed::Roles(_));
        // Whoever signed in may read its session, choose its language and leave, also while the provider is away.
        let why = if operation.is_order() && has_roles {
            Look::Changing
        } else {
            Look::Reading
        };
        self.look_for(program, seen, (operation, why))
    }

    /// The same, for `why`.
    pub(crate) fn look_for(
        &self,
        program: &P,
        (key, session): (SessionKey, &Seen),
        (operation, why): (&Operation, Look),
    ) -> Result<Person, Refusal> {
        let is_answer = program.is_answer(&operation.name, key);
        let why = if is_answer { Look::Reading } else { why };
        // Before anybody is asked about the role: it could not be read now.
        if let Some(busy) = program.busy().filter(|_| why == Look::Changing) {
            return Err(busy);
        }
        let looked = program.look(&session.person, why).map_err(|_| Refusal::failed())?;
        let Some(person) = looked else {
            self.sessions.end(key, Gone::Ended);
            return Err(Refusal::signed_out(Gone::Ended.reason()));
        };
        if person != session.person {
            self.sessions.is_now(key, person.clone());
        }
        let is_allowed = operation.allowed.has(&person.roles);
        is_allowed.then_some(person).ok_or(Refusal::not_allowed())
    }

    /// Answer an operation that only reads.
    fn read(&self, operation: &Operation, (key, session): (SessionKey, &Seen), call: Call) -> Result<Answer, Refusal> {
        match (operation.name.as_str(), operation.form) {
            ("getSession", _) => Ok(Answer::json(200, &self.written_session(key, session, &call)?)),
            ("getOrder", _) => {
                let state = self.orders.of(call.value("order"), key)?;
                Ok(Answer::json(200, &self.state_of(state, call.identifier)))
            }
            ("getTask", _) => {
                let task = self.program()?.task(call.value("task"), (&call.person, key));
                Ok(Answer::json(200, &task.ok_or(Refusal::absent())?))
            }
            (_, Form::Events) => {
                let task = call.value("task");
                let seen = self.program()?.task(task, (&call.person, key));
                seen.ok_or(Refusal::absent())?;
                let mut answer = Answer::whole(200, "text/event-stream", "");
                answer.content = Content::Events {
                    task: task.to_owned(),
                    session: key,
                };
                Ok(answer)
            }
            (_, form) => {
                let given = self.program()?.answer(&call, None)?;
                match (form, given.body) {
                    (Form::Address, Some(Value::String(address))) => Ok(Answer::to(&address)),
                    (Form::Json(status), Some(body)) => Ok(Answer::json(status, &body)),
                    _ => Err(Refusal::failed()),
                }
            }
        }
    }

    /// `Session` of the document.
    fn written_session(&self, key: SessionKey, session: &Seen, call: &Call) -> Result<Value, Refusal> {
        let facts = self.program()?.facts();
        let (person, language) = (&call.person, &call.language);
        let roles: Vec<&str> = person.roles.iter().map(|role| role.key()).collect();
        Ok(json!({
            "name": person.name,
            "organization": facts.organization,
            "roles": roles,
            "language": language,
            "token": session.token.expose(),
            "network": facts.network,
            "dashboards": facts.dashboards,
            "confirmed": self.sessions.has_answer(key),
        }))
    }

    /// `OrderState` of the document.
    fn state_of(&self, outcome: Option<Outcome>, identifier: TaskIdentifier) -> Value {
        let (state, task, problem) = match outcome {
            None => ("unknown", None, None),
            Some(Outcome::Pending) => ("pending", None, None),
            Some(Outcome::Accepted { task, .. }) => ("accepted", task, None),
            Some(Outcome::Refused(refusal)) => {
                let refusal = *refusal;
                (
                    "refused",
                    None,
                    Some(crate::problem::Problem { refusal, identifier }.written()),
                )
            }
        };
        json!({ "state": state, "task": task, "problem": problem })
    }
}

/// What the address says after `?` of what the document names; any other name is no part of the call.
fn query_of(operation: &Operation, asked: &Asked) -> BTreeMap<String, String> {
    let named = operation.query.iter();
    named
        .filter_map(|name| Some((name.clone(), asked.query(name)?)))
        .collect()
}

/// The body of `asked`: JSON when the operation takes one, and nothing otherwise.
fn body_of(operation: &Operation, asked: &Asked) -> Result<Option<Value>, Refusal> {
    if !operation.has_body {
        return if asked.body.is_empty() {
            Ok(None)
        } else {
            Err(Refusal::malformed())
        };
    }
    if asked.header("content-type") != Some("application/json") {
        return Err(Refusal::malformed());
    }
    serde_json::from_slice(&asked.body)
        .map(Some)
        .map_err(|_| Refusal::malformed())
}
