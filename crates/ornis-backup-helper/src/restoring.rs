//! Putting a backup in its place (BKP-5.7); `restore_ended.rs` brings back what was before. `ornis` decides the order of the steps; the
//! helper sees by itself which file it is, who signed it, and what stays as it is now (BKP-5.11).
//!
//! The first step that changes anything keeps what was before: the places of the modules get another name, which needs no room,
//! and the few small files are kept in the folder that only the system opens. So the way back never depends on the file, on
//! its key nor on a disk with room. Each step brings the same end when it is done again, after a cut at any point.

use crate::checking::{Exchanges, to_verify};
use crate::helper::Helper;
use crate::kept::{KEYS_FILE, KeptKeys};
use crate::making::{OF_THE_TASK, RECORD_FILES};
use crate::message::{Told, Typed};
use crate::places::{Found, small_files};
use crate::refusal::Refusal;
use crate::restore_kept::{Before, KeptRestore};
use crate::row::Row;
use crate::streams::{Receiving, Sending};
use ornis_backup::{
    AUTHORITY, BackupError, Checked, MANIFEST_LIMIT, ORNIS, Opener, Place, RECORD, RecoveryKey, SECRETS, Signer,
    Signers, copy_wiped, read_backup,
};
use ornis_durable::DocumentError;
use ornis_findings::Module;
use ornis_local_call::Stream;
use ornis_module::{Folder, Owner, ProviderPlace};
use ornis_random::TaskIdentifier;
use ornis_release_files::Sha256;
use ornis_release_sheet::{BackupMethod, ReleaseSheet};
use std::collections::BTreeSet;
use std::io::Read;
use zeroize::Zeroizing;

/// The folder of the state of ornis, and that of its configuration, in what is kept of before.
pub(crate) const STATE: &str = "state";
pub(crate) const CONFIGURATION: &str = "configuration";
/// The files of the state of ornis that say what exists now, and stay (BKP-5.11).
const EVIDENCE: [&str; 2] = ["backups.json", "stamps.jsonl"];
/// The owners whose keys stay.
const HELPERS: [Owner; 2] = [Owner::BackupHelper, Owner::IssuingHelper];

/// Where the files of the backup go: those of the modules to their exchange folders, and the small ones to the memory.
struct Restoring<'exchange> {
    exchanges: Exchanges<'exchange>,
    small: Before,
    /// The bytes that the memory still takes.
    left: u64,
}

impl Restoring<'_> {
    /// Keep the whole `content` of the file `name` of `folder`.
    fn keep(&mut self, folder: &str, name: &str, content: &mut dyn Read) -> Result<(), BackupError> {
        let mut whole = Zeroizing::new(Vec::new());
        // The manifest says the size, but it is not in this hand: the limit is what keeps the memory.
        content.take(self.left + 1).read_to_end(&mut whole)?;
        let left = self.left.checked_sub(whole.len() as u64);
        self.left = left.ok_or_else(|| BackupError::Files(folder.to_owned()))?;
        self.small
            .entry(folder.to_owned())
            .or_default()
            .insert(name.to_owned(), whole);
        Ok(())
    }
}

impl Place for Restoring<'_> {
    fn empty_folder(&mut self, part: &str, path: &str) -> Result<(), BackupError> {
        match part {
            ORNIS | RECORD | AUTHORITY | SECRETS => Ok(()),
            _ => self.exchanges.empty_folder(part, path),
        }
    }

    fn file(&mut self, part: &str, path: &str, content: &mut dyn Read) -> Result<(), BackupError> {
        let wrong = || BackupError::Content(format!("{part}/{path}"));
        match part {
            ORNIS => match path.split_once('/').ok_or_else(wrong)? {
                (STATE, name) => self.keep(STATE, name, content),
                // `ornis` reads it there, and keeps the parts that are of this computer.
                (_, name) => self.exchanges.file(ORNIS, name, content),
            },
            // It goes on from the record of now, or takes this one where there is none.
            RECORD => self.exchanges.file(ORNIS, path, content),
            // The folder of the issuing helper, in the secrets, has the whole authority.
            AUTHORITY => Ok(copy_wiped(content, &mut std::io::sink())?),
            SECRETS => {
                let (owner, name) = path.split_once('/').ok_or_else(wrong)?;
                self.keep(owner, name, content)
            }
            _ => self.exchanges.file(part, path, content),
        }
    }

    fn checked(&mut self) -> Result<(), BackupError> {
        // Nothing has its place before the last file is checked.
        Ok(())
    }
}

/// Whether the file `name` of the state of ornis stays as it is: always what is of the task and of the record, and the
/// evidence of an installation, but what of it is `lost`.
pub(crate) fn stays(name: &str, is_over: bool, lost: &[String]) -> bool {
    let is_evidence = EVIDENCE.contains(&name) && is_over && !lost.iter().any(|lost| lost == name);
    OF_THE_TASK.contains(&name) || RECORD_FILES.contains(&name) || is_evidence
}

impl Helper {
    /// Who may have signed a backup: of the keys that it brings itself, those whose check code is accepted.
    fn accepted(&self, typed: Option<&str>) -> Result<impl Fn(&[u8]) -> Vec<Signer> + use<>, Refusal> {
        let known = self.accepted_check_codes(typed)?;
        Ok(move |keys: &[u8]| {
            let keys: Option<KeptKeys> = serde_json::from_slice(keys).ok();
            let signers = keys.iter().flat_map(KeptKeys::signers);
            signers
                .filter(|signer| known.contains(&signer.fingerprint().to_hex()))
                .collect()
        })
    }

    /// The check codes that count (PRC-5.6): the one that a person `typed` only while there is no installation.
    fn accepted_check_codes(&self, typed: Option<&str>) -> Result<BTreeSet<String>, Refusal> {
        let typed = typed.map(str::to_owned);
        if !self.is_over()? {
            return Ok(typed.into_iter().collect());
        }
        let own = self.parts.kept.keys()?.map(|keys| keys.signings).unwrap_or_default();
        let own: BTreeSet<String> = own.iter().map(|key| key.signer().fingerprint().to_hex()).collect();
        Ok(match typed {
            Some(typed) => own.contains(&typed).then_some(typed).into_iter().collect(),
            None => own,
        })
    }

    /// Whether there is an installation, whose first start ended, as the updater recorded it.
    fn is_over(&self) -> Result<bool, Refusal> {
        let installed = self.parts.updater.installed()?;
        Ok(installed.is_some_and(|installed| installed.complete))
    }

    /// Read the whole backup that `stream` gives, with the key that a person `typed` and the check code beside it, with those of
    /// this computer, or, once the restore of `task` began, with that of the file. Nothing changes. `stream` then receives the
    /// manifest as it was signed, for the updater.
    pub(crate) fn check_restore(
        &self,
        row: &Row,
        (task, typed, check_code): (TaskIdentifier, Option<&Typed>, Option<&str>),
        stream: &mut dyn Stream,
    ) -> Result<Told, Refusal> {
        self.forget_checked();
        let begun = self.parts.kept.restore_of(task)?;
        let file_key = begun.as_ref().map(KeptRestore::file_key).transpose()?;
        let recovery = typed.map(|typed| RecoveryKey::parse(&typed.text())).transpose()?;
        let own = self.parts.kept.keys();
        let own = if file_key.is_none() && recovery.is_none() {
            own?.map(|keys| keys.installations).unwrap_or_default()
        } else {
            Vec::new()
        };
        let openers: Vec<Opener<'_>> = match (&file_key, &recovery) {
            (Some(key), _) => vec![Opener::File(key)],
            (None, Some(key)) => vec![Opener::Recovery(key)],
            (None, None) => own.iter().map(Opener::Installation).collect(),
        };
        let accepted = self.accepted(check_code)?;
        // What was accepted when the restore began is known by its digest.
        let any = |keys: &[u8]| {
            serde_json::from_slice(keys)
                .ok()
                .iter()
                .flat_map(KeptKeys::signers)
                .collect()
        };
        let signers: &dyn Fn(&[u8]) -> Vec<Signer> = if begun.is_some() { &any } else { &accepted };
        let inside = format!("{SECRETS}/{}/{KEYS_FILE}", Owner::BackupHelper.as_str());
        let mut receiving = Receiving::new(stream);
        let checked = read_backup(&mut receiving, &openers, Signers::Inside(&inside, signers))?;
        receiving.end()?;
        let digest = Sha256::of(&checked.signed().manifest).to_hex();
        if begun.is_some_and(|begun| begun.manifest != digest) {
            return Err(BackupError::Signature.into());
        }
        self.answer_checked(row, task, checked, stream)
    }

    fn answer_checked(
        &self,
        row: &Row,
        task: TaskIdentifier,
        checked: Checked,
        stream: &mut dyn Stream,
    ) -> Result<Told, Refusal> {
        let manifest = checked.manifest();
        if manifest.row != row.version {
            return Err(Refusal::OtherRow(manifest.row.as_str().to_owned()));
        }
        let modules = to_verify(row, &checked)?.into_iter().map(str::to_owned).collect();
        let has_provider = manifest
            .part(ornis_backup::PROVIDER)
            .is_some_and(|part| !part.files.is_empty());
        let signed = checked.signed();
        let told = Told {
            bytes: Some(manifest.bytes()),
            instant: Some(manifest.instant.written()),
            fingerprint: Some(signed.signer.fingerprint().to_hex()),
            signer: Some(signed.signer.written()),
            signature: Some(signed.signature.iter().map(|byte| format!("{byte:02x}")).collect()),
            modules: Some(modules),
            has_provider: Some(has_provider),
            is_over: Some(self.is_over()?),
            ..Told::default()
        };
        let mut sending = Sending::new(stream);
        std::io::Write::write_all(&mut sending, &signed.manifest).map_err(BackupError::from)?;
        sending.end().map_err(BackupError::from)?;
        self.remember_checked(task, checked);
        Ok(told)
    }

    /// Keep the key of the file that `task` checked: from now on the restore needs no person (BKP-5.7).
    pub(crate) fn begin_restore(&self, task: TaskIdentifier) -> Result<(), Refusal> {
        if self.parts.kept.restore_of(task)?.is_some() {
            return Ok(());
        }
        let checked = self.checked_by(task).ok_or(Refusal::NotChecked)?;
        let key = checked.file_key().ok_or(Refusal::NotChecked)?;
        let digest = Sha256::of(&checked.signed().manifest).to_hex();
        // What another restore left is of one that has ended.
        self.parts.kept.forget_restore()?;
        let restore = KeptRestore::new(task, key, digest, self.is_over()?);
        self.parts.kept.write_restore(&restore)
    }

    /// The restore of `task`, once it began.
    fn restoring(&self, task: TaskIdentifier) -> Result<KeptRestore, Refusal> {
        self.parts.kept.restore_of(task)?.ok_or(Refusal::NotChecked)
    }

    /// The secret folders whose files the restore changes, with the name of each.
    pub(crate) fn secrets_of<'row>(row: &'row Row, restore: &KeptRestore) -> Vec<(&'static str, &'row Folder)> {
        let stay: &[Owner] = if restore.is_over { &HELPERS } else { &HELPERS[..1] };
        let secrets = row.secrets().into_iter();
        let secrets = secrets.filter(|folder| !stay.contains(&folder.owner));
        secrets.map(|folder| (folder.owner.as_str(), folder)).collect()
    }

    /// Keep the small files as they are, once.
    fn keep_before(&self, row: &Row, task: TaskIdentifier, restore: &KeptRestore) -> Result<(), Refusal> {
        if self.parts.kept.before(task)?.is_some() {
            return Ok(());
        }
        let places = self.parts.places.as_ref();
        let [configuration, state] = row.of_ornis()?;
        let mut before = Before::new();
        let secrets = Self::secrets_of(row, restore);
        for (name, folder) in secrets.into_iter().chain([(CONFIGURATION, configuration)]) {
            before.insert(
                name.to_owned(),
                small_files(places, folder, &|_| false, MANIFEST_LIMIT)?,
            );
        }
        let left_out = |name: &str| stays(name, restore.is_over, &[]);
        before.insert(STATE.to_owned(), small_files(places, state, &left_out, MANIFEST_LIMIT)?);
        let keys = self.parts.kept.bytes()?;
        let keys = keys.map(|keys| (KEYS_FILE.to_owned(), keys)).into_iter().collect();
        before.insert(Owner::BackupHelper.as_str().to_owned(), keys);
        self.parts.kept.write_before(task, &before)
    }

    /// Read the file that `task` checked once more: its small files take their places, and what is of each module, of the
    /// provider and of the record waits in its exchange folder. Of the evidence of now, `lost` cannot be read any more. What
    /// came from the file although there is an installation is named.
    pub(crate) fn put_restored(
        &self,
        row: &Row,
        (task, lost): (TaskIdentifier, &[String]),
        stream: &mut dyn Stream,
    ) -> Result<Told, Refusal> {
        let restore = self.restoring(task)?;
        let checked = self.checked_by(task).ok_or(Refusal::NotChecked)?;
        self.keep_before(row, task, &restore)?;
        let small = self.read_restored(row, (task, &restore, &checked), stream)?;
        let places = self.parts.places.as_ref();
        for (name, folder) in Self::secrets_of(row, &restore) {
            let files = small.get(name).cloned().unwrap_or_default();
            places.replace(folder, &files, &|_| false)?;
        }
        let left_out = |name: &str| stays(name, restore.is_over, lost);
        let mut state = small.get(STATE).cloned().unwrap_or_default();
        state.retain(|name, _| !left_out(name));
        places.replace(row.of_ornis()?[1], &state, &left_out)?;
        let mut from_backup: Vec<String> = lost.iter().filter(|name| state.contains_key(*name)).cloned().collect();
        if self.put_keys(&restore, &small)? {
            from_backup.push(Owner::BackupHelper.as_str().to_owned());
        }
        Ok(Told {
            from_backup: restore.is_over.then_some(from_backup),
            ..Told::default()
        })
    }

    /// Put the keys of the file in force where there are none, or where those of now cannot be read. Whether it did.
    fn put_keys(&self, restore: &KeptRestore, small: &Before) -> Result<bool, Refusal> {
        let own = self.parts.kept.keys();
        if restore.is_over && !matches!(own, Ok(None) | Err(DocumentError::Format)) {
            return Ok(false);
        }
        let keys = small
            .get(Owner::BackupHelper.as_str())
            .and_then(|files| files.get(KEYS_FILE));
        let keys = keys.ok_or_else(|| BackupError::Content(KEYS_FILE.to_owned()))?;
        serde_json::from_slice::<KeptKeys>(keys).map_err(|_| DocumentError::Format)?;
        self.parts.kept.put(Some(keys))?;
        Ok(true)
    }

    /// Give what `stream` brings again to the exchange folders, and the small files to who asks.
    fn read_restored(
        &self,
        row: &Row,
        (task, restore, checked): (TaskIdentifier, &KeptRestore, &Checked),
        stream: &mut dyn Stream,
    ) -> Result<Before, Refusal> {
        let places = self.parts.places.as_ref();
        if row.provider.is_some() {
            // Its program fills it from the exchange folder.
            places.empty(row.provider_place(ProviderPlace::New)?)?;
        }
        let mut restoring = Restoring {
            exchanges: Exchanges::new(places, row.exchanges()),
            small: Before::new(),
            left: MANIFEST_LIMIT,
        };
        let mut receiving = Receiving::new(stream);
        let key = restore.file_key()?;
        let put = checked.put(&mut receiving, &[Opener::File(&key)], &mut restoring);
        let put = put.and_then(|()| receiving.end());
        let Restoring { exchanges, small, .. } = restoring;
        let given = put.and_then(|()| exchanges.give());
        if given.is_err() {
            self.clean(task, row.exchanges());
        }
        given?;
        Ok(small)
    }

    /// Set the places of the stopped module `name` aside, and make them again: with its copy, when it is copied while it is
    /// stopped, or empty for its own command. The bundled provider gets the folder that its command filled.
    pub(crate) fn place_restored(&self, row: &Row, task: TaskIdentifier, name: &str) -> Result<(), Refusal> {
        self.restoring(task)?;
        let places = self.parts.places.as_ref();
        if name == Owner::Provider.as_str() {
            let (current, new) = (
                row.provider_place(ProviderPlace::Current)?,
                row.provider_place(ProviderPlace::New)?,
            );
            if places.bytes(new)? == 0 {
                return Err(BackupError::Content(name.to_owned()).into());
            }
            places.set_aside(current)?;
            places.take_place(new, current)?;
            return Ok(places.empty(new)?);
        }
        let (module, sheet) = row.module(name)?;
        for folder in row.all_places(module, sheet) {
            places.set_aside(folder)?;
            places.empty(folder)?;
        }
        if sheet.backup() == BackupMethod::StoppedCopy {
            self.fill_places(row, module, sheet)?;
        }
        Ok(())
    }

    /// Copy each folder of the exchange folder of `module` to its place (DLV-10.7).
    fn fill_places(&self, row: &Row, module: Module, sheet: &ReleaseSheet) -> Result<(), Refusal> {
        let places = self.parts.places.as_ref();
        let exchange = row.exchange(Owner::Module(module))?;
        for (name, folder) in row.places(module, sheet)? {
            let copy = Folder {
                path: exchange.path.join(name),
                ..exchange.clone()
            };
            let mut filling = places.close(folder)?;
            places.read(&copy, &|_| false, &mut |path, found| match found {
                Found::EmptyFolder => filling.empty_folder(path),
                Found::File { content, .. } => filling.file(path, content),
            })?;
            drop(filling);
            places.give(folder)?;
        }
        Ok(())
    }
}
