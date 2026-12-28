//! `ornis allow-new-recovery-key` (BKP-2.11): an administrator of the computer allows one new recovery key, once and for a
//! while. The backup helper decides, by who the system says that calls; this program only asks the person and sends it.

use crate::backup::{Ask, HelperError, NoPieces, ask};
use crate::network::address::Address;
use ornis_catalog::{Catalog, Key, Message};
use ornis_configuration::Configuration;
use ornis_local_call::{CallError, Caller};
use ornis_random::{Randomness, TaskIdentifier};
use std::io::{BufRead, ErrorKind, Read, Write};
use std::path::Path;

/// The most bytes of an answer that are read.
const ANSWER_LIMIT: u64 = 1000;
/// The answers that allow it, in both languages.
const YES: [&str; 5] = ["yes", "y", "sí", "si", "s"];

/// How the command ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The next new recovery key is allowed.
    Allowed,
    /// The person did not say yes: nobody was asked.
    Declined,
    /// The system does not let this account reach the helper.
    Refused,
    /// The helper did not answer, or has no recovery key yet.
    Failed,
}

impl Ended {
    /// What the person reads.
    const fn text(self) -> Key {
        match self {
            Self::Allowed => Key::RECOVERY_KEY_ALLOWED,
            Self::Declined => Key::RECOVERY_KEY_DECLINED,
            Self::Refused => Key::RECOVERY_KEY_REFUSED,
            Self::Failed => Key::RECOVERY_KEY_FAILED,
        }
    }
}

/// Whether the line `answer` allows it.
pub fn is_yes(answer: &str) -> bool {
    YES.contains(&answer.trim().to_lowercase().as_str())
}

/// The question of an installation: with a local authority every device has to trust a new root (NET-2.9). Without a
/// configuration that can be read, it says all that may follow.
pub fn question(configuration_file: &Path) -> Key {
    let content = std::fs::read(configuration_file).ok();
    let configuration = content.and_then(|content| Configuration::parse(&content).ok());
    match configuration {
        Some(configuration) if Address::of(&configuration).is_none() => Key::RECOVERY_KEY_ASK_PUBLIC,
        _ => Key::RECOVERY_KEY_ASK,
    }
}

/// The person at the computer.
pub struct Person<'person> {
    /// The texts in the language of the person.
    pub catalog: &'person Catalog,
    /// What the person types.
    pub input: &'person mut dyn BufRead,
    /// What the person reads.
    pub output: &'person mut dyn Write,
}

impl Person<'_> {
    /// Write the text of `key`; whether it is written.
    pub fn tell(&mut self, key: Key) -> bool {
        let text = self.catalog.render(&Message::new(key));
        writeln!(self.output, "{text}")
            .and_then(|()| self.output.flush())
            .is_ok()
    }

    /// The next line, or `None` at the end of the input. What is no text is no answer.
    fn line(&mut self) -> Option<String> {
        let mut line = String::new();
        let read = (&mut *self.input).take(ANSWER_LIMIT).read_line(&mut line);
        read.is_ok_and(|bytes| bytes > 0).then_some(line)
    }

    /// Keep the window open until the person closes it: a line, or the end of the input.
    pub fn close(&mut self) {
        if self.tell(Key::RECOVERY_KEY_CLOSE) {
            let _closed = self.line();
        }
    }
}

/// Ask `person` once with `question`, and then the backup helper at the other end of `helper`.
pub fn allow(person: &mut Person<'_>, question: Key, helper: &dyn Caller, randomness: &dyn Randomness) -> Ended {
    // Nobody allows what could not be read.
    let is_read = person.tell(question) && person.tell(Key::RECOVERY_KEY_ANSWER);
    let answered = is_read.then(|| person.line()).flatten();
    let ended = if answered.is_some_and(|answer| is_yes(&answer)) {
        ask_helper(helper, randomness)
    } else {
        Ended::Declined
    };
    person.tell(ended.text());
    ended
}

fn ask_helper(helper: &dyn Caller, randomness: &dyn Randomness) -> Ended {
    let Ok(task) = TaskIdentifier::draw(randomness) else {
        return Ended::Failed;
    };
    match ask(helper, task, &Ask::AllowNewRecoveryKey {}, &mut NoPieces) {
        Ok(_) => Ended::Allowed,
        // The system does not open the call to another account, or the helper ends the connection of a stranger.
        Err(HelperError::Call(CallError::Closed | CallError::Failed(ErrorKind::PermissionDenied))) => Ended::Refused,
        Err(_) => Ended::Failed,
    }
}
