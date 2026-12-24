//! The suites that every implementation of the doors passes, the one of the tests included
//! (ARC-2.2). The real ones run with `just system`: they make accounts and services.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::{Folder, Installation, Owner, Purpose, ServiceName, folders_of};
use ornis_services::{
    Ground, Phase, Power, ServiceManager, SimulatedGround, SimulatedServices, SystemError, SystemFault,
};
use std::path::Path;
use support::{OWNER, installation};

/// Every folder is made once more without a change, and the secrets are replaced and removed.
fn the_ground_conforms(ground: &dyn Ground, installation: &Installation, content_of: &dyn Fn(&Path) -> Vec<u8>) {
    let folders = folders_of(installation);
    assert_eq!(ground.check(&folders), Ok(()));
    for _ in 0..2 {
        assert_eq!(ground.make(&folders), Ok(()));
    }
    let folder = folders
        .iter()
        .find(|folder| folder.owner == OWNER && folder.purpose == Purpose::Secrets);
    let folder = folder.expect("a secret folder");
    let secret = folder.path.join("keys.sessions");
    assert_eq!(ground.has_secret(&secret), Ok(false));
    assert_eq!(ground.read_secret(&secret), Ok(None));
    for content in [&b"one"[..], b"two"] {
        assert_eq!(ground.write_secrets(folder, &[("keys.sessions", content)]), Ok(()));
        assert_eq!(ground.has_secret(&secret), Ok(true));
        assert_eq!(ground.read_secret(&secret), Ok(Some(content.to_vec())));
    }
    // Neither of two takes its place when one of them cannot be written (PRC-5.7).
    let pair: [(&str, &[u8]); 2] = [("keys.sessions", b"three"), ("no/such/folder", b"x")];
    assert!(ground.write_secrets(folder, &pair).is_err());
    assert_eq!(content_of(&secret), b"two");
    let absent = Folder {
        path: installation.layout().secrets(Owner::Provider),
        ..folder.clone()
    };
    assert!(ground.write_secrets(&absent, &[("x", b"x")]).is_err());
    for _ in 0..2 {
        assert_eq!(ground.remove(&folders), Ok(()));
    }
    assert_eq!(ground.has_secret(&secret), Ok(false));
}

/// Install, start, stop, remove, and what each says meanwhile.
fn the_manager_conforms(manager: &dyn ServiceManager, installation: &Installation) {
    let services = installation.services();
    let service = OWNER.service();
    assert_eq!(manager.status(&service), Err(SystemError::Unknown));
    assert!(manager.start(&service).is_err() && manager.stop(&service).is_err());
    for _ in 0..2 {
        assert_eq!(manager.install(&services), Ok(()));
    }
    assert_eq!(manager.status(&service).map(|status| status.phase), Ok(Phase::Stopped));
    for _ in 0..2 {
        assert_eq!(manager.remove(&services), Ok(()));
    }
    assert_eq!(manager.status(&service), Err(SystemError::Unknown));
}

#[test]
fn arc_2_2_case_4_the_simulated_doors_conform() {
    let installation = installation(Path::new("/"));
    let ground = SimulatedGround::default();
    the_ground_conforms(&ground, &installation, &|path| ground.secrets()[path].1.clone());
    the_manager_conforms(&SimulatedServices::default(), &installation);
}

#[test]
fn arc_4_4_the_simulated_doors_fail_and_lose_their_power_at_a_chosen_call() {
    let services = installation(Path::new("/")).services();
    let power = Power::default();
    let manager = SimulatedServices::new(power.clone());
    for (fault, there, off) in [
        (SystemFault::Fail, false, false),
        (SystemFault::CutBefore, false, true),
        (SystemFault::CutAfter, true, true),
    ] {
        manager.remove(&services).expect("removed");
        power.fault_at(1, fault);
        assert!(manager.install(&services).is_err());
        let there_now = manager
            .installed()
            .iter()
            .any(|service| service.name == ServiceName::ornis());
        assert_eq!((there_now, power.is_off()), (there, off), "{fault:?}");
        assert_eq!(manager.start(&ServiceName::ornis()).is_err(), !there || off);
        power.start_again();
    }
}

#[test]
fn prc_5_9_case_19d_a_folder_of_a_person_is_refused_and_named() {
    let installation = installation(Path::new("/"));
    let ground = SimulatedGround::default();
    ground.take("/var/lib/ornis");
    let folders = folders_of(&installation);
    assert_eq!(ground.check(&folders), Err(SystemError::Taken("/var/lib/ornis".into())));
    assert!(folders.iter().any(|folder| folder.purpose == Purpose::Private));
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use ornis_module::Layout;
    use ornis_services::{LinuxGround, Systemd};

    #[test]
    #[ignore = "it makes accounts, folders and services of the system: `just system` runs it"]
    fn arc_2_2_case_4_the_doors_of_linux_conform() {
        let installation = installation(Path::new("/"));
        let manager = Systemd::new(Layout::linux(Path::new("/")));
        the_manager_conforms(&manager, &installation);
        // The accounts of the folders are those of the services.
        manager.install(&installation.services()).expect("installed");
        the_ground_conforms(&LinuxGround, &installation, &|path| {
            std::fs::read(path).expect("readable")
        });
        manager.remove(&installation.services()).expect("removed");
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use ornis_module::Layout;
    use ornis_services::{WindowsGround, WindowsServices};
    use ornis_windows::{data_folder, programs_folder};

    #[test]
    #[ignore = "it makes folders and services of the system: `just system` runs it"]
    fn arc_2_2_case_4_the_doors_of_windows_conform() {
        let (programs, data) = (programs_folder().expect("a folder"), data_folder().expect("a folder"));
        let layout = Layout::windows(&programs, &data);
        let installation = support::installation_in(layout.clone());
        let manager = WindowsServices::new(layout);
        the_manager_conforms(&manager, &installation);
        // The accounts of the folders are those of the services.
        manager.install(&installation.services()).expect("installed");
        the_ground_conforms(&WindowsGround, &installation, &|path| {
            std::fs::read(path).expect("readable")
        });
        manager.remove(&installation.services()).expect("removed");
    }
}
