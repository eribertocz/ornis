//! The calls of `ornis` and of an administrator, one after the other, and the tries that settle an operation meanwhile
//! (PRC-5.5).

use crate::refusal::Refusal;
use crate::staged::RowSource;
use crate::updater::Updater;
use ornis_local_call::{CallError, CallerKind, Receiver, Stream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::Duration;

/// How long the updater rests after a failure of the system, which would come again at once.
const REST: Duration = Duration::from_secs(1);

/// The updater and what it still owes.
struct Own {
    updater: Updater,
    /// The services did not start while an operation was not settled, and have to.
    owes_services: bool,
}

/// The updater while it serves: one operation at a time.
pub struct Settling {
    own: Mutex<Own>,
    /// Whether its own operation is settled. It is looked at without waiting for the operation.
    has_started: AtomicBool,
    /// Whether the updater has removed itself.
    is_over: AtomicBool,
}

impl Settling {
    /// The updater `updater`, which has not started yet.
    pub const fn new(updater: Updater) -> Self {
        Self {
            own: Mutex::new(Own {
                updater,
                owes_services: false,
            }),
            has_started: AtomicBool::new(false),
            is_over: AtomicBool::new(false),
        }
    }

    fn own(&self) -> MutexGuard<'_, Own> {
        self.own.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Do what is left to do: start, unless it already did (PRC-5.5), and, with `services`, start the
    /// services that did not while an operation was not settled; without such an operation none is
    /// started, because a person may have stopped it. Whether nothing is left. The caller asks again
    /// every minute, also after that: an operation that fails later leaves something again.
    pub fn try_to_start(&self, source: &dyn RowSource, services: bool) -> bool {
        let mut own = self.own();
        if !self.has_started.load(Ordering::SeqCst) {
            own.owes_services |= services && !matches!(own.updater.kept.journal(), Ok(None));
            let started = own.updater.start(source);
            own.updater.say(None, "settle", &started);
            if started.is_err() {
                return false;
            }
            self.is_over.store(own.updater.keeps_nothing(), Ordering::SeqCst);
            self.has_started.store(true, Ordering::SeqCst);
        }
        let kept = own.updater.keep_rules();
        if kept.is_err() {
            own.updater.say(None, "firewall", &kept);
        }
        if own.owes_services {
            let started = own.updater.start_services();
            own.updater.say(None, "start", &started);
            own.owes_services = started.is_err();
        }
        !own.owes_services && kept.is_ok()
    }

    /// The answer to one message of `caller`.
    pub fn answer(&self, caller: CallerKind, message: &[u8], stream: &mut dyn Stream) -> Vec<u8> {
        if !self.has_started.load(Ordering::SeqCst) {
            // It does not wait for the operation that is being settled.
            return Refusal::Unsettled.answer().written();
        }
        let own = self.own();
        let (answer, is_done) = own.updater.answered(caller, message, stream);
        let keeps_nothing = own.updater.keeps_nothing();
        self.is_over.store(keeps_nothing && is_done, Ordering::SeqCst);
        // An operation that stopped in the middle is settled by the tries of every minute: it left its
        // journal, or, at the very end, only what an updater that keeps nothing still has to remove.
        let is_settled = own.updater.kept.is_settled() && (is_done || !keeps_nothing);
        self.has_started.store(is_settled, Ordering::SeqCst);
        answer
    }

    /// Whether nothing is installed any more: the updater removed itself.
    pub fn is_uninstalled(&self) -> bool {
        self.is_over.load(Ordering::SeqCst)
    }

    /// Whether no operation is in progress: then none begins again while the result lives.
    pub fn hold_still(&self) -> Option<impl Sized + '_> {
        match self.own.try_lock() {
            Ok(own) => Some(own),
            Err(TryLockError::Poisoned(own)) => Some(own.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }
}

/// Answer the calls of `receiver` until the updater has removed itself. A call that fails is only that
/// call: nobody can stop the updater with one.
pub fn serve_calls(receiver: &mut dyn Receiver, updater: &Settling) {
    while !updater.is_uninstalled() {
        if let Err(CallError::Failed(_)) =
            receiver.serve_next_with(&mut |caller, message, stream| updater.answer(caller, message, stream))
        {
            std::thread::sleep(REST);
        }
    }
}
