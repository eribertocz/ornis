//! The question that proves a name (PRT-4.4): a multicast DNS question from a socket of its own,
//! and what the answers of a device, invented here on the loopback addresses, prove.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_practical_test::dns_message::{address_question, answered_addresses};
use ornis_practical_test::name_question::{MulticastQuestion, NameQuestion, Proof};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

const HOST: &str = "office.local";
const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;
const OTHER: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 77);

/// The answer to the question for `host`: one record A per address, its name compressed.
fn answer(host: &str, addresses: &[Ipv4Addr]) -> Vec<u8> {
    let mut message = address_question(host).expect("a question");
    message[2] = 0x84;
    message[7] = u8::try_from(addresses.len()).expect("few addresses");
    for address in addresses {
        message.extend([0xC0, 12, 0, 1, 0x80, 1, 0, 0, 0, 120, 0, 4]);
        message.extend(address.octets());
    }
    message
}

/// A device at `device` that answers every question it gets with `message`, until the test ends.
fn device(device: Ipv4Addr, message: Vec<u8>) -> SocketAddrV4 {
    let socket = UdpSocket::bind((device, 0)).expect("the device");
    let SocketAddr::V4(address) = socket.local_addr().expect("an address") else {
        unreachable!("an IPv4 socket")
    };
    let _device = std::thread::spawn(move || {
        let mut question = [0u8; 512];
        while let Ok((_, asker)) = socket.recv_from(&mut question) {
            let _sent = socket.send_to(&message, asker);
        }
    });
    address
}

fn prove(destination: SocketAddrV4) -> Proof {
    let question = MulticastQuestion {
        destination,
        pause: Duration::from_millis(50),
        limit: Duration::from_millis(300),
    };
    question.prove(HOST, IpAddr::V4(LOOPBACK))
}

#[test]
fn prt_4_4_the_question_is_of_type_a_for_the_host() {
    let mut expected = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 6];
    expected.extend(b"office");
    expected.push(5);
    expected.extend(b"local");
    expected.extend([0, 0, 1, 0x80, 1]);
    assert_eq!(address_question(HOST), Some(expected));
    assert_eq!(address_question(&"a".repeat(64)), None);
    assert_eq!(address_question("office..local"), None);
}

#[test]
fn prt_4_4_the_question_goes_to_the_multicast_group_for_at_most_10_seconds() {
    let question = MulticastQuestion::NETWORK;
    assert_eq!(
        question.destination,
        SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353)
    );
    assert_eq!(question.limit, Duration::from_secs(10));
}

#[test]
fn prt_4_4_only_the_records_of_the_host_in_an_answer_count() {
    assert_eq!(
        answered_addresses(&answer(HOST, &[LOOPBACK, OTHER]), HOST),
        [LOOPBACK, OTHER]
    );
    assert_eq!(answered_addresses(&answer("OFFICE.Local", &[OTHER]), HOST), [OTHER]);
    assert!(answered_addresses(&answer("office-id.local", &[OTHER]), HOST).is_empty());
    let mut question = answer(HOST, &[OTHER]);
    question[2] = 0;
    assert!(answered_addresses(&question, HOST).is_empty());
}

#[test]
fn prt_4_4_a_damaged_answer_is_read_without_failing() {
    let whole = answer(HOST, &[LOOPBACK, OTHER]);
    for length in 0..whole.len() {
        assert!(answered_addresses(&whole[..length], HOST).len() < 2);
    }
    for position in 0..whole.len() {
        for value in 0..=u8::MAX {
            let mut damaged = whole.clone();
            damaged[position] = value;
            assert!(answered_addresses(&damaged, HOST).len() <= 2);
        }
    }
    let mut looping = whole;
    looping[12] = 0xC0;
    looping[13] = 12;
    assert!(answered_addresses(&looping, HOST).is_empty());
}

#[test]
fn prt_4_4_an_answer_with_the_address_of_this_computer_proves_the_name() {
    assert_eq!(prove(device(LOOPBACK, answer(HOST, &[LOOPBACK]))), Proof::Answered);
}

#[test]
fn prt_4_4_a_name_nobody_answers_is_silent_after_the_limit() {
    let mute = UdpSocket::bind((LOOPBACK, 0)).expect("a mute device");
    let SocketAddr::V4(address) = mute.local_addr().expect("an address") else {
        unreachable!("an IPv4 socket")
    };
    let asked = Instant::now();
    assert_eq!(prove(address), Proof::Silent);
    assert!(asked.elapsed() >= Duration::from_millis(300));
}

#[test]
fn prt_4_4_an_answer_of_this_computer_without_its_address_is_silence() {
    assert_eq!(prove(device(LOOPBACK, answer(HOST, &[OTHER]))), Proof::Silent);
}

// macOS gives only 127.0.0.1 to its loopback interface.
#[cfg(not(target_os = "macos"))]
#[test]
fn prt_4_4_a_name_answered_from_another_address_is_taken() {
    let other = Ipv4Addr::new(127, 0, 0, 2);
    assert_eq!(prove(device(other, answer(HOST, &[other]))), Proof::Taken(other.into()));
}
