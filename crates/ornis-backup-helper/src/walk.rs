//! A walk through a folder that another account fills.

use crate::places::{Found, LeftOut, Visit};
use ornis_backup::{BackupError, Names};
use ornis_services::{NameKind, OpenFolder};

/// Refuse the thing `path`, whatever the reason: the person reads which one it is.
fn refused(path: &str) -> BackupError {
    BackupError::Content(path.to_owned())
}

/// The walk: the names seen so far, those left out of the first level, and what is done with each thing.
pub(crate) struct Walk<'walk> {
    pub names: Names,
    pub left_out: LeftOut<'walk>,
    pub visit: Visit<'walk>,
}

impl Walk<'_> {
    /// Visit everything in `folder`, whose path is `prefix`, empty or ending in `/`. Whether there was anything.
    pub fn through(&mut self, folder: &OpenFolder, prefix: &str) -> Result<bool, BackupError> {
        let entries = self.entries(folder, prefix)?;
        let is_any = !entries.is_empty();
        for (path, name, kind) in entries {
            let whole = path.strip_suffix('/').unwrap_or(&path);
            self.names.add(whole)?;
            match kind {
                NameKind::Folder => {
                    let inside = folder.folder(&name).map_err(|_| refused(&path))?;
                    if !self.through(&inside, &path)? {
                        (self.visit)(whole, Found::EmptyFolder)?;
                    }
                }
                NameKind::File => {
                    let (mut file, bytes) = folder.file(&name).map_err(|_| refused(&path))?;
                    let content = &mut file;
                    (self.visit)(&path, Found::File { bytes, content })?;
                }
                NameKind::Other => return Err(refused(&path)),
            }
        }
        Ok(is_any)
    }

    /// What `folder` holds, in the order of the backup: each path, that of a folder with its `/`, its name and its kind.
    fn entries(&self, folder: &OpenFolder, prefix: &str) -> Result<Vec<Entry>, BackupError> {
        let mut entries = Vec::new();
        for (name, kind) in folder.names().map_err(|_| refused(prefix))? {
            // A name that is no text is shown as far as it can be.
            let Some(text) = name.to_str() else {
                return Err(BackupError::Name(format!("{prefix}{}", name.to_string_lossy())));
            };
            if prefix.is_empty() && (self.left_out)(text) {
                continue;
            }
            let end = if kind == NameKind::Folder { "/" } else { "" };
            entries.push((format!("{prefix}{text}{end}"), name, kind));
        }
        // With the `/` of the folders, the order of the names of each level is that of the whole paths.
        entries.sort_by(|one, two| one.0.cmp(&two.0));
        Ok(entries)
    }
}

/// One thing of a folder: its path, its name and its kind.
type Entry = (String, std::ffi::OsString, NameKind);
