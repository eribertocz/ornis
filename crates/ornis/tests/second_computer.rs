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

use callers::{FOR_ITSELF, FOR_OTHERS, Heard, address_of, helper, installation, now, root_of, updater};
use computers::{ADAPTER, Computers, OTHER, OTHER_PUBLIC, OWN, OWN_PUBLIC, alone, ip};
use ornis::network::guide::Guide;
use ornis::network::{Change, NamesAssistant, NetworkDoors, NetworkWatch};
use ornis::office::Office;
use ornis::service_watch::Services;
use ornis_catalog::Catalogs;
use ornis_clock::{ManualClock, SystemMonotonic};
use ornis_durable::SimulatedDisk;
use ornis_firewall::{HostFirewall, LinuxFirewall, Made, Policy, Port, Ranges, Reach, Transport};
use ornis_local_call::Caller;
use ornis_module::Layout;
use ornis_names::{
    InstallationName, MulticastQuestion, NameQuestion, OwnResponder, Proof, Publisher, ROOT_PORT, Responder,
    ResponderQuestion, ServiceName, SystemInterfaces, SystemResponders,
};
use ornis_notices::Cause;
use ornis_ports::LinuxPorts;
use ornis_random::CountingRandomness;
use ornis_services::SimulatedServices;
use serde_json::json;
use std::io::{BufRead, BufReader, Read};
use std::net::IpAddr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The variables that give this program the part of the second computer: the name that it asks for or answers, and its
/// own address.
const ASK: &str = "ORNIS_TEST_ASK";
const ANSWER: &str = "ORNIS_TEST_ANSWER";
const FROM: &str = "ORNIS_TEST_FROM";

/// Ask for a name as the second computer, or answer it, when this process was started for it.
#[allow(clippy::print_stdout, reason = "what the first computer reads of the second")]
fn is_other() -> bool {
    let Ok(from) = std::env::var(FROM) else {
        return false;
    };
    if let Ok(host) = std::env::var(ANSWER) {
        let (names, from) = (ServiceName::all(&installation()), from.parse().expect("an address"));
        let name = names.iter().find(|name| name.host() == host).expect("a name");
        let responder = OwnResponder::on(from).expect("started");
        let _held = responder.register(name, &[from.into()]).expect("registered");
        println!("\nanswers");
        let _until_the_end = std::io::stdin().read(&mut [0]);
        return true;
    }
    let host = std::env::var(ASK).expect("a name");
    match MulticastQuestion::SOON.prove(&host, from.parse().expect("an address")) {
        Proof::Taken(address) => println!("\nheard {address}"),
        Proof::Answered | Proof::Silent => println!("\nheard nothing"),
    }
    true
}

/// A program that ends with the test.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _stopped = self.0.kill();
        let _ended = self.0.wait();
    }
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

    /// The second computer answers `host` until its program, which is given, ends.
    fn answers(&self, host: &str) -> Running {
        let program = std::env::current_exe().expect("a program");
        let mut command = self.computers.on_other(&program.to_string_lossy());
        command.args(["--ignored", "--exact", "--nocapture", self.test]);
        command.env(ANSWER, host).env(FROM, OTHER);
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("started");
        let mut lines = BufReader::new(child.stdout.take().expect("its output")).lines();
        assert!(lines.by_ref().map_while(Result::ok).any(|line| line == "answers"));
        Running(child)
    }

    /// What the second computer receives from `/root` of `address`.
    fn received(&self, address: &str) -> Vec<u8> {
        self.asks(address, "GET /root")
    }

    /// What it receives from `address` when it asks for `what`.
    fn asks(&self, address: &str, what: &str) -> Vec<u8> {
        let script = format!(
            "exec 3<>/dev/tcp/{address}/80; printf '{what} HTTP/1.1\\r\\nHost: tejidos.local\\r\\n\\r\\n' >&3; cat <&3"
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

/// The watch of `ornis` for `configuration` with every door of the network real, and the two calls invented.
fn watch(configuration: &str, updater: Arc<dyn Caller>) -> (NetworkWatch, NamesAssistant) {
    let clock = ManualClock::at(now());
    let services = Services {
        layout: Layout::linux(Path::new("/absent")),
        manager: Arc::new(SimulatedServices::default()),
    };
    let office = Office { services, updater };
    let doors = NetworkDoors {
        trusted: Arc::new(ornis_certificates::SystemRoots),
        issuing: helper(&root_of(&installation())),
        interfaces: Arc::new(SystemInterfaces),
        publisher: Arc::new(publisher),
        has_own_responder: Arc::new(SystemResponders::needs_own),
        ports: Arc::new(LinuxPorts::new(Vec::new())),
        root: NetworkDoors::ROOT,
    };
    let address = address_of(configuration).expect("an address");
    let monotonic = Arc::new(SystemMonotonic::new());
    let randomness = Arc::new(CountingRandomness::starting_at(0));
    let clocks = (Arc::new(clock.clone()), monotonic.clone());
    let assistant = NamesAssistant::open(
        Arc::new(SimulatedDisk::new()),
        doors.interfaces.clone(),
        (clocks.0, clocks.1),
    );
    let assistant = assistant.expect("read");
    let guide = Guide::new(&Catalogs::read().expect("the catalogs"), "");
    let watch = NetworkWatch::new(address, office, doors, Arc::new(clock), monotonic, randomness);
    (watch.helping(assistant.clone(), guide), assistant)
}

/// An updater that only does what operation 4 does with the firewall of this computer.
fn updater_of_the_firewall() -> Arc<dyn Caller> {
    let done = updater(&ManualClock::at(now()));
    let (firewall, made) = (LinuxFirewall::default(), Mutex::new(Vec::<Made>::new()));
    Heard::new(move |operation| {
        if operation["kind"] == "prepare-address" {
            let ports = operation["ports"].as_array().expect("a list").iter();
            let ports = ports.map(|port| port.as_u64().and_then(|port| u16::try_from(port).ok()).expect("a port"));
            let (policy, mut made) = (policy(ports.collect()), made.lock().expect("no panic"));
            if policy.ports.is_empty() {
                firewall.remove(&made).expect("removed");
                made.clear();
            } else {
                let plan = firewall.plan(&policy, &made).expect("planned");
                firewall.apply(&policy, &plan, &made).expect("applied");
                *made = plan;
            }
        }
        let answer = done.call(&serde_json::to_vec(&json!({ "operation": operation })).expect("JSON"))?;
        Ok(serde_json::from_slice(&answer).expect("JSON"))
    })
}

/// What the updater puts in force for `ports` of an address.
fn policy(ports: Vec<u16>) -> Policy {
    let address = address_of(FOR_OTHERS).expect("an address");
    let ports = ports.into_iter().map(|number| Port {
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
    let (mut watch, assistant) = watch(FOR_OTHERS, updater(&ManualClock::at(now())));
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
    let policy = policy(address_of(FOR_OTHERS).expect("an address").ports());
    let plan = firewall.plan(&policy, &[]).expect("planned");
    firewall.apply(&policy, &plan, &[]).expect("applied");
    assert_eq!(office.heard(OTHER, &host), Some(own));
    // A device that takes every connection it can leaves the others theirs.
    let connect = |_| std::net::TcpStream::connect((own, ROOT_PORT)).expect("connected");
    let held: Vec<_> = (0..40).map(connect).collect();
    std::thread::sleep(Duration::from_millis(500));
    let arrived = |watch: &mut NetworkWatch| watch.look().contains(&Change::Solved(Cause::NoDevice));
    assert!(!arrived(&mut watch), "only this computer asked until now");
    assert_eq!(assistant.arrived(), None);
    let head = office.asks(OWN, "HEAD /guide");
    assert!(
        head.starts_with(b"HTTP/1.1 200 OK\r\n") && !arrived(&mut watch),
        "it received nothing"
    );
    assert_eq!(assistant.arrived(), None);
    let guide = office.asks(OWN, "GET /guide");
    assert!(guide.starts_with(b"HTTP/1.1 200 OK\r\n") && guide.ends_with(b"</html>"));
    assert!(
        arrived(&mut watch) && assistant.arrived() == Some(now()),
        "the guide is an arrival (NET-4.5)"
    );
    let received = office.received(OWN);
    drop(held);
    assert!(
        received.starts_with(b"HTTP/1.1 200 OK\r\n"),
        "{}",
        String::from_utf8_lossy(&received)
    );
    assert!(arrived(&mut watch) && !arrived(&mut watch), "told once (NET-1.6)");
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

fn done(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().expect("installed");
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{program} {arguments:?}: {said}");
    String::from_utf8(output.stdout).expect("text")
}

/// Avahi and `firewalld`, whose zone `public` closes the names, in the computer of the test.
fn avahi_behind_firewalld() -> [Running; 3] {
    let start =
        |program: &str, arguments: &[&str]| Running(Command::new(program).args(arguments).spawn().expect("installed"));
    let until = |what: &str, is_there: &dyn Fn() -> bool| {
        let started = Instant::now();
        while !is_there() {
            assert!(started.elapsed() < Duration::from_secs(60), "{what} runs");
            std::thread::sleep(Duration::from_millis(300));
        }
    };
    std::fs::create_dir_all("/run/dbus").expect("a folder");
    let bus = start("dbus-daemon", &["--system", "--nofork", "--nopidfile"]);
    until("the bus", &|| Path::new("/run/dbus/system_bus_socket").exists());
    let firewalld = start("/usr/sbin/firewalld", &["--nofork", "--nopid"]);
    until("firewalld", &|| {
        let state = Command::new("firewall-cmd").arg("--state").output();
        state.expect("ran").status.success()
    });
    done(
        "firewall-cmd",
        &["--zone=public", &format!("--change-interface={ADAPTER}")],
    );
    let avahi = start("avahi-daemon", &["--no-drop-root", "--no-chroot", "--no-rlimits"]);
    until("Avahi", &|| !SystemResponders::needs_own());
    [avahi, firewalld, bus]
}

#[test]
#[ignore = "needs an administrator: it makes a second computer (just system)"]
fn net_5_1_and_net_2_2_case_2l_the_names_of_avahi_through_a_zone_that_closes_them() {
    let test = "net_5_1_and_net_2_2_case_2l_the_names_of_avahi_through_a_zone_that_closes_them";
    if is_other() {
        return;
    }
    let Some(computers) = alone(test) else {
        return;
    };
    let office = SecondComputer { computers, test };
    // Two computers of a home: a responder answers from any address of its adapter, and from a public one the
    // firewall refuses it.
    ip(&format!("address delete {OWN_PUBLIC}/24 dev {ADAPTER}"));
    office
        .computers
        .ip_of_other(&format!("address delete {OTHER_PUBLIC}/24 dev {ADAPTER}"));
    let _programs = avahi_behind_firewalld();
    let zone = || done("firewall-cmd", &["--zone=public", "--list-all"]);
    let before = zone();
    let names = ServiceName::all(&installation());
    let [first, others @ ..] = &names;
    let _other = office.answers(&first.host());
    let updater = updater_of_the_firewall();
    let (mut of_others, _) = watch(FOR_OTHERS, updater.clone());
    let taken = Change::Found(Cause::NameTaken {
        name: first.host(),
        address: Some(OTHER.into()),
    });
    let started = Instant::now();
    while !of_others.look().contains(&taken) {
        assert!(started.elapsed() < Duration::from_secs(40), "{:?}", of_others.look());
        std::thread::sleep(Duration::from_millis(500));
    }
    let own: IpAddr = OWN.parse().expect("an address");
    for name in others {
        assert_eq!(office.heard(OTHER, &name.host()), Some(own), "{}", name.host());
    }

    // The installation goes back to only this computer.
    drop(of_others);
    watch(FOR_ITSELF, updater).0.look();
    assert_eq!(zone(), before, "UDP 5353 is closed as before");
    assert_eq!(done("nft", &["list", "tables"]).matches("inet ornis").count(), 0);
}
