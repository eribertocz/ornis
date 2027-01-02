//! The order that waits for a fresh sign-in (ADM-1.8): it is carried out exactly as it was given, once, and only by its person.

use crate::answer::Answer;
use crate::asked::Asked;
use crate::attempts::Purpose;
use crate::console::Console;
use crate::giving::Arrived;
use crate::problem::{Problem, Refusal};
use crate::program::{Call, Fresh, Given, Look, Person, Program, SignedIn};
use crate::sessions::{SessionKey, Waiting};
use ornis_random::TaskIdentifier;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::SystemTime;

impl<P: Program> Console<P> {
    /// Send the browser to the fresh sign-in of the order that waits.
    pub(crate) fn confirm(&self, asked: &Asked, key: SessionKey, call: &Call) -> Result<Answer, Refusal> {
        let Some(waiting) = self.sessions.waiting(key) else {
            return Ok(Answer::to("/"));
        };
        let purpose = Purpose::Confirm {
            session: key,
            order: waiting.order,
        };
        self.begin(asked, purpose, Some(&call.person))
    }

    /// Send the browser to the fresh sign-in after which the person of `call` makes another passkey (ADM-5.1). It is no order: by
    /// itself it changes nothing, and what waits in the session stays there.
    pub(crate) fn open_passkey(&self, asked: &Asked, call: &Call) -> Result<Answer, Refusal> {
        self.program()?.needs_confirmation(call)?;
        let purpose = Purpose::Passkey {
            session: call.session,
            asked: self.clock.now(),
        };
        self.begin(asked, purpose, Some(&call.person))
    }

    /// The return of that sign-in: the page of the provider where that person, and no other, makes it.
    pub(crate) fn passkey_page(
        &self,
        (session, asked): (SessionKey, SystemTime),
        signed_in: SignedIn,
    ) -> Option<String> {
        let person = self.sessions.get(session).ok()?.person;
        let program = self.program().ok()?;
        let call = Call {
            operation: "openOwnPasskey".to_owned(),
            path: BTreeMap::new(),
            query: BTreeMap::new(),
            body: None,
            person: person.clone(),
            session,
            language: program.language().code().to_owned(),
            identifier: TaskIdentifier::draw(self.randomness.as_ref()).ok()?,
        };
        let waiting = Waiting {
            order: String::new(),
            call,
            asked,
        };
        let given = self
            .carry_out_confirmed(session, &waiting, &person, Some(signed_in))
            .ok()?;
        given.body?.as_str().map(str::to_owned)
    }

    /// The return of that sign-in: the page of the order. `None` when nothing waits for it any more.
    pub(crate) fn confirmed(&self, (key, order): (SessionKey, &str), signed_in: Option<SignedIn>) -> Option<String> {
        let waiting = self.sessions.take_waiting(key, order)?;
        let person = self.sessions.get(key).ok()?.person;
        // From here on whoever asks for it hears that it is being carried out, and never that it was refused.
        self.orders.go_on(order);
        let arrived = Arrived::new(self, order);
        let call = &waiting.call;
        let done = self.carry_out_confirmed(key, &waiting, &person, signed_in);
        arrived.end(&done);
        let program = self.program().ok()?;
        let outcome = done
            .as_ref()
            .err()
            .map_or("done", |refusal| refusal.code.unwrap_or("refused"));
        program.log(call.identifier, &call.operation, outcome);
        if let Ok(Given { task: Some(task), .. }) = &done {
            return Some(format!("/tasks/{task}"));
        }
        self.sessions.keep_answer(key, answer_of(call, done));
        Some(self.page_of(call))
    }

    fn carry_out_confirmed(
        &self,
        key: SessionKey,
        waiting: &Waiting,
        person: &Person,
        signed_in: Option<SignedIn>,
    ) -> Result<Given, Refusal> {
        let signed_in = signed_in.ok_or(Refusal::unconfirmed())?;
        let is_same = (&signed_in.person.issuer, &signed_in.person.subject) == (&person.issuer, &person.subject);
        let is_later = signed_in.sign_in.instant.is_some_and(|instant| {
            waiting
                .asked
                .duration_since(instant)
                .map_or(true, |before| before < signed_in.behind)
        });
        // It is also later than the sign-in that this session had, as the provider itself counts the time.
        let is_new = |instant| self.sessions.signs_in_again(key, instant);
        if !is_same || !is_later || !signed_in.sign_in.instant.is_some_and(is_new) {
            return Err(Refusal::unconfirmed());
        }
        // From here on this is the session of the provider that signing out ends.
        self.sessions.is_now(key, signed_in.person.clone());
        let program = self.program()?;
        if let Some(busy) = program.busy() {
            return Err(busy);
        }
        let looked = program
            .look(&signed_in.person, Look::Changing)
            .map_err(|_| Refusal::failed())?;
        let person = looked.ok_or(Refusal::not_allowed())?;
        let operation = self
            .document
            .operations()
            .iter()
            .find(|one| one.name == waiting.call.operation);
        if !operation.ok_or(Refusal::failed())?.allowed.has(&person.roles) {
            return Err(Refusal::not_allowed());
        }
        let call = Call {
            person,
            ..waiting.call.clone()
        };
        let fresh = Fresh {
            sign_in: signed_in.sign_in,
            asked: waiting.asked,
        };
        program.answer(&call, Some(&fresh))
    }

    /// The page of the console of `call`, which the document gives: one of a closed list, with the values of its own path, whose
    /// form was already checked.
    fn page_of(&self, call: &Call) -> String {
        let operation = self.document.operations().iter().find(|one| one.name == call.operation);
        let page = operation.and_then(|operation| operation.page.clone());
        let page = page.unwrap_or_else(|| "/".to_owned());
        call.path
            .iter()
            .fold(page, |page, (name, value)| page.replace(&format!("{{{name}}}"), value))
    }
}

/// `Confirmed` of the document.
fn answer_of(call: &Call, done: Result<Given, Refusal>) -> Value {
    let (state, problem, given) = match done {
        Ok(given) => ("done", None, given),
        Err(refusal) => {
            let problem = Problem {
                refusal,
                identifier: call.identifier,
            };
            ("refused", Some(problem.written()), Given::default())
        }
    };
    let once = |name: &str| given.body.clone().filter(|_| given.once == Some(name));
    json!({
        "operation": call.operation,
        "state": state,
        "problem": problem,
        "link": once("link"),
        "recovery_key": once("recovery_key"),
        "parameters": given.parameters,
        "notes": given.notes,
    })
}
