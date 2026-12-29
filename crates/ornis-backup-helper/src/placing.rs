//! The places of one module, or of the bundled provider, in a restore: those of now are set aside, and what was restored takes
//! their names.

use crate::helper::Helper;
use crate::places::Found;
use crate::refusal::Refusal;
use crate::row::Row;
use ornis_backup::BackupError;
use ornis_findings::Module;
use ornis_module::{Folder, Owner, ProviderPlace};
use ornis_random::TaskIdentifier;
use ornis_release_sheet::{BackupMethod, ReleaseSheet};

impl Helper {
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
