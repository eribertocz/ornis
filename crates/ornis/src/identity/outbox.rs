//! The mails that wait to be sent, in a thread of their own: a mail server that is slow or that fails stops nothing and
//! undoes nothing (ACS-3.7).

use ornis_notices::{Letter, Mail, Person};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// How often a mail that failed is tried again.
const AGAIN: Duration = Duration::from_secs(60);
/// How often one mail is tried at most.
const MOST_TRIES: u8 = 10;
/// The most mails that wait: more than any office makes in the time of all the tries.
const MOST_WAITING: usize = 1_000;

/// A mail to a person.
type Addressed = (Person, Letter);

/// The mails of the people while a mail server is configured: those that wait, and the way of one that is sent now.
#[derive(Clone)]
pub(super) struct Mails {
    pub waiting: Sender<Vec<Addressed>>,
    pub way: Arc<dyn Mail>,
}

impl Mails {
    /// Send what comes through `way`, for as long as the result is kept.
    pub fn start(way: Arc<dyn Mail>) -> std::io::Result<Self> {
        let waiting = Outbox::new(way.clone()).start()?;
        Ok(Self { waiting, way })
    }
}

/// The mails that wait.
pub struct Outbox {
    mail: Arc<dyn Mail>,
    waiting: VecDeque<(Addressed, u8)>,
}

impl Outbox {
    /// The mails that `mail` sends.
    pub fn new(mail: Arc<dyn Mail>) -> Self {
        Self {
            mail,
            waiting: VecDeque::new(),
        }
    }

    /// Add mails. The oldest ones go when there are too many.
    pub fn add(&mut self, mails: impl IntoIterator<Item = Addressed>) {
        self.waiting.extend(mails.into_iter().map(|mail| (mail, 0)));
        let extra = self.waiting.len().saturating_sub(MOST_WAITING);
        self.waiting.drain(..extra);
    }

    /// Try each mail that waits once.
    pub fn send(&mut self) {
        let waiting = std::mem::take(&mut self.waiting);
        for ((person, letter), tries) in waiting {
            if self.mail.send(&person, &letter).is_err() && tries + 1 < MOST_TRIES {
                self.waiting.push_back(((person, letter), tries + 1));
            }
        }
    }

    /// How many wait.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Send what the result receives, for as long as it is kept.
    pub fn start(mut self) -> std::io::Result<Sender<Vec<Addressed>>> {
        let (sender, receiver) = channel();
        std::thread::Builder::new()
            .name("mail".to_owned())
            .spawn(move || self.go_on(&receiver))?;
        Ok(sender)
    }

    fn go_on(&mut self, receiver: &Receiver<Vec<Addressed>>) {
        loop {
            match receiver.recv_timeout(AGAIN) {
                Ok(mails) => self.add(mails),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.send();
        }
    }
}
