//! Signing in and out (ADM-1.3, ADM-1.4, ADM-2.6).

use crate::answer::Answer;
use crate::asked::Asked;
use crate::attempts::{LASTS, Purpose};
use crate::console::Console;
use crate::document::Operation;
use crate::gate::COOKIE;
use crate::problem::Refusal;
use crate::program::{Begun, NotSignedIn, Person, Program, Returned, SignedIn};
use crate::sessions::{Gone, SessionKey};
use ornis_random::TaskIdentifier;
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The cookie of a sign-in in progress.
pub(crate) const IN_PROGRESS: &str = "__Host-ornis-sign-in";
const HOME: &str = "/";

/// The most that wait for the provider at a time without a session. It is fewer than what answers everybody, so that nobody from
/// outside keeps those who work waiting while the provider is slow.
const MOST: usize = 8;
/// The most of one device, so that one alone leaves places to the others.
const MOST_OF_ONE: usize = 2;

/// The places that are taken, each by the device that has it.
#[derive(Default)]
pub(crate) struct Places(Mutex<Vec<Option<IpAddr>>>);

/// The place of one of them, until its answer.
struct Place<'a>(&'a Places, Option<IpAddr>);

impl Places {
    fn taken(&self) -> MutexGuard<'_, Vec<Option<IpAddr>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take(&self, device: Option<IpAddr>) -> Option<Place<'_>> {
        let mut taken = self.taken();
        let own = taken.iter().filter(|one| **one == device).count();
        (taken.len() < MOST && own < MOST_OF_ONE).then(|| taken.push(device))?;
        Some(Place(self, device))
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let mut taken = self.0.taken();
        if let Some(place) = taken.iter().position(|one| *one == self.1) {
            taken.swap_remove(place);
        }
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
        match operation.name.as_str() {
            // Only the page of a person goes to the provider: no picture nor script of another page takes it there.
            "signIn" if !asked.is_opened() => Ok(self.pages(asked)?.not_signed_in(400, identifier)),
            "signIn" => {
                let earlier = self.sessions.find(asked.cookie(COOKIE)).ok().map(|(key, _)| key);
                self.begin(asked, Purpose::Enter(earlier), None)
            }
            "signedIn" => self.signed_in(asked, identifier),
            "leaveProvider" => self.leave_provider(asked),
            _ => Err(Refusal::failed()),
        }
    }

    /// Send the browser to the provider for `purpose`, with the cookie that ties its return to it.
    pub(crate) fn begin(&self, asked: &Asked, purpose: Purpose, fresh: Option<&Person>) -> Result<Answer, Refusal> {
        let _place = self.entering.take(asked.from).ok_or(Refusal::failed())?;
        let Begun {
            address,
            state,
            attempt,
        } = self.program()?.begin(fresh).map_err(|_| Refusal::failed())?;
        let begun = self.attempts.begin(asked.from, purpose, (&state, attempt));
        let begun = begun.map_err(|_| Refusal::failed())?;
        // The return comes from another site, so a strict cookie would not come with it.
        let tied = cookie(IN_PROGRESS, begun.expose(), "Lax", Some(LASTS.as_secs()));
        Ok(Answer::to(&address).with("set-cookie", tied))
    }

    /// The return from the provider, once for each sign-in.
    fn signed_in(&self, asked: &Asked, identifier: TaskIdentifier) -> Result<Answer, Refusal> {
        let pages = self.pages(asked)?;
        let state = asked.query("state").unwrap_or_default();
        let attempt = self.attempts.take(asked.cookie(IN_PROGRESS), &state);
        let attempt = attempt.ok_or(NotSignedIn::OtherReturn);
        let is_other = attempt.is_err();
        let came =
            attempt.and_then(|(purpose, attempt)| self.came_back(purpose, self.finished(attempt, asked, &state)));
        let outcome = came.as_ref().map_or_else(|why| why.as_str(), |_| "done");
        self.tell(asked, identifier, ("signedIn", outcome));
        let answer = match came {
            Ok((address, cookie)) => cookie.into_iter().fold(pages.going_on(&address), |answer, cookie| {
                answer.with("set-cookie", cookie)
            }),
            Err(NotSignedIn::Unavailable) => pages.not_signed_in(500, identifier),
            Err(NotSignedIn::OtherReturn | NotSignedIn::Refused) => pages.not_signed_in(400, identifier),
        };
        // The sign-in that this browser began goes on.
        let ended = (!is_other).then(|| no_cookie(IN_PROGRESS, "Lax"));
        Ok(ended
            .into_iter()
            .fold(answer, |answer, cookie| answer.with("set-cookie", cookie)))
    }

    fn finished(&self, attempt: P::Attempt, asked: &Asked, state: &str) -> Result<SignedIn, NotSignedIn> {
        // Without a code the person cancelled, or the provider refused: nobody is asked.
        let code = asked.query("code").ok_or(NotSignedIn::Refused)?;
        let _place = self.entering.take(asked.from).ok_or(NotSignedIn::Unavailable)?;
        let program = self.program().map_err(|_| NotSignedIn::Unavailable)?;
        program.finish(attempt, &Returned { state, code: &code })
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
        let session = self.sessions.open(signed_in.person, signed_in.sign_in.instant);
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
    fn leave_provider(&self, asked: &Asked) -> Result<Answer, Refusal> {
        let person = self.sessions.take_leaving(asked.cookie(COOKIE));
        let Some(person) = person else {
            return Ok(Answer::to(HOME));
        };
        let address = self.program().ok().and_then(|program| program.leave(&person));
        Ok(Answer::to(address.as_deref().unwrap_or(HOME)).with("set-cookie", no_cookie(COOKIE, "Strict")))
    }
}
