//! The one place where a request of an operation is checked: its origin, its session, its permission, its order and its fresh
//! sign-in, in this order (ADM-1.4, ADM-1.7, ADM-1.8). What is after it does what was asked, and checks nothing of this.

use crate::answer::{Answer, Content};
use crate::asked::Asked;
use crate::console::Console;
use crate::document::{Allowed, Form, Operation, is_identifier};
use crate::orders::{Arrival, Outcome};
use crate::problem::Refusal;
use crate::program::{Call, Fresh, Given, Look, Person, Program};
use crate::sessions::{Gone, Session, SessionKey, Waiting};
use crate::ticket::Key;
use ornis_random::TaskIdentifier;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The cookie of the session, as the document names it.
pub(crate) const COOKIE: &str = "__Host-ornis";

/// Settles an order also when what carries it out never comes back.
struct Arrived<'a, P: Program> {
    console: &'a Console<P>,
    order: &'a str,
    outcome: Option<Outcome>,
}

impl<P: Program> Drop for Arrived<'_, P> {
    fn drop(&mut self) {
        let outcome = self.outcome.take();
        let outcome = outcome.unwrap_or_else(|| Outcome::Refused(Box::new(Refusal::failed())));
        self.console.orders.settle(self.order, outcome);
    }
}

/// What is known of an order once it was carried out, or was not.
pub(crate) fn outcome_of(done: &Result<Given, Refusal>) -> Outcome {
    match done {
        Ok(given) => Outcome::Accepted {
            task: given.task.clone(),
            had_answer: given.body.is_some() && given.task.is_none(),
        },
        Err(refusal) => Outcome::Refused(Box::new(refusal.clone())),
    }
}

impl<P: Program> Console<P> {
    /// Answer a request of `operation`, and leave a line of how it ended.
    pub(crate) fn operate(
        &self,
        asked: &Asked,
        (operation, path): (&Operation, BTreeMap<String, String>),
        identifier: TaskIdentifier,
    ) -> Answer {
        let answered = self.checked(asked, (operation, path), identifier);
        if let Ok(program) = self.program()
            && (operation.is_order() || answered.is_err())
        {
            let outcome = match &answered {
                Ok(answer) => answer.status.to_string(),
                Err(refusal) => refusal.code.map_or_else(|| refusal.status.to_string(), str::to_owned),
            };
            program.log(identifier, &operation.name, &outcome);
        }
        answered.unwrap_or_else(|refusal| match operation.form {
            // The browser itself opened it: the console says what there is to say (ADM-1.1).
            Form::Address if refusal.status != 500 => Answer::to("/"),
            Form::Address => crate::pages::not_signed_in(500),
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
            return self.open_to_all(operation, asked);
        }
        if !is_of_the_console {
            return Err(Refusal::of_another_origin());
        }
        let found = self.sessions.find(asked.cookie(COOKIE));
        let (key, session) = found.map_err(|gone| Refusal::signed_out(gone.reason()))?;
        if operation.is_order()
            && !asked
                .header("ornis-session")
                .is_some_and(|token| session.token.is(token))
        {
            return Err(Refusal::of_another_origin());
        }
        // A stream is asked by the page alone, and its request cannot say it.
        if !asked.is_background() && operation.form != Form::Events {
            self.sessions.is_used(key);
        }
        let call = Call {
            operation: operation.name.clone(),
            query: query_of(operation, asked),
            path,
            body: body_of(operation, asked)?,
            person: session.person.clone(),
            language: session.language.clone(),
            identifier,
        };
        if operation.is_order() {
            return self.order(asked, operation, (key, session), call);
        }
        let person = self.look(self.program()?.as_ref(), (key, &session), operation)?;
        let call = Call { person, ..call };
        if operation.name == "confirm" {
            return self.confirm(asked, key, &call);
        }
        self.read(operation, (key, &session), call)
    }

    /// The person of a session as it is now, when it may ask for `operation` (ADM-1.1).
    pub(crate) fn look(
        &self,
        program: &P,
        (key, session): (SessionKey, &Session),
        operation: &Operation,
    ) -> Result<Person, Refusal> {
        let has_roles = matches!(operation.allowed, Allowed::Roles(_));
        // Whoever signed in may read its session, choose its language and leave, also while the provider is away.
        let why = if operation.is_order() && has_roles {
            Look::Changing
        } else {
            Look::Reading
        };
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

    /// Give an order once (ADM-1.7).
    fn order(
        &self,
        asked: &Asked,
        operation: &Operation,
        (key, session): (SessionKey, Session),
        call: Call,
    ) -> Result<Answer, Refusal> {
        let order = asked.header("ornis-order").filter(|order| is_identifier(order));
        let order = order.ok_or(Refusal::malformed())?;
        match self.orders.arrive(order, key, digest_of(asked)) {
            Arrival::New => {}
            Arrival::Again(outcome) => return self.again(operation, &call, outcome),
            Arrival::Refused => return Err(Refusal::order_refused()),
            Arrival::TooMany => return Err(Refusal::new(429)),
        }
        let mut arrived = Arrived {
            console: self,
            order,
            outcome: None,
        };
        let done = self.carry_out(operation, (key, &session), call, order);
        arrived.outcome = Some(outcome_of(
            &done.as_ref().map(|(given, _)| given.clone()).map_err(Clone::clone),
        ));
        drop(arrived);
        let (given, cookie) = done?;
        let answer = match (operation.form, given.body) {
            (Form::Json(status), Some(body)) => Answer::json(status, &body),
            (Form::Json(status), None) => Answer::empty(status),
            _ => return Err(Refusal::failed()),
        };
        Ok(cookie
            .into_iter()
            .fold(answer, |answer, cookie| answer.with("set-cookie", cookie)))
    }

    /// The outcome of an order that came before: nothing is done.
    fn again(&self, operation: &Operation, call: &Call, outcome: Outcome) -> Result<Answer, Refusal> {
        match outcome {
            Outcome::Pending => Err(Refusal::failed()),
            Outcome::Refused(refusal) => Err(*refusal),
            Outcome::Accepted { task: Some(task), .. } => {
                let state = self.program()?.task(&task, &call.person).ok_or(Refusal::absent())?;
                Ok(Answer::json(202, &state))
            }
            // What it answered was given once, and is kept nowhere.
            Outcome::Accepted { had_answer: true, .. } => Err(Refusal::absent()),
            Outcome::Accepted { .. } => match operation.form {
                Form::Json(status) => Ok(Answer::empty(status)),
                _ => Err(Refusal::failed()),
            },
        }
    }

    /// Carry out the order of `call`, or keep it until a fresh sign-in; with it, the cookie that it changes.
    fn carry_out(
        &self,
        operation: &Operation,
        (key, session): (SessionKey, &Session),
        call: Call,
        order: &str,
    ) -> Result<(Given, Option<String>), Refusal> {
        let program = self.program()?;
        let person = self.look(&program, (key, session), operation)?;
        let call = Call { person, ..call };
        match operation.name.as_str() {
            "signOut" => return Ok((Given::default(), Some(self.sign_out(key)))),
            "setLanguage" => return self.speak(key, &call).map(|given| (given, None)),
            "takeConfirmed" => {
                let answer = self.sessions.take_answer(key).ok_or(Refusal::absent())?;
                return Ok((Given::read(answer), None));
            }
            _ => {}
        }
        if operation.confirmation && program.needs_confirmation(&call)? {
            let waiting = Waiting {
                order: order.to_owned(),
                call,
                asked: self.clock.now(),
            };
            self.sessions.wait(key, waiting);
            return Err(Refusal::unconfirmed());
        }
        program.answer(&call, None::<&Fresh>).map(|given| (given, None))
    }

    fn speak(&self, key: SessionKey, call: &Call) -> Result<Given, Refusal> {
        let language = call.body.as_ref().and_then(|body| body.get("language")?.as_str());
        let known = language.and_then(ornis_catalog::Language::of_code);
        let is_whole = call
            .body
            .as_ref()
            .and_then(Value::as_object)
            .is_some_and(|body| body.len() == 1);
        let language = known.filter(|_| is_whole).ok_or(Refusal::malformed())?;
        self.sessions.speak(key, language.code().to_owned());
        Ok(Given::default())
    }

    /// Answer an operation that only reads.
    fn read(
        &self,
        operation: &Operation,
        (key, session): (SessionKey, &Session),
        call: Call,
    ) -> Result<Answer, Refusal> {
        match (operation.name.as_str(), operation.form) {
            ("getSession", _) => Ok(Answer::json(200, &self.session_of(key, session, &call.person)?)),
            ("getOrder", _) => {
                let state = self.orders.of(call.value("order"), key)?;
                Ok(Answer::json(200, &self.state_of(state, call.identifier)))
            }
            ("getTask", _) => {
                let task = self.program()?.task(call.value("task"), &call.person);
                Ok(Answer::json(200, &task.ok_or(Refusal::absent())?))
            }
            (_, Form::Events) => {
                let task = call.value("task");
                self.program()?.task(task, &call.person).ok_or(Refusal::absent())?;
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
    fn session_of(&self, key: SessionKey, session: &Session, person: &Person) -> Result<Value, Refusal> {
        let facts = self.program()?.facts();
        let roles: Vec<&str> = person.roles.iter().map(|role| role.key()).collect();
        Ok(json!({
            "name": person.name,
            "organization": facts.organization,
            "roles": roles,
            "language": session.language,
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

/// The digest of everything that an order says.
fn digest_of(asked: &Asked) -> Key {
    let mut whole = Vec::new();
    for part in [
        asked.method.as_bytes(),
        asked.path.as_bytes(),
        asked.query.as_bytes(),
        &asked.body,
    ] {
        whole.extend((part.len() as u64).to_be_bytes());
        whole.extend(part);
    }
    Key::of_bytes(&whole)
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
