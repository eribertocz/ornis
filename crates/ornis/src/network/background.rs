//! What looks at the network of the installation in a thread of its own, because the updater may take long to answer: the
//! notices that change come to the rest of `ornis` as a list.

use crate::network::address::AddressError;
use crate::updater_call::UpdaterError;
use ornis_local_call::CallError;
use ornis_notices::{Board, Cause};
use ornis_random::TaskIdentifier;
use ornis_schedule::ASK_AGAIN;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

/// A notice that changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Its cause is there.
    Found(Cause),
    /// Its cause is solved.
    Solved(Cause),
    /// Its cause happened once more.
    Happened(Cause),
    /// These are all the differences between the provider and the record (ACS-1.10).
    OnlyRolesOf(Vec<Cause>),
    /// No notice: a service has a new certificate, and has to take it (DLV-6.6).
    Renewed(Renewed),
}

/// A new certificate of a service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renewed {
    /// The name of its folders.
    pub owner: String,
    /// The end of the one that it had before; `None` when it had none.
    pub before: Option<SystemTime>,
}

impl Change {
    /// Change `board`.
    pub fn apply(self, board: &mut Board, now: SystemTime) {
        match self {
            Self::Found(cause) => board.found(cause, now),
            Self::Solved(cause) => board.solved(&cause),
            Self::Happened(cause) => {
                board.happened(cause, 1, now);
            }
            Self::OnlyRolesOf(causes) => {
                board.keep_only_roles_of(&causes);
                causes.into_iter().for_each(|cause| board.found(cause, now));
            }
            Self::Renewed(_) => {}
        }
    }
}

/// What looks at the network in a thread of its own.
pub trait Look: Send + 'static {
    /// Look once: the notices that change.
    fn look(&mut self) -> Vec<Change>;

    /// Undo the address (INS-6.3), for the task `task`: nothing opens it again.
    fn undo(&mut self, task: TaskIdentifier) -> Result<(), AddressError>;

    /// How long until the next look, when nobody asks for one before.
    fn rest(&self) -> Duration {
        ASK_AGAIN
    }
}

/// Let `watch` look every minute in a thread of its own, for as long as the result is kept.
pub fn start(mut watch: impl Look) -> std::io::Result<Background> {
    let (changes, received) = channel();
    let (asks, asked) = channel::<Ask>();
    let go_on = move || {
        while changes.send(watch.look()).is_ok() {
            match asked.recv_timeout(watch.rest()) {
                Ok(Ask::Undo { task, done }) => {
                    // Who asked may not wait for it.
                    let _told = done.send(watch.undo(task));
                }
                Ok(Ask::Look) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    };
    let thread = std::thread::Builder::new().name("network".to_owned()).spawn(go_on)?;
    Ok(Background {
        changes: received,
        asks,
        thread,
    })
}

/// What the thread is asked.
enum Ask {
    /// [`Look::undo`].
    Undo {
        task: TaskIdentifier,
        done: Sender<Result<(), AddressError>>,
    },
    /// To look now: something changed.
    Look,
}

/// Asks the thread to look now.
#[derive(Clone)]
pub struct Waker(Sender<Ask>);

impl Waker {
    /// Look now.
    pub fn wake(&self) {
        // Without a thread nobody looks.
        let _asked = self.0.send(Ask::Look);
    }
}

/// The watch in its thread. When it is dropped the thread ends, without a wait for an updater that is busy.
pub struct Background {
    changes: Receiver<Vec<Change>>,
    asks: Sender<Ask>,
    thread: JoinHandle<()>,
}

impl Background {
    /// End the watch, and wait until it does nothing more.
    pub fn end(self) {
        drop((self.asks, self.changes));
        let _ended = self.thread.join();
    }

    /// What asks the watch to look now.
    pub fn waker(&self) -> Waker {
        Waker(self.asks.clone())
    }

    /// Change `board` with what was found since the last time; the services that have a new certificate.
    pub fn apply(&self, board: &mut Board, now: SystemTime) -> Vec<Renewed> {
        let mut renewed = Vec::new();
        for change in self.changes.try_iter().flatten() {
            match change {
                Change::Renewed(service) => renewed.push(service),
                change => change.apply(board, now),
            }
        }
        renewed
    }

    /// Undo the address as [`Look::undo`] does, and wait for it.
    pub fn undo(&self, task: TaskIdentifier) -> Result<(), AddressError> {
        let ended = AddressError::Updater(UpdaterError::Call(CallError::Absent));
        let (done, told) = channel();
        self.asks.send(Ask::Undo { task, done }).map_err(|_| ended.clone())?;
        told.recv().unwrap_or(Err(ended))
    }
}
