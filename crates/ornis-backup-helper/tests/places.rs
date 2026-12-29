//! The suite of the folders, which every implementation passes, the one of the tests included (ARC-2.2), and what only a
//! real folder can hold: links, devices, pipes, sockets, and an account that changes everything while it is read
//! (PRC-5.6).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/folders.rs"]
mod folders;

use folders::{folder, read};
use ornis_backup::BackupError;
use ornis_backup_helper::{Places, SimulatedPlaces, SmallFiles, Thing, aside, small_files};
use ornis_module::{Folder, Purpose};
use std::path::Path;

/// The suite, for a place that `put` fills and an exchange folder.
fn conforms(places: &dyn Places, put: &dyn Fn(&str, Thing), place: &Folder, exchange: &Folder) {
    let file = |text: &str| Thing::File(text.as_bytes().to_vec());
    for (path, thing) in [
        ("a/b/c.txt", file("deep")),
        ("a.txt", file("before the folder a")),
        ("a0", file("after it")),
        ("empty", Thing::EmptyFolder),
        ("left-out", file("not read")),
        ("ñandú", file("")),
    ] {
        put(path, thing);
    }
    let content = |text: &str| Some(text.as_bytes().to_vec());
    let expected = [
        ("a.txt", content("before the folder a")),
        ("a/b/c.txt", content("deep")),
        ("a0", content("after it")),
        ("empty", None),
        ("ñandú", content("")),
    ];
    let expected = expected.map(|(path, content)| (path.to_owned(), content));
    assert_eq!(read(places, place), Ok(expected.to_vec()));
    assert!(places.bytes(place).expect("counted") >= 27 + 4);
    assert!(places.room(place).expect("counted") > 0);
    assert_eq!(places.is_there(place), Ok(true));
    // Filled, given and read again; and then emptied.
    let mut filling = places.close(exchange).expect("closed");
    filling.empty_folder("one").expect("made");
    filling.file("one/two/three", &mut &b"abc"[..]).expect("written");
    for wrong in ["../x", "/x", "a//b", "one/../../x"] {
        assert_eq!(filling.file(wrong, &mut &b""[..]), Err(BackupError::Name(wrong.into())));
    }
    drop(filling);
    places.give(exchange).expect("given");
    assert_eq!(
        read(places, exchange),
        Ok(vec![("one/two/three".into(), content("abc"))])
    );
    assert_eq!(places.is_there(exchange), Ok(true));
    // What an earlier use left goes first.
    drop(places.close(exchange).expect("closed"));
    places.give(exchange).expect("given");
    assert_eq!(read(places, exchange), Ok(vec![]));
    places.empty(exchange).expect("emptied");
    assert_eq!(read(places, exchange), Ok(vec![]));
    let expected = |content: &[(&str, Option<Vec<u8>>)]| {
        let content = content
            .iter()
            .map(|(path, content)| ((*path).to_owned(), content.clone()));
        Ok(content.collect::<Vec<_>>())
    };
    returns(places, place, exchange, &expected);
}

type Expected<'content> = &'content dyn Fn(&[(&str, Option<Vec<u8>>)]) -> Result<Vec<folders::Entry>, BackupError>;

/// What a restore does with a folder, and undoes (BKP-5.7).
fn returns(places: &dyn Places, place: &Folder, exchange: &Folder, expected: Expected<'_>) {
    let before = read(places, place);
    let one = |text: &str| expected(&[("new/file", Some(text.as_bytes().to_vec()))]);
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
    small(places, exchange, expected);
}

/// A folder whose files are replaced one by one, because somebody holds it.
fn small(places: &dyn Places, folder: &Folder, expected: Expected<'_>) {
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
        let content = |text: &str| Some(text.as_bytes().to_vec());
        let whole = [
            ("b", content("three")),
            ("c", content("")),
            ("stays", content("of now")),
        ];
        assert_eq!(read(places, folder), expected(&whole));
        assert_eq!(small_files(places, folder, &left_out, 5), Ok(second.clone()));
    }
    places.replace(folder, &SmallFiles::new(), &nothing).expect("emptied");
    assert_eq!(read(places, folder), Ok(vec![]));
}

#[test]
fn prc_5_6_the_test_implementation_conforms() {
    let places = SimulatedPlaces::default();
    let (place, exchange) = (Path::new("/place"), Path::new("/exchange"));
    let of = |path: &Path, purpose| folder(path.to_owned(), purpose);
    let put = |path: &str, thing| places.put(place, path, thing);
    conforms(
        &places,
        &put,
        &of(place, Purpose::Place(None)),
        &of(exchange, Purpose::Exchange),
    );
}

/// The folders of this computer, which only root gives to another account.
#[cfg(target_os = "linux")]
mod linux {
    use super::folders::read_while;
    use super::*;
    use ornis_backup_helper::SystemPlaces;
    use ornis_services::{Ground, LinuxGround};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, chown, symlink};
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// The account of the invented module.
    const MODULE: u32 = 977;

    /// The door that makes the folders, with an account that the computer does not have to know.
    struct TestGround;

    impl TestGround {
        fn path(folder: &Folder) -> &Path {
            &folder.path
        }
    }

    impl Ground for TestGround {
        fn check(&self, folders: &[Folder]) -> Result<(), ornis_services::SystemError> {
            LinuxGround.check(folders)
        }
        fn make(&self, folders: &[Folder]) -> Result<(), ornis_services::SystemError> {
            for folder in folders {
                let _there = std::fs::DirBuilder::new().mode(0o700).create(Self::path(folder));
                let (user, mode) = match folder.purpose {
                    Purpose::Private => (0, 0o711),
                    _ => (MODULE, 0o700),
                };
                chown(Self::path(folder), Some(user), Some(user))?;
                std::fs::set_permissions(Self::path(folder), std::fs::Permissions::from_mode(mode))?;
            }
            Ok(())
        }
        fn remove(&self, folders: &[Folder]) -> Result<(), ornis_services::SystemError> {
            LinuxGround.remove(folders)
        }
        fn rename(&self, from: &Path, to: &Path) -> Result<(), ornis_services::SystemError> {
            LinuxGround.rename(from, to)
        }
        fn has_folder(&self, path: &Path) -> Result<bool, ornis_services::SystemError> {
            LinuxGround.has_folder(path)
        }
        fn bytes_in(&self, path: &Path) -> Result<u64, ornis_services::SystemError> {
            LinuxGround.bytes_in(path)
        }
        fn remove_secret(&self, folder: &Folder, name: &str) -> Result<(), ornis_services::SystemError> {
            LinuxGround.remove_secret(folder, name)
        }
        fn write_secrets(&self, folder: &Folder, files: &[(&str, &[u8])]) -> Result<(), ornis_services::SystemError> {
            // Whole beside its place and then in it, for the account that the computer does not know.
            for (name, bytes) in files {
                let (new, place) = (folder.path.join(".new"), folder.path.join(name));
                std::fs::write(&new, bytes)?;
                chown(&new, Some(MODULE), Some(MODULE))?;
                std::fs::rename(new, place)?;
            }
            Ok(())
        }
        fn has_secret(&self, path: &Path) -> Result<bool, ornis_services::SystemError> {
            LinuxGround.has_secret(path)
        }
        fn read_secret(&self, path: &Path) -> Result<Option<Vec<u8>>, ornis_services::SystemError> {
            LinuxGround.read_secret(path)
        }
        fn make_inside_a_disk(
            &self,
            chosen: &Path,
            inside: &ornis_services::Inside<'_>,
            may_lack_owners: bool,
        ) -> Result<bool, ornis_services::SystemError> {
            LinuxGround.make_inside_a_disk(chosen, inside, may_lack_owners)
        }
    }

    struct World {
        root: PathBuf,
        places: SystemPlaces,
    }

    impl World {
        fn new(name: &str) -> Self {
            assert_eq!(
                std::fs::metadata("/proc/self").expect("the process").uid(),
                0,
                "only root gives files to another account"
            );
            let root = std::env::temp_dir().join(format!("ornis-places-{name}-{}", std::process::id()));
            let _nothing_before = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("place")).expect("made");
            for folder in [&root, &root.join("place")] {
                std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755)).expect("open");
            }
            chown(root.join("place"), Some(MODULE), Some(MODULE)).expect("given");
            let accounts = |name: &str| (name == "ornis-ceyx").then_some((MODULE, MODULE));
            let places = SystemPlaces::new(Arc::new(TestGround), accounts);
            Self { root, places }
        }

        fn place(&self) -> Folder {
            folder(self.root.join("place"), Purpose::Place(None))
        }

        fn exchange(&self) -> Folder {
            folder(self.root.join("exchange"), Purpose::Exchange)
        }

        fn put(&self, path: &str, thing: &Thing) {
            let whole = self.root.join("place").join(path);
            let mut above = self.root.join("place");
            for part in Path::new(path).parent().into_iter().flat_map(Path::components) {
                above.push(part);
                let _there = std::fs::create_dir(&above);
                chown(&above, Some(MODULE), Some(MODULE)).expect("given");
            }
            match thing {
                Thing::File(content) => std::fs::write(&whole, content).expect("written"),
                Thing::EmptyFolder => std::fs::create_dir(&whole).expect("made"),
                Thing::Hostile => symlink("/etc/passwd", &whole).expect("a link"),
            }
            if *thing != Thing::Hostile {
                chown(&whole, Some(MODULE), Some(MODULE)).expect("given");
            }
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _removed = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn prc_5_6_the_folders_of_this_computer_conform_and_a_module_receives_its_copy() {
        let world = World::new("suite");
        std::fs::create_dir(world.root.join("exchange")).expect("made");
        let (place, exchange) = (world.place(), world.exchange());
        conforms(&world.places, &|path, thing| world.put(path, &thing), &place, &exchange);
        let mut filling = world.places.close(&exchange).expect("closed");
        filling.file("a/b", &mut &b"x"[..]).expect("written");
        let owner = |path: &str| {
            let found = std::fs::symlink_metadata(exchange.path.join(path)).expect("there");
            (found.uid(), found.mode() & 0o777)
        };
        assert_eq!(
            (owner("").0, owner("a").0, owner("a/b").0),
            (0, 0, 0),
            "closed while it is filled"
        );
        drop(filling);
        world.places.give(&exchange).expect("given");
        assert_eq!((owner("").0, owner("a").0, owner("a/b").0), (MODULE, MODULE, MODULE));
        assert_eq!(owner("").1, 0o700);
        // A place that another module reads goes to the group of its readers (DLV-6.8).
        let read = folder(world.root.join("read"), Purpose::Place(Some("daemon".into())));
        let mut filling = world.places.close(&read).expect("closed");
        filling.file("a/b", &mut &b"x"[..]).expect("written");
        drop(filling);
        world.places.give(&read).expect("given");
        let rights = |path: &str| {
            let found = std::fs::symlink_metadata(read.path.join(path)).expect("there");
            (found.uid(), found.gid(), found.mode() & 0o7777)
        };
        let daemon = ornis_services::group("daemon").expect("a group of every system");
        assert_eq!(rights("a"), (MODULE, daemon, 0o2750));
        assert_eq!(rights("a/b"), (MODULE, daemon, 0o640));
    }

    /// Case 15 of `processes.md`: nothing of these is ever opened, and nobody waits for the other end of a pipe.
    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn prc_5_6_case_15_each_hostile_thing_is_refused_by_its_name() {
        type Plant = fn(&Path);
        let secret = |folder: &Path| folder.join("../secret");
        let plants: [(&str, Plant); 9] = [
            ("a link outside", |path| symlink("/etc/shadow", path).expect("a link")),
            ("a link inside", |path| symlink("good", path).expect("a link")),
            ("a link to a folder", |path| symlink("..", path).expect("a link")),
            ("a broken link", |path| symlink("nowhere", path).expect("a link")),
            ("a pipe", |path| {
                assert!(Command::new("mkfifo").arg(path).status().expect("ran").success());
            }),
            ("a device", |path| {
                let made = Command::new("mknod").arg(path).args(["c", "1", "5"]).status();
                assert!(made.expect("ran").success());
            }),
            ("a socket", |path| drop(UnixListener::bind(path).expect("bound"))),
            ("a second name of a secret", |path| {
                std::fs::hard_link(path.with_file_name("../../secret"), path).expect("a name");
            }),
            ("a file of another account", |path| {
                std::fs::write(path, "secret").expect("written");
                chown(path, Some(MODULE + 1), None).expect("given");
            }),
        ];
        for (what, plant) in plants {
            let world = World::new("hostile");
            world.put("good", &Thing::File(b"good".to_vec()));
            world.put("folder/good", &Thing::File(b"good".to_vec()));
            std::fs::write(secret(&world.place().path), "secret").expect("written");
            plant(&world.place().path.join("folder/planted"));
            let refused = BackupError::Content("folder/planted".into());
            assert_eq!(read(&world.places, &world.place()), Err(refused), "{what}");
        }
        // The place itself is a link.
        let world = World::new("linked");
        std::fs::remove_dir(world.place().path).expect("removed");
        symlink("/etc", world.place().path).expect("a link");
        assert!(matches!(
            read(&world.places, &world.place()),
            Err(BackupError::System(_))
        ));
    }

    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn prc_5_6_and_bkp_2_7_case_6j_a_path_of_5000_characters_and_a_name_that_is_no_text_are_refused() {
        use std::os::{fd::AsRawFd, unix::ffi::OsStrExt};
        let world = World::new("long");
        let step = "d".repeat(200);
        let mut level = std::fs::File::open(world.place().path).expect("open");
        for _ in 0..25 {
            // By the open folder, because the whole path is longer than the system takes.
            let next = PathBuf::from(format!("/proc/self/fd/{}", level.as_raw_fd())).join(&step);
            std::fs::create_dir(&next).expect("made");
            level = std::fs::File::open(&next).expect("open");
        }
        let refused = read(&world.places, &world.place());
        assert!(
            matches!(&refused, Err(BackupError::Name(path)) if path.len() > 4096),
            "{refused:?}"
        );
        let world = World::new("bytes");
        let name = world.place().path.join(std::ffi::OsStr::from_bytes(b"a\xff"));
        std::fs::write(name, "").expect("written");
        assert_eq!(
            read(&world.places, &world.place()),
            Err(BackupError::Name("a\u{fffd}".into()))
        );
    }

    /// A module that was taken over exchanges a file and a folder for links, as fast as it can, while they are read.
    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn prc_5_6_a_link_swapped_during_the_read_never_gives_the_file_of_another() {
        let world = World::new("swapped");
        std::fs::create_dir(world.root.join("secrets")).expect("made");
        std::fs::write(world.root.join("secrets/key"), "SECRET").expect("written");
        world.put("folder/key", &Thing::File(b"plain!".to_vec()));
        world.put("key", &Thing::File(b"plain!".to_vec()));
        let place = world.place().path;
        let is_over = AtomicBool::new(false);
        let (mut good, mut refused) = (0, 0);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !is_over.load(Ordering::SeqCst) {
                    for (name, target) in [("folder", "../secrets"), ("key", "../secrets/key")] {
                        let (own, aside) = (place.join(name), world.root.join("aside"));
                        std::fs::rename(&own, &aside).expect("moved");
                        symlink(target, &own).expect("a link");
                        std::fs::remove_file(&own).expect("removed");
                        std::fs::rename(&aside, &own).expect("back");
                    }
                }
            });
            for _ in 0..3000 {
                match read(&world.places, &world.place()) {
                    Ok(all) => {
                        let is_plain = |content: &Option<Vec<u8>>| content.as_deref() != Some(b"SECRET");
                        assert!(all.iter().all(|(_, content)| is_plain(content)), "{all:?}");
                        good += 1;
                    }
                    Err(BackupError::Content(_)) => refused += 1,
                    Err(other) => unreachable!("{other}"),
                }
            }
            is_over.store(true, Ordering::SeqCst);
        });
        assert!(good > 0 && refused > 0, "both were seen: {good} and {refused}");
    }

    /// Case 19f of `processes.md`.
    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn prc_5_9_case_19f_a_link_left_in_the_exchange_folder_is_never_followed() {
        let world = World::new("left");
        let (exchange, secrets) = (world.exchange(), world.root.join("secrets"));
        std::fs::create_dir(&secrets).expect("made");
        std::fs::write(secrets.join("key"), "SECRET").expect("written");
        std::fs::create_dir(&exchange.path).expect("made");
        symlink(&secrets, exchange.path.join("a")).expect("a link");
        let mut filling = world.places.close(&exchange).expect("closed");
        filling.file("a/key", &mut &b"copy"[..]).expect("written");
        drop(filling);
        assert_eq!(std::fs::read(secrets.join("key")).expect("there"), b"SECRET");
        symlink(&secrets, exchange.path.join("b")).expect("a link");
        world.places.empty(&exchange).expect("emptied");
        assert_eq!(std::fs::read_dir(&exchange.path).expect("there").count(), 0);
        assert_eq!(std::fs::read(secrets.join("key")).expect("there"), b"SECRET");
    }

    /// Case 6l of `backup.md`: with the same size, and also when its account gives it back the time that it had.
    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn bkp_2_10_case_6l_a_file_written_again_while_it_is_read_fails_naming_it() {
        let world = World::new("changed");
        world.put("folder/data", &Thing::File(b"before".to_vec()));
        let path = world.place().path.join("folder/data");
        let written = std::fs::metadata(&path).and_then(|found| found.modified());
        let written = written.expect("a time");
        // The clock of the system does not tell two changes of the same instant apart.
        let write = |text: &str| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            std::fs::write(&path, text).expect("written");
        };
        let refused = Err(BackupError::Content("folder/data".into()));
        let read = |change: &dyn Fn()| read_while(&world.places, &world.place(), change);
        assert_eq!(read(&|| write("after!")), refused, "the same size");
        assert_eq!(read(&|| write("longer than it was")), refused);
        assert_eq!(read(&|| write("")), refused);
        let hide = || {
            write("hidden");
            let file = std::fs::File::options().write(true).open(&path).expect("open");
            file.set_modified(written).expect("set");
        };
        assert_eq!(read(&hide), refused, "with the time of before");
        // Whoever replaces the file whole changes nothing of the one that is read.
        let replace = || {
            std::fs::write(world.root.join("new"), "another").expect("written");
            chown(world.root.join("new"), Some(MODULE), Some(MODULE)).expect("given");
            std::fs::rename(world.root.join("new"), &path).expect("replaced");
        };
        assert_eq!(read(&replace), Ok(()));
    }

    /// As deep as a path of 4 096 bytes may be, on the small stack of a thread.
    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn prc_5_6_the_deepest_folder_is_read_copied_and_emptied() {
        const LEVELS: usize = 2000;
        // That of the unit of the helper: each folder of the path is held open.
        let limit = format!("--nofile={0}:{0}", ornis_services::HELPER_OPEN_FILES);
        let process = format!("--pid={}", std::process::id());
        let raised = Command::new("prlimit").args([&process, &limit]).status();
        assert!(raised.expect("ran").success());
        let world = World::new("deep");
        let deep = vec!["d"; LEVELS].join("/");
        let (place, exchange) = (world.place(), world.exchange());
        std::fs::create_dir(&exchange.path).expect("made");
        // By steps, because one whole path is longer than the system takes.
        let mut level = std::fs::File::open(&place.path).expect("open");
        for _ in 0..LEVELS {
            use std::os::fd::AsRawFd;
            let next = PathBuf::from(format!("/proc/self/fd/{}/d", level.as_raw_fd()));
            std::fs::create_dir(&next).expect("made");
            level = std::fs::File::open(&next).expect("open");
        }
        assert_eq!(read(&world.places, &place), Ok(vec![(deep, None)]));
        assert_eq!(world.places.bytes(&place), Ok(0));
        world.places.empty(&place).expect("emptied");
        assert_eq!(read(&world.places, &place), Ok(vec![]));
    }

    /// What is counted goes through no link, and what is given is only what the system made.
    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn prc_5_6_no_link_is_counted_and_nothing_of_another_is_given() {
        let world = World::new("counted");
        std::fs::create_dir(world.root.join("secrets")).expect("made");
        std::fs::write(world.root.join("secrets/key"), vec![7; 5000]).expect("written");
        world.put("own", &Thing::File(vec![1; 30]));
        symlink("../secrets", world.place().path.join("folder")).expect("a link");
        symlink("../secrets/key", world.place().path.join("file")).expect("a link");
        assert_eq!(world.places.bytes(&world.place()), Ok(30));
        let exchange = world.exchange();
        type Plant = fn(&Path);
        let plants: [Plant; 3] = [
            |path| symlink("/etc/shadow", path).expect("a link"),
            |path| std::fs::hard_link(path.with_file_name("../../secrets/key"), path).expect("a name"),
            |path| {
                std::fs::write(path, "").expect("written");
                chown(path, Some(MODULE + 1), None).expect("given");
            },
        ];
        for plant in plants {
            let mut filling = world.places.close(&exchange).expect("closed");
            filling.empty_folder("in").expect("made");
            plant(&exchange.path.join("in/planted"));
            drop(filling);
            assert!(world.places.give(&exchange).is_err());
            let owner = std::fs::metadata(world.root.join("secrets/key")).expect("there").uid();
            assert_eq!(owner, 0);
        }
        world.places.empty(&exchange).expect("emptied");
    }

    /// A module that was taken over goes on making files in what it had open before.
    #[test]
    #[ignore = "it needs an administrator, to give files to another account: `just system` runs it"]
    fn prc_5_9_an_exchange_folder_that_its_module_never_stops_filling_is_emptied() {
        let world = World::new("filled");
        let exchange = world.exchange();
        world.places.empty(&exchange).expect("made");
        // An account without rights, in the folder where it is and in one inside.
        let script =
            "mkdir in && cd in && echo ready && while :; do mkdir -p a/b$i 2>/dev/null; : >f$i; i=$((i+1)); done";
        let mut filling = Command::new("setpriv")
            .args(["--reuid=977", "--regid=977", "--clear-groups", "sh", "-c", script])
            .current_dir(&exchange.path)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("ran");
        let mut ready = [0; 6];
        std::io::Read::read_exact(filling.stdout.as_mut().expect("a pipe"), &mut ready).expect("it began");
        std::thread::sleep(std::time::Duration::from_millis(200));
        let emptied = world.places.empty(&exchange);
        filling.kill().expect("ended");
        filling.wait().expect("ended");
        assert_eq!(emptied, Ok(()));
        assert_eq!(std::fs::read_dir(&exchange.path).expect("there").count(), 0);
    }
}
