//! A desktop and a computer in memory, for tests.

use crate::icon::{Computer, Desktop, Entry, IconError, Shown, State};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Duration;

/// What happens to a desktop in memory at one wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The person chooses this entry.
    Chosen(Entry),
    /// Nothing.
    Nothing,
    /// The desktop stops showing icons, or shows them again.
    ShowsIcons(bool),
}

/// A desktop in memory, whose session ends after its last event.
#[derive(Debug, Default)]
pub struct SimulatedDesktop {
    /// What happens, first the next.
    pub events: VecDeque<Event>,
    /// Everything that it showed.
    pub shown: Vec<Shown>,
    has_no_icons: bool,
}

impl SimulatedDesktop {
    /// One where these events happen.
    pub fn new(events: impl IntoIterator<Item = Event>) -> Self {
        Self {
            events: events.into_iter().collect(),
            ..Self::default()
        }
    }
}

impl Desktop for SimulatedDesktop {
    fn show(&mut self, shown: &Shown) -> Result<(), IconError> {
        if self.has_no_icons {
            return Err(IconError::NoIcons);
        }
        self.shown.push(shown.clone());
        Ok(())
    }

    fn chosen(&mut self, _longest: Duration) -> Result<Option<Entry>, IconError> {
        match self.events.pop_front() {
            Some(Event::Chosen(_)) if self.has_no_icons => Ok(None),
            // As a real menu, it lets nobody choose an entry that is closed.
            Some(Event::Chosen(entry)) => {
                let place = Entry::ALL.iter().position(|known| *known == entry);
                let shown = self.shown.last().and_then(|shown| shown.entries.get(place?));
                Ok(shown.is_some_and(|(_, is_open)| *is_open).then_some(entry))
            }
            Some(Event::Nothing) => Ok(None),
            Some(Event::ShowsIcons(shows)) => {
                self.has_no_icons = !shows;
                if shows { Ok(None) } else { Err(IconError::NoIcons) }
            }
            None => Err(IconError::Over),
        }
    }
}

/// A computer in memory.
#[derive(Debug, Default)]
pub struct SimulatedComputer {
    /// The state at each look; the last one stays.
    pub states: RefCell<VecDeque<Option<State>>>,
    /// The host of the console.
    pub console: Option<String>,
    /// The addresses that were opened.
    pub opened: RefCell<Vec<String>>,
}

impl Computer for SimulatedComputer {
    fn state(&self) -> Option<State> {
        let mut states = self.states.borrow_mut();
        if states.len() > 1 {
            states.pop_front().flatten()
        } else {
            states.front().copied().flatten()
        }
    }

    fn console(&self) -> Option<String> {
        self.console.clone()
    }

    fn open(&self, address: &str) {
        self.opened.borrow_mut().push(address.to_owned());
    }
}
