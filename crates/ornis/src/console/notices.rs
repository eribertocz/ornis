//! The notices as a person sees them (NTC-1), and what it does with one.

use super::behind::Behind;
use super::desk::Ask;
use super::entering::asker_of;
use super::wishes::{item_of, stable_name};
use crate::network::Change;
use crate::not_wanted::Wish;
use ornis_catalog::Catalog;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_notices::{Cause, Notice, Severity, Viewer};
use ornis_random::TaskIdentifier;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::{Mutex, PoisonError};

/// The most answers that a person can still undo.
const ANSWERED: usize = 64;

/// The names by which the browser speaks of the notices: random, and the same for one cause while the program runs. Those that may be
/// marked "Not wanted" have one that never changes, because the undo comes also after another start (ADM-1.12).
#[derive(Default)]
pub(super) struct Names {
    known: Mutex<Vec<(Cause, String)>>,
    /// Those that a person answered, to show them again.
    answered: Mutex<VecDeque<(String, Notice)>>,
}

/// What a person does with a notice (`NoticeAnswer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Reply {
    Closed,
    NotWanted,
    Reviewed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoticeAnswer {
    answer: Reply,
}

/// Whether an administrator solves it by marking it as reviewed.
const fn is_reviewable(cause: &Cause) -> bool {
    matches!(cause, Cause::PasskeyRemoved { .. } | Cause::RecoveryKeyChanged)
}

/// The place of a severe notice in the order of NTC-2.1; those of attention have one, and follow by their age.
const fn order_of(cause: &Cause) -> u8 {
    match cause {
        Cause::BackupFailed | Cause::RestoreTestFailed => 0,
        Cause::RescueUsed => 1,
        Cause::NoAdministrator => 2,
        Cause::Certificate { .. } | Cause::CompanyCertificate { .. } => 3,
        Cause::RowWithdrawn => 4,
        Cause::NameTaken { .. } => 5,
        Cause::PortTaken { .. } => 6,
        Cause::DiskRoom { .. } => 7,
        Cause::ClockMoved => 8,
        Cause::RecordAltered { .. } => 9,
        Cause::LocalCallTaken => 10,
        Cause::BackupFolderAbsent { .. } => 11,
        Cause::RolesDiffer { .. } => 12,
        Cause::PasskeyRemoved { .. } => 13,
        Cause::AdministratorWaits { .. } => 14,
        _ => 15,
    }
}

impl Names {
    /// The name of the notice of `cause`; a new one is drawn by `draw`.
    fn of(&self, cause: &Cause, draw: impl FnOnce() -> Option<TaskIdentifier>) -> Option<String> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, name)) = known.iter().find(|(one, _)| one.is_same(cause)) {
            return Some(name.clone());
        }
        let name = match item_of(cause) {
            Some(item) => stable_name(item, cause),
            None => draw()?.to_string(),
        };
        known.push((cause.clone(), name.clone()));
        Some(name)
    }

    fn cause(&self, name: &str) -> Option<Cause> {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known
            .iter()
            .find(|(_, one)| one == name)
            .map(|(cause, _)| cause.clone())
    }

    fn remember(&self, name: &str, notice: Notice) {
        let mut answered = self.answered.lock().unwrap_or_else(PoisonError::into_inner);
        answered.retain(|(one, _)| one != name);
        if answered.len() == ANSWERED {
            answered.pop_front();
        }
        answered.push_back((name.to_owned(), notice));
    }

    fn answered(&self, name: &str) -> Option<Notice> {
        let answered = self.answered.lock().unwrap_or_else(PoisonError::into_inner);
        answered
            .iter()
            .find(|(one, _)| one == name)
            .map(|(_, notice)| notice.clone())
    }
}

impl Behind {
    /// `Notice` of the document, for each that `viewer` sees.
    pub(super) fn notices(&self, viewer: &Viewer, catalog: &Catalog) -> Vec<Value> {
        let board = self.desk.board();
        let mut notices = board.seen_by(viewer);
        // Those of one place keep their order: the oldest first.
        notices.sort_by_key(|notice| match notice.cause.severity() {
            Severity::Severe => order_of(&notice.cause),
            Severity::Attention => u8::MAX,
        });
        let written = |notice: &&Notice| self.written(notice, catalog);
        notices.iter().filter_map(written).collect()
    }

    fn written(&self, notice: &Notice, catalog: &Catalog) -> Option<Value> {
        let draw = || TaskIdentifier::draw(self.doors.randomness.as_ref()).ok();
        let message = notice.cause.message(&self.doors.zone.zone());
        let parameters = catalog.values(&message).into_iter();
        let parameters = parameters.map(|(name, value)| (name.to_owned(), value.into()));
        Some(json!({
            "notice": self.shown.names.of(&notice.cause, draw)?,
            "text": notice.cause.key().identifier(),
            "parameters": serde_json::Map::from_iter(parameters),
            "severity": match notice.cause.severity() {
                Severity::Severe => "severe",
                Severity::Attention => "attention",
            },
            "place": notice.cause.place().identifier(),
            "count": notice.count.max(1),
            "refusable": item_of(&notice.cause).is_some(),
            "reviewable": is_reviewable(&notice.cause),
        }))
    }

    /// The notice that the path of `call` names, when its person sees it.
    fn named(&self, call: &Call) -> Result<Notice, Refusal> {
        let cause = self.shown.names.cause(call.value("notice")).ok_or(Refusal::absent())?;
        let (board, viewer) = (self.desk.board(), Self::viewer(&call.person));
        let seen = board
            .seen_by(&viewer)
            .into_iter()
            .find(|notice| notice.cause.is_same(&cause));
        seen.cloned().ok_or(Refusal::absent())
    }
}

/// `answerNotice` (NTC-1.4).
pub(super) fn answer(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let answer: NoticeAnswer = super::operations::body(call)?;
    let notice = behind.named(call)?;
    match (answer.answer, item_of(&notice.cause)) {
        (Reply::Closed, _) => {
            let close = Ask::Close(notice.cause.clone(), Behind::viewer(&call.person));
            // A severe one is not closed without solving it.
            behind.desk.ask(close)?.then_some(()).ok_or(Refusal::absent())?;
        }
        (Reply::NotWanted, Some(item)) => {
            behind.wish(call, item, Wish::NotWanted)?;
            behind.solved(&notice.cause);
        }
        (Reply::Reviewed, _) if is_reviewable(&notice.cause) => return behind.review(call, &notice.cause),
        (Reply::NotWanted | Reply::Reviewed, _) => return Err(Refusal::absent()),
    }
    behind.shown.names.remember(call.value("notice"), notice);
    Ok(Given::default())
}

/// `reopenNotice`.
pub(super) fn reopen(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let name = call.value("notice");
    if let Some((item, cause)) = behind.refused_as(call, name) {
        behind.wish(call, item, Wish::Undone)?;
        // What it recommends may have been done meanwhile.
        if behind.is_asked(&call.person, item) {
            behind.tell(Change::Found(cause));
        }
        return Ok(Given::default());
    }
    let answered = behind.shown.names.answered(name).ok_or(Refusal::absent())?;
    let is_there = behind.desk.ask(Ask::Reopen(answered, Behind::viewer(&call.person)))?;
    is_there.then(Given::default).ok_or(Refusal::absent())
}

impl Behind {
    /// Change the notices for something that is already written: that is what was asked, and it is done. When the program cannot
    /// change them now, its next look does.
    pub(super) fn tell(&self, change: Change) {
        self.desk.tell(change);
    }

    fn solved(&self, cause: &Cause) {
        self.tell(Change::Solved(cause.clone()));
    }

    /// The person found out what `cause` says (IDP-4.11, BKP-2.11).
    fn review(&self, call: &Call, cause: &Cause) -> Result<Given, Refusal> {
        let (people, asker) = (
            self.entrance.people().ok_or(Refusal::absent())?,
            asker_of(&call.person)?,
        );
        let reviewed = match cause {
            Cause::PasskeyRemoved { person, .. } => {
                let subject = ornis_access::Subject::try_from(person.subject.clone());
                people.review_passkey(&asker, &subject.map_err(|_| Refusal::absent())?)
            }
            _ => people.review_recovery_key(&asker),
        };
        reviewed.map_err(|error| self.refusal_of(&error))?;
        self.solved(cause);
        Ok(Given::default())
    }
}
