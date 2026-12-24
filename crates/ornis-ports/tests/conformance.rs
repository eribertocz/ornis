//! The suite that every implementation of the ports passes, the one of the tests included (ARC-2.2).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_ports::{Holder, Ports, SimulatedPorts, shown};

/// A port that is free, held by this process and free again. `hold` holds one and says which.
fn it_conforms(ports: &dyn Ports, hold: &dyn Fn() -> (u16, Box<dyn FnOnce()>), name: &str) {
    let (port, free) = hold();
    let holder = ports.holder(port).expect("readable").expect("held");
    assert!(!holder.is_own);
    let shown = holder.name.expect("a name");
    assert_eq!(shown, name);
    free();
    assert_eq!(ports.holder(port), Ok(None));
}

#[test]
fn arc_2_2_case_4_the_simulated_ports_conform() {
    let ports = SimulatedPorts::default();
    let hold = || {
        let name = Some("nginx".to_owned());
        ports.hold(443, Holder { name, is_own: false });
        let ports = ports.clone();
        (443, Box::new(move || ports.free(443)) as Box<dyn FnOnce()>)
    };
    it_conforms(&ports, &hold, "nginx");
    ports.hide(true);
    assert!(ports.holder(443).is_err());
}

/// The name of this program as a person is told it: that of its file, or of the service that started it, as the
/// kernel says it to the program itself. The runner of CI is such a service.
#[cfg(any(target_os = "linux", windows))]
fn this_program() -> String {
    #[cfg(target_os = "linux")]
    {
        let groups = std::fs::read_to_string("/proc/self/cgroup").expect("readable");
        let service = groups.lines().find_map(|line| {
            let parts = line.rsplit(['/', ':']);
            parts.filter_map(|part| part.strip_suffix(".service")).next()
        });
        if let Some(service) = service.filter(|name| !name.starts_with("user@")) {
            return service.to_owned();
        }
    }
    let program = std::env::current_exe().expect("a program");
    program.file_name().expect("a name").to_string_lossy().into_owned()
}

#[cfg(any(target_os = "linux", windows))]
#[test]
fn arc_2_2_case_4_and_ins_5_1_the_ports_of_this_computer_name_the_program() {
    #[cfg(target_os = "linux")]
    let ports = ornis_ports::LinuxPorts::new(vec!["ornis".to_owned()]);
    #[cfg(windows)]
    let ports = ornis_ports::WindowsPorts::new(r"C:\Program Files\Ornis\programs".into());
    for address in ["127.0.0.1", "0.0.0.0", "::1"] {
        // A computer without IPv6 has nothing to try there.
        let Ok(listener) = std::net::TcpListener::bind((address, 0)) else {
            assert_eq!(address, "::1");
            continue;
        };
        let port = listener.local_addr().expect("an address").port();
        let listener = std::cell::Cell::new(Some(listener));
        let hold = || {
            let listener = listener.take();
            (port, Box::new(move || drop(listener)) as Box<dyn FnOnce()>)
        };
        it_conforms(&ports, &hold, &this_program());
    }
}

#[test]
fn ins_5_6_a_program_chooses_no_text_that_deceives() {
    assert_eq!(shown("nginx"), Some("nginx".into()));
    assert_eq!(shown("evil\n\u{202e}txt.exe\u{7}"), Some("eviltxt.exe".into()));
    assert_eq!(shown("<script>alert(1)</script>"), Some("scriptalert(1)script".into()));
    assert_eq!(shown("\0\t"), None);
    assert_eq!(shown(&"a".repeat(1000)).map(|name| name.len()), Some(64));
}
