//! The notices as a person sees them (NTC-1), and what it does with one.

use super::behind::Behind;
use super::desk::Ask;
use super::entering::{asker_of, refusal_of};
use crate::network::Change;
use ornis_catalog::Catalog;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_notices::{Cause, Notice, Severity, Viewer};
use ornis_random::TaskIdentifier;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

/// The most answers that a person can still undo.
const ANSWERED: usize = 64;

/// The names by which the browser speaks of the notices: random, and the same for one cause while the program runs.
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

/// Whether it may be marked "Not wanted" for good.
const fn is_refusable(cause: &Cause) -> bool {
    matches!(
        cause,
        Cause::SecondPasskey { .. } | Cause::SecondAdministrator | Cause::OutsideCopy
    )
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
        let name = draw()?.to_string();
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
            "refusable": is_refusable(&notice.cause),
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
pub(super) fn answer(behind: &Behind, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let answer: NoticeAnswer = super::operations::body(call)?;
    let notice = behind.named(call)?;
    match answer.answer {
        Reply::Closed => {
            let close = Ask::Close(notice.cause.clone(), Behind::viewer(&call.person));
            // A severe one is not closed without solving it.
            behind.desk.ask(close)?.then_some(()).ok_or(Refusal::absent())?;
        }
        Reply::NotWanted if is_refusable(&notice.cause) => behind.refuse(call, &notice.cause)?,
        Reply::Reviewed if is_reviewable(&notice.cause) => return behind.review(call, &notice.cause),
        Reply::NotWanted | Reply::Reviewed => return Err(Refusal::absent()),
    }
    behind.shown.names.remember(call.value("notice"), notice);
    Ok(Given::default())
}

/// `reopenNotice`.
pub(super) fn reopen(behind: &Behind, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let notice = behind
        .shown
        .names
        .answered(call.value("notice"))
        .ok_or(Refusal::absent())?;
    behind
        .desk
        .ask(Ask::Reopen(notice))?
        .then_some(())
        .ok_or(Refusal::failed())?;
    Ok(Given::default())
}

impl Behind {
    /// The person does not want what `cause` recommends.
    fn refuse(&self, call: &Call, cause: &Cause) -> Result<(), Refusal> {
        if *cause == Cause::SecondAdministrator {
            let people = self.entrance.people().ok_or(Refusal::absent())?;
            let refused = people.want_one_administrator(&asker_of(&call.person)?);
            refused.map_err(|error| refusal_of(&error))?;
        }
        let solved = self.desk.ask(Ask::Change(Change::Solved(cause.clone())))?;
        solved.then_some(()).ok_or(Refusal::failed())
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
        reviewed.map_err(|error| refusal_of(&error))?;
        let solved = self.desk.ask(Ask::Change(Change::Solved(cause.clone())))?;
        solved.then_some(Given::default()).ok_or(Refusal::failed())
    }
}
