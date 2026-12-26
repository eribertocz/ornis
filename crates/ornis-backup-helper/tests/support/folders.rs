//! The folders that the tests of the places read.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use ornis_backup::BackupError;
use ornis_backup_helper::{Found, Places};
use ornis_findings::Module;
use ornis_module::{Folder, Owner, Purpose};
use std::path::PathBuf;

pub const CEYX: Owner = Owner::Module(Module::Ceyx);

pub fn folder(path: PathBuf, purpose: Purpose) -> Folder {
    Folder {
        path,
        owner: CEYX,
        purpose,
        accounts: vec![CEYX.service()],
        readers: Vec::new(),
        is_written: false,
    }
}

/// A path with its content; `None` for an empty folder.
pub type Entry = (String, Option<Vec<u8>>);

/// Read `folder`, and do `change` once the first file was read and before the visit ends.
pub fn read_while(places: &dyn Places, folder: &Folder, change: &dyn Fn()) -> Result<(), BackupError> {
    places.read(folder, &|_| false, &mut |_, found| {
        if let Found::File { content, .. } = found {
            std::io::copy(content, &mut std::io::sink())?;
            change();
        }
        Ok(())
    })
}

/// Everything in `folder`.
pub fn read(places: &dyn Places, folder: &Folder) -> Result<Vec<Entry>, BackupError> {
    let mut all = Vec::new();
    places.read(folder, &|name| name == "left-out", &mut |path, found| {
        let content = match found {
            Found::EmptyFolder => None,
            Found::File { bytes, content } => {
                let mut whole = Vec::new();
                content.read_to_end(&mut whole)?;
                assert_eq!(whole.len() as u64, bytes);
                Some(whole)
            }
        };
        all.push((path.to_owned(), content));
        Ok(())
    })?;
    Ok(all)
}
