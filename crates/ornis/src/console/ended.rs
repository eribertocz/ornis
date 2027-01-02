//! How a task that the console began ended, as its page shows it.

use ornis_console::Refusal;
use serde_json::Value;

/// What a task that ended well made, for its page.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Made {
    /// What a backup made.
    pub backup: Option<Value>,
    /// What is left to do on the computer of Ornis, after the last backup before uninstalling (ADM-8.1).
    pub last_step: Option<Value>,
}

/// How a task ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ended {
    /// Well, with what it made.
    Finished(Made),
    /// A step failed: why. Everything is as it was.
    Failed(Box<Refusal>),
}
