//! The outside copy of the seals (BKP-4): what is on, and what a person chooses.

use super::backing::told_of;
use super::behind::Behind;
use super::copies::{not_allowed, note_of, written_folder};
use super::moment::{clock, moment};
use super::operations::body;
use crate::seals::{Chosen, Copies, CopyInUse, Kind, NotTurnedOn, SealDoors, SealWishes, TurnedOn};
use ornis_access::ConfirmedAction;
use ornis_configuration::{Configuration, ConfigurationError, OutsideCopy, with_outside_copy, with_seals_folder};
use ornis_console::{Call, Fresh, Given, Refusal};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

/// The text of a service that did not answer, which only the browser has.
const ONE_SILENT: &str = "seals.one-silent";

/// What the console has of the outside copy.
#[derive(Clone)]
pub struct Sealing {
    /// Where "Not wanted" is kept.
    pub wishes: SealWishes,
    /// What the running copy copies.
    pub in_use: CopyInUse,
    /// What a copy takes from the computer.
    pub doors: SealDoors,
}

/// `SealChange` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    choice: String,
    folder: Option<PathBuf>,
}

/// What `change` chooses. The services are those of the configuration.
fn chosen_of(change: Change, configuration: &Configuration) -> Result<Chosen, Refusal> {
    match (change.choice.as_str(), change.folder) {
        ("off", None) => Ok(Chosen::NotWanted),
        ("folder", Some(folder)) => Ok(Chosen::Copy(Kind::Folder(folder))),
        ("services", None) => {
            let services = configuration.seals.timestamp_services.clone();
            Ok(Chosen::Copy(Kind::Stamps(services)))
        }
        _ => Err(Refusal::malformed()),
    }
}

/// The file with what was `chosen`.
fn written(before: &[u8], chosen: &Chosen) -> Result<Vec<u8>, ConfigurationError> {
    match chosen {
        Chosen::NotWanted => with_outside_copy(before, Some(OutsideCopy::NotWanted)),
        Chosen::Copy(Kind::Stamps(_)) => with_outside_copy(before, Some(OutsideCopy::Timestamp)),
        Chosen::Copy(Kind::Folder(folder)) => with_seals_folder(before, folder),
    }
}

fn refusal_of(error: &NotTurnedOn) -> Refusal {
    match error {
        NotTurnedOn::Unconfirmed => Refusal::unconfirmed(),
        NotTurnedOn::Unreachable(error) => Refusal {
            status: 409,
            ..told_of(error)
        },
        NotTurnedOn::Folder(error) => not_allowed(error),
        NotTurnedOn::Disk(_) => Refusal::failed(),
    }
}

impl Behind {
    fn sealing(&self) -> Result<&Sealing, Refusal> {
        self.seals.as_ref().ok_or(Refusal::failed())
    }

    /// What `change` chooses, when its folder is one of a person by its text.
    fn chosen_by(&self, change: Change) -> Result<Chosen, Refusal> {
        let chosen = chosen_of(change, &self.configuration()?)?;
        if let Chosen::Copy(Kind::Folder(folder)) = &chosen {
            self.check_path(folder)?;
        }
        Ok(chosen)
    }

    /// The installed modules that seal, by their names, which have no copy in the folder of a person (BKP-4.5).
    fn without_copy(&self) -> Vec<String> {
        // The updater gives a module its folder from the version whose sheet asks for it: in this one none has it.
        Vec::new()
    }

    /// `Seals` of the document.
    pub(super) fn written_seals(&self) -> Result<Value, Refusal> {
        let seals = self.sealing()?;
        let in_use = seals.in_use.now();
        let services = match in_use.as_ref().map(|copies| &copies.kind) {
            Some(Kind::Stamps(services)) => services.len(),
            _ => 0,
        };
        let state = match in_use {
            Some(_) => "on",
            None if seals.wishes.unwanted.is_so() => "not_wanted",
            None => "off",
        };
        Ok(json!({ "state": state, "services": services, "without": self.without_copy() }))
    }
}

/// `getSeals`.
pub(super) fn read(behind: &Arc<Behind>, _: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let seals = behind.sealing()?;
    let last = seals.in_use.last();
    let (choice, folder) = match seals.in_use.now().map(|copies| copies.kind) {
        Some(Kind::Stamps(_)) => ("services", None),
        Some(Kind::Folder(folder)) => ("folder", Some(folder)),
        None => ("off", None),
    };
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "choice": choice,
        "folder": folder.as_deref().map(written_folder),
        "path": folder.as_ref().map(|folder| folder.display().to_string()),
        "last": last.map(|last| moment(last, &zone)),
        "folders": behind.choices(None, false),
    })))
}

/// Whether `chooseSeals` is confirmed: always, when it can be done.
pub(super) fn confirms(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    behind.sealing()?;
    behind.chosen_by(body(call)?).map(|_| true)
}

/// `chooseSeals`: it is tried first, and only then written and followed.
pub(super) fn choose(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let fresh = fresh.ok_or(Refusal::unconfirmed())?;
    let seals = behind.sealing()?;
    let change: Change = body(call)?;
    let choice = change.choice.clone();
    let chosen = behind.chosen_by(change)?;
    let action = ConfirmedAction::ChangeOutsideCopy;
    let authorized = behind.entrance.authorize(action, &call.person, fresh)?;
    // No task that writes the configuration too is between the reading and the writing of it.
    let _alone = behind.alone()?;
    let in_use = seals.in_use.now().map(|copies| copies.kind);
    // The permission may be with the other folder by now.
    let stays = || {
        if matches!(chosen, Chosen::Copy(Kind::Folder(_))) {
            seals.doors.allow_again(in_use.as_ref());
        }
    };
    let turned_on = seals
        .doors
        .choose(authorized, chosen.clone(), behind.doors.clock.as_ref())
        .inspect_err(|_| stays())
        .map_err(|error| refusal_of(&error))?;
    let actor = Behind::actor(&call.person);
    let kept = behind
        .settings
        .write(&actor, Vec::new(), |before| written(before, &chosen));
    kept.inspect_err(|_| stays()).map_err(|_| Refusal::failed())?;
    // One that the service does not see yet is kept once `ornis` starts again.
    let first = (!turned_on.waits_for_a_start).then(|| behind.doors.clock.now());
    follow(seals, chosen, first);
    Ok(Given {
        parameters: BTreeMap::from([("choice".to_owned(), choice)]),
        notes: notes_of(turned_on),
        ..Given::default()
    })
}

/// Let the running copy follow what was `chosen`.
fn follow(seals: &Sealing, chosen: Chosen, first: Option<SystemTime>) {
    let copies = match chosen {
        Chosen::Copy(kind) => Some(Copies {
            doors: seals.doors.clone(),
            kind,
        }),
        Chosen::NotWanted => None,
    };
    seals.wishes.unwanted.set(copies.is_none());
    let first = first.filter(|_| copies.is_some());
    seals.in_use.set(copies, first);
}

/// What the person has to read of a copy that works.
fn notes_of(turned_on: TurnedOn) -> Vec<Value> {
    let silent = turned_on.silent.into_iter();
    let silent = silent.map(|service| json!({ "text": ONE_SILENT, "parameters": { "service": service } }));
    turned_on.to_read.map(note_of).into_iter().chain(silent).collect()
}
