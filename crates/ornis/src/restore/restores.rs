//! Restoring a backup, and undoing that (BKP-5.1, BKP-5.2, BKP-5.5): what each asks before it begins, and how it ended.

use super::assistant::RESTORE_TASK;
use super::desk::Order;
use super::doors::RestoreDoors;
use super::driving::Left;
use super::file::{Found, NotRead, Source, Typed};
use super::putting::{Before, Known, Restoring};
use super::waits::{Waits, WaitsFor};
use crate::backup::{Backups, Kind};
use crate::identity::{Authorized, PeopleError, ProviderPage};
use ornis_access::{ConfirmationRequired, ConfirmedAction, Subject};
use ornis_backup::BackupInstant;

use ornis_findings::Code;
use ornis_one_time_link::{Kept, Purpose};
use ornis_random::TaskIdentifier;
use ornis_record::Actor;
use ornis_services::Phase;
use ornis_task::{Assistant, Assistants, Engine, Failure, Parameters, RoomNeeded, Settled, TaskError};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Who may restore (BKP-5.2).
#[derive(Debug)]
pub enum Allowed {
    /// An administrator, with a fresh sign-in (ACS-3.5).
    Confirmed(Authorized),
    /// Whoever has the link of the first start or of the rescue, the recovery key and the check code.
    Link(Kept),
}

/// A restore that ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restored {
    /// The instant that it went back to.
    pub since: BackupInstant,
    /// What came from the file although an installation keeps it as it is, because it could not be read (BKP-5.11).
    pub from_backup: Vec<String>,
    /// Who had something that was given after that instant, and has it no more (BKP-5.12).
    pub not_given: Vec<Subject>,
    /// The name of the file with what could be read of before, when a part could not: nothing is undone from it (BKP-5.13).
    pub partial_archive: Option<String>,
}

/// Why nothing is restored, or not yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRestored {
    /// It was not confirmed (`ORN_ACS_CONFIRMATION_REQUIRED`): nothing changed.
    Unconfirmed(ConfirmationRequired),
    /// The file is not one that can be restored: nothing changed.
    File(NotRead),
    /// Something that it needs is not right: nothing changed.
    Refused(Vec<Failure>),
    /// It goes on once a person answers this, with the services held (BKP-5.6).
    Waits(Box<WaitsFor>),
    /// It did not end: whether everything is as before, the error says it.
    Task(TaskError),
}

impl NotRestored {
    /// The code of the registry, when it has one.
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Unconfirmed(required) => Some(required.code().as_str()),
            Self::File(not_read) => not_read.code().map(Code::as_str),
            Self::Refused(failures) => failures.first().and_then(|failure| match failure {
                Failure::Error(error) => error.code(),
                Failure::NoRoom { code, .. } => *code,
                Failure::Disk(_) => None,
            }),
            Self::Waits(_) | Self::Task(_) => None,
        }
    }
}

/// Restores the backups of this computer. Its copies are the same.
#[derive(Clone)]
pub struct Restores {
    /// What it takes from the computer.
    pub doors: RestoreDoors,
    /// The tasks, one of which is the restore.
    pub engine: Engine,
    waits: Waits,
    /// The restore that this program began or goes on with: what it knows is lost with a cut alone.
    current: Arc<Mutex<Option<Arc<Restoring>>>>,
    memory: Arc<Mutex<Memory>>,
}

/// What the program remembers of a restore after it ended.
#[derive(Default)]
struct Memory {
    /// How the last one ended.
    last: Option<Result<Restored, NotRestored>>,
    /// The parts of now that stopped one because nobody could read them: only these may be left out (BKP-5.13).
    unreadable: BTreeSet<String>,
}

impl Allowed {
    /// Who does it, with what it `typed`.
    fn actor(self, typed: Option<&Typed>) -> Result<(Actor, Option<Kept>), ConfirmationRequired> {
        match self {
            Self::Confirmed(authorized) => Ok((authorized.actor_of(ConfirmedAction::Restore)?, None)),
            Self::Link(link) if link.is_alive() && typed.is_some() => match link.purpose {
                Purpose::FirstStart => Ok((Actor::ORNIS, Some(link))),
                Purpose::Rescue => Ok((Actor::RESCUE, Some(link))),
                Purpose::Invitation | Purpose::Registration => Err(ConfirmationRequired),
            },
            Self::Link(_) => Err(ConfirmationRequired),
        }
    }
}

impl Restores {
    /// The restores with `doors`, whose tasks `engine` runs.
    pub fn new(doors: RestoreDoors, engine: Engine) -> Self {
        Self {
            doors,
            engine,
            waits: Waits::default(),
            current: Arc::default(),
            memory: Arc::default(),
        }
    }

    fn current(&self) -> MutexGuard<'_, Option<Arc<Restoring>>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remember what `earlier` does: the program made these again after a restore.
    pub(crate) fn follow(&mut self, earlier: &Self) {
        self.memory = earlier.memory.clone();
    }

    pub(super) fn draw(&self) -> Result<TaskIdentifier, NotRead> {
        TaskIdentifier::draw(self.doors.backups.randomness.as_ref()).map_err(|_| NotRead::Absent)
    }

    /// Read `source` whole, with what a person `typed` of the sheet of its time: what a restore of it goes back to. Nothing
    /// changes. Without what is typed only the keys of this computer open it, as for an undo (BKP-5.5).
    pub fn look(&self, source: &Source, typed: Option<&Typed>) -> Result<Found, NotRead> {
        self.doors.check(self.draw()?, source, typed)
    }

    /// Do what `order` asks. Nothing else of `ornis` may follow the installation meanwhile.
    pub fn restore(&self, assistants: &dyn Assistants, order: Order) -> Result<Restored, NotRestored> {
        let (actor, link) = order
            .allowed
            .actor(order.typed.as_ref())
            .map_err(NotRestored::Unconfirmed)?;
        // A part is never left out before a restore stopped because of it, and somebody read that.
        let is_known = order.without.iter().all(|part| self.memory().unreadable.contains(part));
        is_known
            .then_some(())
            .ok_or(NotRestored::Unconfirmed(ConfirmationRequired))?;
        self.waits.clear();
        let begun = self.begin(&order.found, (actor.clone(), link), (order.typed, order.without));
        let (restoring, room) = begun.map_err(|failure| NotRestored::Refused(vec![failure]))?;
        let Some(assistant) = restoring.assistant(room) else {
            return Err(NotRestored::File(NotRead::Absent));
        };
        *self.current() = Some(restoring);
        let ran = self.engine.run(assistants, &assistant, actor).map(drop);
        self.end(ran)
    }

    fn begin(
        &self,
        found: &Found,
        (actor, link): (Actor, Option<Kept>),
        (typed, without): (Option<Typed>, Vec<String>),
    ) -> Result<(Arc<Restoring>, Vec<RoomNeeded>), Failure> {
        let doors = &self.doors.backups;
        let manager = &doors.office.services.manager;
        let services = self.doors.services()?.into_iter();
        // One that a person had stopped stays so.
        let ran = services.filter(|service| {
            let status = manager.status(&service.hosted.service);
            !found.is_over || !status.is_ok_and(|status| status.phase == Phase::Stopped)
        });
        let known = doors.kept.now();
        let before = Before {
            is_over: found.is_over,
            has_provider: doors.office.layout().provider_settings().exists(),
            ran: ran.map(|service| service.module).collect(),
            archives: known.backups.iter().filter(|known| known.kind != Kind::Backup).count(),
            without,
        };
        let restoring = Restoring {
            doors: self.doors.clone(),
            engine: self.engine.clone(),
            source: found.source.clone(),
            since: found.instant,
            before,
            actor,
            link,
            waits: self.waits.clone(),
            known: Mutex::new(Known {
                typed,
                ..Known::default()
            }),
        };
        Ok((Arc::new(restoring), self.room(found)?))
    }

    /// The room for the archive, and for what is restored beside what is there, in its places and in the exchange folders
    /// (`ORN_BKP_SPACE`).
    fn room(&self, found: &Found) -> Result<Vec<RoomNeeded>, Failure> {
        let doors = &self.doors.backups;
        let restored = found.bytes.saturating_mul(2);
        let of_state = |bytes| RoomNeeded {
            disk: doors.exchange.clone(),
            bytes,
            code: Some(Code::BackupSpace.as_str()),
        };
        if !found.is_over {
            return Ok(vec![of_state(restored)]);
        }
        let (folder, _) = doors.folder()?;
        let archive = Backups::measure(doors)?;
        // The copies of the archive are gone before anything is restored, but its file stays.
        let mut room = Backups::room(doors, folder.path, archive);
        let is_one = matches!(room.as_slice(), [one, _] if one.disk.room().ok() == doors.exchange.room().ok());
        room.push(of_state(restored.saturating_add(if is_one { archive } else { 0 })));
        Ok(room)
    }

    /// How the task that `ran` ended; what the pause stopped starts again, unless the task still holds it.
    fn end(&self, ran: Result<(), TaskError>) -> Result<Restored, NotRestored> {
        self.doors.backups.start_paused();
        if let (Err(TaskError::Unfinished { .. }), Some(asked)) = (&ran, self.waits.now()) {
            return Err(NotRestored::Waits(Box::new(asked)));
        }
        let restoring = self.current().clone();
        let ended = match (ran, restoring) {
            (Ok(()), Some(restoring)) => {
                let mut known = restoring.known();
                Ok(Restored {
                    since: restoring.since,
                    from_backup: std::mem::take(&mut known.from_backup),
                    not_given: std::mem::take(&mut known.not_given),
                    partial_archive: self.partial_archive(),
                })
            }
            (Err(TaskError::Refused(failures)), _) => Err(NotRestored::Refused(failures)),
            (Err(error), _) => Err(NotRestored::Task(error)),
            (Ok(()), None) => Err(NotRestored::File(NotRead::Absent)),
        };
        if !matches!(
            ended,
            Err(NotRestored::Task(
                TaskError::Unfinished { .. } | TaskError::Unsettled { .. }
            ))
        ) {
            self.waits.clear();
            let ended_one = self.current().take();
            let mut memory = self.memory();
            memory.last = Some(ended.clone());
            match ended_one.and_then(|restoring| restoring.known().unreadable.take()) {
                Some(part) => memory.unreadable.insert(part),
                None => std::mem::take(&mut memory.unreadable).is_empty(),
            };
        }
        ended
    }

    /// What the restore waits for a person to say.
    pub fn waits_for(&self) -> Option<WaitsFor> {
        self.waits.now()
    }

    /// How the last restore ended, since this program started.
    pub fn last(&self) -> Option<Result<Restored, NotRestored>> {
        self.memory().last.clone()
    }

    /// Whether a restore goes on, or waits.
    pub(crate) fn goes_on(&self) -> bool {
        self.current().is_some()
    }

    /// Go on with the restore that the last run left, from the step that was cut (BKP-5.7).
    pub fn settle(&self) -> Result<Restored, NotRestored> {
        // One that only has to be recorded is not built again, and its outcome says the same.
        if let Some(left) = Left::of(self.engine.disk.as_ref()) {
            let _known = self.build(&left.assistant, &left.parameters);
        }
        let settled = self.engine.recover(self);
        self.end(settled.and_then(|settled| match settled {
            Some(Settled { finished: false, .. }) => Err(TaskError::Undone(super::doors::FAILED)),
            _ => Ok(()),
        }))
    }

    /// Go on with the restore that waits, or that the disk stopped; `None` when there is none.
    pub fn go_on(&self, assistants: &dyn Assistants) -> Option<Result<Restored, NotRestored>> {
        self.current().as_ref()?;
        match self.engine.go_on_waiting(assistants) {
            Ok(None) => None,
            Ok(Some(settled)) if settled.assistant != RESTORE_TASK => None,
            Ok(Some(Settled { finished: true, .. })) => Some(self.end(Ok(()))),
            Ok(Some(_)) => Some(self.end(Err(TaskError::Undone(super::doors::FAILED)))),
            Err(error) => Some(self.end(Err(error))),
        }
    }

    /// The people of the list are those that have to be there: the session that drives the restore said it.
    pub fn confirm_people(&self, assistants: &dyn Assistants) -> Option<Result<Restored, NotRestored>> {
        matches!(self.waits.now()?, WaitsFor::People(_)).then_some(())?;
        self.waits.confirm_people();
        self.go_on(assistants)
    }

    /// Name `subject` an administrator, because nobody else would be left.
    pub fn name_administrator(
        &self,
        assistants: &dyn Assistants,
        subject: &Subject,
    ) -> Option<Result<Restored, NotRestored>> {
        matches!(self.waits.now()?, WaitsFor::Administrator(_)).then_some(())?;
        self.waits.name(subject.clone());
        self.go_on(assistants)
    }

    /// Create the administrator `name`, because nobody else would be left: the page of the provider where it makes its
    /// passkey. Once it exists the restore goes on.
    pub fn create_administrator(&self, name: &str) -> Option<Result<ProviderPage, PeopleError>> {
        matches!(self.waits.now()?, WaitsFor::Administrator(_)).then_some(())?;
        let restoring = self.current().clone()?;
        let reopened = restoring.reopened().ok()??;
        let created = reopened.people.create_administrator(restoring.actor.clone(), name);
        Some(created.map(|(subject, page)| {
            self.waits.create(subject);
            page
        }))
    }
}

impl Assistants for Restores {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        (identifier == RESTORE_TASK).then_some(())?;
        let mut current = self.current();
        if let Some(known) = current.as_ref().filter(|known| known.is_of(parameters)) {
            return known.assistant(Vec::new());
        }
        let restoring = Arc::new(Restoring::read((&self.doors, &self.waits, &self.engine), parameters)?);
        let assistant = restoring.assistant(Vec::new());
        *current = Some(restoring);
        assistant
    }
}
