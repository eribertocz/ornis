//! What the updater is asked for each signing key (PRC-5.2, operation 12), in the words of its schema.

use ornis_local_call::{Caller, Pieces};
use ornis_random::TaskIdentifier;
use std::io::ErrorKind;

/// A question without any large content: a piece of one is a mistake of the other end.
struct NoPieces;

impl Pieces for NoPieces {
    fn take(&mut self, _: &[u8]) -> std::io::Result<()> {
        Err(ErrorKind::InvalidData.into())
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        Err(ErrorKind::InvalidData.into())
    }
}

/// Let the updater at the other end of `updater` record the key of this `fingerprint`, for the task `task`: whether it did.
pub fn record_key(updater: &dyn Caller, task: TaskIdentifier, fingerprint: &str) -> bool {
    let operation = format!(r#"{{"kind":"record-signing-key","fingerprint":"{fingerprint}"}}"#);
    let message = format!(r#"{{"version":1,"task":"{task}","operation":{operation}}}"#);
    let answer = updater.call_with(message.as_bytes(), &mut NoPieces);
    let answer = answer.ok().and_then(|answer| serde_json::from_slice(&answer).ok());
    answer.is_some_and(|answer: serde_json::Value| answer["outcome"] == "done")
}
