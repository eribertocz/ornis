//! The registration of the names through a responder (NET-2.1, NET-2.2, PRT-4.2), with an
//! invented responder.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_names::{
    InstallationName, NAME_TAKEN, NamesError, Operation, RegisterFailure, Registration, Responder, ResponderError,
    ResponderKind, ServiceName, choose_responder, register_names,
};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};

const OWN_ADDRESS: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 7, 10));
const OTHER_DEVICE: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 7, 99));

/// An invented responder: the names other devices answer, the names it finds in conflict while
/// probing, and a journal of what it was asked.
#[derive(Default)]
struct InventedResponder {
    answered: BTreeMap<String, IpAddr>,
    conflicts: Vec<String>,
    journal: Arc<Mutex<Vec<String>>>,
}

struct InventedRegistration {
    host: String,
    journal: Arc<Mutex<Vec<String>>>,
}

impl Registration for InventedRegistration {}

impl Drop for InventedRegistration {
    fn drop(&mut self) {
        self.journal
            .lock()
            .expect("the journal")
            .push(format!("unregister {}", self.host));
    }
}

impl Responder for InventedResponder {
    fn kind(&self) -> ResponderKind {
        ResponderKind::Avahi
    }

    fn answering_address(&self, name: &ServiceName) -> Result<Option<IpAddr>, ResponderError> {
        Ok(self.answered.get(&name.host()).copied())
    }

    fn register(&self, name: &ServiceName, _addresses: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        self.journal
            .lock()
            .expect("the journal")
            .push(format!("register {}", name.host()));
        if self.conflicts.contains(&name.host()) {
            return Err(RegisterFailure::Conflict);
        }
        Ok(Box::new(InventedRegistration {
            host: name.host(),
            journal: Arc::clone(&self.journal),
        }))
    }
}

fn names() -> [ServiceName; 5] {
    ServiceName::all(&InstallationName::parse("office").expect("a valid name"))
}

fn journal(responder: &InventedResponder) -> Vec<String> {
    responder.journal.lock().expect("the journal").clone()
}

#[test]
fn net_2_1_every_name_is_registered_through_the_responder() {
    let responder = InventedResponder::default();
    let registrations = register_names(&responder, &names(), &[OWN_ADDRESS]).expect("registered");
    assert_eq!(registrations.names(), names());
    assert_eq!(registrations.kind(), ResponderKind::Avahi);
    assert_eq!(journal(&responder).len(), 5);
    registrations.unregister();
    assert_eq!(
        journal(&responder)
            .iter()
            .filter(|line| line.starts_with("unregister"))
            .count(),
        5
    );
}

#[test]
fn net_2_2_case_2_a_name_already_answered_is_not_renamed_and_is_taken() {
    let mut responder = InventedResponder::default();
    responder.answered.insert("office-id.local".to_owned(), OTHER_DEVICE);
    let error = register_names(&responder, &names(), &[OWN_ADDRESS]).expect_err("the name is taken");
    assert_eq!(
        error,
        NamesError::NameTaken {
            name: names()[1].clone(),
            address: Some(OTHER_DEVICE)
        }
    );
    assert_eq!(error.code(), Some("ORN_NET_NAME_TAKEN"));
    assert_eq!(
        journal(&responder),
        ["register office.local", "unregister office.local"]
    );
}

#[test]
fn net_2_2_case_2_a_conflict_found_while_probing_is_not_renamed_and_is_taken() {
    let mut responder = InventedResponder::default();
    responder.conflicts.push("office-data.local".to_owned());
    let error = register_names(&responder, &names(), &[OWN_ADDRESS]).expect_err("the name is taken");
    assert_eq!(
        error,
        NamesError::NameTaken {
            name: names()[2].clone(),
            address: None
        }
    );
    let lines = journal(&responder);
    assert!(lines.iter().all(|line| !line.contains("office-data-")), "{lines:?}");
    assert_eq!(lines.iter().filter(|line| line.starts_with("register")).count(), 3);
    assert_eq!(lines.iter().filter(|line| line.starts_with("unregister")).count(), 2);
}

#[test]
fn net_2_2_an_answer_from_this_computer_is_not_another_device() {
    let mut responder = InventedResponder::default();
    responder.answered.insert("office.local".to_owned(), OWN_ADDRESS);
    assert!(register_names(&responder, &names(), &[OWN_ADDRESS]).is_ok());
}

#[test]
fn net_2_2_the_code_of_a_taken_name_is_in_the_registry() {
    let registry = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/reference/codes.md"))
        .expect("the registry of codes");
    assert!(registry.contains(&format!("| `{NAME_TAKEN}` | NET-2.2 |")));
}

struct OwnStandIn;

impl Responder for OwnStandIn {
    fn kind(&self) -> ResponderKind {
        ResponderKind::Own
    }

    fn answering_address(&self, _name: &ServiceName) -> Result<Option<IpAddr>, ResponderError> {
        Ok(None)
    }

    fn register(&self, _name: &ServiceName, _addresses: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        Err(RegisterFailure::Responder(ResponderError::new(
            ResponderKind::Own,
            Operation::Register,
        )))
    }
}

#[test]
fn prt_4_2_the_system_responder_comes_first() {
    let system: Box<dyn Responder> = Box::new(InventedResponder::default());
    let chosen = choose_responder(Some(system), || panic!("the own responder must not start")).expect("chosen");
    assert_eq!(chosen.kind(), ResponderKind::Avahi);
    assert!(chosen.kind().is_system());
}

#[cfg(windows)]
#[test]
fn prt_4_2_on_windows_the_own_responder_publishes_the_names() {
    assert!(ornis_names::system_responder().is_none());
    let chosen = ornis_names::local_responder().expect("the own responder starts beside the DNS client");
    assert_eq!(chosen.kind(), ResponderKind::Own);
}

#[test]
fn prt_4_2_the_own_responder_only_where_no_system_responder_runs() {
    let chosen = choose_responder(None, || Ok(Box::new(OwnStandIn))).expect("chosen");
    assert_eq!(chosen.kind(), ResponderKind::Own);
    assert!(!chosen.kind().is_system());
    assert_eq!(chosen.kind().as_str(), "mdns-sd");
}
