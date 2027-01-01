//! The server of the console (ADM-1): the interface of `openapi.json`, the sessions, the orders, and one place where each
//! request is checked before anything is done.
//!
//! What a request asks is done by a [`Program`]: here is no rule of an assistant, and no way to do anything without its
//! session, its permission, its origin and its fresh sign-in. This crate listens and never opens a connection (CFG-3.1).
#![forbid(unsafe_code)]

mod answer;
mod asked;
mod attempts;
mod body;
mod choice;
mod confirming;
mod console;
mod document;
mod entering;
mod files;
mod gate;
mod giving;
mod listener;
mod log;
mod orders;
mod pages;
mod patient;
mod places;
mod problem;
mod program;
mod sessions;
mod simulated;
mod stream;
mod ticket;
mod turns;

pub use answer::{Answer, Content};
pub use asked::{Asked, LONGEST_BODY, Site};
pub use console::Console;
pub use document::{Allowed, Document, Form, OWN, Operation};
pub use files::Files;
pub use listener::{Limits, serve};
pub use problem::{Problem, Refusal};
pub use program::{
    Begun, Call, Facts, Fresh, Given, Held, Look, NotSignedIn, Person, Program, Returned, SignedIn, Unavailable,
};
pub use sessions::{HOURS_IN_ALL, SessionKey, WITHOUT_USE};
pub use simulated::{Simulated, SimulatedProgram};
