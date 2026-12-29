//! The end of a restore (BKP-5.7): what was before comes back, however far it came, or goes once the services opened.

use crate::helper::{Helper, empty_all};
use crate::kept::KEYS_FILE;
use crate::places::SmallFiles;
use crate::refusal::Refusal;
use crate::restoring::{CONFIGURATION, STATE, stays};
use crate::row::Row;
use ornis_module::{Folder, Owner, ProviderPlace};
use ornis_random::TaskIdentifier;

impl Helper {
    /// Every folder that a restore sets aside.
    fn set_aside_by(row: &Row) -> Result<Vec<&Folder>, Refusal> {
        let modules = row.modules().iter();
        let mut folders: Vec<&Folder> = modules
            .flat_map(|(module, sheet)| row.all_places(*module, sheet))
            .collect();
        if row.provider.is_some() {
            folders.push(row.provider_place(ProviderPlace::Current)?);
        }
        Ok(folders)
    }

    /// Bring back everything that the restore of `task` changed, however far it came. Without one, nothing.
    pub(crate) fn undo_restore(&self, row: &Row, task: TaskIdentifier) -> Result<(), Refusal> {
        if self.parts.kept.restore_of(task)?.is_none() {
            return Ok(());
        }
        let places = self.parts.places.as_ref();
        for folder in Self::set_aside_by(row)? {
            places.bring_back(folder)?;
        }
        if row.provider.is_some() {
            places.empty(row.provider_place(ProviderPlace::New)?)?;
        }
        if let Some(before) = self.parts.kept.before(task)? {
            let files = |name: &str| before.get(name).cloned().unwrap_or_default();
            let [configuration, state] = row.of_ornis()?;
            let secrets = self.secrets_of(row, Some(&before))?.into_iter();
            for (name, folder) in secrets.chain([(CONFIGURATION, configuration)]) {
                places.replace(folder, &files(name), &|_| false)?;
            }
            let (is_over, of_state) = (self.is_over()?, files(STATE));
            // Of what an installation keeps, only what could not be read was replaced: it is there as it was.
            let left_out = |name: &str| stays(name, is_over, &[]) && !of_state.contains_key(name);
            places.replace(state, &of_state, &left_out)?;
            let keys: SmallFiles = files(Owner::BackupHelper.as_str());
            if self.parts.kept.bytes()?.as_ref() != keys.get(KEYS_FILE) {
                self.parts.kept.put(keys.get(KEYS_FILE).map(|keys| keys.as_slice()))?;
            }
        }
        self.end_restore(row)
    }

    /// The services opened with what the restore of `task` brought: what was before goes.
    pub(crate) fn settle_restore(&self, row: &Row, task: TaskIdentifier) -> Result<(), Refusal> {
        if self.parts.kept.restore_of(task)?.is_none() {
            return Ok(());
        }
        for folder in Self::set_aside_by(row)? {
            self.parts.places.forget_aside(folder)?;
        }
        self.end_restore(row)
    }

    fn end_restore(&self, row: &Row) -> Result<(), Refusal> {
        self.forget_checked();
        empty_all(self.parts.places.as_ref(), row.exchanges())?;
        self.parts.kept.forget_restore()
    }
}
