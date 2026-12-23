//! The calls of `ornis`, one after the other, and the tries that settle an operation meanwhile
//! (PRC-5.5).

use crate::refusal::Refusal;
use crate::staged::RowSource;
use crate::updater::Updater;
use ornis_local_call::{CallError, Receiver};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// How long the updater rests after a failure of the system, which would come again at once.
const REST: Duration = Duration::from_secs(1);

/// The updater while it serves: one operation at a time.
pub struct Settling {
    updater: Mutex<(Updater, bool)>,
}

impl Settling {
    /// The updater `updater`, which has not started yet.
    pub const fn new(updater: Updater) -> Self {
        Self {
            updater: Mutex::new((updater, false)),
        }
    }

    /// Try to start, unless it already did (PRC-5.5): whether it has. With `services`, the services
    /// that did not start while an operation was not settled do now; without such an operation, none
    /// is started, because a person may have stopped it. The caller tries again every minute.
    pub fn try_to_start(&self, source: &dyn RowSource, services: bool) -> bool {
        let mut own = self.updater.lock().unwrap_or_else(PoisonError::into_inner);
        let (updater, has_started) = &mut *own;
        if !*has_started {
            let waited = services && !matches!(updater.kept.journal(), Ok(None));
            let started = updater
                .start(source)
                .and_then(|()| if waited { updater.start_services() } else { Ok(()) });
            *has_started = started.is_ok();
            updater.say(None, "settle", &started);
        }
        *has_started
    }

    /// The answer to one message.
    fn answer(&self, message: &[u8]) -> Vec<u8> {
        let own = self.updater.lock().unwrap_or_else(PoisonError::into_inner);
        let (updater, has_started) = &*own;
        if *has_started {
            updater.answer(message)
        } else {
            updater.say(None, "none", &Err(Refusal::Unsettled));
            Refusal::Unsettled.answer().written()
        }
    }

    /// Whether nothing is installed any more: the updater removed itself.
    pub fn is_uninstalled(&self) -> bool {
        let own = self.updater.lock().unwrap_or_else(PoisonError::into_inner);
        let (updater, has_started) = &*own;
        *has_started && matches!((updater.kept.installed(), updater.kept.journal()), (Ok(None), Ok(None)))
    }

    /// Wait until no operation is in progress, and let none begin again.
    pub fn hold_still(&self) -> impl Sized + '_ {
        self.updater.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Answer the calls of `receiver` until the updater has removed itself. A call that fails is only that
/// call: nobody can stop the updater with one.
pub fn serve_calls(receiver: &mut dyn Receiver, updater: &Settling) {
    while !updater.is_uninstalled() {
        if let Err(CallError::Failed(_)) = receiver.serve_next(&mut |message| updater.answer(message)) {
            std::thread::sleep(REST);
        }
    }
}
