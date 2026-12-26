//! When a certificate of the public authority is renewed (NET-3.4, NET-3.10).

use crate::domain::orders::{KeptWindow, Renewal};
use ornis_acme::Window;
use ornis_authority::{Validity, renewal_due};
use ornis_random::Randomness;
use std::time::{Duration, SystemTime};

/// How often the authority is asked for the window, when it does not say it.
const ASK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// The least and the most between two questions, whatever it says.
const ASK_WITHIN: (Duration, Duration) = (Duration::from_secs(60), Duration::from_secs(24 * 60 * 60));

/// One instant at random between `start` and `end`, to the millisecond, as it is written.
fn one_of(start: SystemTime, end: SystemTime, randomness: &dyn Randomness) -> Option<SystemTime> {
    let mut bytes = [0; 8];
    randomness.fill(&mut bytes).ok()?;
    let length = u64::try_from(end.duration_since(start).ok()?.as_millis()).ok()?;
    let chosen = u64::from_le_bytes(bytes) % length.saturating_add(1);
    Some(start + Duration::from_millis(chosen))
}

/// The renewal of `certificate`, the SHA-256 of one valid for `validity`, after the authority answered `window` at `now`.
/// `before` is what was decided for it before. A window is cut to the life of the certificate but its last sixth, so that
/// a failure still has time (NET-3.10), and one that begins after that life has no sense.
pub fn renewal_of(
    (certificate, validity): (&str, Validity),
    window: Option<Window>,
    before: Option<&Renewal>,
    now: SystemTime,
    randomness: &dyn Randomness,
) -> Renewal {
    let wait = window.and_then(|window| window.ask_again).unwrap_or(ASK_EVERY);
    let ask_again = now + wait.clamp(ASK_WITHIN.0, ASK_WITHIN.1);
    let window = window.filter(|window| window.start < window.end && window.start < validity.not_after);
    let kept = window.map(|window| {
        let latest = validity.not_after - validity.life() / 6;
        let start = window.start.max(validity.not_before).min(latest);
        let end = window.end.min(latest).max(start);
        KeptWindow { start, end }
    });
    // The same window keeps its instant: one that is drawn at each question would move without end.
    let same = before.filter(|before| before.certificate == certificate && before.window == kept);
    let chosen = kept
        .as_ref()
        .and_then(|window| one_of(window.start, window.end, randomness));
    let at = same.map(|before| before.at).or(chosen).unwrap_or(renewal_due(validity));
    Renewal {
        certificate: certificate.to_owned(),
        window: kept,
        at,
        ask_again,
    }
}

/// The renewal of a certificate when the authority did not answer at `now`: what it said before of this one, or two
/// thirds of its life.
pub fn renewal_without_answer(
    certificate: (&str, Validity),
    before: Option<&Renewal>,
    now: SystemTime,
    randomness: &dyn Randomness,
) -> Renewal {
    match before.filter(|before| before.certificate == certificate.0) {
        Some(before) => Renewal {
            ask_again: now + ASK_EVERY,
            ..before.clone()
        },
        None => renewal_of(certificate, None, None, now, randomness),
    }
}

impl Renewal {
    /// Whether the window of `certificate` has to be asked at `now`. An instant that is further away than the longest wait
    /// is that of a clock that was wrong.
    pub fn is_to_ask(kept: Option<&Self>, certificate: &str, now: SystemTime) -> bool {
        kept.is_none_or(|kept| {
            kept.certificate != certificate || kept.ask_again <= now || kept.ask_again > now + ASK_WITHIN.1
        })
    }
}
