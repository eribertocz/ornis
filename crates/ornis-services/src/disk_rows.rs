//! The programs on the disk (PRC-5.1, INS-1.2).

use crate::error::SystemError;
use crate::rows::{Part, RowFiles, Rows};
use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, read_tar_gzip, read_zip};
use ornis_findings::{Deliverer, Version};
use ornis_module::{Installation, Layout, Owner, System, provider_program};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, ErrorKind, Read};
use std::path::{Path, PathBuf};

/// The folder of the sheets of a row, beside its programs.
const SHEETS: &str = "sheets";
/// The table of a row, beside its programs.
const TABLE: &str = "compatibility.json";

/// The programs under the folders of a layout.
#[derive(Clone, Debug)]
pub struct DiskRows {
    layout: Layout,
}

/// The result of deleting something that may not exist.
fn gone(result: std::io::Result<()>) -> Result<(), SystemError> {
    match result {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// Bring the names of `folder` to the disk; on Windows the file system keeps its own journal.
fn sync_names(folder: &Path) -> std::io::Result<()> {
    if cfg!(unix) {
        File::open(folder)?.sync_all()?;
    }
    Ok(())
}

/// Write the new file `path` with `content`, on the disk when it returns. It is a program for
/// everybody to run, or a file for everybody to read; only the system writes it.
fn write_new(path: &Path, content: &mut dyn Read, is_program: bool) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = BufWriter::new(options.open(path)?);
    std::io::copy(content, &mut file)?;
    let file = file.into_inner().map_err(std::io::IntoInnerError::into_error)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if is_program { 0o755 } else { 0o644 };
        file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    }
    #[cfg(windows)]
    let _the_folder_gives_the_rights = is_program;
    file.sync_all()
}

/// Make the folder `path` and those above it that are missing, for everybody to go through.
fn make_folder(path: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o755);
    builder.create(path)
}

/// Give a folder that this process made its mode, whatever its mask took from it.
fn open_folder(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    sync_names(path)
}

/// Give every folder under `folder`, and itself, its mode, and bring its names to the disk.
fn finish_folders(folder: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            finish_folders(&entry.path())?;
        }
    }
    open_folder(folder)
}

/// Unpack the archive of `part` in `folder`. The reader of archives already refuses a path that
/// leaves the folder and two entries of one path (DLV-3.5, DLV-3.10); an entry that is neither a file nor a
/// folder is refused here, because a link would let a later file be written somewhere else.
fn unpack_part(part: &Part, folder: &Path) -> Result<(), SystemError> {
    let programs: Vec<&str> = part
        .sheet
        .programs()
        .iter()
        .map(|program| program.name.as_str())
        .collect();
    let is_program = |path: &str| programs.contains(&path.strip_suffix(".exe").unwrap_or(path));
    let mut failure = None;
    let mut place = |entry: &Entry, content: &mut dyn Read| -> Result<(), ArchiveError> {
        let path = entry.normalized_path();
        let target = folder.join(&path);
        let placed = match entry.kind() {
            EntryKind::Directory => make_folder(&target),
            EntryKind::File => target
                .parent()
                .map_or(Ok(()), make_folder)
                .and_then(|()| write_new(&target, content, is_program(&path))),
            _ => Err(ErrorKind::InvalidData.into()),
        };
        placed.map_err(|error| {
            failure = Some(error.kind());
            ArchiveError::from(error)
        })
    };
    let archive = File::open(&part.archive)?;
    let is_zip = part.archive.extension().is_some_and(|extension| extension == "zip");
    let read = if is_zip {
        read_zip(archive, Limits::DLV_14_11, &mut place)
    } else {
        read_tar_gzip(BufReader::new(archive), Limits::DLV_14_11, &mut place)
    };
    match (read, failure) {
        (_, Some(kind)) => Err(SystemError::Failed(kind, None)),
        (Err(_), None) => Err(SystemError::Failed(ErrorKind::InvalidData, None)),
        (Ok(_), None) => Ok(()),
    }
}

impl DiskRows {
    /// The programs under the folders of `layout`.
    pub const fn new(layout: Layout) -> Self {
        Self { layout }
    }

    /// The sheets of the modules of the row in service, which everybody may read.
    pub fn current_sheets(&self) -> Result<Vec<ReleaseSheet>, SystemError> {
        sheets_in(&self.layout.current())
    }

    /// The bytes of the table of the row in service, which everybody may read; its row is that of this version.
    pub fn current_table(&self) -> Result<Vec<u8>, SystemError> {
        Ok(std::fs::read(self.layout.current().join(TABLE))?)
    }

    /// The unfinished stable path, which then takes the place of the old one.
    fn next(&self) -> PathBuf {
        self.layout.programs().join("next")
    }
}

/// The sheets of the modules of the row whose programs are in `folder`.
fn sheets_in(folder: &Path) -> Result<Vec<ReleaseSheet>, SystemError> {
    let invalid = || SystemError::Failed(ErrorKind::InvalidData, None);
    let reader = SheetReader::new().map_err(|_| invalid())?;
    let mut sheets = Vec::new();
    for entry in std::fs::read_dir(folder.join(SHEETS))? {
        let sheet = reader.read(&std::fs::read(entry?.path())?).map_err(|_| invalid())?;
        if matches!(sheet.module(), Deliverer::Module(_)) {
            sheets.push(sheet);
        }
    }
    Ok(sheets)
}

/// Make `link` lead to the folder `target` beside it.
fn link_to(target: &str, link: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, link);
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(target, link)
}

/// Delete a link to a folder, and never what it leads to.
fn remove_link(link: &Path) -> std::io::Result<()> {
    if cfg!(windows) {
        std::fs::remove_dir(link)
    } else {
        std::fs::remove_file(link)
    }
}

impl Rows for DiskRows {
    fn unpack(&self, row: &Version, files: &RowFiles) -> Result<(), SystemError> {
        let folder = self.layout.row(row);
        gone(std::fs::remove_dir_all(&folder))?;
        make_folder(&folder.join(SHEETS))?;
        for part in &files.parts {
            let own = folder.join(part.owner.as_str());
            make_folder(&own)?;
            unpack_part(part, &own)?;
            let sheet = folder.join(SHEETS).join(format!("{}.json", part.owner.as_str()));
            write_new(&sheet, &mut part.sheet_bytes.as_slice(), false)?;
        }
        if let Some(provider) = &files.provider {
            let own = folder.join(Owner::Provider.as_str());
            make_folder(&own)?;
            let program = own.join(provider_program(self.layout.system()));
            write_new(&program, &mut File::open(provider)?, true)?;
        }
        write_new(&folder.join(TABLE), &mut files.table.as_slice(), false)?;
        finish_folders(&folder)?;
        Ok(sync_names(self.layout.programs())?)
    }

    fn describe(&self, row: &Version, installation: &Installation) -> Result<(), SystemError> {
        let folder = self.layout.row(row).join("services");
        gone(std::fs::remove_dir_all(&folder))?;
        make_folder(&folder)?;
        for service in installation.services() {
            let hosted = serde_json::to_vec(&service.hosted).map_err(std::io::Error::from)?;
            let file = folder.join(format!("{}.json", service.name));
            write_new(&file, &mut hosted.as_slice(), false)?;
        }
        open_folder(&folder)?;
        Ok(sync_names(&self.layout.row(row))?)
    }

    fn switch(&self, row: &Version) -> Result<(), SystemError> {
        let (next, current) = (self.next(), self.layout.current());
        gone(remove_link(&next))?;
        link_to(row.as_str(), &next)?;
        if self.layout.system() == System::Windows {
            // Windows does not replace one link to a folder by another in one step. In this version
            // there is only a first row, so that there is none to replace.
            gone(remove_link(&current))?;
        }
        std::fs::rename(&next, &current)?;
        Ok(sync_names(self.layout.programs())?)
    }

    fn sheets(&self, row: &Version) -> Result<Vec<ReleaseSheet>, SystemError> {
        sheets_in(&self.layout.row(row))
    }

    fn has_provider(&self, row: &Version) -> bool {
        let folder = self.layout.row(row).join(Owner::Provider.as_str());
        folder.join(provider_program(self.layout.system())).is_file()
    }

    fn publish_console(&self, host: Option<&str>) -> Result<(), SystemError> {
        let file = self.layout.console();
        let Some(host) = host else {
            return gone(std::fs::remove_file(&file));
        };
        let document = serde_json::json!({ "version": 1, "host": host }).to_string();
        let document = document.as_bytes();
        if std::fs::read(&file).is_ok_and(|there| there == document) {
            return Ok(());
        }
        let new = file.with_extension("new");
        gone(std::fs::remove_file(&new))?;
        write_new(&new, &mut &*document, false)?;
        std::fs::rename(&new, &file)?;
        Ok(sync_names(&self.layout.programs_parent())?)
    }

    fn remove_all(&self) -> Result<(), SystemError> {
        for link in [self.next(), self.layout.current()] {
            gone(remove_link(&link))?;
        }
        #[cfg(unix)]
        return gone(std::fs::remove_dir_all(self.layout.programs()));
        // The updater removes the programs while it runs from them.
        #[cfg(windows)]
        Ok(ornis_windows::delete_or_set_aside(&self.layout.programs_parent())?)
    }
}
