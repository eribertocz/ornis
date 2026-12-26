//! The suite of the folders, which every implementation passes, the one of the tests included (ARC-2.2), and what only a
//! real folder can hold: links, devices, pipes, sockets, and an account that changes everything while it is read
//! (PRC-5.6).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_backup::BackupError;
use ornis_backup_helper::{Found, Places, SimulatedPlaces, Thing};
use ornis_findings::Module;
use ornis_module::{Folder, Owner, Purpose};
use std::path::{Path, PathBuf};

const CEYX: Owner = Owner::Module(Module::Ceyx);

fn folder(path: PathBuf, purpose: Purpose) -> Folder {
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
type Entry = (String, Option<Vec<u8>>);

/// Everything in `folder`.
fn read(places: &dyn Places, folder: &Folder) -> Result<Vec<Entry>, BackupError> {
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
    // What an earlier use left goes first.
    drop(places.close(exchange).expect("closed"));
    places.give(exchange).expect("given");
    assert_eq!(read(places, exchange), Ok(vec![]));
    places.empty(exchange).expect("emptied");
    assert_eq!(read(places, exchange), Ok(vec![]));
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
    use super::*;
    use ornis_backup_helper::SystemPlaces;
    use ornis_services::{Ground, LinuxGround};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, chown, symlink};
    use std::os::unix::net::UnixListener;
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
            LinuxGround.write_secrets(folder, files)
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
}

/// The folders of this computer: the exchange folder needs the accounts of real services, and is tried with them.
#[cfg(windows)]
mod windows {
    use super::*;
    use ornis_backup_helper::SystemPlaces;
    use ornis_services::WindowsGround;
    use std::process::Command;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct World(PathBuf);

    impl World {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("ornis-places-{name}-{}", std::process::id()));
            std::fs::create_dir_all(root.join(r"place\folder")).expect("made");
            std::fs::create_dir_all(root.join("secrets")).expect("made");
            std::fs::write(root.join(r"secrets\key"), "SECRET").expect("written");
            std::fs::write(root.join(r"place\folder\key"), "plain!").expect("written");
            // The system may give the temporary folder by its short name.
            Self(std::fs::canonicalize(root).expect("there"))
        }

        fn read(&self) -> Result<Vec<Entry>, BackupError> {
            let place = folder(self.0.join("place"), Purpose::Place(None));
            read(&SystemPlaces::new(Arc::new(WindowsGround)), &place)
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _removed = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Make `link` a junction to `target`, as any account may.
    fn junction(link: &Path, target: &Path) -> bool {
        // The tool of the system does not take the prefix of a path without a limit.
        let plain = |path: &Path| path.display().to_string().trim_start_matches(r"\\?\").to_owned();
        let made = Command::new("cmd")
            .args(["/C", "mklink", "/J", &plain(link), &plain(target)])
            .output();
        made.is_ok_and(|made| made.status.success())
    }

    #[test]
    fn prc_5_6_case_15_a_junction_and_a_second_name_are_refused_by_their_names() {
        let world = World::new("hostile");
        let plain = vec![("folder/key".to_owned(), Some(b"plain!".to_vec()))];
        assert_eq!(world.read(), Ok(plain));
        let planted = world.0.join(r"place\folder\planted");
        let refused = Err(BackupError::Content("folder/planted".into()));
        assert!(junction(&planted, &world.0.join("secrets")));
        assert_eq!(world.read(), refused);
        std::fs::remove_dir(&planted).expect("removed");
        std::fs::hard_link(world.0.join(r"secrets\key"), &planted).expect("a name");
        assert_eq!(world.read(), refused);
    }

    /// An account that was taken over exchanges a folder for a junction, as fast as it can, while it is read.
    #[test]
    fn prc_5_6_a_junction_swapped_during_the_read_never_gives_the_file_of_another() {
        let world = World::new("swapped");
        let (own, aside) = (world.0.join(r"place\folder"), world.0.join("aside"));
        let is_over = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !is_over.load(Ordering::SeqCst) {
                    // While the folder is held open nobody moves it.
                    if std::fs::rename(&own, &aside).is_err() {
                        continue;
                    }
                    let is_linked = junction(&own, &world.0.join("secrets"));
                    while is_linked && std::fs::remove_dir(&own).is_err() {}
                    while std::fs::rename(&aside, &own).is_err() {}
                }
            });
            let seen: Vec<_> = (0..300).filter_map(|_| world.read().ok()).flatten().collect();
            is_over.store(true, Ordering::SeqCst);
            // Only now, because the other end waits for the end.
            let is_plain = |(_, content): &Entry| content.as_deref() != Some(b"SECRET");
            assert!(seen.iter().all(is_plain), "{seen:?}");
        });
    }
}
