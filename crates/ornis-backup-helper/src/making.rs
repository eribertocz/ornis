//! Making a backup (BKP-1.3): what is in each part, and where it is read.

use crate::authority::Authority;
use crate::helper::Helper;
use crate::message::Told;
use crate::places::{Found, Places};
use crate::refusal::Refusal;
use crate::restore_kept::{BEFORE_FOLDER, RESTORE_FILE};
use crate::row::{Place, Row};
use ornis_backup::{
    AUTHORITY, About, BackupError, BackupInstant, BackupWriter, Method, ORNIS, PROVIDER, RECORD, SECRETS, Sending,
};
use ornis_local_call::{MESSAGE_LIMIT, Stream};
use ornis_module::{Folder, Owner};
use ornis_random::TaskIdentifier;
use ornis_release_sheet::BackupMethod;
use std::io::{ErrorKind, Write};

/// The files of the state of `ornis` that are its record (ADM-6.4).
pub(crate) const RECORD_FILES: [&str; 2] = ["record-head.json", "record.jsonl"];
/// Those that are of the task that runs, or of a pause: restored, they would be a task that never ends, or a pause that nobody
/// asked for (BKP-1.11, PRC-3.2).
pub(crate) const OF_THE_TASK: [&str; 6] = ["hold.json", "lock", "pause.json", "reserve", "run.lock", "task.json"];

/// Whether `name` is an unfinished copy of a file that a service is replacing now.
fn is_unfinished(name: &str) -> bool {
    name.starts_with(".new-") || name.ends_with(".new")
}

/// Whether the secret file `name` is of no backup: an unfinished one, or what the helper keeps while a restore goes on.
fn is_no_secret_of_a_backup(name: &str) -> bool {
    is_unfinished(name) || [RESTORE_FILE, BEFORE_FOLDER].contains(&name)
}

/// The backup that is being written.
struct Making<'making, W: Write> {
    writer: BackupWriter<W>,
    places: &'making dyn Places,
    row: &'making Row,
    /// The parts that are left out.
    without: &'making [String],
}

impl<W: Write> Making<'_, W> {
    fn has(&self, part: &str) -> bool {
        !self.without.iter().any(|without| without == part)
    }

    /// Add everything of `folder` but what is `left_out` to this part, below `prefix`. Whether there was anything.
    fn add(&mut self, folder: &Folder, prefix: &str, left_out: &dyn Fn(&str) -> bool) -> Result<bool, BackupError> {
        let mut is_any = false;
        let writer = &mut self.writer;
        self.places.read(folder, left_out, &mut |path, found| {
            is_any = true;
            let path = format!("{prefix}{path}");
            match found {
                Found::EmptyFolder => writer.empty_folder(&path),
                Found::File { bytes, content } => writer.file(&path, bytes, content),
            }
        })?;
        Ok(is_any)
    }

    /// The parts of `ornis` itself, with what the issuing helper says of its `authority`.
    fn of_ornis(&mut self, authority: Option<Authority>) -> Result<(), Refusal> {
        let version = || self.row.version.clone();
        let [configuration, state] = self.row.of_ornis()?;
        self.writer.part(ORNIS, version(), Method::None)?;
        self.add(configuration, "configuration/", &is_unfinished)?;
        let is_apart = |name: &str| is_unfinished(name) || OF_THE_TASK.contains(&name) || RECORD_FILES.contains(&name);
        self.add(state, "state/", &is_apart)?;
        self.writer.part(RECORD, self.row.version.clone(), Method::None)?;
        // `ornis` copies it there while it writes no entry: the file of its state grows meanwhile.
        let exchange = self.row.exchange(Owner::Ornis)?;
        self.add(exchange, "", &|name| !RECORD_FILES.contains(&name))?;
        if self.has(AUTHORITY) {
            self.writer.part(AUTHORITY, self.row.version.clone(), Method::None)?;
        }
        if let Some(Authority { root, sealed }) = authority {
            for (path, text) in [("root-key.age", sealed), ("root.pem", Some(root))] {
                if let Some(text) = text {
                    self.writer.file(path, text.len() as u64, &mut text.as_bytes())?;
                }
            }
        }
        self.writer.part(SECRETS, self.row.version.clone(), Method::None)?;
        for folder in self.row.secrets() {
            let prefix = format!("{}/", folder.owner.as_str());
            self.add(folder, &prefix, &is_no_secret_of_a_backup)?;
        }
        Ok(())
    }

    /// The part `name`, of what its `owner` left in its exchange folder: one that is empty was not made.
    fn of_exchange(&mut self, owner: Owner) -> Result<(), Refusal> {
        let exchange = self.row.exchange(owner)?;
        if self.add(exchange, "", &|_| false)? {
            Ok(())
        } else {
            Err(BackupError::Content(owner.as_str().to_owned()).into())
        }
    }

    fn of_provider(&mut self) -> Result<(), Refusal> {
        if !self.has(PROVIDER) {
            return Ok(());
        }
        let Some(version) = self.row.provider.clone() else {
            return Ok(self.writer.part(PROVIDER, self.row.version.clone(), Method::None)?);
        };
        self.writer.part(PROVIDER, version, Method::Commands)?;
        self.of_exchange(Owner::Provider)
    }

    fn of_modules(&mut self) -> Result<(), Refusal> {
        for (module, sheet) in self.row.modules() {
            if !self.has(module.as_str()) {
                continue;
            }
            let method = match sheet.backup() {
                BackupMethod::None => Method::None,
                BackupMethod::Commands => Method::Commands,
                BackupMethod::StoppedCopy => Method::StoppedCopy,
            };
            self.writer.part(module.as_str(), sheet.version().clone(), method)?;
            if method != Method::None {
                self.of_exchange(Owner::Module(*module))?;
            }
        }
        Ok(())
    }
}

impl Helper {
    /// Make the backup of now but the parts `without`, and give it to `stream` as it is made.
    pub(crate) fn backup(&self, row: &Row, without: &[String], stream: &mut dyn Stream) -> Result<Told, Refusal> {
        let keys = self.parts.kept.keys()?.filter(|keys| keys.is_confirmed);
        let keys = keys.ok_or(Refusal::NoRecoveryKey)?;
        if row.name.is_empty() {
            return Err(Refusal::NoAddress);
        }
        self.record_keys()?;
        let has_authority = !without.iter().any(|without| without == AUTHORITY);
        let authority = if has_authority { (self.parts.authority)()? } else { None };
        let about = About {
            installation: row.name.clone(),
            instant: BackupInstant::of(self.parts.clock.now()),
            row: row.version.clone(),
            platform: self.parts.platform,
        };
        // The first of each is the one of the next backup.
        let first = keys.installations.first().zip(keys.signings.first());
        let (installation, signing) = first.ok_or(Refusal::NoRecoveryKey)?;
        let recipients = [&installation.recipient(), &keys.recovery];
        let mut making = Making {
            writer: BackupWriter::begin(
                Sending::new(MESSAGE_LIMIT, |piece: &[u8]| stream.send(piece)),
                recipients,
                about,
            )?,
            places: self.parts.places.as_ref(),
            row,
            without,
        };
        making.of_ornis(authority)?;
        making.of_provider()?;
        making.of_modules()?;
        let (manifest, sending) = making.writer.finish(signing)?;
        sending.end().map_err(BackupError::from)?;
        Ok(Told {
            bytes: Some(manifest.bytes()),
            instant: Some(manifest.instant.written()),
            fingerprint: Some(signing.signer().fingerprint().to_hex()),
            recipient: Some(keys.recovery.to_string()),
            ..Told::default()
        })
    }

    /// How many bytes a backup would have, more or less.
    pub(crate) fn measure(&self, row: &Row) -> Result<Told, Refusal> {
        let mut bytes = 0_u64;
        for folder in row.measured()? {
            bytes = bytes.saturating_add(self.parts.places.bytes(folder)?);
        }
        Ok(Told {
            bytes: Some(bytes),
            ..Told::default()
        })
    }

    /// Copy the durable places of the module `name`, which is stopped, to its exchange folder: one folder for each,
    /// also for one that is empty (DLV-10.7).
    pub(crate) fn copy(&self, row: &Row, task: TaskIdentifier, name: &str) -> Result<(), Refusal> {
        let (module, sheet) = row.module(name)?;
        if sheet.backup() != BackupMethod::StoppedCopy {
            return Err(Refusal::Unknown);
        }
        let exchange = row.exchange(Owner::Module(module))?;
        let places = row.places(module, sheet)?;
        let copied = self.has_room(exchange, &places);
        let copied = copied.and_then(|()| self.copy_places(exchange, &places));
        if copied.is_err() {
            self.clean(task, [exchange]);
        }
        copied
    }

    /// Whether everything of `places` fits beside them (BKP-1.5), before anything is written: a file counts with the size
    /// that it says, also one with holes, because its copy has none.
    fn has_room(&self, exchange: &Folder, places: &[Place<'_>]) -> Result<(), Refusal> {
        let doors = self.parts.places.as_ref();
        let bytes = places.iter().try_fold(0_u64, |sum, (_, folder)| {
            let bytes = doors.bytes(folder)?;
            Ok::<_, BackupError>(sum.saturating_add(bytes))
        })?;
        if bytes > doors.room(exchange)? {
            let full = BackupError::System(ErrorKind::StorageFull);
            return Err(Refusal::Exchange(exchange.owner.as_str().to_owned(), full));
        }
        Ok(())
    }

    fn copy_places(&self, exchange: &Folder, places: &[Place<'_>]) -> Result<(), Refusal> {
        let of_exchange = |error| Refusal::Exchange(exchange.owner.as_str().to_owned(), error);
        let mut filling = self.parts.places.close(exchange).map_err(of_exchange)?;
        for (name, folder) in places {
            filling.empty_folder(name)?;
            self.parts.places.read(folder, &|_| false, &mut |path, found| {
                let path = format!("{name}/{path}");
                match found {
                    Found::EmptyFolder => filling.empty_folder(&path),
                    Found::File { content, .. } => filling.file(&path, content),
                }
            })?;
        }
        drop(filling);
        self.parts.places.give(exchange).map_err(of_exchange)
    }
}
