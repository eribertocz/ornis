//! Opening a backup for the restore test (BKP-3.1): the first reading checks it, and the second puts the part of each
//! module where only that module and the system see it. A restore puts the other parts too, by the same two readings.

use crate::helper::{Helper, empty_all};
use crate::kept::Keys;
use crate::message::{Told, Typed};
use crate::places::{Filling, Places};
use crate::refusal::Refusal;
use crate::row::Row;
use ornis_backup::{
    BackupError, Checked, InstallationKey, Method, Opener, Place, Receiving, RecoveryKey, Signer, SigningKey,
    copy_wiped, read_backup,
};
use ornis_local_call::Stream;
use ornis_module::Folder;
use ornis_random::TaskIdentifier;
use std::collections::BTreeMap;
use std::io::Read;

/// The key of a test: those of the computer, or the one that a person typed.
enum Chosen<'keys> {
    Installation(&'keys [InstallationKey]),
    Recovery(RecoveryKey),
}

impl<'keys> Chosen<'keys> {
    fn of(keys: &'keys Keys, typed: Option<&Typed>) -> Result<Self, BackupError> {
        match typed {
            None => Ok(Self::Installation(&keys.installations)),
            Some(typed) => RecoveryKey::parse(&typed.text()).map(Self::Recovery),
        }
    }

    fn openers(&self) -> Vec<Opener<'_>> {
        match self {
            Self::Installation(keys) => keys.iter().map(Opener::Installation).collect(),
            Self::Recovery(key) => vec![Opener::Recovery(key)],
        }
    }

    /// The place of the key of the computer that opened `checked`; none for that of a person.
    fn place(&self, checked: &Checked) -> Option<usize> {
        matches!(self, Self::Installation(_)).then_some(checked.opened_by())
    }
}

/// The exchange folders that are being filled, each closed to its module.
pub(crate) struct Exchanges<'exchange> {
    places: &'exchange dyn Places,
    folders: BTreeMap<&'exchange str, &'exchange Folder>,
    /// The part that comes now, and its folder; `None` for a part that no module verifies.
    filling: Option<(String, Option<Box<dyn Filling>>)>,
}

impl<'exchange> Exchanges<'exchange> {
    /// The `folders`, each for the part of its owner.
    pub fn new(places: &'exchange dyn Places, folders: impl IntoIterator<Item = &'exchange Folder>) -> Self {
        let folders = folders.into_iter().map(|folder| (folder.owner.as_str(), folder));
        Self {
            places,
            folders: folders.collect(),
            filling: None,
        }
    }

    /// Give every folder, filled, to its module.
    pub fn give(self) -> Result<(), BackupError> {
        drop(self.filling);
        self.folders.values().try_for_each(|folder| self.places.give(folder))
    }

    /// The folder of `part`, closed when its first file comes.
    fn of(&mut self, part: &str) -> Result<Option<&mut Box<dyn Filling>>, BackupError> {
        if self.filling.as_ref().is_none_or(|(known, _)| known != part) {
            let folder = self.folders.get(part);
            let closed = folder.map(|folder| self.places.close(folder)).transpose()?;
            self.filling = Some((part.to_owned(), closed));
        }
        Ok(self.filling.as_mut().and_then(|(_, filling)| filling.as_mut()))
    }
}

impl Place for Exchanges<'_> {
    fn empty_folder(&mut self, part: &str, path: &str) -> Result<(), BackupError> {
        self.of(part)?.map_or(Ok(()), |filling| filling.empty_folder(path))
    }

    fn file(&mut self, part: &str, path: &str, content: &mut dyn Read) -> Result<(), BackupError> {
        match self.of(part)? {
            Some(filling) => filling.file(path, content),
            // A secret of the backup is read and compared, and written nowhere.
            None => Ok(copy_wiped(content, &mut std::io::sink())?),
        }
    }

    fn checked(&mut self) -> Result<(), BackupError> {
        // No module opens the folder before the last file is checked, and one that is not empties it.
        Ok(())
    }
}

/// The modules whose part of `checked` has something to verify, with the version that is installed.
pub(crate) fn to_verify<'checked>(row: &Row, checked: &'checked Checked) -> Result<Vec<&'checked str>, Refusal> {
    let parts = checked
        .manifest()
        .parts
        .iter()
        .filter(|part| part.method != Method::None);
    let of_modules = parts.filter(|part| part.name != ornis_backup::PROVIDER);
    let known = of_modules.map(|part| {
        let (_, sheet) = row.module(&part.name).map_err(|_| Refusal::Row)?;
        // Its module put something there, or its place is an empty folder: with nothing, nobody has anything to verify.
        if part.files.is_empty() {
            return Err(BackupError::Checksum(part.name.clone()).into());
        }
        // Only the version that made it checks it (DLV-10.5).
        let is_same = *sheet.version() == part.version;
        is_same.then_some(part.name.as_str()).ok_or(Refusal::Row)
    });
    known.collect()
}

impl Helper {
    /// Read the backup that `stream` gives and check all of it. It is remembered for the second reading of `task`.
    pub(crate) fn check(
        &self,
        row: &Row,
        (task, typed): (TaskIdentifier, Option<&Typed>),
        stream: &mut dyn Stream,
    ) -> Result<Told, Refusal> {
        self.forget_checked();
        let keys = self.parts.kept.keys()?.ok_or(Refusal::NoRecoveryKey)?;
        let key = Chosen::of(&keys, typed)?;
        let mut receiving = Receiving::new(|| stream.receive());
        let signers: Vec<Signer> = keys.signings.iter().map(SigningKey::signer).collect();
        let checked = read_backup(&mut receiving, &key.openers(), &signers)?;
        receiving.end()?;
        let instant = checked.manifest().instant.written();
        self.prove(&instant, key.place(&checked), checked.signed_by())?;
        let modules = to_verify(row, &checked)?.into_iter().map(str::to_owned).collect();
        let told = Told {
            bytes: Some(checked.manifest().bytes()),
            instant: Some(instant),
            modules: Some(modules),
            ..Told::default()
        };
        self.remember_checked(task, checked);
        Ok(told)
    }

    /// Read the same backup again and put the part of each module in its exchange folder. When anything is another, no
    /// folder keeps anything.
    pub(crate) fn open(
        &self,
        row: &Row,
        (task, typed): (TaskIdentifier, Option<&Typed>),
        stream: &mut dyn Stream,
    ) -> Result<(), Refusal> {
        let checked = self.checked_by(task).ok_or(Refusal::NotChecked)?;
        let keys = self.parts.kept.keys()?.ok_or(Refusal::NoRecoveryKey)?;
        let key = Chosen::of(&keys, typed)?;
        let modules = to_verify(row, &checked)?;
        let folders = modules.iter().map(|name| row.exchange_of(name));
        let folders: Vec<&Folder> = folders.collect::<Result<_, Refusal>>()?;
        let mut exchanges = Exchanges::new(self.parts.places.as_ref(), folders);
        let mut receiving = Receiving::new(|| stream.receive());
        let put = checked.put(&mut receiving, &key.openers(), &mut exchanges);
        // Without its end it was cut, also after the last file of a module.
        let put = put.and_then(|()| receiving.end());
        let given = put.and_then(|()| exchanges.give());
        if given.is_err() {
            self.clean(task, row.exchanges());
        }
        Ok(given?)
    }

    /// Empty every exchange folder.
    pub(crate) fn clear(&self, row: &Row) -> Result<(), Refusal> {
        empty_all(self.parts.places.as_ref(), row.exchanges())
    }
}
