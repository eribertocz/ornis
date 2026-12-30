//! The folders that the tests of the places read.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use ornis_backup::BackupError;
use ornis_backup_helper::{Found, Places, SmallFiles, aside, small_files};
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

/// What `read` gives of a folder with this content.
fn expected(content: &[(&str, &str)]) -> Result<Vec<Entry>, BackupError> {
    let content = content.iter();
    Ok(content
        .map(|(path, text)| ((*path).to_owned(), Some(text.as_bytes().to_vec())))
        .collect())
}

/// What a restore does with a folder, and undoes (BKP-5.7).
pub fn returns(places: &dyn Places, place: &Folder, exchange: &Folder) {
    let before = read(places, place);
    let one = |text: &str| expected(&[("new/file", text)]);
    let fill = |folder: &Folder, text: &str| {
        let mut filling = places.close(folder).expect("closed");
        filling.file("new/file", &mut text.as_bytes()).expect("written");
        drop(filling);
        places.give(folder).expect("given");
    };
    // Nothing aside yet: nothing comes back.
    places.bring_back(place).expect("nothing to do");
    assert_eq!(read(places, place), before);
    for text in ["first", "again"] {
        places.set_aside(place).expect("aside");
        fill(place, text);
        assert_eq!(read(places, place), one(text));
        assert_eq!(
            read(places, &aside(place)),
            before,
            "what is aside is always that of before"
        );
    }
    for _ in 0..2 {
        places.bring_back(place).expect("back");
        assert_eq!(read(places, place), before);
    }
    places.set_aside(place).expect("aside");
    fill(exchange, "from another folder");
    places.take_place(exchange, place).expect("exchanged");
    assert_eq!(read(places, place), one("from another folder"));
    places.empty(exchange).expect("made again");
    for _ in 0..2 {
        places.forget_aside(place).expect("forgotten");
    }
    places.bring_back(place).expect("nothing to do");
    assert_eq!(read(places, place), one("from another folder"));
    small(places, exchange);
}

/// A folder whose files are replaced one by one, because somebody holds it.
fn small(places: &dyn Places, folder: &Folder) {
    let files = |files: &[(&str, &str)]| -> SmallFiles {
        let files = files.iter();
        files
            .map(|(name, text)| ((*name).to_owned(), text.as_bytes().to_vec().into()))
            .collect()
    };
    let left_out = |name: &str| name == "stays";
    let nothing = |_: &str| false;
    let first = files(&[("a", "one"), ("b", "two"), ("stays", "of now")]);
    places.replace(folder, &first, &nothing).expect("written");
    assert_eq!(small_files(places, folder, &nothing, 12), Ok(first));
    assert_eq!(
        small_files(places, folder, &nothing, 11),
        Err(BackupError::Files("ceyx".into())),
        "never more than the limit in memory"
    );
    let second = files(&[("b", "three"), ("c", "")]);
    for _ in 0..2 {
        places.replace(folder, &second, &left_out).expect("written");
        let whole = [("b", "three"), ("c", ""), ("stays", "of now")];
        assert_eq!(read(places, folder), expected(&whole));
        assert_eq!(small_files(places, folder, &left_out, 5), Ok(second.clone()));
    }
    places.replace(folder, &SmallFiles::new(), &nothing).expect("emptied");
    assert_eq!(read(places, folder), Ok(vec![]));
}
