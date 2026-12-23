//! The one engine of every assistant (ARC-2.3): it runs the steps of a task, and it alone writes
//! the journal (PRC-7.1), the hold (PRC-7.3), the lock (ADM-7.1) and the reserve (PRC-8.4).
//!
//! A task that fails is undone by the engine (EXP-3.3). One that a crash or a power cut
//! interrupted is finished or undone by [`Engine::recover`] at the next start (PRC-7.2). One that
//! the disk stopped ends by [`Engine::go_on_waiting`], or before the next task (PRC-8.5).
//!
//! The files are contracts (ARC-2.5): their schemas and examples are in `contract/`.
#![forbid(unsafe_code)]

mod assistant;
mod engine;
mod failure;
mod hold;
mod journal;
mod keeping;
mod recovery;
mod reserve;
mod step;
mod waiting;

pub use assistant::{Assistant, Assistants, RoomNeeded};
pub use engine::Engine;
pub use failure::{Failure, Running, TaskError};
pub use hold::{HOLD_FILE, ServiceName};
pub use journal::{JOURNAL_FILE, LOCK_FILE, Parameters};
pub use recovery::Settled;
pub use reserve::{RESERVE_BYTES, RESERVE_FILE};
pub use step::{Context, Step};
pub use waiting::Waiting;
