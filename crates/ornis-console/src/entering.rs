//! Signing in and out (ADM-1.3, ADM-1.4, ADM-2.6).

use crate::answer::Answer;
use crate::asked::Asked;
use crate::attempts::{LASTS, Purpose};
use crate::console::Console;
use crate::document::Operation;
use crate::gate::COOKIE;
use crate::pages;
use crate::problem::Refusal;
use crate::program::{Person, Program, Returned, SignedIn};
use crate::sessions::{Gone, SessionKey};
use ornis_random::TaskIdentifier;

/// The cookie of a sign-in in progress.
pub(crate) const IN_PROGRESS: &str = "__Host-ornis-sign-in";
const HOME: &str = "/";

/// The cookie `name` with `value`, that only the browser reads. `same_site` says from where it is sent.
pub(crate) fn cookie(name: &str, value: &str, same_site: &str, seconds: Option<u64>) -> String {
    let lasts = seconds
        .map(|seconds| format!("; Max-Age={seconds}"))
        .unwrap_or_default();
    format!("{name}={value}; Path=/; Secure; HttpOnly; SameSite={same_site}{lasts}")
}

/// The end of the cookie `name`.
fn no_cookie(name: &str, same_site: &str) -> String {
    cookie(name, "", same_site, Some(0))
}

impl<P: Program> Console<P> {
    /// The operations that need no session.
    pub(crate) fn open_to_all(&self, operation: &Operation, asked: &Asked) -> Result<Answer, Refusal> {
        match operation.name.as_str() {
            "signIn" => {
                let earlier = self.sessions.find(asked.cookie(COOKIE)).ok().map(|(key, _)| key);
                self.begin(asked, Purpose::Enter(earlier), None)
            }
            "leaveProvider" => Ok(self.leave_provider(asked)),
            _ => Err(Refusal::failed()),
        }
    }

    /// Send the browser to the provider for `purpose`, with the cookie that ties its return to it.
    pub(crate) fn begin(&self, asked: &Asked, purpose: Purpose, fresh: Option<&Person>) -> Result<Answer, Refusal> {
        let (address, attempt) = self.program()?.begin(fresh).map_err(|_| Refusal::failed())?;
        let begun = self
            .attempts
            .begin(asked.from, purpose, attempt)
            .map_err(|_| Refusal::failed())?;
        // The return comes from another site, so a strict cookie would not come with it.
        let tied = cookie(IN_PROGRESS, begun.expose(), "Lax", Some(LASTS.as_secs()));
        Ok(Answer::to(&address).with("set-cookie", tied))
    }

    /// The return from the provider, once for each sign-in.
    pub(crate) fn signed_in(&self, asked: &Asked, identifier: TaskIdentifier) -> Answer {
        let attempt = self.attempts.take(asked.cookie(IN_PROGRESS));
        let answered = attempt.and_then(|(purpose, attempt)| match purpose {
            Purpose::Enter(earlier) => self.enter(earlier, self.finished(attempt, asked)?),
            Purpose::Confirm { session, order } => {
                let signed_in = self.finished(attempt, asked);
                self.confirmed((session, &order), signed_in)
                    .map(|address| pages::going_on(&address))
            }
        });
        if let Ok(program) = self.program() {
            let outcome = if answered.is_some() { "done" } else { "refused" };
            program.log(identifier, "signedIn", outcome);
        }
        let answer = answered.unwrap_or_else(|| pages::not_signed_in(403));
        answer.with("set-cookie", no_cookie(IN_PROGRESS, "Lax"))
    }

    fn finished(&self, attempt: P::Attempt, asked: &Asked) -> Option<SignedIn> {
        let (state, code) = (asked.query("state")?, asked.query("code")?);
        let returned = Returned {
            state: &state,
            code: &code,
        };
        self.program().ok()?.finish(attempt, &returned).ok()
    }

    /// Open the session of who signed in, always a new one; the one that this browser had ends.
    fn enter(&self, earlier: Option<SessionKey>, signed_in: SignedIn) -> Option<Answer> {
        let language = self.program().ok()?.language();
        let session = self.sessions.open(signed_in.person, language).ok()?;
        if let Some(earlier) = earlier {
            self.sessions.end(earlier, Gone::Absent);
        }
        Some(pages::going_on(HOME).with("set-cookie", cookie(COOKIE, session.expose(), "Strict", None)))
    }

    /// End the session `key`: the cookie that takes the place of its own, with which the browser ends that of the provider.
    pub(crate) fn sign_out(&self, key: SessionKey) -> String {
        self.sessions.leave(key).map_or_else(
            || no_cookie(COOKIE, "Strict"),
            |way| cookie(COOKIE, way.expose(), "Strict", Some(60)),
        )
    }

    /// End the session of the provider of who has just signed out. Without such a person nothing ends.
    fn leave_provider(&self, asked: &Asked) -> Answer {
        let person = self.sessions.take_leaving(asked.cookie(COOKIE));
        let Some(person) = person else {
            return Answer::to(HOME);
        };
        let address = self.program().ok().and_then(|program| program.leave(&person));
        Answer::to(address.as_deref().unwrap_or(HOME)).with("set-cookie", no_cookie(COOKIE, "Strict"))
    }
}
