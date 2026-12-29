//! What the helper does with a request.

use crate::authority::Authority;
use crate::kept::Kept;
use crate::message::{Answer, Ask, Outcome, Request, Told, parse};
use crate::places::Places;
use crate::refusal::Refusal;
use crate::row::{Row, possible_exchanges};
use ornis_backup::Checked;
use ornis_catalog::{LogKey, log_message};
use ornis_clock::{Clock, instant};
use ornis_durable::{Level, Log, LogLine};
use ornis_local_call::{CallerKind, Stream};
use ornis_module::{Folder, Layout};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_release_files::Platform;
use ornis_services::Rows;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Who says which authority there is; `None` where there is none.
pub type AskAuthority = Box<dyn Fn() -> Result<Option<Authority>, Refusal> + Send + Sync>;

/// Lets the updater record the signing key of a check code (PRC-5.2, operation 12): whether it did.
pub type RecordKey = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// What the helper takes from the system.
pub struct Parts {
    /// The folders of the installation.
    pub layout: Layout,
    /// What the updater keeps, only to be read.
    pub updater: ornis_updater_files::Kept,
    /// The programs of the rows, only to read their sheets.
    pub rows: Arc<dyn Rows>,
    /// The folders that it reads and fills.
    pub places: Arc<dyn Places>,
    /// Its own keys.
    pub kept: Kept,
    /// The way to the issuing helper.
    pub authority: AskAuthority,
    /// The way to the updater, which records each signing key.
    pub record_key: RecordKey,
    /// This computer.
    pub platform: Platform,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The source of randomness.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The log.
    pub log: Arc<dyn Log>,
}

/// Empty `exchanges`: every one is asked before the first failure is told, with whose it is.
pub(crate) fn empty_all<'folder>(
    places: &dyn Places,
    exchanges: impl IntoIterator<Item = &'folder Folder>,
) -> Result<(), Refusal> {
    let empty = |folder: &Folder| {
        let emptied = places.empty(folder);
        emptied.map_err(|error| Refusal::Exchange(folder.owner.as_str().to_owned(), error))
    };
    let emptied: Vec<_> = exchanges.into_iter().map(empty).collect();
    emptied.into_iter().collect()
}

/// The helper. One request at a time.
pub struct Helper {
    pub(crate) parts: Parts,
    /// The backup that was checked last, and the task that asked.
    checked: Mutex<Option<(TaskIdentifier, Arc<Checked>)>>,
}

impl Helper {
    /// The helper with `parts`.
    pub const fn new(parts: Parts) -> Self {
        Self {
            parts,
            checked: Mutex::new(None),
        }
    }

    fn row(&self) -> Result<Row, Refusal> {
        let row = Row::read(&self.parts.layout, &self.parts.updater, self.parts.rows.as_ref());
        row?.ok_or(Refusal::Row)
    }

    /// Empty what a power cut left in the exchange folders (PRC-5.9). It runs before the first request, and what it says
    /// stops nothing: a folder that cannot be emptied is of one module, whose own requests fail too.
    pub fn start(&self) -> Result<(), Refusal> {
        let row = Row::read(&self.parts.layout, &self.parts.updater, self.parts.rows.as_ref());
        let done = match row {
            // Nothing is installed yet, so there is nothing to empty.
            Ok(None) => Ok(()),
            Ok(Some(row)) => self.clear(&row),
            // Which modules there are is not known: what a cut left goes from every folder that there is.
            Err(refusal) => self.empty_every_one().and(Err(refusal)),
        };
        self.say(None, "start", done.as_ref().err());
        // One that the updater did not record then is asked for again.
        if let Err(refusal) = self.record_keys() {
            self.say(None, "record-signing-key", Some(&refusal));
        }
        done
    }

    /// Let the updater record every signing key that it does not know yet: before that a key signs nothing.
    pub(crate) fn record_keys(&self) -> Result<(), Refusal> {
        let Some(keys) = self.parts.kept.document()? else {
            return Ok(());
        };
        let known = self.parts.updater.signing_keys()?;
        let codes = keys.signers().into_iter().map(|signer| signer.fingerprint().to_hex());
        let mut unknown = codes.filter(|code| !known.contains(code));
        let is_recorded = unknown.all(|code| (self.parts.record_key)(&code));
        is_recorded.then_some(()).ok_or(Refusal::Unrecorded)
    }

    /// Empty every exchange folder that exists, whatever is installed.
    fn empty_every_one(&self) -> Result<(), Refusal> {
        let places = self.parts.places.as_ref();
        let folders = possible_exchanges(&self.parts.layout);
        empty_all(
            places,
            folders.iter().filter(|folder| places.is_there(folder).unwrap_or(true)),
        )
    }

    fn last_checked(&self) -> MutexGuard<'_, Option<(TaskIdentifier, Arc<Checked>)>> {
        self.checked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn remember_checked(&self, task: TaskIdentifier, checked: Checked) {
        *self.last_checked() = Some((task, Arc::new(checked)));
    }

    pub(crate) fn forget_checked(&self) {
        *self.last_checked() = None;
    }

    /// The backup that `task` checked.
    pub(crate) fn checked_by(&self, task: TaskIdentifier) -> Option<Arc<Checked>> {
        let checked = self.last_checked();
        checked
            .as_ref()
            .filter(|(known, _)| *known == task)
            .map(|(_, checked)| checked.clone())
    }

    /// Answer one message of `caller`, whose content comes and goes by `stream`. What is not exactly a request, or not one
    /// for `caller`, does nothing.
    pub fn answer(&self, caller: CallerKind, message: &[u8], stream: &mut dyn Stream) -> Vec<u8> {
        let Some(Request { task, operation, .. }) = parse(message) else {
            self.say(None, "none", Some(&Refusal::Invalid));
            return Refusal::Invalid.answer().written();
        };
        let done = if operation.is_open_to(caller) {
            self.operate(task, &operation, stream)
        } else {
            Err(Refusal::WrongCaller)
        };
        self.say(Some(task), operation.name(), done.as_ref().err());
        let answer = done.map_or_else(
            |refusal| refusal.answer(),
            |told| Answer {
                told,
                ..Answer::new(Outcome::Done)
            },
        );
        answer.written()
    }

    /// Do `operation`, one of a restore.
    fn restore(&self, task: TaskIdentifier, operation: &Ask, stream: &mut dyn Stream) -> Result<Told, Refusal> {
        let row = self.row()?;
        let done = match operation {
            Ask::CheckRestore { recovery, fingerprint } => {
                let typed = (task, recovery.as_ref(), fingerprint.as_deref());
                return self.check_restore(&row, typed, stream);
            }
            Ask::PutRestored { lost } => return self.put_restored(&row, (task, lost), stream),
            Ask::BeginRestore {} => self.begin_restore(task),
            Ask::PlaceRestored { module } => self.place_restored(&row, task, module),
            Ask::UndoRestore {} => self.undo_restore(&row, task),
            Ask::SettleRestore {} => self.settle_restore(&row, task),
            _ => Err(Refusal::Unknown),
        };
        done.map(|()| Told::default())
    }

    fn operate(&self, task: TaskIdentifier, operation: &Ask, stream: &mut dyn Stream) -> Result<Told, Refusal> {
        let nothing = |()| Told::default();
        match operation {
            Ask::Describe {} => self.describe(),
            Ask::MakeRecoveryKey { recovery } => self.make_recovery_key(recovery.as_ref()),
            Ask::ConfirmRecoveryKey {} => self.confirm_recovery_key(),
            Ask::ForgetRecoveryKey {} => self.forget_recovery_key().map(nothing),
            Ask::AllowNewRecoveryKey {} => self.allow_new_recovery_key().map(nothing),
            Ask::MakeComputerKeys {} => self.make_computer_keys(task),
            Ask::KeepCheckCode { fingerprint } => self.keep_check_code(fingerprint).map(nothing),
            Ask::SettleComputerKeys { backup } => self.settle_computer_keys(backup).map(nothing),
            Ask::Measure {} => self.measure(&self.row()?),
            Ask::Empty { module } => {
                let row = self.row()?;
                empty_all(self.parts.places.as_ref(), [row.exchange_of(module)?]).map(nothing)
            }
            Ask::Copy { module } => self.copy(&self.row()?, task, module).map(nothing),
            Ask::Backup { without } => self.backup(&self.row()?, without, stream),
            Ask::Check { recovery } => self.check(&self.row()?, (task, recovery.as_ref()), stream),
            Ask::Open { recovery } => self.open(&self.row()?, (task, recovery.as_ref()), stream).map(nothing),
            Ask::Clear {} => {
                self.forget_checked();
                self.clear(&self.row()?).map(nothing)
            }
            Ask::CheckRestore { .. }
            | Ask::BeginRestore {}
            | Ask::PutRestored { .. }
            | Ask::PlaceRestored { .. }
            | Ask::UndoRestore {}
            | Ask::SettleRestore {} => self.restore(task, operation, stream),
        }
    }

    /// Empty `exchanges` after something else of `task` failed: that is what is answered, and the log has this one.
    pub(crate) fn clean<'folder>(&self, task: TaskIdentifier, exchanges: impl IntoIterator<Item = &'folder Folder>) {
        if let Err(refusal) = empty_all(self.parts.places.as_ref(), exchanges) {
            self.say(Some(task), "clean", Some(&refusal));
        }
    }

    /// Write the line of a request: its name and how it ended, never what the message held.
    fn say(&self, task: Option<TaskIdentifier>, operation: &str, refusal: Option<&Refusal>) {
        let level = if refusal.is_some() { Level::Warn } else { Level::Info };
        let outcome = refusal.map_or_else(|| "done".to_owned(), Refusal::to_string);
        let values = [("operation", operation.to_owned()), ("outcome", outcome)];
        self.parts.log.write(&LogLine {
            timestamp: instant::written(self.parts.clock.now()),
            level,
            message: log_message(LogKey::OPERATION, &values),
            task: task.map(|task| task.to_string()),
        });
    }
}
