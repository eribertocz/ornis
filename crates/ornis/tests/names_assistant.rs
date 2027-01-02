//! What the assistant of names keeps, and its notice when the address of this computer changes (NET-2.6, 4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;

use ornis::network::{Change, NAMES_FILE, NamesAssistant};
use ornis_clock::{Clock, FixedClock, ManualClock};
use ornis_durable::{Disk, DocumentError, Fault, FileName, SimulatedDisk};
use ornis_names::{Interface, InterfaceKind, SimulatedInterfaces};
use ornis_notices::Cause;
use serde_json::Value;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

const FIRST: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 20);
const SECOND: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 77);
const THIRD: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 78);
const MINUTE: Duration = Duration::from_secs(60);

/// A computer whose address changes, and the state folder of its installation.
struct Computer {
    disk: SimulatedDisk,
    interfaces: SimulatedInterfaces,
    clock: ManualClock,
}

impl Computer {
    fn new() -> Self {
        let computer = Self {
            disk: SimulatedDisk::new(),
            interfaces: SimulatedInterfaces::default(),
            clock: ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now()),
        };
        computer.has(Some(FIRST));
        computer
    }

    /// From now on the router gives it `address`, or the network is away.
    fn has(&self, address: Option<Ipv4Addr>) {
        let adapter = |address: Ipv4Addr| Interface {
            name: "eth0".into(),
            index: 2,
            kind: InterfaceKind::Physical,
            addresses: vec![address.into()],
            way_out: Some(100),
        };
        self.interfaces.set(address.map(adapter).into_iter().collect());
    }

    /// The assistant of a program that starts now.
    fn start(&self) -> Result<NamesAssistant, DocumentError> {
        let (disk, interfaces) = (Arc::new(self.disk.clone()), Arc::new(self.interfaces.clone()));
        let clocks = (Arc::new(self.clock.clone()), Arc::new(self.clock.clone()));
        NamesAssistant::open(disk, interfaces, (clocks.0, clocks.1))
    }

    fn file(&self) -> Option<Vec<u8>> {
        let name = FileName::new(NAMES_FILE).expect("a name");
        self.disk.read(&name).expect("readable")
    }
}

/// The address that the notice found by `change` says; `None` when nothing was found.
fn found(change: Option<Change>) -> Option<String> {
    match change {
        Some(Change::Found(Cause::NamesAddressChanged { address })) => Some(address),
        _ => None,
    }
}

/// Whether `change` takes the notice away, whatever address it said.
fn is_solved(change: Option<&Change>) -> bool {
    matches!(change, Some(Change::Solved(Cause::NamesAddressChanged { .. })))
}

#[test]
fn net_2_6_case_2o_the_notice_comes_after_ten_minutes_and_goes_when_the_address_comes_back_or_is_shown() {
    let computer = Computer::new();
    let assistant = computer.start().expect("read");
    assert!(assistant.show(FIRST).expect("kept"));
    assert!(is_solved(assistant.look().as_ref()));
    computer.has(Some(SECOND));
    assert_eq!(assistant.look(), None);
    computer.clock.advance(10 * MINUTE - Duration::from_secs(1));
    assert_eq!(assistant.look(), None, "not before 10 minutes");
    computer.clock.advance(Duration::from_secs(1));
    assert_eq!(found(assistant.look()).as_deref(), Some("192.168.1.77"));
    // The address comes back.
    computer.has(Some(FIRST));
    assert!(is_solved(assistant.look().as_ref()));
    // It changes again: the 10 minutes begin again, and a third address does not begin them once more.
    computer.has(Some(SECOND));
    assert_eq!(assistant.look(), None);
    computer.clock.advance(9 * MINUTE);
    computer.has(Some(THIRD));
    assert_eq!(assistant.look(), None);
    computer.clock.advance(MINUTE);
    assert_eq!(found(assistant.look()).as_deref(), Some("192.168.1.78"));
    // A page of steps is opened.
    assert!(assistant.show(THIRD).expect("kept"));
    assert!(is_solved(assistant.look().as_ref()));
}

#[test]
fn net_2_6_case_2o_nobody_opened_a_page_of_steps() {
    let computer = Computer::new();
    let assistant = computer.start().expect("read");
    computer.has(Some(SECOND));
    for _ in 0..30 {
        assert_eq!(found(assistant.look()), None);
        computer.clock.advance(MINUTE);
    }
    assert_eq!(computer.file(), None);
}

#[test]
fn net_2_6_4_without_an_address_nothing_is_said_and_the_ten_minutes_begin_again() {
    let computer = Computer::new();
    let assistant = computer.start().expect("read");
    assistant.show(FIRST).expect("kept");
    computer.has(Some(SECOND));
    assert_eq!(assistant.look(), None);
    computer.clock.advance(9 * MINUTE);
    computer.has(None);
    assert_eq!(assistant.look(), None);
    computer.clock.advance(30 * MINUTE);
    computer.has(Some(SECOND));
    assert_eq!(assistant.look(), None);
    computer.clock.advance(10 * MINUTE);
    assert!(found(assistant.look()).is_some());
}

#[test]
fn net_2_6_4_only_the_address_of_now_is_kept_and_it_outlives_a_start() {
    let computer = Computer::new();
    let assistant = computer.start().expect("read");
    for other in [
        SECOND,
        Ipv4Addr::LOCALHOST,
        Ipv4Addr::UNSPECIFIED,
        Ipv4Addr::new(8, 8, 8, 8),
    ] {
        assert!(!assistant.show(other).expect("refused"), "{other}");
    }
    assert_eq!(computer.file(), None);
    assert!(assistant.show(FIRST).expect("kept"));
    computer.disk.start_again();
    computer.has(Some(SECOND));
    let assistant = computer.start().expect("read");
    assert_eq!(assistant.look(), None);
    computer.clock.advance(10 * MINUTE);
    assert!(found(assistant.look()).is_some());
}

#[test]
fn arc_4_4_a_fault_while_the_address_is_kept_leaves_the_one_of_before_or_the_new_one() {
    for fault in [
        Fault::Fail,
        Fault::FillAfter(5),
        Fault::CutAfter(5),
        Fault::Delay(Duration::from_millis(1)),
    ] {
        for call in 0..8 {
            let computer = Computer::new();
            let assistant = computer.start().expect("read");
            assistant.show(FIRST).expect("kept");
            computer.has(Some(SECOND));
            computer.disk.fault_at(computer.disk.calls() + call, fault.clone());
            let shown = assistant.show(SECOND);
            computer.disk.make_room();
            computer.disk.start_again();
            let kept = computer.file().expect("a file");
            let document: Value = serde_json::from_slice(&kept).expect("JSON");
            if shown.is_ok() {
                assert_eq!(document["address"], "192.168.1.77", "{fault:?} {call}");
            }
            assert!(["192.168.1.20", "192.168.1.77"].contains(&document["address"].as_str().expect("text")));
            // The next time keeps it.
            assert!(computer.start().expect("read").show(SECOND).expect("kept"));
        }
    }
}

#[test]
fn arc_2_5_and_prc_7_4_the_file_is_a_contract_and_a_damaged_one_is_unknown() {
    let schema: Value = serde_json::from_str(include_str!("../contract/names-1.schema.json")).expect("JSON");
    let example: Value = serde_json::from_str(include_str!("../contract/examples/names-1.json")).expect("JSON");
    assert!(schema::is_valid(&schema, &example));
    let computer = Computer::new();
    computer.start().expect("read").show(FIRST).expect("kept");
    let written = computer.file().expect("a file");
    assert_eq!(serde_json::from_slice::<Value>(&written).expect("JSON"), example);
    let name = FileName::new(NAMES_FILE).expect("a name");
    for damaged in [
        &written[..10],
        b"{}",
        b"{\"version\":2,\"address\":\"192.168.1.20\"}",
        b"{\"version\":1,\"address\":\"router\"}",
        b"{\"version\":1,\"address\":\"192.168.1.20\",\"more\":1}",
    ] {
        computer.disk.write(&name, damaged).expect("written");
        assert_eq!(computer.start().err(), Some(DocumentError::Format));
    }
}

#[test]
fn net_2_6_1_the_last_arrival_is_known_until_the_program_ends() {
    let computer = Computer::new();
    let assistant = computer.start().expect("read");
    assert_eq!(assistant.arrived(), None);
    assistant.arrive();
    let first = computer.clock.now();
    computer.clock.advance(MINUTE);
    assert_eq!(assistant.arrived(), Some(first));
    assistant.arrive();
    assert_eq!(assistant.arrived(), Some(first + MINUTE));
    assert_eq!(computer.start().expect("read").arrived(), None);
}
