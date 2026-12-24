//! The names follow the computer (NET-2.1, NET-2.2, NET-2.8). One suite passes on a network in memory and on
//! a real one, where a second computer asks.
#![allow(clippy::expect_used, reason = "tests: a failed expectation is a failed test")]

use ornis_names::{
    InstallationName, NetworkQuestion, OwnAddress, Publication, Publisher, ServiceName, SimulatedNetwork,
    StartResponder, TakenName,
};
use std::any::Any;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

#[cfg(target_os = "linux")]
#[path = "../../../tests/network/computers.rs"]
mod computers;

/// The addresses of the computer of the installation and of another device.
const OWN: Ipv4Addr = Ipv4Addr::new(10, 98, 0, 2);
const OTHER: Ipv4Addr = Ipv4Addr::new(10, 98, 0, 1);

/// The start of the clock.
const START: Duration = Duration::ZERO;

fn installation() -> InstallationName {
    InstallationName::parse("tejidos").expect("a name")
}

/// The five names on the network with `address`.
const fn all_at(address: Ipv4Addr) -> Publication {
    Publication::On {
        address,
        published: 5,
        taken: Vec::new(),
    }
}

/// The network of the suite, as another device sees it.
trait Network: Sync {
    fn own(&self) -> OwnAddress;
    fn start(&self) -> Box<dyn StartResponder>;
    fn question(&self) -> Box<dyn NetworkQuestion>;
    /// The address that the other device hears for `host`.
    fn heard(&self, host: &str) -> Option<IpAddr>;
    /// The other device answers `host` while the result is kept.
    fn other_answers(&self, host: &str) -> Box<dyn Any>;
}

fn conforms(network: &dyn Network) {
    let own = network.own();
    let names = ServiceName::all(&installation());
    let mut publisher = Publisher::new(&installation(), network.start(), network.question());
    assert_eq!(publisher.publication(), &Publication::Waiting);
    let published = all_at(own.address);
    let hears = |expected: Option<Ipv4Addr>| {
        let heard = std::thread::scope(|scope| {
            let ask = |name: &ServiceName| {
                let host = name.host();
                scope.spawn(move || network.heard(&host))
            };
            names.each_ref().map(ask).map(|asked| asked.join().expect("asked"))
        });
        assert_eq!(heard, [expected.map(IpAddr::V4); 5]);
    };

    publisher.follow(Some(own), false, START);
    assert_eq!(publisher.publication(), &published);
    hears(Some(own.address));
    assert_eq!(
        network.heard("another-tejidos.local"),
        None,
        "no other name is answered"
    );
    publisher.check(START);
    assert_eq!(publisher.publication(), &published);
    publisher.follow(Some(own), true, START);
    assert_eq!(publisher.publication(), &published, "again, after waking up");
    hears(Some(own.address));

    publisher.follow(None, false, START);
    assert_eq!(publisher.publication(), &Publication::NoAddress);
    hears(None);

    // NET-2.2: the name of another device is never taken nor changed, and only it is withdrawn.
    let taken = names.last().expect("a name");
    let other = network.other_answers(&taken.host());
    publisher.follow(Some(own), false, START);
    let one_taken = Publication::On {
        address: own.address,
        published: 4,
        taken: vec![TakenName {
            name: taken.clone(),
            address: Some(OTHER.into()),
        }],
    };
    assert_eq!(publisher.publication(), &one_taken);
    assert_eq!(network.heard(&taken.host()), Some(OTHER.into()));
    assert_eq!(
        network.heard(&names.first().expect("a name").host()),
        Some(own.address.into())
    );
    publisher.follow(Some(own), false, START);
    assert_eq!(publisher.publication(), &one_taken, "tried again, and still taken");
    drop(other);
    publisher.follow(Some(own), false, START);
    assert_eq!(
        publisher.publication(),
        &published,
        "without a person, once the name is free"
    );
    drop(publisher);
    hears(None);
}

impl Network for SimulatedNetwork {
    fn own(&self) -> OwnAddress {
        OwnAddress { address: OWN, index: 2 }
    }

    fn start(&self) -> Box<dyn StartResponder> {
        Box::new(self.clone())
    }

    fn question(&self) -> Box<dyn NetworkQuestion> {
        Box::new(self.clone())
    }

    fn heard(&self, host: &str) -> Option<IpAddr> {
        Self::heard(self, host).first().copied()
    }

    fn other_answers(&self, host: &str) -> Box<dyn Any> {
        Box::new(self.answer(host, OTHER.into()))
    }
}

#[test]
fn net_2_1_the_names_conform_in_memory() {
    conforms(&SimulatedNetwork::default());
}

fn publisher(network: &SimulatedNetwork) -> Publisher {
    Publisher::new(&installation(), Box::new(network.clone()), Box::new(network.clone()))
}

fn at(last: u8) -> OwnAddress {
    OwnAddress {
        address: Ipv4Addr::new(10, 98, 0, last),
        index: 2,
    }
}

#[test]
fn net_2_8_the_names_follow_the_address() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    let host = ServiceName::all(&installation()).first().expect("a name").host();
    for last in [2, 7, 2] {
        publisher.follow(Some(at(last)), false, START);
        assert_eq!(publisher.publication(), &all_at(at(last).address));
        assert_eq!(
            network.heard(&host),
            [IpAddr::V4(at(last).address)],
            "only the new address"
        );
    }
}

#[test]
fn net_2_8_names_that_were_lost_are_published_again() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    publisher.follow(Some(at(2)), false, START);
    network.forget();
    publisher.check(START);
    assert_eq!(publisher.publication(), &all_at(at(2).address));
    for name in ServiceName::all(&installation()) {
        assert_eq!(network.heard(&name.host()), [IpAddr::V4(at(2).address)]);
    }
    network.set_failing(true);
    publisher.follow(Some(at(3)), false, START);
    let nothing = Publication::On {
        address: at(3).address,
        published: 0,
        taken: Vec::new(),
    };
    assert_eq!(publisher.publication(), &nothing);
    network.set_failing(false);
    publisher.follow(Some(at(3)), false, START);
    assert_eq!(publisher.publication(), &all_at(at(3).address));
}

#[test]
fn net_2_2_a_device_that_takes_a_name_later_is_found() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    publisher.follow(Some(at(2)), false, START);
    let name = ServiceName::all(&installation()).first().expect("a name").clone();
    let _other = network.answer(&name.host(), OTHER.into());
    publisher.check(START);
    let taken = TakenName {
        name: name.clone(),
        address: Some(OTHER.into()),
    };
    let one_taken = Publication::On {
        address: at(2).address,
        published: 4,
        taken: vec![taken],
    };
    assert_eq!(publisher.publication(), &one_taken);
    assert_eq!(network.heard(&name.host()), [IpAddr::V4(OTHER)]);
    let another = ServiceName::all(&installation()).last().expect("a name").host();
    assert_eq!(network.heard(&another), [IpAddr::V4(at(2).address)]);
}

#[test]
fn net_2_2_an_address_that_this_computer_lost_is_of_another_device_after_120_seconds() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    publisher.follow(Some(at(2)), false, START);
    let moved = Duration::from_secs(1000);
    publisher.follow(Some(at(7)), false, moved);
    // The router gave the old address to another device, which answers one of the names with it.
    let name = ServiceName::all(&installation()).first().expect("a name").clone();
    let _other = network.answer(&name.host(), at(2).address.into());
    publisher.follow(Some(at(7)), false, moved + Duration::from_secs(119));
    publisher.check(moved + Duration::from_secs(119));
    assert_eq!(
        publisher.publication(),
        &all_at(at(7).address),
        "a memory of the network"
    );
    publisher.follow(Some(at(7)), false, moved + Duration::from_secs(120));
    publisher.check(moved + Duration::from_secs(120));
    let taken = TakenName {
        name,
        address: Some(at(2).address.into()),
    };
    let one_taken = Publication::On {
        address: at(7).address,
        published: 4,
        taken: vec![taken],
    };
    assert_eq!(publisher.publication(), &one_taken);
}

#[cfg(target_os = "linux")]
mod real {
    //! Two computers on one cable.

    use super::{Any, IpAddr, Network, OTHER, OWN, START, all_at, conforms, installation};
    use crate::computers::{ADAPTER, Computers, alone, ip};
    use ornis_names::{
        Interfaces, MulticastQuestion, NameQuestion, NetworkQuestion, OwnAddress, OwnResponder, Proof, Publication,
        Publisher, Responder, ResponderError, ResponderKind, ResponderQuestion, ServiceName, SharedResponder,
        StartResponder, SystemInterfaces, SystemResponders, TakenName, own_address, system_responder,
    };
    use std::io::{BufRead, BufReader, Lines, Read};
    use std::net::Ipv4Addr;
    use std::process::{Child, ChildStdout, Command, Stdio};
    use std::time::{Duration, Instant};

    /// The variables that give this program the part of the second computer.
    const ASK: &str = "ORNIS_TEST_ASK";
    const ANSWER: &str = "ORNIS_TEST_ANSWER";
    const FROM: &str = "ORNIS_TEST_FROM";

    #[allow(clippy::print_stdout, reason = "what the first computer reads of the second")]
    /// Play the part of the second computer, when this process was started for it.
    fn is_other() -> bool {
        let from = std::env::var(FROM).ok().and_then(|text| text.parse::<Ipv4Addr>().ok());
        let Some(from) = from else {
            return false;
        };
        if let Ok(host) = std::env::var(ASK) {
            match MulticastQuestion::SOON.prove(&host, from.into()) {
                Proof::Taken(address) => println!("\nheard {address}"),
                Proof::Answered => println!("\nheard {from}"),
                Proof::Silent => println!("\nheard nothing"),
            }
        }
        if let Ok(host) = std::env::var(ANSWER) {
            let names = ServiceName::all(&installation());
            let name = names.iter().find(|name| name.host() == host).expect("a name");
            let responder = OwnResponder::on(from).expect("started");
            let held = responder.register(name, &[from.into()]).expect("registered");
            println!("\nanswers");
            let _until_the_end = std::io::stdin().read(&mut [0]);
            drop(held);
            responder.close();
            std::thread::sleep(Duration::from_millis(500));
        }
        true
    }

    /// The program of the second computer, whose output stays open until it ends.
    struct Device {
        program: Child,
        _output: Lines<BufReader<ChildStdout>>,
    }

    impl Drop for Device {
        fn drop(&mut self) {
            drop(self.program.stdin.take());
            let _ended = self.program.wait();
        }
    }

    struct Real {
        computers: Computers,
        test: &'static str,
    }

    impl Real {
        /// This program again, on the second computer.
        fn other(&self, from: Ipv4Addr) -> Command {
            let program = std::env::current_exe().expect("a program");
            let mut command = self.computers.on_other(&program.to_string_lossy());
            command
                .args(["--ignored", "--exact", "--nocapture", self.test])
                .env(FROM, from.to_string());
            command
        }

        /// What the second computer hears for `host` through its adapter with the address `from`.
        fn heard_from(&self, from: Ipv4Addr, host: &str) -> Option<IpAddr> {
            let output = self.other(from).env(ASK, host).output().expect("ran");
            let said = String::from_utf8_lossy(&output.stdout).into_owned();
            let line = said
                .lines()
                .find_map(|line| line.strip_prefix("heard "))
                .expect("an answer");
            line.parse().ok()
        }
    }

    /// The own responder, also where the system has one.
    struct OwnOnly;

    impl StartResponder for OwnOnly {
        fn start(&self, own: OwnAddress) -> Result<SharedResponder, ResponderError> {
            Ok(Box::new(OwnResponder::on(own.address)?))
        }
    }

    impl Network for Real {
        fn own(&self) -> OwnAddress {
            own_address(&SystemInterfaces.list().expect("listed")).expect("an address")
        }

        fn start(&self) -> Box<dyn StartResponder> {
            if system_responder().is_some() {
                Box::new(SystemResponders)
            } else {
                Box::new(OwnOnly)
            }
        }

        fn question(&self) -> Box<dyn NetworkQuestion> {
            Box::new(ResponderQuestion)
        }

        fn heard(&self, host: &str) -> Option<IpAddr> {
            self.heard_from(OTHER, host)
        }

        fn other_answers(&self, host: &str) -> Box<dyn Any> {
            let mut command = self.other(OTHER);
            command.env(ANSWER, host).stdin(Stdio::piped()).stdout(Stdio::piped());
            let mut child = command.spawn().expect("started");
            let mut lines = BufReader::new(child.stdout.take().expect("its output")).lines();
            assert!(lines.by_ref().map_while(Result::ok).any(|line| line == "answers"));
            Box::new(Device {
                program: child,
                _output: lines,
            })
        }
    }

    #[test]
    #[ignore = "needs an administrator: it makes a second computer (just system)"]
    fn net_2_1_the_names_conform_to_a_second_computer() {
        let test = "real::net_2_1_the_names_conform_to_a_second_computer";
        if is_other() {
            return;
        }
        if let Some(computers) = alone(test) {
            assert!(system_responder().is_none());
            conforms(&Real { computers, test });
        }
    }

    /// A program of the system, stopped at the end.
    struct Running(Child);

    impl Drop for Running {
        fn drop(&mut self) {
            let _stopped = self.0.kill();
            let _ended = self.0.wait();
        }
    }

    fn start(program: &str, arguments: &[&str]) -> Running {
        Running(Command::new(program).args(arguments).spawn().expect("installed"))
    }

    /// Avahi with the lines `publish` in its settings. The computer of the test has its own `/run` and `/etc`:
    /// neither program meets one of the runner.
    fn start_avahi(publish: &[&str]) -> [Running; 2] {
        if !publish.is_empty() {
            let settings = format!("[publish]\n{}\n", publish.join("\n"));
            std::fs::write("/etc/avahi/avahi-daemon.conf", settings).expect("written");
        }
        std::fs::create_dir_all("/run/dbus").expect("a folder");
        let bus = start("dbus-daemon", &["--system", "--nofork", "--nopidfile"]);
        std::thread::sleep(Duration::from_secs(1));
        [
            start("avahi-daemon", &["--no-drop-root", "--no-chroot", "--no-rlimits"]),
            bus,
        ]
    }

    #[test]
    #[ignore = "needs an administrator: it makes a second computer (just system)"]
    fn net_2_1_case_2k_a_responder_of_the_system_that_refuses_to_publish_is_not_used() {
        let test = "real::net_2_1_case_2k_a_responder_of_the_system_that_refuses_to_publish_is_not_used";
        if is_other() {
            return;
        }
        let Some(computers) = alone(test) else {
            return;
        };
        let _programs = start_avahi(&["disable-publishing=yes"]);
        let end = Instant::now() + Duration::from_secs(20);
        let is_there = || {
            let asked = ["--system", "--print-reply", "--dest=org.freedesktop.Avahi", "/"];
            let mut command = Command::new("dbus-send");
            command.args(asked).arg("org.freedesktop.Avahi.Server.GetVersionString");
            command.output().expect("installed").status.success()
        };
        while !is_there() {
            assert!(Instant::now() < end, "Avahi runs");
            std::thread::sleep(Duration::from_millis(200));
        }
        assert!(system_responder().is_none() && SystemResponders::needs_own());
        let real = Real { computers, test };
        let host = ServiceName::all(&installation()).first().expect("a name").host();
        let mut publisher = Publisher::new(&installation(), Box::new(SystemResponders), real.question());
        publisher.follow(Some(real.own()), false, START);
        assert_eq!(publisher.publication(), &all_at(OWN));
        assert_eq!(real.heard(&host), Some(OWN.into()));
    }

    /// One of the names is of the second computer, behind the firewall that `close` puts in force: its address is
    /// found, and the other four are answered.
    fn one_is_disputed(test: &'static str, close: &dyn Fn() -> Vec<Running>) {
        if is_other() {
            return;
        }
        let Some(computers) = alone(test) else {
            return;
        };
        let real = Real { computers, test };
        let _firewall = close();
        let names = ServiceName::all(&installation());
        let [first, others @ ..] = &names;
        let _other = real.other_answers(&first.host());
        let mut publisher = Publisher::new(&installation(), real.start(), real.question());
        publisher.follow(Some(real.own()), false, START);
        let taken = TakenName {
            name: first.clone(),
            address: Some(OTHER.into()),
        };
        let one_taken = Publication::On {
            address: OWN,
            published: 4,
            taken: vec![taken],
        };
        assert_eq!(publisher.publication(), &one_taken);
        assert_eq!(real.heard(&first.host()), Some(OTHER.into()));
        for name in others {
            assert_eq!(real.heard(&name.host()), Some(OWN.into()), "{}", name.host());
        }
    }

    fn done(program: &str, arguments: &[&str]) {
        let output = Command::new(program).args(arguments).output().expect("installed");
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "{program} {arguments:?}: {said}");
    }

    #[test]
    #[ignore = "needs an administrator: it makes a second computer (just system)"]
    fn net_2_2_case_2j_one_disputed_name_with_ufw() {
        one_is_disputed("real::net_2_2_case_2j_one_disputed_name_with_ufw", &|| {
            done("ufw", &["--force", "enable"]);
            Vec::new()
        });
    }

    #[test]
    #[ignore = "needs an administrator: it makes a second computer (just system)"]
    fn net_2_2_case_2j_one_disputed_name_with_firewalld() {
        one_is_disputed("real::net_2_2_case_2j_one_disputed_name_with_firewalld", &|| {
            std::fs::create_dir_all("/run/dbus").expect("a folder");
            let bus = start("dbus-daemon", &["--system", "--nofork", "--nopidfile"]);
            std::thread::sleep(Duration::from_secs(1));
            let firewalld = start("/usr/sbin/firewalld", &["--nofork", "--nopid"]);
            let end = Instant::now() + Duration::from_secs(60);
            let is_there = || {
                Command::new("firewall-cmd")
                    .arg("--state")
                    .output()
                    .expect("ran")
                    .status
                    .success()
            };
            while !is_there() {
                assert!(Instant::now() < end, "firewalld runs");
                std::thread::sleep(Duration::from_millis(500));
            }
            // As operation 4 leaves it: the names are open.
            done(
                "firewall-cmd",
                &["--zone=public", &format!("--change-interface={ADAPTER}")],
            );
            done("firewall-cmd", &["--zone=public", "--add-port=5353/udp"]);
            vec![firewalld, bus]
        });
    }

    #[test]
    #[ignore = "needs an administrator: it makes a second computer (just system)"]
    fn net_2_1_the_names_conform_with_the_responder_of_the_system() {
        let test = "real::net_2_1_the_names_conform_with_the_responder_of_the_system";
        if is_other() {
            return;
        }
        let Some(computers) = alone(test) else {
            return;
        };
        let _programs = start_avahi(&[]);
        let end = Instant::now() + Duration::from_secs(20);
        while system_responder().map(|responder| responder.kind()) != Some(ResponderKind::Avahi) {
            assert!(Instant::now() < end, "Avahi runs");
            std::thread::sleep(Duration::from_millis(200));
        }
        conforms(&Real { computers, test });
    }

    #[test]
    #[ignore = "needs an administrator: it makes a second computer (just system)"]
    fn net_2_8_the_names_follow_a_real_address_within_30_seconds() {
        let test = "real::net_2_8_the_names_follow_a_real_address_within_30_seconds";
        if is_other() {
            return;
        }
        let Some(computers) = alone(test) else {
            return;
        };
        let real = Real { computers, test };
        let host = ServiceName::all(&installation()).first().expect("a name").host();
        // A VPN that takes the whole traffic, and the bridge of a program of containers, which reaches a
        // device of its own.
        ip("tuntap add vpn mode tun");
        ip("address add 10.8.0.2/24 dev vpn");
        ip("link set vpn up");
        ip("route add 0.0.0.0/1 dev vpn");
        ip("route add 128.0.0.0/1 dev vpn");
        ip("link add containers type bridge");
        ip("address add 172.17.0.1/16 dev containers");
        real.computers
            .ip_of_other("link add inside type veth peer name outside");
        let process = std::process::id().to_string();
        let namespace = Command::new("ip").args(["netns", "identify", &process]).output();
        let own = String::from_utf8(namespace.expect("ran").stdout).expect("a name");
        real.computers
            .ip_of_other(&format!("link set outside netns {}", own.trim()));
        ip("link set outside master containers up");
        ip("link set containers up");
        real.computers.ip_of_other("address add 172.17.0.2/16 dev inside");
        real.computers.ip_of_other("link set inside multicast on up");

        let mut publisher = Publisher::new(&installation(), real.start(), real.question());
        let mut follow = || {
            let own = own_address(&SystemInterfaces.list().expect("listed"));
            publisher.follow(own, false, START);
            publisher.publication().clone()
        };
        assert_eq!(follow(), all_at(OWN));
        assert_eq!(real.heard(&host), Some(OWN.into()));
        assert_eq!(
            real.heard_from(Ipv4Addr::new(172, 17, 0, 2), &host),
            None,
            "never to a virtual adapter"
        );

        let new = Ipv4Addr::new(10, 98, 0, 77);
        let changed = Instant::now();
        ip(&format!("address flush dev {ADAPTER}"));
        ip(&format!("address add {new}/24 dev {ADAPTER}"));
        ip(&format!("route add default via {OTHER}"));
        assert_eq!(follow(), all_at(new));
        assert_eq!(real.heard(&host), Some(new.into()));
        assert!(changed.elapsed() < Duration::from_secs(30), "{:?}", changed.elapsed());

        ip(&format!("address flush dev {ADAPTER}"));
        assert_eq!(
            follow(),
            Publication::NoAddress,
            "neither the VPN nor the bridge takes its place"
        );
    }
}
