//! The folder of the backups on the real Windows, with the real accounts of the services (PRC-5.2,
//! operation 8). `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::{Layout, Service};
use ornis_services::{Ground, Inside, ServiceManager, SystemError, Unfit, WindowsGround, WindowsServices};
use ornis_windows::{data_folder, is_in_a_local_disk, owner_of, programs_folder};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What a tool of the system says.
fn said(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().expect("ran");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The services of an invented installation, in this computer: only then their accounts exist.
fn installed() -> (WindowsServices, Vec<Service>) {
    let layout = Layout::windows(&programs_folder().expect("a folder"), &data_folder().expect("a folder"));
    let services = support::installation_in(layout.clone()).services();
    let manager = WindowsServices::new(layout);
    manager.install(&services).expect("installed");
    (manager, services)
}

/// Make the folder of the backups in `path`.
fn make_in(path: &Path, services: &[Service], may_be_chosen: &dyn Fn(&Path) -> bool) -> Result<bool, SystemError> {
    make_for(true, path, services, may_be_chosen)
}

/// The same; `may_lack_owners` is so only for the backups.
fn make_for(
    may_lack_owners: bool,
    path: &Path,
    services: &[Service],
    may_be_chosen: &dyn Fn(&Path) -> bool,
) -> Result<bool, SystemError> {
    let inside = Inside {
        name: "ornis-backups",
        services,
        may_be_chosen,
    };
    WindowsGround.make_inside_a_disk(path, &inside, may_lack_owners)
}

/// Make `link` a junction to `target`, as any person may.
fn junction(link: &Path, target: &Path) {
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .status()
        .expect("ran");
    assert!(status.success());
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_2_cases_22e_22g_and_22h_the_folder_of_the_backups_is_the_one_that_was_opened() {
    let (manager, services) = installed();
    let chosen = PathBuf::from(format!(r"C:\ornis chosen {}", std::process::id()));
    let (real, link, victim) = (chosen.join("real"), chosen.join("link"), chosen.join("victim"));
    for folder in [&real.join("inner"), &victim] {
        std::fs::create_dir_all(folder).expect("made");
    }
    junction(&link, &real);
    let make_with = |path: &Path, may_be_chosen: &dyn Fn(&Path) -> bool| make_in(path, &services, may_be_chosen);
    let make = |path: &Path| make_with(path, &|_| true);
    let refused = |path: &Path| assert_eq!(make(path), Err(SystemError::Taken(path.to_owned())), "{path:?}");
    refused(&link);
    refused(&link.join("inner"));
    for far in [r"\\localhost\C$", r"\\?\C:\", r"\\.\pipe\x", r"B:\x"] {
        assert!(!is_in_a_local_disk(Path::new(far)), "{far}");
        refused(Path::new(far));
    }
    // The path that is compared is that of the system, whatever the spelling.
    let short = Path::new(r"C:\PROGRA~1");
    let seen = std::cell::RefCell::new(PathBuf::new());
    let look = |path: &Path| {
        seen.replace(path.to_owned());
        false
    };
    if short.exists() {
        assert!(make_with(short, &look).is_err());
        assert_eq!(*seen.borrow(), programs_folder().expect("a folder"));
    }
    for _ in 0..2 {
        assert_eq!(make(&real), Ok(true));
        std::fs::write(real.join("ornis-backups/kept"), "").expect("written");
    }
    // Case 22g: what `ornis` made, and what an account of the installation owns or is named in.
    refused(&real.join("ornis-backups"));
    let owned = chosen.join("owned");
    std::fs::create_dir(&owned).expect("made");
    let icacls = |arguments: &[&str]| {
        let status = Command::new("icacls")
            .arg(&owned)
            .args(arguments)
            .status()
            .expect("ran");
        assert!(status.success());
    };
    icacls(&["/grant", r"NT SERVICE\ornis-nucifraga:(M)"]);
    refused(&owned);
    icacls(&["/remove", r"NT SERVICE\ornis-nucifraga"]);
    icacls(&["/setowner", r"NT SERVICE\ornis"]);
    refused(&owned);
    // `ornis` only reads the one of another installation: empty it is given to write, and with something in it it is not its own.
    let read = chosen.join("read");
    let inner = read.join("ornis-backups");
    std::fs::create_dir_all(&inner).expect("made");
    for entry in [["/setowner", "*S-1-5-32-544"], ["/grant", r"NT SERVICE\ornis:(RX)"]] {
        let status = Command::new("icacls").arg(&inner).args(entry).status().expect("ran");
        assert!(status.success(), "{entry:?}");
    }
    std::fs::write(inner.join("kept"), "").expect("written");
    refused(&read);
    std::fs::remove_file(inner.join("kept")).expect("removed");
    assert_eq!(make(&read), Ok(true));
    std::fs::write(inner.join("kept"), "").expect("written");
    assert_eq!(make(&read), Ok(true), "made before");
    // The same folder again: nothing is made, and without the file that says which one it is, it may be that of another disk.
    let again = |path: &Path| {
        let inside = Inside {
            name: "ornis-backups",
            services: &services,
            may_be_chosen: &|_| true,
        };
        WindowsGround.give_again(path, &inside)
    };
    assert_eq!(again(&read), Err(SystemError::Taken(read.clone())), "never used");
    std::fs::write(inner.join("ornis-folder.json"), "{}").expect("written");
    assert_eq!(again(&read), Ok(true));
    let empty = chosen.join("empty");
    std::fs::create_dir(&empty).expect("made");
    assert_eq!(again(&empty), Err(SystemError::Taken(empty.clone())));
    assert!(!empty.join("ornis-backups").exists(), "nothing is made");
    // Case 22h: nobody moves the chosen folder while it is open, and a link in place of the new one is
    // never given.
    let person = chosen.join("person");
    std::fs::create_dir(&person).expect("made");
    let replace = |_: &Path| {
        assert!(std::fs::rename(&person, chosen.join("away")).is_err());
        assert!(std::fs::rename(&chosen, r"C:\ornis-away").is_err());
        junction(&person.join("ornis-backups"), &victim);
        true
    };
    let before = owner_of(&victim).expect("an owner");
    assert_eq!(make_with(&person, &replace), Err(SystemError::Taken(person.clone())));
    let list = said("icacls", &[&victim.display().to_string()]);
    assert!(!list.contains("ornis:"), "{list}");
    assert_eq!(owner_of(&victim).expect("an owner"), before);
    std::fs::remove_dir(person.join("ornis-backups")).expect("removed");
    std::fs::remove_dir_all(&chosen).expect("removed");
    manager.remove(&services).expect("removed");
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_2_case_22j_a_folder_open_to_everybody_is_right_and_one_whose_list_names_ornis_is_not() {
    let (manager, services) = installed();
    // The second disk, where this computer has one.
    let disks = [r"C:\", r"D:\"].map(Path::new);
    for disk in disks.into_iter().filter(|disk| is_in_a_local_disk(disk)) {
        let chosen = disk.join(format!("ornis open {}", std::process::id()));
        std::fs::create_dir(&chosen).expect("made");
        let grant = |entry: &str| {
            let status = Command::new("icacls").arg(&chosen).args(["/grant", entry]).status();
            assert!(status.expect("ran").success(), "{entry}");
        };
        // Everybody, and every account that signed in, as Windows makes the folders of a second disk.
        grant("*S-1-1-0:(OI)(CI)(M)");
        grant("*S-1-5-11:(OI)(CI)(M)");
        assert_eq!(make_in(&chosen, &services, &|_| true), Ok(true), "{chosen:?}");
        let made = chosen.join("ornis-backups");
        let list = said("icacls", &[&made.display().to_string()]);
        assert!(list.contains(r"NT SERVICE\ornis:"), "{list}");
        assert!(!list.contains("Everyone") && !list.contains("Authenticated"), "{list}");
        grant(r"NT SERVICE\ornis:(RX)");
        let refused = make_in(&chosen, &services, &|_| true);
        assert_eq!(refused, Err(SystemError::Taken(chosen.clone())));
        std::fs::remove_dir_all(&chosen).expect("removed");
    }
    manager.remove(&services).expect("removed");
}

/// The entries that `icacls` shows of `path`, each in its line, without the path.
fn entries(path: &Path) -> Vec<String> {
    let text = said("icacls", &[&path.display().to_string()]);
    let text = text.replacen(&path.display().to_string(), "", 1);
    let lines = text.lines().map(str::trim).take_while(|line| !line.is_empty());
    lines.map(str::to_owned).collect()
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_2_case_29d_only_the_backups_of_another_folder_are_read_and_nothing_else_changes() {
    let (manager, services) = installed();
    let chosen = PathBuf::from(format!(r"C:\ornis read {}", std::process::id()));
    let folder = chosen.join("ornis-backups");
    let let_read = |path: &Path| {
        let inside = Inside {
            name: "ornis-backups",
            services: &services,
            may_be_chosen: &|_| true,
        };
        WindowsGround.let_read_backups(path, &inside)
    };
    std::fs::create_dir(&chosen).expect("made");
    assert_eq!(let_read(&chosen), Ok(false));
    assert!(!folder.exists(), "nothing is made");
    std::fs::create_dir(&folder).expect("made");
    let named = |day: u8| folder.join(format!("ornis-backup-202612{day}T063000Z.age"));
    let (backup, twice, other, outside) = (named(23), named(24), folder.join("other"), chosen.join("outside"));
    for file in [&backup, &other, &outside] {
        std::fs::write(file, "x").expect("written");
    }
    std::fs::hard_link(&outside, &twice).expect("linked");
    std::os::windows::fs::symlink_file(&outside, named(25)).expect("linked");
    junction(&named(26), &chosen);
    // One with an entry of its own and a refusal, besides what comes from above.
    for entry in [["/grant", "*S-1-5-32-546:(R)"], ["/deny", "*S-1-5-32-546:(W)"]] {
        let status = Command::new("icacls").arg(&backup).args(entry).status().expect("ran");
        assert!(status.success());
    }
    let all = [&backup, &folder, &other, &outside, &chosen];
    let before = all.map(|path| (entries(path), owner_of(path).expect("an owner")));
    for _ in 0..2 {
        assert_eq!(let_read(&chosen), Ok(true));
        let after = all.map(|path| (entries(path), owner_of(path).expect("an owner")));
        for (place, (before, after)) in before.iter().zip(&after).enumerate() {
            assert_eq!(before.1, after.1, "the owner stays");
            let added: Vec<&String> = after.0.iter().filter(|entry| !before.0.contains(entry)).collect();
            let rights = [Some("(R)"), Some("(RX)"), None, None, None][place];
            let expected = rights.map(|rights| format!(r"NT SERVICE\ornis:{rights}"));
            assert_eq!(added, expected.iter().collect::<Vec<_>>(), "{after:?}");
            assert_eq!(after.0.len(), before.0.len() + added.len(), "{after:?}");
        }
    }
    // A link in the place of the folder is never followed.
    let linked = chosen.join("linked");
    std::fs::create_dir(&linked).expect("made");
    junction(&linked.join("ornis-backups"), &folder);
    assert_eq!(let_read(&linked), Ok(false));
    std::fs::remove_dir_all(&chosen).expect("removed");
    manager.remove(&services).expect("removed");
}

/// A virtual disk with one volume, taken out when it drops.
struct Disk {
    file: PathBuf,
    letter: char,
}

impl Disk {
    fn new(letter: char, format: &str) -> Self {
        let file = PathBuf::from(format!(r"C:\ornis-disk-{format}-{}.vhd", std::process::id()));
        let disk = Self { file, letter };
        disk.part(&format!(
            "create vdisk file=\"{0}\" maximum=256 type=expandable\nselect vdisk file=\"{0}\"\nattach vdisk\n\
             create partition primary\nformat fs={format} quick\nassign letter={letter}\n",
            disk.file.display()
        ));
        disk
    }

    /// Let the tool of the system for disks run `script`.
    fn part(&self, script: &str) -> bool {
        let name = self.file.with_extension("txt");
        std::fs::write(&name, script).expect("written");
        let status = Command::new("diskpart").arg("/s").arg(&name).status();
        std::fs::remove_file(&name).expect("removed");
        status.is_ok_and(|status| status.success())
    }

    fn root(&self) -> PathBuf {
        PathBuf::from(format!(r"{}:\", self.letter))
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _out = self.part(&format!(
            "select vdisk file=\"{}\"\ndetach vdisk\n",
            self.file.display()
        ));
        let _removed = std::fs::remove_file(&self.file);
    }
}

#[test]
#[ignore = "it attaches disks to this computer: `just system` runs it"]
fn prc_5_2_cases_22k_and_22l_a_disk_without_owners_serves_only_for_the_backups_and_one_of_fat32_never() {
    let (manager, services) = installed();
    let exfat = Disk::new('R', "exfat");
    assert!(is_in_a_local_disk(&exfat.root()), "the disk is there");
    let seals = make_for(false, &exfat.root(), &services, &|_| true);
    assert_eq!(seals, Err(SystemError::Unfit(Unfit::NoOwners)));
    let made = exfat.root().join("ornis-backups");
    assert!(!made.exists());
    for _ in 0..2 {
        assert_eq!(make_in(&exfat.root(), &services, &|_| true), Ok(false));
        std::fs::write(made.join("kept"), "").expect("written");
    }
    let fat32 = Disk::new('S', "fat32");
    assert!(is_in_a_local_disk(&fat32.root()), "the disk is there");
    for may_lack_owners in [true, false] {
        let refused = make_for(may_lack_owners, &fat32.root(), &services, &|_| true);
        assert_eq!(refused, Err(SystemError::Unfit(Unfit::Fat32)));
    }
    assert!(!fat32.root().join("ornis-backups").exists());
    manager.remove(&services).expect("removed");
}
