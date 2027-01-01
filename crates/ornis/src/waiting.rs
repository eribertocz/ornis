//! What `ornis run` waits for between two looks.

use crate::run::Parts;
use crate::state::State;
use ornis_schedule::ASK_AGAIN;
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;
use tokio::time::Instant;

/// How often the program looks whether something was asked.
const LOOK: Duration = Duration::from_millis(500);

/// How often the console looks at its certificate, so that it comes soon after its first one.
const CERTIFICATE: Duration = Duration::from_secs(2);

/// Why the program does not wait any longer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// It was told to stop: that wins, and what was asked for in the same moment is not begun.
    Stop,
    /// A person asked for something that nothing may follow.
    Asked,
    /// The console asked for a change of the notices.
    Told,
}

/// The result of `other`, or `None` when `stop` ends before it.
pub(crate) async fn until<T>(
    mut stop: Pin<&mut impl Future<Output = ()>>,
    other: impl Future<Output = T>,
) -> Option<T> {
    let mut other = std::pin::pin!(other);
    std::future::poll_fn(|context| {
        if stop.as_mut().poll(context).is_ready() {
            return Poll::Ready(None);
        }
        other.as_mut().poll(context).map(Some)
    })
    .await
}

/// Wait until a person asks for something.
async fn is_asked(parts: &Parts) -> Next {
    loop {
        if parts.restores.is_asked() || parts.openings.is_asked() {
            return Next::Asked;
        }
        if parts.console.desk.is_asked() {
            return Next::Told;
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// How long until the next look at `begun`.
fn rest(begun: Instant) -> Duration {
    ASK_AGAIN.saturating_sub(begun.elapsed())
}

/// Wait for `rest`, until the next look, unless `stop` ends or something is asked for before.
async fn next(parts: &Parts, stop: Pin<&mut impl Future<Output = ()>>, rest: Duration) -> Option<Next> {
    match until(stop, tokio::time::timeout(rest, is_asked(parts))).await {
        None => Some(Next::Stop),
        Some(Ok(next)) => Some(next),
        Some(Err(_)) => None,
    }
}

/// Do what the console asks of the notices until the next look, or until the program follows the installation no more.
pub(crate) async fn follow_console(
    state: &mut State,
    parts: &Parts,
    mut stop: Pin<&mut impl Future<Output = ()>>,
) -> Option<Next> {
    let begun = Instant::now();
    loop {
        parts.console.desk.follow(state, parts.clock.now());
        parts.console.look();
        match next(parts, stop.as_mut(), rest(begun).min(CERTIFICATE)).await {
            Some(Next::Told) => {}
            None if !rest(begun).is_zero() => {}
            ended => return ended,
        }
    }
}
