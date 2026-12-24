//! The network of `ornis` as another computer finds it, through the real firewall (NET-2.1, NET-4.5, NET-5.1): two
//! network namespaces on one cable. `just system` runs it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/callers.rs"]
mod callers;
#[path = "../../../tests/network/computers.rs"]
mod computers;

use callers::{FOR_OTHERS, address_of, helper, installation, now, root_of, updater};
use computers::{Computers, OTHER, OTHER_PUBLIC, OWN, OWN_PUBLIC, alone};
use ornis::network::{NetworkDoors, NetworkWatch};
use ornis::office::Office;
use ornis::service_watch::Services;
use ornis_clock::{ManualClock, SystemMonotonic};
use ornis_firewall::{HostFirewall, LinuxFirewall, Policy, Port, Ranges, Reach, Transport};
use ornis_module::Layout;
use ornis_names::{
    InstallationName, MulticastQuestion, NameQuestion, Proof, Publisher, ROOT_PORT, ResponderQuestion, ServiceName,
    SystemInterfaces, SystemResponders,
};
use ornis_ports::LinuxPorts;
use ornis_random::CountingRandomness;
use ornis_services::SimulatedServices;
use std::net::IpAddr;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The variables that give this program the part of the second computer: a name, and its own address.
const ASK: &str = "ORNIS_TEST_ASK";
const FROM: &str = "ORNIS_TEST_FROM";

/// Ask for a name as the second computer, when this process was started for it.
#[allow(clippy::print_stdout, reason = "what the first computer reads of the second")]
fn is_other() -> bool {
    let (Ok(host), Ok(from)) = (std::env::var(ASK), std::env::var(FROM)) else {
        return false;
    };
    match MulticastQuestion::SOON.prove(&host, from.parse().expect("an address")) {
        Proof::Taken(address) => println!("\nheard {address}"),
        Proof::Answered | Proof::Silent => println!("\nheard nothing"),
    }
    true
}

struct SecondComputer {
    computers: Computers,
    test: &'static str,
}

impl SecondComputer {
    /// What the second computer hears for `host`, asked from its address `from`.
    fn heard(&self, from: &str, host: &str) -> Option<IpAddr> {
        let program = std::env::current_exe().expect("a program");
        let mut command = self.computers.on_other(&program.to_string_lossy());
        command.args(["--ignored", "--exact", "--nocapture", self.test]);
        let output = command.env(ASK, host).env(FROM, from).output().expect("ran");
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        let line = said
            .lines()
            .find_map(|line| line.strip_prefix("heard "))
            .expect("an answer");
        line.parse().ok()
    }

    /// What the second computer receives from `/root` of `address`.
    fn received(&self, address: &str) -> Vec<u8> {
        let script = format!(
            "exec 3<>/dev/tcp/{address}/80; printf 'GET /root HTTP/1.1\\r\\nHost: tejidos.local\\r\\n\\r\\n' >&3; cat <&3"
        );
        let output = self
            .computers
            .on_other("timeout")
            .args(["3", "bash", "-c", &script])
            .output();
        output.expect("ran").stdout
    }
}

fn publisher(installation: &InstallationName) -> Publisher {
    Publisher::new(installation, Box::new(SystemResponders), Box::new(ResponderQuestion))
}

/// The watch of `ornis` with every door of the network real, and the two calls invented.
fn watch() -> NetworkWatch {
    let clock = ManualClock::at(now());
    let services = Services {
        layout: Layout::linux(Path::new("/absent")),
        manager: Arc::new(SimulatedServices::default()),
    };
    let office = Office {
        services,
        updater: updater(&clock),
    };
    let doors = NetworkDoors {
        issuing: helper(&root_of(&installation())),
        interfaces: Arc::new(SystemInterfaces),
        publisher: Arc::new(publisher),
        has_own_responder: Arc::new(SystemResponders::needs_own),
        ports: Arc::new(LinuxPorts::new(Vec::new())),
        root: NetworkDoors::ROOT,
    };
    let address = address_of(FOR_OTHERS).expect("an address");
    let monotonic = Arc::new(SystemMonotonic::new());
    let randomness = Arc::new(CountingRandomness::starting_at(0));
    NetworkWatch::new(address, office, doors, Arc::new(clock), monotonic, randomness)
}

/// What the updater puts in force for that address.
fn policy() -> Policy {
    let address = address_of(FOR_OTHERS).expect("an address");
    let ports = address
        .ports(SystemResponders::needs_own())
        .into_iter()
        .map(|number| Port {
            transport: if number == 5353 { Transport::Udp } else { Transport::Tcp },
            number,
            reach: Reach::Internal,
        });
    let ports = ports.collect();
    Policy {
        ranges: Ranges::parse(address.ranges.iter().map(String::as_str)).expect("the default ranges"),
        ports,
    }
}

/// The names and the root arrive at the second computer only once `ornis` opened its firewall, which refuses
/// everything else.
fn arrives_through(office: &SecondComputer, others: &dyn Fn()) {
    let host = ServiceName::all(&installation()).last().expect("a name").host();
    let mut watch = watch();
    let started = Instant::now();
    let own: IpAddr = OWN.parse().expect("an address");
    let is_there = || MulticastQuestion::SOON.prove(&host, own) == Proof::Answered;
    while watch.root_at().is_none() || !is_there() {
        watch.look();
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "it is there for this computer"
        );
    }
    others();
    assert!(
        !office.computers.arrives(OWN, ROOT_PORT),
        "the firewall of the person refuses it"
    );
    assert_eq!(office.heard(OTHER, &host), None);
    let firewall = LinuxFirewall::default();
    let plan = firewall.plan(&policy(), &[]).expect("planned");
    firewall.apply(&policy(), &plan, &[]).expect("applied");
    assert_eq!(office.heard(OTHER, &host), Some(own));
    // A device that takes every connection it can leaves the others theirs.
    let connect = |_| std::net::TcpStream::connect((own, ROOT_PORT)).expect("connected");
    let held: Vec<_> = (0..40).map(connect).collect();
    std::thread::sleep(Duration::from_millis(500));
    let received = office.received(OWN);
    drop(held);
    assert!(
        received.starts_with(b"HTTP/1.1 200 OK\r\n"),
        "{}",
        String::from_utf8_lossy(&received)
    );
    assert!(office.received(OWN_PUBLIC).is_empty(), "a public address is refused");
    assert_eq!(office.heard(OTHER_PUBLIC, &host), None);
    firewall.remove(&plan).expect("removed");
    assert!(!office.computers.arrives(OWN, ROOT_PORT));
    assert_eq!(office.heard(OTHER, &host), None);
}

#[test]
#[ignore = "needs an administrator: it makes a second computer (just system)"]
fn net_5_1_case_11_a_name_and_the_root_from_another_computer_through_ufw() {
    let test = "net_5_1_case_11_a_name_and_the_root_from_another_computer_through_ufw";
    if is_other() {
        return;
    }
    let Some(computers) = alone(test) else {
        return;
    };
    arrives_through(&SecondComputer { computers, test }, &|| {
        // As delivered, ufw lets everybody ask for names: this person closed that too.
        let file = "/etc/ufw/before.rules";
        let rules = std::fs::read_to_string(file).expect("the rules of ufw");
        let kept = rules
            .lines()
            .filter(|line| !line.contains("5353"))
            .map(|line| format!("{line}\n"));
        std::fs::write(file, kept.collect::<String>()).expect("written");
        let enabled = Command::new("ufw")
            .args(["--force", "enable"])
            .output()
            .expect("installed");
        assert!(enabled.status.success(), "{}", String::from_utf8_lossy(&enabled.stderr));
    });
}
