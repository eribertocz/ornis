//! What the program and its console tell each other: the program alone changes the notices, and the console reads a copy of them
//! and asks for each change.

use crate::network::Change;
use crate::state::State;
use ornis_console::Refusal;
use ornis_notices::{Board, Cause, Notice, Viewer};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// How long the console waits for the program, which looks twice each second.
const PATIENCE: Duration = Duration::from_secs(8);

/// What the console asks to change in the notices.
pub(crate) enum Ask {
    /// The person who sees this notice closes it (NTC-1.4).
    Close(Cause, Viewer),
    /// Show this notice again as it was before its person closed it.
    Reopen(Notice, Viewer),
    /// Something that the console did solves it, or finds it.
    Change(Change),
}

struct Asked {
    number: u64,
    ask: Ask,
    done: SyncSender<bool>,
}

#[derive(Default)]
struct OnDesk {
    board: Board,
    asked: Vec<Asked>,
    /// The number of the last one that was asked.
    last: u64,
}

/// Where both meet. Its copies are the same.
#[derive(Clone, Default)]
pub struct Desk(Arc<Mutex<OnDesk>>);

impl Desk {
    fn on_desk(&self) -> MutexGuard<'_, OnDesk> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The notices as the program has them now.
    pub(crate) fn board(&self) -> Board {
        self.on_desk().board.clone()
    }

    /// Ask for a change and wait for it: whether it was done. One that the program did not take in time is taken back, so that
    /// nothing changes after somebody heard that nothing did.
    pub(crate) fn ask(&self, ask: Ask) -> Result<bool, Refusal> {
        let (done, is_done) = sync_channel(1);
        let number = {
            let mut desk = self.on_desk();
            desk.last += 1;
            let number = desk.last;
            desk.asked.push(Asked { number, ask, done });
            number
        };
        if let Ok(is_done) = is_done.recv_timeout(PATIENCE) {
            return Ok(is_done);
        }
        let mut desk = self.on_desk();
        let waiting = desk.asked.len();
        desk.asked.retain(|asked| asked.number != number);
        let is_back = desk.asked.len() < waiting;
        drop(desk);
        if is_back {
            return Err(Refusal::failed());
        }
        // The program has it: what it says is what was done.
        is_done.recv().map_err(|_| Refusal::failed())
    }

    /// Whether somebody waits for a change.
    pub(crate) fn is_asked(&self) -> bool {
        !self.on_desk().asked.is_empty()
    }

    /// Do every change that was asked in the notices of `state`, and let the console read them as they are at `now`.
    pub fn follow(&self, state: &mut State, now: SystemTime) {
        let asked = std::mem::take(&mut self.on_desk().asked);
        let mut told = Vec::new();
        for Asked { ask, done, .. } in asked {
            let mut board = state.board.clone();
            let is_done = answer(ask, &mut board, now) && board.keep(state.disk.as_ref()).is_ok();
            if is_done {
                state.board = board;
            }
            told.push((done, is_done));
        }
        self.on_desk().board.clone_from(&state.board);
        for (done, is_done) in told {
            // The browser may have left. Whoever did not reads the notices as they are now.
            let _told = done.send(is_done);
        }
    }
}

fn answer(ask: Ask, board: &mut Board, now: SystemTime) -> bool {
    match ask {
        Ask::Close(cause, viewer) => board.close(&cause, &viewer).is_ok(),
        Ask::Reopen(notice, viewer) => {
            // One that was solved meanwhile is not there any more, also not among those that are closed.
            if board.clone().close(&notice.cause, &viewer).is_err() {
                return false;
            }
            board.solved(&notice.cause);
            board.happened(notice.cause, notice.count, notice.since);
            true
        }
        Ask::Change(change) => {
            change.apply(board, now);
            true
        }
    }
}
