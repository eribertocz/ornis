//! The first screen and that of the services (ADM-2.1, ADM-2.3): what `ornis` knows, and nothing that it does not.

use super::behind::Behind;
use super::moment::{clock, moment};
use super::pieces::Piece;
use crate::backup::{Ended, KeptBackup, KeptBackups};
use crate::pause::paused;
use crate::service_watch::DownCause;
use ornis_clock::Zone;
use ornis_console::{Call, Fresh, Given, Person, Refusal};
use ornis_findings::Code;
use ornis_notices::Cause;
use ornis_record::{Action, Actor, Entry, Outcome};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::SystemTime;

const MINUTE: u64 = 60;

/// `ServiceCause` of the document.
fn written_cause(cause: &DownCause) -> Value {
    let (kind, parameters) = match cause {
        DownCause::Ended { code, meaning } => {
            let parameters = BTreeMap::from([("code", code.to_string()), ("meaning", meaning.clone())]);
            ("ended", parameters)
        }
        DownCause::Silent => ("silent", BTreeMap::new()),
        DownCause::Clock => ("clock", BTreeMap::new()),
        DownCause::Unknown => ("unknown", BTreeMap::new()),
    };
    json!({ "kind": kind, "parameters": parameters })
}

/// `ServiceState` of the document.
fn written_piece(piece: &Piece, zone: &Zone) -> Value {
    json!({
        "service": piece.service,
        "name": piece.name,
        "state": piece.standing.as_str(),
        "since": piece.since.map(|since| moment(since, zone)),
        "cause": piece.cause.as_ref().map(written_cause),
    })
}

/// `Folder` of the document.
pub(super) fn folder_of(kept: &KeptBackups) -> Value {
    let place = kept.folder.as_ref().map(|folder| folder.path.display().to_string());
    json!({ "label": null, "place": place.unwrap_or_default() })
}

/// Why the last backups failed, one after the other; `None` once one is good (NTC-1.5).
fn failure_of(kept: &KeptBackups) -> Option<Value> {
    let failed: Vec<&KeptBackup> = kept
        .here()
        .rev()
        .take_while(|backup| backup.outcome == Ended::Failed)
        .collect();
    let last = failed.first()?;
    let code = last.code.as_deref().unwrap_or_default();
    let cause = [
        (Code::BackupFolderAbsent, "folder_absent"),
        (Code::BackupSpace, "space"),
        (Code::BackupIncomplete, "incomplete"),
    ];
    let cause = cause.iter().find(|(known, _)| known.as_str() == code);
    Some(json!({ "nights": failed.len(), "cause": cause.map_or("other", |(_, cause)| cause) }))
}

/// Whether `cause` is of a certificate of the address.
pub(super) const fn is_of_a_certificate(cause: &Cause) -> bool {
    matches!(
        cause,
        Cause::Certificate { .. } | Cause::CompanyCertificate { .. } | Cause::CertificateTerms
    )
}

impl Behind {
    /// The next quiet hour after `now`.
    fn next_backup(&self, now: SystemTime, zone: &Zone) -> SystemTime {
        let today = zone.local(now).0;
        let on = |days: i32| zone.instant(today.plus_days(days), self.hour);
        if on(0) > now { on(0) } else { on(1) }
    }

    /// `BackupSummary` of the document.
    pub(super) fn summary(&self, now: SystemTime, zone: &Zone) -> Value {
        let Some(backups) = &self.backups else {
            return json!({ "last": null, "next": null, "folder": { "label": null, "place": "" }, "failure": null, "pause": null });
        };
        let kept = backups.doors.kept.now();
        let pauses = backups.doors.plan().is_some_and(|plan| plan.pauses());
        let minutes = backups
            .doors
            .stopped
            .last()
            .map(|pause| pause.as_secs().div_ceil(MINUTE).max(1));
        json!({
            "last": kept.last_good().map(|backup| moment(backup.instant.time(), zone)),
            "next": kept.folder.is_some().then(|| moment(self.next_backup(now, zone), zone)),
            "folder": folder_of(&kept),
            "failure": failure_of(&kept),
            "pause": pauses.then(|| json!({ "minutes": minutes })),
        })
    }

    /// The modules that the pause of a person stopped, and since when.
    pub(super) fn pause(&self) -> Option<(SystemTime, Vec<String>)> {
        let pause = paused(self.engine.disk.as_ref()).ok()??;
        Some((pause.since, pause.services.into_iter().collect()))
    }

    /// `Pause` of the document: who paused is only in the record.
    fn written_pause(&self, person: &Person, zone: &Zone) -> Option<Value> {
        let (since, _) = self.pause()?;
        let is_it = |entry: &Entry| {
            entry.action.known() == Some(Action::Paused) && entry.target.known.outcome() != Some(Outcome::Undone)
        };
        let by = self.entries().into_iter().rev().find(is_it).map(|entry| entry.actor);
        let by = by.map_or(Value::Null, |actor| self.doer(&actor, person));
        Some(json!({ "since": moment(since, zone), "started_by": by }))
    }

    /// `Doer` of the document, for `person`; null for who is no person.
    pub(super) fn doer(&self, actor: &Actor, person: &Person) -> Value {
        let Actor::Person { issuer, subject } = actor else {
            return Value::Null;
        };
        let is_you = (issuer, subject) == (&person.issuer, &person.subject);
        let known = if is_you {
            Some(person.name.clone())
        } else {
            self.entrance.name_of(issuer, subject)
        };
        json!({ "name": known.unwrap_or_else(|| subject.clone()), "you": is_you })
    }

    /// When the last probe ended, and every piece as `person` sees it.
    fn pieces_of(&self, person: &Person) -> Result<(SystemTime, Vec<Piece>), Refusal> {
        let paused = self.pause().map(|(_, services)| services).unwrap_or_default();
        let now = self.pieces.now(&self.desk.board(), &Self::viewer(person), &paused);
        // Before the first probe nobody knows: the console never says a state then (ADM-2.1).
        now.ok_or(Refusal::failed())
    }
}

/// `getInstallation` (ADM-2.1).
pub(super) fn installation(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let (checked, pieces) = behind.pieces_of(&call.person)?;
    let viewer = Behind::viewer(&call.person);
    let board = behind.desk.board();
    let asks = board
        .seen_by(&viewer)
        .iter()
        .any(|notice| is_of_a_certificate(&notice.cause));
    let people = behind.entrance.count();
    let people = people.map(|(active, administrators)| json!({ "active": active, "administrators": administrators }));
    let named = |actor: &Actor| behind.doer(actor, &call.person);
    let task = behind
        .tasks
        .running()
        .and_then(|task| behind.tasks.state(&task, &zone, &named));
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "checked": moment(checked, &zone),
        "services": pieces.iter().map(|piece| written_piece(piece, &zone)).collect::<Vec<_>>(),
        "backups": behind.summary(now, &zone),
        "people": people,
        "certificate": if asks { "attention" } else { "current" },
        "version": env!("CARGO_PKG_VERSION"),
        "notices": behind.notices(&viewer, behind.catalog(&call.language)?),
        "task": task,
        "paused": behind.written_pause(&call.person, &zone),
    })))
}

/// `getServices`.
pub(super) fn services(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let (checked, pieces) = behind.pieces_of(&call.person)?;
    let kept = behind.backups.as_ref().map(|backups| backups.doors.kept.now());
    let last = kept.and_then(|kept| kept.last_good().map(|backup| backup.instant.time()));
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "checked": moment(checked, &zone),
        "services": pieces.iter().map(|piece| written_piece(piece, &zone)).collect::<Vec<_>>(),
        "last_backup": last.map(|last| moment(last, &zone)),
    })))
}
