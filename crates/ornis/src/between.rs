//! What the program does between two starts, while nothing of it follows the installation.

use crate::arguments::Folders;
use crate::opening;
use crate::output::Output;
use crate::restore::{Driven, Order, drive};
use crate::run::Parts;
use crate::settling::is_free;
use crate::state::StateError;
use std::pin::Pin;

/// Do what comes between two starts, while nothing of before stays in the memory: the restore that `order` asks for, or that a cut
/// left (BKP-5.7), and then the opening to other devices (NET-1.6).
pub(crate) async fn between_starts(
    (folders, parts, output): (&Folders, &Parts, &Output<'_>),
    order: Option<Order>,
    mut stop: Pin<&mut impl Future<Output = ()>>,
) -> Result<Driven, StateError> {
    let is_asked = order.is_some() || parts.openings.is_asked();
    // The console of the run before may still start a service: what a person asked for waits for the end of that, and does not fail.
    if is_asked && !is_free(parts.state.as_ref(), output, stop.as_mut()).await {
        return Ok(Driven::Stopped);
    }
    match drive((folders, parts, output.log.clone()), order, stop.as_mut()).await? {
        Driven::Ended => opening::drive((folders, parts, output.log.clone()), stop).await,
        Driven::Stopped => Ok(Driven::Stopped),
    }
}
