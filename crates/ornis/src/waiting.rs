//! What `ornis run` waits for between two looks.

use crate::run::Parts;
use ornis_schedule::ASK_AGAIN;
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;

/// How often the program looks whether something was asked.
const LOOK: Duration = Duration::from_millis(500);

/// Why the program follows the installation no more.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// It was told to stop: that wins, and what was asked for in the same moment is not begun.
    Stop,
    /// A person asked for something that nothing may follow.
    Asked,
}

/// The result of `other`, or `None` when `stop` ends before it.
async fn until<T>(mut stop: Pin<&mut impl Future<Output = ()>>, other: impl Future<Output = T>) -> Option<T> {
    let mut other = std::pin::pin!(other);
    std::future::poll_fn(|context| {
        if stop.as_mut().poll(context).is_ready() {
            return Poll::Ready(None);
        }
        other.as_mut().poll(context).map(Some)
    })
    .await
}

/// Wait until a person asks for something that nothing may follow.
async fn is_asked(parts: &Parts) {
    while !parts.restores.is_asked() && !parts.openings.is_asked() {
        tokio::time::sleep(LOOK).await;
    }
}

/// Wait until the next look, unless `stop` ends or something is asked for before.
pub(crate) async fn next(parts: &Parts, stop: Pin<&mut impl Future<Output = ()>>) -> Option<Next> {
    match until(stop, tokio::time::timeout(ASK_AGAIN, is_asked(parts))).await {
        None => Some(Next::Stop),
        Some(Ok(())) => Some(Next::Asked),
        Some(Err(_)) => None,
    }
}
