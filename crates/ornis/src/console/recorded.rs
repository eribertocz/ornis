//! The record as a person reads it (ADM-6.3), and its review (ADM-6.6).

use super::behind::Behind;
use super::desk::Ask;
use super::moment::{clock, moment};
use crate::network::Change;
use ornis_backup::FileDigest;
use ornis_console::{Call, Fresh, Given, Person, Refusal};
use ornis_durable::{Disk, DiskError, FileName};
use ornis_notices::Cause;
use ornis_record::{Action, Actor, Entry, NewEntry, ProgramActor, RECORD_FILE, Record, Target, TargetMember};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::io::Read;
use std::sync::{Mutex, PoisonError};

/// The entries of one page.
const PAGE: usize = 20;
/// How many of the last heads that were shown are remembered.
const SHOWN: usize = 64;

/// What the record was when a page of it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown {
    /// The digest of its last entry, which came with the page (ADM-6.4).
    head: String,
    /// Its bytes: how many, and their digest.
    length: usize,
    bytes: String,
}

/// The heads that were shown.
#[derive(Default)]
pub(super) struct Heads(Mutex<VecDeque<Shown>>);

impl Heads {
    fn remember(&self, shown: Shown) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if known.contains(&shown) {
            return;
        }
        if known.len() == SHOWN {
            known.pop_front();
        }
        known.push_back(shown);
    }

    /// What was shown with `head`. A record that was altered twice may have been shown twice with it: the last time counts.
    fn of(&self, head: &str) -> Option<Shown> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.iter().rev().find(|shown| shown.head == head).cloned()
    }
}

fn digest(bytes: &[u8]) -> Result<String, Refusal> {
    let digest = FileDigest::of(&mut &*bytes).map_err(|_| Refusal::failed())?;
    Ok(digest.to_hex())
}

/// Every byte of the record as the disk has it now.
fn content(disk: &dyn Disk) -> Result<Vec<u8>, Refusal> {
    let read = || -> Result<Vec<u8>, DiskError> {
        let mut bytes = Vec::new();
        if let Some(mut reader) = disk.reader(&FileName::new(RECORD_FILE).ok_or(DiskError::Refused)?)? {
            reader.read_to_end(&mut bytes)?;
        }
        Ok(bytes)
    };
    read().map_err(|_| Refusal::failed())
}

/// The digest of the last whole line of `bytes`; 64 zeros when there is none.
fn head_of(bytes: &[u8]) -> Result<String, Refusal> {
    let whole = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let last = whole.rsplit(|byte| *byte == b'\n').next().unwrap_or_default();
    if last.is_empty() {
        Ok("0".repeat(64))
    } else {
        digest(last)
    }
}

/// Whether `bytes` are whole entries that go on after the entry whose digest is `head`, up to the one whose digest is `last`.
fn goes_on(bytes: &[u8], head: &str, last: &str) -> Result<bool, Refusal> {
    let Some(lines) = bytes.strip_suffix(b"\n") else {
        return Ok(bytes.is_empty());
    };
    let mut head = head.to_owned();
    for line in lines.split(|byte| *byte == b'\n') {
        let entry: Option<Entry> = serde_json::from_slice(line).ok();
        if entry.is_none_or(|entry| entry.previous.to_string() != head) {
            return Ok(false);
        }
        head = digest(line)?;
    }
    Ok(head == last)
}

impl Behind {
    /// Every entry of the record that can be read.
    pub(super) fn entries(&self) -> Vec<Entry> {
        let record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        record.read(1, usize::MAX).unwrap_or_default()
    }

    /// `RecordEntry` of the document, the identifiers of persons as names.
    fn written_entry(&self, entry: &Entry, person: &Person) -> Value {
        let zone = self.doors.zone.zone();
        let name = |issuer: &str, subject: &str| {
            let is_own = (issuer, subject) == (person.issuer.as_str(), person.subject.as_str());
            self.entrance
                .name_of(issuer, subject)
                .or_else(|| is_own.then(|| person.name.clone()))
        };
        let (actor, who) = match &entry.actor {
            Actor::Person { issuer, subject } => ("person", name(issuer, subject)),
            Actor::Program(ProgramActor::Ornis) => ("ornis", None),
            Actor::Program(ProgramActor::Rescue) => ("rescue", None),
        };
        let known = &entry.target.known;
        let mut target = Map::new();
        for (member, key) in [
            (TargetMember::Role, "role"),
            (TargetMember::Old, "old"),
            (TargetMember::New, "new"),
            (TargetMember::Item, "item"),
            (TargetMember::Row, "row"),
        ] {
            target.extend(known.get(member).map(|value| (key.to_owned(), value.into())));
        }
        let since = known.get(TargetMember::Since).and_then(ornis_clock::instant::read);
        target.extend(since.map(|since| ("since".to_owned(), moment(since, &zone).into())));
        target.extend(
            known
                .outcome()
                .map(|outcome| ("outcome".to_owned(), outcome.as_str().into())),
        );
        if let (Some(issuer), Some(subject)) = (known.get(TargetMember::Issuer), known.get(TargetMember::Subject)) {
            let name = name(issuer, subject).unwrap_or_else(|| subject.to_owned());
            target.insert("name".to_owned(), name.into());
        }
        json!({
            "entry": entry.entry,
            "at": moment(entry.instant, &zone),
            "action": entry.action.to_string(),
            "actor": actor,
            "name": who,
            "target": target,
        })
    }

    /// The first entry that fails, until an administrator reviews it (ADM-6.5).
    fn altered(&self) -> Option<u64> {
        let administrator = ornis_notices::Viewer {
            person: ornis_notices::Person {
                issuer: String::new(),
                subject: String::new(),
            },
            roles: [ornis_notices::Role::Administrator].into(),
        };
        let board = self.desk.board();
        let mut seen = board.seen_by(&administrator).into_iter();
        seen.find_map(|notice| match notice.cause {
            Cause::RecordAltered { entry } => Some(entry.max(1)),
            _ => None,
        })
    }
}

/// `getRecord`.
pub(super) fn page(behind: &Behind, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let before = call
        .query
        .get("before")
        .map(|before| before.parse::<u64>().ok().filter(|before| *before > 0));
    let before = before.map_or(Ok(u64::MAX), |before| before.ok_or(Refusal::malformed()))?;
    let bytes = {
        // Nobody writes it meanwhile.
        let _record = behind.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        content(behind.engine.disk.as_ref())?
    };
    let shown = Shown {
        head: head_of(&bytes)?,
        length: bytes.len(),
        bytes: digest(&bytes)?,
    };
    // The number of an entry is that of its line, whatever an altered one states (ADM-6.6).
    let lines = (1_u64..).zip(bytes.split(|byte| *byte == b'\n'));
    let mut entries = VecDeque::new();
    let mut is_more = false;
    for (number, line) in lines.take_while(|(number, _)| *number < before) {
        if let Ok(entry) = serde_json::from_slice::<Entry>(line) {
            entries.push_back(Entry { entry: number, ..entry });
        }
        if entries.len() > PAGE {
            entries.pop_front();
            is_more = true;
        }
    }
    let zone = behind.doors.zone.zone();
    let page = json!({
        "clock": clock(behind.doors.clock.now(), &zone),
        "head": shown.head,
        "entries": entries.iter().rev().map(|entry| behind.written_entry(entry, &call.person)).collect::<Vec<_>>(),
        "more": is_more,
        "altered": behind.altered(),
    });
    behind.shown.heads.remember(shown);
    Ok(Given::read(page))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    head: String,
}

/// `reviewRecord` (ADM-6.6): only of the record that the person saw, but for whole entries that `ornis` added after it.
pub(super) fn review(behind: &Behind, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let review: Review = super::operations::body(call)?;
    let shown = behind.shown.heads.of(&review.head).ok_or(Refusal::order_refused())?;
    let disk = &behind.engine.disk;
    let mut record = behind.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
    let bytes = content(disk.as_ref())?;
    let seen = bytes.get(..shown.length).ok_or(Refusal::order_refused())?;
    let (_, last) = record.head();
    let added = bytes.get(shown.length..).unwrap_or_default();
    if digest(seen)? != shown.bytes || !goes_on(added, &shown.head, &last.to_string())? {
        return Err(Refusal::order_refused());
    }
    // The review covers the bytes of the disk, and not those that the program remembers of before the alteration.
    let (mut again, _) = Record::open(disk.clone()).map_err(|_| Refusal::failed())?;
    let entry = NewEntry {
        actor: Behind::actor(&call.person),
        action: Action::RecordReviewed,
        target: Target::new(),
        task: call.identifier,
    };
    again
        .append(behind.doors.clock.as_ref(), entry)
        .map_err(|_| Refusal::failed())?;
    *record = again;
    drop(record);
    let solved = behind
        .desk
        .ask(Ask::Change(Change::Solved(Cause::RecordAltered { entry: 1 })))?;
    solved.then_some(Given::default()).ok_or(Refusal::failed())
}
