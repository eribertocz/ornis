//! The file that a session gave to be restored, and what its person typed of the sheet (BKP-5.1): only in the memory, until the
//! restore ends, the session forgets it or nobody asks for it for as long as a session without use.

use super::backing::told_of;
use super::behind::{Behind, Shown};
use super::moment::moment;
use crate::backup::{Ask, Kind, named};
use crate::restore::{Found, HowFar, NotRead, Restores, Source, Typed};
use ornis_backup::Manifest;
use ornis_clock::Zone;
use ornis_console::{Problem, Refusal, SessionKey, WITHOUT_USE};
use ornis_durable::FileName;
use ornis_random::TaskIdentifier;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How far the reading is.
#[derive(Clone)]
enum State {
    Reading,
    Ready(Box<Found>),
    Refused(Box<Refusal>),
}

/// The file of one session.
#[derive(Clone)]
pub(super) struct Checked {
    session: SessionKey,
    /// Which reading: another one may have taken its place when it ends.
    identifier: TaskIdentifier,
    pub source: Source,
    bytes: u64,
    seen: HowFar,
    pub typed: Typed,
    state: State,
    /// When its session asked for it the last time.
    asked: Duration,
}

/// The most that are kept: each is read whole, and only administrators give one.
const MOST: usize = 8;

/// The file of each session that gave one. Its copies are the same.
#[derive(Clone, Default)]
pub(super) struct CheckedFile(Arc<Mutex<Vec<Checked>>>);

/// `RestoreFile` of the document.
pub(super) fn written_file((folder, file): (&Path, &str), bytes: u64, zone: &Zone) -> Option<Value> {
    let (kind, instant) = named(file)?;
    Some(json!({
        "folder": folder.display().to_string(),
        "file": file,
        "kind": if kind == Kind::Backup { "backup" } else { "archive" },
        "at": moment(instant.time(), zone),
        "bytes": bytes,
    }))
}

/// Why a file is not one that can be restored.
pub(super) fn refusal_of(error: &NotRead) -> Refusal {
    let conflict = |message| Refusal {
        status: 409,
        ..told_of(&message)
    };
    error.message().map_or(Refusal::failed(), conflict)
}

impl CheckedFile {
    fn known(&self) -> MutexGuard<'_, Vec<Checked>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The file of `session`, which asks for it at `now`.
    pub fn of(&self, session: SessionKey, now: Duration) -> Option<Checked> {
        self.forget_late(now, |_| true);
        let mut known = self.known();
        let own = known.iter_mut().find(|known| known.session == session)?;
        own.asked = now;
        Some(own.clone())
    }

    /// Forget that of `session`, and what was typed.
    pub fn forget(&self, session: SessionKey) {
        self.forget_all(|known| known.session == session);
    }

    /// Forget every one: a restore ended, and what they said of the installation is of before.
    pub fn clear(&self) {
        self.forget_all(|_| true);
    }

    /// Forget those that nobody asked for since as long as a session without use, and those of a session that does not last.
    pub fn forget_late(&self, now: Duration, lasts: impl Fn(SessionKey) -> bool) {
        self.forget_all(|known| now.saturating_sub(known.asked) >= WITHOUT_USE || !lasts(known.session));
    }

    fn forget_all(&self, is_gone: impl Fn(&Checked) -> bool) {
        for gone in self.known().extract_if(.., |known| is_gone(known)) {
            gone.seen.stop();
        }
    }

    /// Begin to read `source`, of this many `bytes`, for `session`, whose person `typed` the sheet: it takes the place of the one that
    /// this session gave before, and never that of another one.
    pub fn begin(
        &self,
        restores: Restores,
        (session, now): (SessionKey, Duration),
        (source, bytes): (Source, u64),
        typed: Typed,
        identifier: TaskIdentifier,
    ) -> Result<(), Refusal> {
        let checked = Checked {
            session,
            identifier,
            source,
            bytes,
            seen: HowFar::default(),
            typed,
            state: State::Reading,
            asked: now,
        };
        self.forget(session);
        let mut known = self.known();
        if known.len() >= MOST {
            return Err(Refusal::new(429));
        }
        known.push(checked.clone());
        drop(known);
        let own = self.clone();
        let read = move || {
            let found = restores.look_seen(&checked.source, Some(&checked.typed), &checked.seen);
            own.end(identifier, found);
        };
        let begun = std::thread::Builder::new().name("check-backup".to_owned()).spawn(read);
        begun.map(drop).map_err(|_| {
            self.forget(session);
            Refusal::failed()
        })
    }

    fn end(&self, identifier: TaskIdentifier, found: Result<Found, NotRead>) {
        let mut known = self.known();
        if let Some(own) = known.iter_mut().find(|known| known.identifier == identifier) {
            own.state = match found {
                Ok(found) => State::Ready(Box::new(found)),
                Err(error) => State::Refused(Box::new(refusal_of(&error))),
            };
        }
    }
}

impl Shown {
    /// How many files are kept, each with what was typed of its sheet.
    pub fn files(&self) -> usize {
        self.checked.known().len()
    }
}

impl Checked {
    /// What was found, once it was read whole and may be restored.
    pub fn found(&self) -> Option<&Found> {
        match &self.state {
            State::Ready(found) => Some(found),
            State::Reading | State::Refused(_) => None,
        }
    }

    /// `CheckedFile` of the document, of an installation at `address`.
    pub fn written(&self, zone: &Zone, address: &str) -> Value {
        let seen = self.seen.bytes().saturating_mul(100).checked_div(self.bytes);
        let part = seen.unwrap_or_default().min(100);
        let (state, part, problem, found) = match &self.state {
            State::Reading => ("reading", part, None, None),
            State::Ready(found) => ("ready", 100, None, written_found(found, zone, address)),
            State::Refused(refusal) => {
                let problem = Problem {
                    refusal: refusal.as_ref().clone(),
                    identifier: self.identifier,
                };
                ("refused", part, Some(problem.written()), None)
            }
        };
        let name = (self.source.folder.as_path(), self.source.file.as_str());
        json!({ "state": state, "file": written_file(name, self.bytes, zone), "part": part, "problem": problem, "found": found })
    }
}

/// What the file is, for an installation at `address`.
fn written_found(found: &Found, zone: &Zone, address: &str) -> Option<Value> {
    let version = Manifest::read(found.manifest())?.row.as_str().to_owned();
    Some(json!({
        "at": moment(found.instant.time(), zone),
        "version": version,
        // Over an installation its address stays (BKP-5.11), so every passkey works; without one there is no console yet.
        "address": address,
        "same_address": true,
        "over": found.is_over,
        "minutes": null,
    }))
}

impl Behind {
    /// The restores of this computer.
    pub(super) fn restores(&self) -> Result<Restores, Refusal> {
        self.assistance.restores.restores().ok_or(Refusal::failed())
    }

    /// Whether the keys changed since the archive whose check code is `code`: then its sheet is asked (BKP-5.5).
    pub(super) fn needs_sheet(&self, code: Option<&str>) -> bool {
        let told = self.draw().ok().and_then(|task| {
            let doors = &self.backups.as_ref()?.doors;
            doors.ask(task, &Ask::Describe {}).ok()
        });
        // What cannot be known is asked: a sheet that was not needed harms nobody.
        told.is_none_or(|told| told.fingerprint.as_deref() != code)
    }

    /// The file `file` of the folder `folder`, which has a name of a backup, and its size.
    pub(super) fn backup_file(&self, folder: &Path, file: &str) -> Result<(Source, u64), Refusal> {
        let (kind, _) = named(file).ok_or(Refusal::absent())?;
        let files = self.files_of(folder);
        let (file, bytes) = files
            .into_iter()
            .find(|(name, _)| name.as_str() == file)
            .ok_or(Refusal::absent())?;
        let source = Source {
            folder: folder.to_owned(),
            file,
            kind,
        };
        Ok((source, bytes))
    }

    /// The files of the folder of the backups in `folder`, which is allowed only to be read (PRC-5.2); one that is not allowed has none.
    pub(super) fn files_of(&self, folder: &Path) -> Vec<(FileName, u64)> {
        let backups = self.backups.as_ref();
        backups.map_or_else(Vec::new, |backups| backups.doors.files_to_read(folder))
    }
}
