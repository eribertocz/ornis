//! Signing in and out (ADM-1.3, ADM-1.4, ADM-2.6).

use crate::answer::Answer;
use crate::asked::Asked;
use crate::attempts::{LASTS, Purpose};
use crate::console::Console;
use crate::document::Operation;
use crate::gate::COOKIE;
use crate::problem::Refusal;
use crate::program::{NotSignedIn, Person, Program, Returned, SignedIn};
use crate::sessions::{Gone, SessionKey};
use ornis_random::TaskIdentifier;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The cookie of a sign-in in progress.
pub(crate) const IN_PROGRESS: &str = "__Host-ornis-sign-in";
const HOME: &str = "/";

/// The most that wait for the provider at a time without a session. It is fewer than what answers everybody, so that nobody from
/// outside keeps those who work waiting while the provider is slow.
const MOST: usize = 8;

/// The place of one of them, until its answer.
struct Place<'a>(&'a AtomicUsize);

impl<'a> Place<'a> {
    fn take(places: &'a AtomicUsize) -> Option<Self> {
        let more = |taken: usize| (taken < MOST).then_some(taken + 1);
        let taken = places.try_update(Ordering::SeqCst, Ordering::SeqCst, more);
        taken.ok().map(|_| Self(places))
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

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
    pub(crate) fn open_to_all(
        &self,
        operation: &Operation,
        asked: &Asked,
        identifier: TaskIdentifier,
    ) -> Result<Answer, Refusal> {
        let _place = Place::take(&self.entering).ok_or(Refusal::failed())?;
        match operation.name.as_str() {
            "signIn" => {
                let earlier = self.sessions.find(asked.cookie(COOKIE)).ok().map(|(key, _)| key);
                self.begin(asked, Purpose::Enter(earlier), None)
            }
            "signedIn" => self.signed_in(asked, identifier),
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
    fn signed_in(&self, asked: &Asked, identifier: TaskIdentifier) -> Result<Answer, Refusal> {
        let pages = self.pages(asked)?;
        let attempt = self.attempts.take(asked.cookie(IN_PROGRESS));
        let attempt = attempt.ok_or(NotSignedIn::OtherReturn);
        let came = attempt.and_then(|(purpose, attempt)| self.came_back(purpose, self.finished(attempt, asked)));
        if let Ok(program) = self.program() {
            let outcome = came.as_ref().map_or_else(|why| why.as_str(), |_| "done");
            program.log(identifier, "signedIn", outcome);
        }
        let answer = match came {
            Ok((address, cookie)) => cookie.into_iter().fold(pages.going_on(&address), |answer, cookie| {
                answer.with("set-cookie", cookie)
            }),
            Err(NotSignedIn::Unavailable) => pages.not_signed_in(500, identifier),
            Err(NotSignedIn::OtherReturn | NotSignedIn::Refused) => pages.not_signed_in(400, identifier),
        };
        Ok(answer.with("set-cookie", no_cookie(IN_PROGRESS, "Lax")))
    }

    fn finished(&self, attempt: P::Attempt, asked: &Asked) -> Result<SignedIn, NotSignedIn> {
        let (state, code) = (asked.query("state"), asked.query("code"));
        let returned = Returned {
            state: state.as_deref().ok_or(NotSignedIn::OtherReturn)?,
            code: code.as_deref(),
        };
        let program = self.program().map_err(|_| NotSignedIn::Unavailable)?;
        program.finish(attempt, &returned)
    }

    /// Where the browser goes on after `signed_in`, and the cookie of the session that opened.
    fn came_back(
        &self,
        purpose: Purpose,
        signed_in: Result<SignedIn, NotSignedIn>,
    ) -> Result<(String, Option<String>), NotSignedIn> {
        match (purpose, signed_in) {
            // Whoever sends the browser here with the state of another sign-in says nothing about the order that waits.
            (_, Err(NotSignedIn::OtherReturn)) => Err(NotSignedIn::OtherReturn),
            (Purpose::Enter(earlier), signed_in) => self.enter(earlier, signed_in?),
            (Purpose::Confirm { session, order }, signed_in) => {
                let address = self.confirmed((session, &order), signed_in.ok());
                Ok((address.ok_or(NotSignedIn::OtherReturn)?, None))
            }
        }
    }

    /// Open the session of who signed in, always a new one; the one that this browser had ends.
    fn enter(&self, earlier: Option<SessionKey>, signed_in: SignedIn) -> Result<(String, Option<String>), NotSignedIn> {
        let session = self.sessions.open(signed_in.person);
        let session = session.map_err(|_| NotSignedIn::Unavailable)?;
        if let Some(earlier) = earlier {
            self.sessions.end(earlier, Gone::Absent);
        }
        Ok((HOME.to_owned(), Some(cookie(COOKIE, session.expose(), "Strict", None))))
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
