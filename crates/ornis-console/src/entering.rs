//! Signing in and out (ADM-1.3, ADM-1.4, ADM-2.6).

use crate::answer::Answer;
use crate::asked::Asked;
use crate::attempts::{LASTS, Purpose};
use crate::console::Console;
use crate::document::Operation;
use crate::gate::COOKIE;
use crate::places::{Places, Who};
use crate::problem::Refusal;
use crate::program::{Begun, NotSignedIn, Person, Program, Returned, SignedIn};
use crate::sessions::{Gone, SessionKey};
use ornis_random::TaskIdentifier;
use std::time::Duration;

/// The cookie of a sign-in in progress.
pub(crate) const IN_PROGRESS: &str = "__Host-ornis-sign-in";
const HOME: &str = "/";
/// How long a return waits for a place.
const PATIENCE: Duration = Duration::from_secs(5);

/// Where a browser goes on after its return, and the cookie of the session that opened.
type GoesOn = Result<(String, Option<String>), NotSignedIn>;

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

    /// The places where `purpose` waits for the provider: a confirmation has its own, because its person has a session.
    fn places_of(&self, asked: &Asked, purpose: &Purpose) -> (&Places, Who) {
        match purpose {
            Purpose::Enter(_) => (&self.entering, Who::Device(asked.from)),
            Purpose::Confirm { session, .. } | Purpose::Passkey { session, .. } => {
                (&self.confirming, Who::Session(*session))
            }
        }
    }

    /// Send the browser to the provider for `purpose`, with the cookie that ties its return to it.
    pub(crate) fn begin(&self, asked: &Asked, purpose: Purpose, fresh: Option<&Person>) -> Result<Answer, Refusal> {
        let (places, who) = self.places_of(asked, &purpose);
        let _place = places.take(who).ok_or(Refusal::failed())?;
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
        let is_heard = self.sessions.works(asked.cookie(COOKIE));
        let (came, is_over) = self.returned(asked, &state);
        let outcome = came.as_ref().map_or_else(|why| why.as_str(), |_| "done");
        self.tell(identifier, ("signedIn", outcome), is_heard || came.is_ok());
        let answer = match came {
            Ok((address, cookie)) => cookie.into_iter().fold(pages.going_on(&address), |answer, cookie| {
                answer.with("set-cookie", cookie)
            }),
            Err(NotSignedIn::Unavailable) => pages.not_signed_in(500, identifier),
            Err(NotSignedIn::OtherReturn) if self.is_loaded_again(&state) => pages.used_before(HOME),
            Err(NotSignedIn::OtherReturn | NotSignedIn::Refused) => pages.not_signed_in(400, identifier),
        };
        let ended = is_over.then(|| no_cookie(IN_PROGRESS, "Lax"));
        Ok(ended
            .into_iter()
            .fold(answer, |answer, cookie| answer.with("set-cookie", cookie)))
    }

    /// What comes of the return `asked`, and whether the sign-in of its browser is over. One of another sign-in, and one for
    /// which there is no place or no program, leave it as it was, with the order that waits for it.
    fn returned(&self, asked: &Asked, state: &str) -> (GoesOn, bool) {
        let cookie = asked.cookie(IN_PROGRESS);
        let Some(purpose) = self.attempts.purpose(cookie, state) else {
            return (Err(NotSignedIn::OtherReturn), false);
        };
        let Some(program) = self.program().ok().filter(|program| program.busy().is_none()) else {
            return (Err(NotSignedIn::Unavailable), false);
        };
        // Without a code the person cancelled, or the provider refused: nobody is asked, and it needs no place.
        let code = asked.query("code");
        let (places, who) = self.places_of(asked, &purpose);
        let place = code.as_ref().map(|_| places.wait(who, PATIENCE));
        if matches!(place, Some(None)) {
            return (Err(NotSignedIn::Unavailable), false);
        }
        // Another return may have taken it meanwhile.
        let Some((purpose, attempt)) = self.attempts.take(cookie, state) else {
            return (Err(NotSignedIn::OtherReturn), false);
        };
        let finish = |code: String| program.finish(attempt, &Returned { state, code: &code });
        let signed_in = code.ok_or(NotSignedIn::Refused).and_then(finish);
        (self.came_back((purpose, state), signed_in), true)
    }

    /// Whether the return that says `state` was used for a session that lasts: its browser loads the page again, as one does that gave
    /// up a slow one. Its order may be done, and the answer is given once to that session, so nothing may end it.
    fn is_loaded_again(&self, state: &str) -> bool {
        let session = self.attempts.session_of(state);
        session.is_some_and(|session| self.sessions.lasts(session))
    }

    /// Where the browser goes on after `signed_in`, and the cookie of the session that opened.
    fn came_back(&self, (purpose, state): (Purpose, &str), signed_in: Result<SignedIn, NotSignedIn>) -> GoesOn {
        match (purpose, signed_in) {
            // Whoever sends the browser here with the state of another sign-in says nothing about the order that waits.
            (_, Err(NotSignedIn::OtherReturn)) => Err(NotSignedIn::OtherReturn),
            (Purpose::Enter(earlier), signed_in) => self.enter((earlier, state), signed_in?),
            (Purpose::Confirm { session, order }, signed_in) => {
                let address = self.confirmed((session, &order), signed_in.ok());
                Ok((address.ok_or(NotSignedIn::OtherReturn)?, None))
            }
            (Purpose::Passkey { session, asked }, signed_in) => {
                let address = self.passkey_page((session, asked), signed_in?);
                Ok((address.ok_or(NotSignedIn::Refused)?, None))
            }
        }
    }

    /// Open the session of who signed in, always a new one; the one that this browser had ends.
    fn enter(&self, (earlier, state): (Option<SessionKey>, &str), signed_in: SignedIn) -> GoesOn {
        // A token that does not say when the person signed in says when it was given, by the same clock (ADM-1.8).
        let since = signed_in.sign_in.instant.unwrap_or(signed_in.issued);
        let session = self.sessions.open(signed_in.person, since);
        let session = session.map_err(|_| NotSignedIn::Unavailable)?;
        self.attempts.was_of(state, SessionKey(session.key()));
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
