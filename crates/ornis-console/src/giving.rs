//! What becomes of an order after its session, its token and its origin were checked: it is carried out once (ADM-1.7), at once or
//! after a fresh sign-in (ADM-1.8).

use crate::answer::Answer;
use crate::asked::Asked;
use crate::choice::chosen_by;
use crate::console::Console;
use crate::document::{Form, Operation, is_identifier};
use crate::orders::{Arrival, Outcome};
use crate::problem::Refusal;
use crate::program::{Call, Fresh, Given, Look, Program};
use crate::sessions::{Seen, SessionKey, Waiting};
use crate::ticket::Key;

/// Settles an order also when what carries it out never comes back.
pub(crate) struct Arrived<'a, P: Program> {
    console: &'a Console<P>,
    order: &'a str,
    outcome: Option<Outcome>,
}

impl<'a, P: Program> Arrived<'a, P> {
    /// The order `order` of `console` is being carried out.
    pub fn new(console: &'a Console<P>, order: &'a str) -> Self {
        Self {
            console,
            order,
            outcome: None,
        }
    }

    /// It ended with `done`.
    pub fn end(mut self, done: &Result<Given, Refusal>) {
        self.outcome = Some(outcome_of(done));
    }
}

impl<P: Program> Drop for Arrived<'_, P> {
    fn drop(&mut self) {
        let outcome = self.outcome.take();
        let outcome = outcome.unwrap_or_else(|| Outcome::Refused(Box::new(Refusal::failed())));
        self.console.orders.settle(self.order, outcome);
    }
}

/// What is known of an order once it was carried out, or was not.
fn outcome_of(done: &Result<Given, Refusal>) -> Outcome {
    match done {
        Ok(given) => Outcome::Accepted {
            task: given.task.clone(),
            had_answer: given.body.is_some() && given.task.is_none(),
        },
        Err(refusal) => Outcome::Refused(Box::new(refusal.clone())),
    }
}

impl<P: Program> Console<P> {
    /// Give an order once (ADM-1.7).
    pub(crate) fn order(
        &self,
        asked: &Asked,
        operation: &Operation,
        (key, session): (SessionKey, Seen),
        call: Call,
    ) -> Result<Answer, Refusal> {
        let order = asked.header("ornis-order").filter(|order| is_identifier(order));
        let order = order.ok_or(Refusal::malformed())?;
        match self
            .orders
            .arrive(order, (key, |one| self.sessions.lasts(one)), digest_of(asked))
        {
            Arrival::New => {}
            Arrival::Again(outcome) => return self.again(operation, (key, &session), &call, outcome),
            Arrival::Refused => return Err(Refusal::order_refused()),
            Arrival::TooMany => return Err(Refusal::new(429)),
        }
        let arrived = Arrived::new(self, order);
        let done = self.carry_out(operation, (key, &session), call, order);
        arrived.end(&done.as_ref().map(|(given, _)| given.clone()).map_err(Clone::clone));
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
    fn again(
        &self,
        operation: &Operation,
        (key, session): (SessionKey, &Seen),
        call: &Call,
        outcome: Outcome,
    ) -> Result<Answer, Refusal> {
        match outcome {
            Outcome::Pending => Err(Refusal::failed()),
            Outcome::Refused(refusal) => Err(*refusal),
            Outcome::Accepted { task: Some(task), .. } => {
                // Who may give the order now, as when it came the first time. While a task goes on that nothing may follow, only
                // the progress is read, with the role of the last request: the order was carried out, and that is its outcome.
                let program = self.program()?;
                let why = program.busy().map_or(Look::Changing, |_| Look::Reading);
                let person = self.look_for(&program, (key, session), (operation, why))?;
                let state = program.task(&task, (&person, key)).ok_or(Refusal::absent())?;
                Ok(Answer::json(202, &state))
            }
            // What it answered was given once, and is kept nowhere.
            Outcome::Accepted { had_answer: true, .. } => Err(Refusal::absent()),
            Outcome::Accepted { .. } => match operation.form {
                // The answer that did not arrive had the cookie of the choice.
                Form::Json(status) if operation.name == "setLanguage" => {
                    Ok(Answer::empty(status).with("set-cookie", chosen_by(call)?))
                }
                Form::Json(status) => Ok(Answer::empty(status)),
                _ => Err(Refusal::failed()),
            },
        }
    }

    /// Carry out the order of `call`, or keep it until a fresh sign-in; with it, the cookie that it changes.
    fn carry_out(
        &self,
        operation: &Operation,
        (key, session): (SessionKey, &Seen),
        call: Call,
        order: &str,
    ) -> Result<(Given, Option<String>), Refusal> {
        if operation.name == "signOut" {
            // Whoever leaves may do so also when its roles cannot be read any more.
            return Ok((Given::default(), Some(self.sign_out(key))));
        }
        let program = self.program()?;
        let person = self.look(&program, (key, session), operation)?;
        let call = Call { person, ..call };
        match operation.name.as_str() {
            "setLanguage" => return Ok((Given::default(), Some(chosen_by(&call)?))),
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
