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
    /// Show this notice again as it was before its person answered it.
    Reopen(Notice),
    /// Something that the console did solves it, or finds it.
    Change(Change),
}

struct Asked {
    ask: Ask,
    done: SyncSender<bool>,
}

#[derive(Default)]
struct OnDesk {
    board: Board,
    asked: Vec<Asked>,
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

    /// Ask for a change and wait for it: whether it was done.
    pub(crate) fn ask(&self, ask: Ask) -> Result<bool, Refusal> {
        let (done, is_done) = sync_channel(1);
        self.on_desk().asked.push(Asked { ask, done });
        is_done.recv_timeout(PATIENCE).map_err(|_| Refusal::failed())
    }

    /// Whether somebody waits for a change.
    pub(crate) fn is_asked(&self) -> bool {
        !self.on_desk().asked.is_empty()
    }

    /// Do every change that was asked in the notices of `state`, and let the console read them as they are at `now`.
    pub fn follow(&self, state: &mut State, now: SystemTime) {
        let asked = std::mem::take(&mut self.on_desk().asked);
        for Asked { ask, done } in asked {
            let is_done = answer(ask, &mut state.board, now) && state.board.keep(state.disk.as_ref()).is_ok();
            // The browser may have left.
            let _told = done.send(is_done);
        }
        self.on_desk().board.clone_from(&state.board);
    }
}

fn answer(ask: Ask, board: &mut Board, now: SystemTime) -> bool {
    match ask {
        Ask::Close(cause, viewer) => board.close(&cause, &viewer).is_ok(),
        Ask::Reopen(notice) => {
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
