//! The folder of the backups on the real Windows, with the real accounts of the services (PRC-5.2,
//! operation 8). `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::Layout;
use ornis_services::{Ground, Inside, ServiceManager, SystemError, WindowsGround, WindowsServices};
use ornis_windows::{data_folder, is_in_a_local_disk, owner_of, programs_folder};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What a tool of the system says.
fn said(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().expect("ran");
    String::from_utf8_lossy(&output.stdout).into_owned()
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
    let layout = Layout::windows(&programs_folder().expect("a folder"), &data_folder().expect("a folder"));
    let services = support::installation_in(layout.clone()).services();
    let manager = WindowsServices::new(layout);
    manager.install(&services).expect("installed");
    let chosen = PathBuf::from(format!(r"C:\ornis chosen {}", std::process::id()));
    let (real, link, victim) = (chosen.join("real"), chosen.join("link"), chosen.join("victim"));
    for folder in [&real.join("inner"), &victim] {
        std::fs::create_dir_all(folder).expect("made");
    }
    junction(&link, &real);
    let make_with = |path: &Path, may_be_chosen: &dyn Fn(&Path) -> bool| {
        let inside = Inside {
            name: "ornis-backups",
            services: &services,
            may_be_chosen,
        };
        WindowsGround.make_inside(path, &inside)
    };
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
        assert_eq!(make(&real), Ok(()));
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
