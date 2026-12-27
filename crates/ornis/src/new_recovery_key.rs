//! `ornis allow-new-recovery-key` (BKP-2.11): an administrator of the computer allows one new recovery key, once and for a
//! while. The backup helper decides, by who the system says that calls; this program only asks the person and sends it.

use crate::backup::{Ask, NoPieces, ask};
use crate::network::address::Address;
use ornis_catalog::{Catalog, Key, Message};
use ornis_configuration::Configuration;
use ornis_local_call::Caller;
use ornis_random::{Randomness, TaskIdentifier};
use std::io::{BufRead, Read, Write};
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
    /// The helper did not allow it, or did not answer.
    NotAllowed,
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
    fn tell(&mut self, key: Key) -> bool {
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
}

/// Ask `person` once with `question`, and then the backup helper at the other end of `helper`.
pub fn allow(person: &mut Person<'_>, question: Key, helper: &dyn Caller, randomness: &dyn Randomness) -> Ended {
    // Nobody allows what could not be read.
    let answered = person.tell(question).then(|| person.line()).flatten();
    if !answered.is_some_and(|answer| is_yes(&answer)) {
        return Ended::Declined;
    }
    let allowed = TaskIdentifier::draw(randomness)
        .is_ok_and(|task| ask(helper, task, &Ask::AllowNewRecoveryKey {}, &mut NoPieces).is_ok());
    if !allowed {
        return Ended::NotAllowed;
    }
    person.tell(Key::RECOVERY_KEY_ALLOWED);
    Ended::Allowed
}
