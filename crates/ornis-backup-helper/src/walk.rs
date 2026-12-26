//! A walk through a folder that another account fills.

use crate::places::{Found, LeftOut, Visit};
use ornis_backup::{BackupError, ManifestRoom, Names};
use ornis_services::{NameKind, OpenFolder};
use std::ffi::OsStr;

/// Refuse the thing `path`, whatever the reason: the person reads which one it is.
fn refused(path: &str) -> BackupError {
    BackupError::Content(path.to_owned())
}

/// One thing of a folder: its path, that of a folder with its `/`, and its kind.
type Entry = (String, NameKind);

/// A folder that is open, with what is still to visit in it, the last first.
struct Level {
    folder: OpenFolder,
    entries: Vec<Entry>,
}

/// The walk: whose folder it is, the names seen so far, those left out of the first level, and what is done with each
/// thing.
pub(crate) struct Walk<'walk> {
    pub owner: &'walk str,
    pub names: Names,
    pub left_out: LeftOut<'walk>,
    pub visit: Visit<'walk>,
    /// What a manifest that names everything found so far still takes: an account decides how much there is (BKP-2.10).
    pub room: ManifestRoom,
}

impl Walk<'_> {
    /// Visit everything in `folder`. However deep it is, it goes through it without calling itself: only the folders of one
    /// path are open.
    pub fn through(&mut self, folder: OpenFolder) -> Result<(), BackupError> {
        let mut levels = vec![self.level(folder, "")?];
        while let Some(level) = levels.last_mut() {
            let Some((path, kind)) = level.entries.pop() else {
                levels.pop();
                continue;
            };
            let whole = path.strip_suffix('/').unwrap_or(&path);
            self.names.add(whole)?;
            let name = OsStr::new(whole.rsplit('/').next().unwrap_or(whole));
            match kind {
                NameKind::Folder => {
                    let inside = level.folder.folder(name).map_err(|_| refused(&path))?;
                    let inside = self.level(inside, &path)?;
                    if inside.entries.is_empty() {
                        (self.visit)(whole, Found::EmptyFolder)?;
                    }
                    levels.push(inside);
                }
                NameKind::File => self.file(&level.folder, name, &path)?,
                NameKind::Other => return Err(refused(&path)),
            }
        }
        Ok(())
    }

    /// Visit the file `name` of `folder`: what changed while it was read is not what it was at any instant.
    fn file(&mut self, folder: &OpenFolder, name: &OsStr, path: &str) -> Result<(), BackupError> {
        let mut file = folder.file(name).map_err(|_| refused(path))?;
        let (bytes, content) = (file.bytes(), &mut file);
        (self.visit)(path, Found::File { bytes, content })?;
        let is_right = file.was_read_unchanged().unwrap_or(false);
        is_right.then_some(()).ok_or_else(|| refused(path))
    }

    /// What `folder`, whose path is `prefix`, empty or ending in `/`, holds: the last of the order of the backup first.
    fn level(&mut self, folder: OpenFolder, prefix: &str) -> Result<Level, BackupError> {
        let (mut entries, mut failed) = (Vec::new(), None);
        let listed = folder.each(&mut |named| {
            // A name that is no text is shown as far as it can be.
            let Some(text) = named.name.to_str() else {
                let name = format!("{prefix}{}", named.name.to_string_lossy());
                failed = Some(BackupError::Name(name));
                return false;
            };
            if prefix.is_empty() && (self.left_out)(text) {
                return true;
            }
            let end = if named.kind == NameKind::Folder { "/" } else { "" };
            let path = format!("{prefix}{text}{end}");
            if !self.room.take_path(&path) {
                failed = Some(BackupError::Files(self.owner.to_owned()));
                return false;
            }
            entries.push((path, named.kind));
            true
        });
        listed.map_err(|_| refused(prefix))?;
        if let Some(error) = failed {
            return Err(error);
        }
        // With the `/` of the folders, the order of the names of each level is that of the whole paths.
        entries.sort_by(|one: &Entry, two: &Entry| two.0.cmp(&one.0));
        Ok(Level { folder, entries })
    }
}
