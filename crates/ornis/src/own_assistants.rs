//! The tasks of the program while it runs: what builds each one again after a cut, and what one that ended says.

use crate::backup::{BACKUPS_FILE, Backups, backups_of};
use crate::domain::OwnDomain;
use crate::identity::{Opened, PeopleAssistants};
use crate::network::{NAMES_FILE, NamesAssistant};
use crate::pause::Pauses;
use crate::rotation::{Rotations, rotations_of};
use crate::run::Parts;
use crate::state::{State, StateError, of_document};
use ornis_configuration::Configuration;
use ornis_durable::DocumentError;
use ornis_notices::Board;
use ornis_task::{Assistant, Assistants, Engine, Parameters, Settled};
use std::time::SystemTime;

/// The assistants of this version.
pub(crate) struct OwnAssistants {
    people: Option<PeopleAssistants>,
    pub domain: Option<OwnDomain>,
    pub backups: Option<Backups>,
    pub pauses: Option<Pauses>,
    pub rotations: Option<Rotations>,
    /// What the assistant of names knows (NET-2.6), which is no task.
    pub names: Option<NamesAssistant>,
}

/// What the assistant of names knows, when the computer has the doors of its network.
fn names_of(parts: &Parts, state: &State) -> Result<Option<NamesAssistant>, DocumentError> {
    let Some(network) = &parts.network else {
        return Ok(None);
    };
    let clocks = (parts.clock.clone(), parts.monotonic.clone());
    NamesAssistant::open(state.disk.clone(), network.interfaces.clone(), clocks).map(Some)
}

impl Assistants for OwnAssistants {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        let of_domain = self
            .domain
            .as_ref()
            .and_then(|domain| domain.again(identifier, parameters));
        let of_backups = || self.backups.as_ref()?.build(identifier, parameters);
        let of_pauses = || self.pauses.as_ref()?.build(identifier, parameters);
        let of_rotations = || self.rotations.as_ref()?.build(identifier, parameters);
        of_domain
            .or_else(of_backups)
            .or_else(of_pauses)
            .or_else(of_rotations)
            .or_else(|| self.people.as_ref()?.build(identifier, parameters))
    }
}

impl OwnAssistants {
    /// Those of `configuration`, with the people as the disk has them.
    pub fn of(
        configuration: &Configuration,
        parts: &Parts,
        state: &State,
        people: &Opened,
    ) -> Result<Self, StateError> {
        let domain = OwnDomain::new(configuration, parts, state);
        let backups = backups_of(configuration, parts, state).map_err(of_document(BACKUPS_FILE))?;
        let doors = (backups.as_ref(), domain.as_ref());
        Ok(Self {
            rotations: rotations_of(configuration, parts, doors, people.provider_keys()),
            people: people.assistants(),
            pauses: backups.as_ref().map(|backups| Pauses {
                doors: backups.doors.clone(),
            }),
            domain,
            backups,
            names: names_of(parts, state).map_err(of_document(NAMES_FILE))?,
        })
    }

    /// Go on with the task that waits. One that still waits, or that another task delays, is tried again at the next look.
    pub fn go_on(&self, engine: &Engine, board: &mut Board, now: SystemTime) {
        if let (Ok(Some(_)), Some(rotations)) = (engine.go_on_waiting(self), &self.rotations) {
            rotations.look().into_iter().for_each(|change| change.apply(board, now));
        }
    }

    /// Forget a new recovery key that nobody has seen since this program started, unless a task still puts it in force, and
    /// show whether the sheet of a new check code is missing.
    pub fn look_at_keys(&self, engine: &Engine, board: &mut Board, now: SystemTime) {
        let Some(rotations) = &self.rotations else { return };
        if !engine.has_a_task() {
            rotations.forget_new_recovery_key();
        }
        rotations.look().into_iter().for_each(|change| change.apply(board, now));
    }

    /// What the task `settled`, which the last run left, says in the notices.
    pub fn tell_settled(&self, settled: &Settled, board: &mut Board, now: SystemTime) {
        let of_backups = self.backups.iter().flat_map(|backups| backups.told_of_settled(settled));
        of_backups.for_each(|change| change.apply(board, now));
    }
}
