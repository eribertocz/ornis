//! The diagnostic report (ADM-2.4), made for one answer and kept nowhere.

use super::behind::Behind;
use super::cleaning::Cleaner;
use super::moment::clock;
use super::pieces::Standing;
use super::versions::OWN;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_module::Owner;
use ornis_services::read_foreign;
use serde::Deserialize;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

/// The last lines of each piece.
const LINES: usize = 1_000;
/// The most bytes that are read of one file of a log: twice what one has at most (PRC-8.1).
const LONGEST_FILE: u64 = 20 << 20;

/// What is taken of a line of a log (DLV-7.4). Any other member may be a value, and is not even read.
#[derive(Deserialize)]
struct Line {
    timestamp: String,
    level: String,
    message: String,
    task: Option<String>,
}

/// The last lines of the log of the folder `folder`, the oldest first.
fn last_lines(folder: &Path) -> Vec<Line> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut files: Vec<_> = entries
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "jsonl"))
        .collect();
    files.sort();
    let mut lines: Vec<Line> = Vec::new();
    // Each command of a module has files of its own there, whose names say nothing of which are the newest lines.
    for file in &files {
        let Ok(Some(bytes)) = read_foreign(file, LONGEST_FILE) else {
            continue;
        };
        let written = bytes.split(|byte| *byte == b'\n').rev();
        let of_file = written.filter(|line| !line.is_empty()).take(LINES);
        lines.extend(of_file.filter_map(|line| serde_json::from_slice::<Line>(line).ok()));
        lines.sort_by(|one, other| one.timestamp.cmp(&other.timestamp));
        lines.drain(..lines.len().saturating_sub(LINES));
    }
    lines
}

/// Whether `text` is an instant as a log writes it, so that nothing else hides there.
fn is_instant(text: &str) -> bool {
    (20..=35).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || b"TZ:.+-".contains(&byte))
}

impl Line {
    /// The line in the report, for the piece `piece`.
    fn written(&self, piece: &str, cleaner: &Cleaner) -> Option<String> {
        let level = ["error", "warn", "info", "debug", "trace"]
            .into_iter()
            .find(|level| *level == self.level)?;
        let task = self.task.as_deref().and_then(ornis_random::TaskIdentifier::parse);
        // The identifier finds the cause of an error that a person saw (ARC-4.1): it opens nothing.
        let task = task.map(|task| format!(" {task}")).unwrap_or_default();
        let message = cleaner.clean(&self.message);
        is_instant(&self.timestamp).then(|| format!("{} {piece} {level}{task} {message}", self.timestamp))
    }
}

impl Behind {
    /// The names that never leave the computer.
    fn own_names(&self) -> Vec<String> {
        let people = self.entrance.people().map(|service| service.people());
        let people = people.iter().flat_map(|people| people.everybody());
        let names = people.flat_map(|person| [person.name.clone(), person.user_name.clone()]);
        let own = [self.facts.organization.clone()];
        names.chain(own).collect()
    }

    /// The checks of INS-5 as they are now: what they found, never where.
    fn checks(&self) -> Vec<String> {
        let say = |is: Option<bool>| is.map_or("unknown", |is| if is { "yes" } else { "no" });
        let mut checks = Vec::new();
        if let Some(backups) = &self.backups {
            let room = backups.doors.exchange.room().ok();
            checks.push(format!(
                "check room: {} bytes free",
                room.map_or_else(|| "unknown".to_owned(), |room| room.free.to_string())
            ));
            let kept = backups.doors.kept.now();
            let is_there = kept.folder.as_ref().map(|_| backups.doors.is_there());
            checks.push(format!("check backup folder: reached {}", say(is_there)));
        }
        if let Some(found) = self
            .openings
            .openings()
            .and_then(|openings| openings.doors.found().ok())
        {
            checks.push(format!(
                "check names: {} do not lead to this computer",
                found.unresolved.len()
            ));
            checks.push(format!("check network: public {}", say(Some(found.is_public))));
            checks.push(format!("check disk: encrypted {}", say(found.is_encrypted)));
            checks.push(format!("check sleep: sleeps while plugged in {}", say(found.sleeps)));
        }
        checks
    }

    fn states(&self, call: &Call) -> String {
        let paused = self.pause().map(|(_, services)| services).unwrap_or_default();
        let pieces = self
            .pieces
            .now(&self.desk.board(), &Self::viewer(&call.person), &paused);
        let state = |piece: &super::pieces::Piece| {
            let state = if piece.standing == Standing::Works {
                "ok"
            } else {
                piece.standing.as_str()
            };
            format!("{} {state}", piece.service)
        };
        let states: Vec<String> = pieces.iter().flat_map(|(_, pieces)| pieces).map(state).collect();
        format!(
            "services: {}",
            if states.is_empty() {
                "unknown".to_owned()
            } else {
                states.join(", ")
            }
        )
    }
}

/// `getDiagnosticReport`.
pub(super) fn report(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let cleaner = Cleaner::new(behind.own_names());
    let parts = behind
        .parts()
        .into_iter()
        .map(|(service, version)| format!("{service} {version}"));
    let versions: Vec<String> = std::iter::once(format!("ornis {OWN}")).chain(parts).collect();
    let mut report = vec![versions.join(" · "), behind.states(call)];
    report.extend(behind.checks());
    let own = Owner::Ornis.as_str().to_owned();
    let mut lines = Vec::new();
    for piece in behind
        .pieces
        .hosted()
        .into_iter()
        .map(|(module, _)| module)
        .chain([own])
    {
        let folder = behind.office.layout().all_logs().join(&piece);
        lines.extend(
            last_lines(&folder)
                .iter()
                .filter_map(|line| line.written(&piece, &cleaner)),
        );
    }
    // Every piece together, in the order in which it happened.
    lines.sort();
    report.extend(lines);
    let (date, _) = zone.local(now);
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "report": report.join("\n") + "\n",
        "name": format!("ornis-report-{date}.txt"),
    })))
}
