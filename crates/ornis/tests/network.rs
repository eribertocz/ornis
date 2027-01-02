//! The network of the installation as `ornis` watches it (NET, INS-5.6): the names, the root on port 80, the leaves and
//! the ports.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/callers.rs"]
mod callers;
mod support;

use callers::{DAY, FOR_ITSELF, FOR_OTHERS, Heard, OWN, address_of, helper, installation, now, root_of, task, updater};
use ornis::network::names::{Follower, LOOK};
use ornis::network::root_file::{LONGEST_REQUEST, Reply, RootServer, ServedRoot, reply_to};
use ornis::network::{Change, NamesAssistant, NetworkDoors, NetworkWatch};
use ornis::office::Office;
use ornis::service_watch::Services;
use ornis_authority::Certificate;
use ornis_clock::ManualClock;
use ornis_durable::SimulatedDisk;
use ornis_local_call::{CallError, Caller};
use ornis_module::Layout;
use ornis_names::{
    InstallationName, Interface, InterfaceKind, Publication, Publisher, Service, ServiceName, SimulatedInterfaces,
    SimulatedNetwork,
};
use ornis_notices::{Board, Cause, CertificateLevel, Severity};
use ornis_ports::{Holder, SimulatedPorts};
use ornis_random::CountingRandomness;
use ornis_services::SimulatedServices;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::{Program, folders, notices};

/// What the port 80 at `address` answers to `request`.
fn answer(address: SocketAddr, request: &[u8]) -> Vec<u8> {
    let mut connection = TcpStream::connect(address).expect("connected");
    connection.write_all(request).expect("sent");
    let mut answer = Vec::new();
    let _until_the_end = connection.read_to_end(&mut answer);
    answer
}

#[test]
fn net_4_5_only_the_root_is_served_and_no_other_path() {
    let root = root_of(&installation());
    let served = ServedRoot::default();
    let server = RootServer::start((Ipv4Addr::LOCALHOST, 0).into(), served.clone()).expect("served");
    let address = server.address();
    let get = |path: &str| {
        answer(
            address,
            format!("GET {path} HTTP/1.1\r\nHost: tejidos.local\r\n\r\n").as_bytes(),
        )
    };
    let status = |answer: &[u8]| String::from_utf8_lossy(answer).split(' ').nth(1).map(str::to_owned);
    assert_eq!(status(&get("/root")).as_deref(), Some("404"), "before there is a root");
    served.set(root.der());
    let answered = get("/root");
    let text = String::from_utf8_lossy(&answered).into_owned();
    assert!(text.starts_with("HTTP/1.1 200 OK\r\n"), "{text}");
    assert!(text.contains("Content-Type: application/x-x509-ca-cert\r\n"));
    assert!(answered.ends_with(root.der()));
    for path in [
        "/",
        "/guide",
        "/root/",
        "/ROOT",
        "/root/../key",
        "//root",
        "http://tejidos.local/root",
        "*",
    ] {
        let answered = get(path);
        assert_eq!(status(&answered).as_deref(), Some("404"), "{path}");
        assert!(
            !String::from_utf8_lossy(&answered).contains("Location"),
            "no redirection"
        );
    }
    let posted = answer(address, b"POST /root HTTP/1.1\r\nContent-Length: 3\r\n\r\nabc");
    assert_eq!(status(&posted).as_deref(), Some("405"));
    // The first bytes of TLS, and a head without an end.
    assert_eq!(
        answer(address, b"\x16\x03\x01\x02\x00\x01\x00\r\n\r\n")[..13],
        b"HTTP/1.1 400 "[..]
    );
    assert!(answer(address, &vec![b'a'; LONGEST_REQUEST]).is_empty());
}

#[test]
fn net_4_5_many_connections_leave_the_server_whole_and_it_closes_its_port() {
    let served = ServedRoot::default();
    served.set(root_of(&installation()).der());
    let server = RootServer::start((Ipv4Addr::LOCALHOST, 0).into(), served).expect("served");
    let address = server.address();
    let held: Vec<TcpStream> = (0..40)
        .map(|_| TcpStream::connect(address).expect("connected"))
        .collect();
    std::thread::sleep(Duration::from_millis(500));
    drop(held);
    std::thread::sleep(Duration::from_millis(500));
    assert!(answer(address, b"GET /root HTTP/1.1\r\n\r\n").starts_with(b"HTTP/1.1 200 "));
    drop(server);
    assert!(TcpStream::connect(address).is_err(), "its port is closed");
}

#[test]
fn net_4_5_what_each_request_is_answered() {
    let root = |is_head| Reply::Root { is_head };
    for (line, reply) in [
        ("GET /root HTTP/1.1\r\n", root(false)),
        ("GET /root?a=1 HTTP/1.0\r\n", root(false)),
        ("HEAD /root HTTP/1.1\r\n", root(true)),
        ("GET /root", Reply::Malformed),
        ("GET  /root HTTP/1.1\r\n", Reply::Malformed),
        ("GET /root HTTP/2\r\n", Reply::Malformed),
        ("GET /root HTTP/1.1 x\r\n", Reply::Malformed),
        ("get /root HTTP/1.1\r\n", Reply::NotAllowed),
        ("OPTIONS * HTTP/1.1\r\n", Reply::NotAllowed),
        ("CONNECT example.com:443 HTTP/1.1\r\n", Reply::NotAllowed),
        ("", Reply::Malformed),
    ] {
        assert_eq!(reply_to(line.as_bytes()), reply, "{line}");
    }
}

/// An invented computer with an installation that other devices use.
struct Invented {
    clock: ManualClock,
    network: SimulatedNetwork,
    interfaces: SimulatedInterfaces,
    ports: SimulatedPorts,
    updater: Arc<Heard>,
    helper: Arc<Heard>,
}

/// The five names on the network with `address`.
const fn all_at(address: Ipv4Addr) -> Publication {
    Publication::On {
        address,
        published: 5,
        taken: Vec::new(),
    }
}

fn adapter(address: IpAddr) -> Interface {
    Interface {
        name: "eth0".into(),
        index: 2,
        kind: InterfaceKind::Physical,
        addresses: vec![address],
        way_out: Some(100),
    }
}

impl Invented {
    fn new() -> Self {
        let clock = ManualClock::at(now());
        let interfaces = SimulatedInterfaces::default();
        interfaces.set(vec![adapter(OWN.into())]);
        Self {
            network: SimulatedNetwork::default(),
            ports: SimulatedPorts::default(),
            updater: updater(&clock),
            helper: helper(&root_of(&installation())),
            interfaces,
            clock,
        }
    }

    fn doors(&self) -> NetworkDoors {
        let network = self.network.clone();
        let publisher = move |installation: &InstallationName| {
            Publisher::new(installation, Box::new(network.clone()), Box::new(network.clone()))
        };
        NetworkDoors {
            issuing: self.helper.clone(),
            interfaces: Arc::new(self.interfaces.clone()),
            publisher: Arc::new(publisher),
            has_own_responder: Arc::new(|| true),
            ports: Arc::new(self.ports.clone()),
            trusted: Arc::new(ornis_certificates::KnownRoots::default()),
            root: (Ipv4Addr::LOCALHOST, 0).into(),
        }
    }

    fn office(&self) -> Office {
        let services = Services {
            layout: Layout::linux(Path::new("/absent")),
            manager: Arc::new(SimulatedServices::default()),
        };
        Office {
            services,
            updater: self.updater.clone(),
        }
    }

    fn watch(&self, configuration: &str) -> NetworkWatch {
        NetworkWatch::new(
            address_of(configuration).expect("an address"),
            self.office(),
            self.doors(),
            Arc::new(self.clock.clone()),
            Arc::new(self.clock.clone()),
            Arc::new(CountingRandomness::starting_at(0)),
        )
    }

    fn follower(&self) -> Follower {
        Follower::new(
            Arc::new(self.interfaces.clone()),
            (self.doors().publisher)(&installation()),
            Arc::new(self.clock.clone()),
        )
    }

    fn heard(&self) -> Vec<IpAddr> {
        let mut heard: Vec<IpAddr> = ServiceName::all(&installation())
            .iter()
            .flat_map(|name| self.network.heard(&name.host()))
            .collect();
        heard.dedup();
        heard
    }
}

/// Look until `is_there` accepts the changes: the names are published by another thread.
fn wait_for(watch: &mut NetworkWatch, is_there: impl Fn(&[Change]) -> bool) -> Vec<Change> {
    // The names are looked at again after `LOOK`.
    for _ in 0..500 {
        let changes = watch.look();
        if is_there(&changes) {
            return changes;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    unreachable!("it never came: {:?}", watch.look());
}

#[test]
fn net_2_8_case_2f_the_names_follow_a_new_address_and_a_sleep_within_30_seconds() {
    assert!(
        LOOK <= Duration::from_secs(10),
        "the publication itself takes about 6 seconds"
    );
    let invented = Invented::new();
    let mut follower = invented.follower();
    assert_eq!(follower.look().publication, all_at(OWN));
    let new = Ipv4Addr::new(192, 168, 7, 3);
    invented.interfaces.set(vec![adapter(new.into())]);
    invented.clock.advance(LOOK);
    assert_eq!(follower.look().publication, all_at(new));
    assert_eq!(invented.heard(), [IpAddr::V4(new)], "and no other");

    // It slept: the devices forgot the names, and the address is the same.
    invented.network.forget();
    invented.clock.advance(LOOK);
    follower.look();
    assert!(invented.heard().is_empty(), "nothing said that it slept");
    invented.clock.advance(Duration::from_secs(3600));
    follower.look();
    assert_eq!(invented.heard(), [IpAddr::V4(new)]);
}

#[test]
fn net_2_8_a_computer_without_an_address_has_a_lasting_notice() {
    let invented = Invented::new();
    invented.interfaces.set(Vec::new());
    let mut watch = invented.watch(FOR_OTHERS);
    let mut board = Board::default();
    let is_found = |changes: &[Change]| changes.contains(&Change::Found(Cause::NoAddress));
    for change in wait_for(&mut watch, is_found) {
        change.apply(&mut board, now());
    }
    assert_eq!(Cause::NoAddress.severity(), Severity::Attention);
    assert_ne!(board, Board::default());
    invented.interfaces.set(vec![adapter(OWN.into())]);
    // The names that this watch follows, at their next look: its own notice disappears.
    let solved = Change::Solved(Cause::NoAddress);
    for change in wait_for(&mut watch, |changes| changes.contains(&solved)) {
        change.apply(&mut board, now());
    }
    assert_eq!(board, Board::default());
    assert_eq!(invented.heard(), [IpAddr::V4(OWN)]);
}

#[test]
fn net_2_2_case_2_a_name_of_another_device_is_a_severe_notice_with_its_address() {
    let invented = Invented::new();
    let name = ServiceName::new(&installation(), Service::Accipiter).host();
    let _other = invented.network.answer(&name, Ipv4Addr::new(192, 168, 1, 40).into());
    let cause = Cause::NameTaken {
        name: name.clone(),
        address: Some("192.168.1.40".into()),
    };
    assert_eq!(cause.severity(), Severity::Severe);
    let mut watch = invented.watch(FOR_OTHERS);
    wait_for(&mut watch, |changes| changes.contains(&Change::Found(cause.clone())));
    let own = ServiceName::new(&installation(), Service::Ceyx).host();
    assert_eq!(
        invented.network.heard(&own),
        [IpAddr::V4(OWN)],
        "only the disputed name is withdrawn"
    );
    assert_eq!(invented.network.heard(&name).len(), 1, "it is not renamed nor taken");
}

#[test]
fn net_2_1_case_2k_no_name_for_a_minute_has_a_lasting_notice() {
    let invented = Invented::new();
    invented.network.set_failing(true);
    let mut watch = invented.watch(FOR_OTHERS);
    let (found, solved) = (
        Change::Found(Cause::NamesNotPublished),
        Change::Solved(Cause::NamesNotPublished),
    );
    let changes = watch.look();
    assert!(!changes.contains(&found) && !changes.contains(&solved));
    invented.clock.advance(Duration::from_secs(59));
    assert!(!watch.look().contains(&found));
    invented.clock.advance(Duration::from_secs(1));
    assert!(watch.look().contains(&found));
    assert_eq!(Cause::NamesNotPublished.severity(), Severity::Attention);
    invented.network.set_failing(false);
    let changes = wait_for(&mut watch, |changes| changes.contains(&solved));
    assert!(!changes.contains(&found));
}

#[test]
fn net_5_9_case_8e_nothing_is_open_without_the_rules_of_the_firewall() {
    let invented = Invented::new();
    let (made, fails) = (updater(&invented.clock), Arc::new(Mutex::new(true)));
    // What was open when the updater was asked for each operation of the address.
    let open = Arc::new(Mutex::new(Vec::<(bool, usize)>::new()));
    let (seen, network, failing) = (open.clone(), invented.network.clone(), fails.clone());
    let served = Arc::new(Mutex::new(None::<SocketAddr>));
    let port = served.clone();
    let asked = Heard::new(move |operation| {
        if operation["kind"] == "prepare-address" {
            let names = ServiceName::all(&installation());
            let names = names.iter().filter(|name| !network.heard(&name.host()).is_empty());
            let address = *port.lock().expect("no panic");
            let is_served = address.is_some_and(|address| TcpStream::connect(address).is_ok());
            seen.lock().expect("no panic").push((is_served, names.count()));
            if *failing.lock().expect("no panic") {
                return Err(CallError::Absent);
            }
        }
        let answer = made.call(&serde_json::to_vec(&json!({ "operation": operation })).expect("JSON"))?;
        Ok(serde_json::from_slice(&answer).expect("JSON"))
    });
    let invented = Invented {
        updater: asked,
        ..invented
    };
    let mut watch = invented.watch(FOR_OTHERS);
    for _ in 0..2 {
        watch.look();
        std::thread::sleep(Duration::from_millis(100));
        assert!(watch.root_at().is_none() && invented.heard().is_empty());
    }
    *fails.lock().expect("no panic") = false;
    let is_published = |changes: &[Change]| changes.contains(&Change::Solved(Cause::NamesNotPublished));
    wait_for(&mut watch, is_published);
    assert_eq!(invented.heard(), [IpAddr::V4(OWN)]);
    *served.lock().expect("no panic") = watch.root_at();
    assert!(
        watch
            .root_at()
            .is_some_and(|address| TcpStream::connect(address).is_ok())
    );
    invented.updater.operations();

    // An address that is undone: both go before the rules, also when the updater fails the first time.
    *fails.lock().expect("no panic") = true;
    assert!(watch.undo(task()).is_err());
    *fails.lock().expect("no panic") = false;
    assert!(watch.look().is_empty(), "nothing opens it again");
    watch.undo(task()).expect("undone");
    let undone = json!({"kind": "prepare-address", "installation": "tejidos", "root": null,
        "ranges": [], "ports": [], "exposed": false, "address": null});
    assert_eq!(invented.updater.operations(), [undone.clone(), undone]);
    assert!(watch.root_at().is_none() && invented.heard().is_empty());
    assert_eq!(
        *open.lock().expect("no panic"),
        [(false, 0); 5],
        "at no operation of the address"
    );
}

#[test]
fn net_5_9_case_8e_the_watch_of_the_program_undoes_its_address() {
    let invented = Invented::new();
    let background = ornis::network::start(invented.watch(FOR_OTHERS)).expect("started");
    background.undo(task()).expect("undone");
    let ports: Vec<bool> = invented
        .updater
        .operations()
        .iter()
        .filter(|operation| operation["kind"] == "prepare-address")
        .map(|operation| operation["ports"].as_array().expect("a list").is_empty())
        .collect();
    assert_eq!(ports, [false, true], "prepared again after the start, and then undone");
    assert!(invented.heard().is_empty());
}

#[test]
fn net_5_1_a_public_address_has_a_lasting_notice() {
    let invented = Invented::new();
    let public: IpAddr = "2001:db8::7".parse().expect("an address");
    invented.interfaces.set(vec![adapter(OWN.into()), adapter(public)]);
    let cause = Cause::PublicAddress {
        address: "2001:db8::7".into(),
    };
    let mut watch = invented.watch(FOR_OTHERS);
    wait_for(&mut watch, |changes| changes.contains(&Change::Found(cause.clone())));
}

#[test]
fn net_1_2_only_this_computer_publishes_and_serves_nothing() {
    let invented = Invented::new();
    let mut watch = invented.watch(FOR_ITSELF);
    watch.look();
    std::thread::sleep(Duration::from_millis(100));
    assert!(watch.root_at().is_none() && invented.heard().is_empty());
}

#[test]
fn net_4_5_the_root_that_is_served_is_that_of_the_authority() {
    let invented = Invented::new();
    let mut watch = invented.watch(FOR_OTHERS);
    watch.look();
    let address = watch.root_at().expect("served");
    let answered = answer(address, b"GET /root HTTP/1.1\r\n\r\n");
    let found = answered.windows(4).position(|end| end == b"\r\n\r\n").expect("a head");
    let text = invented.helper.call(br#"{"operation":null}"#).expect("an answer");
    let text: Value = serde_json::from_slice(&text).expect("JSON");
    let root = Certificate::from_pem(text["authority"]["root"].as_str().expect("a root")).expect("a root");
    assert_eq!(&answered[found + 4..], root.der());
}

#[test]
fn net_2_6_4_the_watch_says_that_the_address_changed_only_while_other_devices_use_it() {
    let invented = Invented::new();
    let clocks = (Arc::new(invented.clock.clone()), Arc::new(invented.clock.clone()));
    let interfaces = Arc::new(invented.interfaces.clone());
    let assistant = NamesAssistant::open(Arc::new(SimulatedDisk::new()), interfaces, (clocks.0, clocks.1));
    let assistant = assistant.expect("read");
    assert!(assistant.show(OWN).expect("kept"));
    invented
        .interfaces
        .set(vec![adapter(Ipv4Addr::new(192, 168, 1, 77).into())]);
    let (others, itself) = (FOR_OTHERS, FOR_ITSELF);
    let [mut for_others, mut for_itself] =
        [others, itself].map(|configuration| invented.watch(configuration).with(assistant.clone()));
    for_others.look();
    invented.clock.advance(Duration::from_secs(600));
    let cause = Cause::NamesAddressChanged {
        address: "192.168.1.77".into(),
    };
    assert!(for_others.look().contains(&Change::Found(cause.clone())));
    let changes = for_itself.look();
    let is_same = |change: &Change| matches!(change, Change::Solved(other) if other.is_same(&cause));
    assert!(changes.iter().any(is_same) && !changes.contains(&Change::Found(cause.clone())));
}

#[test]
fn net_2_7_case_4_a_leaf_at_two_thirds_of_its_life_is_renewed() {
    let invented = Invented::new();
    let mut watch = invented.watch(FOR_ITSELF);
    watch.look();
    let leaf = json!({"kind": "write-secret", "module": "ornis", "secret": {"kind": "leaf", "again": false}});
    let asked = invented.updater.operations();
    assert_eq!(asked.last(), Some(&leaf), "once after a start");
    // Before it, the address without a port: whatever was open for other devices is closed (NET-5.1).
    assert_eq!((asked.len(), &asked[0]["ports"]), (2, &json!([])));
    invented.clock.advance(19 * DAY);
    watch.look();
    assert!(invented.updater.operations().is_empty());
    invented.clock.advance(DAY);
    watch.look();
    assert_eq!(invented.updater.operations(), [leaf]);
}

#[test]
fn net_2_7_a_failed_renewal_is_tried_every_hour_and_is_severe_in_the_last_7_days() {
    let invented = Invented::new();
    let works = Arc::new(Mutex::new(true));
    let (made, is_working) = (updater(&invented.clock), works.clone());
    let failing = Heard::new(move |operation| {
        if *is_working.lock().expect("no panic") {
            let answer = made.call(&serde_json::to_vec(&json!({ "operation": operation })).expect("JSON"))?;
            return Ok(serde_json::from_slice(&answer).expect("JSON"));
        }
        Ok(
            json!({"version": 1, "outcome": "failed", "reason": "not-signed", "code": "ORN_NET_RENEWAL_FAILED", "address": null, "certificate": null, "refused_by_others": null}),
        )
    });
    let invented = Invented {
        updater: failing,
        ..invented
    };
    let ending = Cause::Certificate {
        name: "tejidos-admin.local".into(),
        level: CertificateLevel::Ending,
    };
    assert_eq!(ending.severity(), Severity::Severe);
    let mut watch = invented.watch(FOR_ITSELF);
    watch.look();
    *works.lock().expect("no panic") = false;
    invented.clock.advance(20 * DAY);
    invented.updater.operations();
    assert!(
        !watch.look().contains(&Change::Found(ending.clone())),
        "10 days are left"
    );
    watch.look();
    assert_eq!(invented.updater.operations().len(), 1);
    invented.clock.advance(Duration::from_secs(3600));
    watch.look();
    assert_eq!(invented.updater.operations().len(), 1, "every hour");
    invented.clock.advance(4 * DAY);
    assert!(watch.look().contains(&Change::Found(ending.clone())));
    *works.lock().expect("no panic") = true;
    invented.clock.advance(Duration::from_secs(3600));
    assert!(watch.look().contains(&Change::Solved(ending)));
}

#[test]
fn ins_5_6_case_14_a_port_that_another_program_takes_later_is_named() {
    let invented = Invented::new();
    let mut watch = invented.watch(FOR_OTHERS);
    let taken = |port, program: Option<&str>| Cause::PortTaken {
        port,
        program: program.map(str::to_owned),
    };
    let holder = |name: &str, is_own| Holder {
        name: Some(name.to_owned()),
        is_own,
    };
    invented.ports.hold(7443, holder("ornis", true));
    invented
        .ports
        .hold(80, holder("World Wide Web Publishing Service", false));
    invented.ports.hold(9443, holder("another", false));
    let changes = watch.look();
    let by_web_server = taken(80, Some("World Wide Web Publishing Service"));
    assert_eq!(by_web_server.severity(), Severity::Severe);
    assert!(changes.contains(&Change::Found(by_web_server)));
    assert!(changes.contains(&Change::Solved(taken(7443, None))));
    assert!(
        !format!("{changes:?}").contains("9443"),
        "Accipiter is not installed here"
    );
    invented.ports.hide(true);
    assert!(!format!("{:?}", watch.look()).contains("PortTaken"), "nothing is known");
    invented.ports.hide(false);
    invented.ports.free(80);
    assert!(watch.look().contains(&Change::Solved(taken(80, None))));
}

#[test]
fn net_2_2_the_program_keeps_the_notices_of_its_network() {
    let invented = Invented::new();
    invented.interfaces.set(Vec::new());
    let folders = folders("network-notices", Some(FOR_OTHERS));
    let program = Program {
        office: Some(invented.office()),
        network: Some(invented.doors()),
        ..Program::new()
    };
    invented.ports.hold(
        80,
        Holder {
            name: None,
            is_own: false,
        },
    );
    // The first look of the network ends after that of the program, which is one minute later on its clock.
    let stop = async {
        for _ in 0..100 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(61)).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let (code, _) = runtime.expect("a runtime").block_on(program.run(&folders, "en", stop));
    assert_eq!(code, 0);
    let taken = Cause::PortTaken {
        port: 80,
        program: None,
    };
    assert!(notices(&folders).contains(&taken), "{:?}", notices(&folders));
}
