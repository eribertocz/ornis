//! The steps of `start`, in order (PRT-2.3): each prints its text as it starts; the first that
//! fails prints `practical-test.failed` with its text, and nothing after it is started.

use crate::catalog::{Key, Message};
use crate::output::Output;

/// A step of `start` (PRT-2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    /// 1. The candidate (PRT-3.1).
    Candidate,
    /// 2. The authority and the leaves (PRT-4.1).
    Authority,
    /// 3. The names (PRT-4.2).
    Names,
    /// 4. The candidate as an unprivileged service, the first administrator and the clients.
    Service,
    /// 5. The test client and the root pages.
    Client,
}

impl Step {
    /// The steps, in the order they run.
    pub const ALL: [Self; 5] = [
        Self::Candidate,
        Self::Authority,
        Self::Names,
        Self::Service,
        Self::Client,
    ];

    /// The key of the text of the step.
    pub const fn key(self) -> Key {
        match self {
            Self::Candidate => Key::StepCandidate,
            Self::Authority => Key::StepAuthority,
            Self::Names => Key::StepNames,
            Self::Service => Key::StepService,
            Self::Client => Key::StepClient,
        }
    }
}

/// A step that failed. The texts it printed, such as `practical-test.mismatch`, are already out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepFailed;

/// What each step does.
pub trait Steps {
    /// The text of `step`, printed as it starts.
    fn text(&mut self, step: Step) -> Message;

    /// Run `step`; it may print texts of its own, such as the one-time link.
    fn run(&mut self, step: Step, output: &mut dyn Output) -> Result<(), StepFailed>;

    /// The texts of the end of the last step, `practical-test.ready` first.
    fn ready(&self) -> Vec<Message>;
}

/// Run every step in order and print the texts of [`Steps::ready`]; at the first step that fails, print
/// `practical-test.failed` with the text of that step and give the step.
pub fn run_steps(steps: &mut dyn Steps, output: &mut dyn Output) -> Result<(), Step> {
    for step in Step::ALL {
        let text = steps.text(step);
        output.line(&text);
        if steps.run(step, output).is_err() {
            let failed = Message::new(Key::Failed).with("step", output.render(&text));
            output.line(&failed);
            return Err(step);
        }
    }
    for text in steps.ready() {
        output.line(&text);
    }
    Ok(())
}
