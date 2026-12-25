//! The proof of a name (PRT-4.4): a multicast DNS question from a socket of its own, as another
//! device of the network asks it, and never through the responder that registered the name.

use crate::dns_message::{address_question, answered_addresses};
use ornis_clock::Deadline;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::Duration;

/// The longest message of multicast DNS (RFC 6762, 17).
const LONGEST_MESSAGE: usize = 9000;

/// What the answers to the question for a name prove.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    /// The name gives the address of this computer.
    Answered,
    /// No answer, or none with that address.
    Silent,
    /// Another device, at this address, answers the name (NET-2.2).
    Taken(IpAddr),
}

/// What asks the network for a name.
pub trait NameQuestion {
    /// Ask for `host` on the interface of `address`, the address of this computer it must give.
    fn prove(&self, host: &str, address: IpAddr) -> Proof;
}

/// The multicast DNS question of type A.
#[derive(Clone, Copy, Debug)]
pub struct MulticastQuestion {
    /// Where the question is sent.
    pub destination: SocketAddrV4,
    /// How long the answers to one question are heard before it is asked again.
    pub pause: Duration,
    /// The longest wait for an answer.
    pub limit: Duration,
}

impl MulticastQuestion {
    /// The question to every device of the network, asked once a second for at most 10 seconds.
    pub const NETWORK: Self = Self {
        destination: SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353),
        pause: Duration::from_secs(1),
        limit: Duration::from_secs(10),
    };

    /// The same question, for names that were published a while ago: they answer at once.
    pub const SOON: Self = Self {
        limit: Duration::from_secs(3),
        ..Self::NETWORK
    };
}

/// What one answer of the device `sender` proves, when `address` is that of this computer.
fn proof_of(sender: IpAddr, answered: &[Ipv4Addr], address: IpAddr) -> Proof {
    let Some(first) = answered.first() else {
        return Proof::Silent;
    };
    if answered.iter().any(|found| IpAddr::V4(*found) == address) {
        Proof::Answered
    } else if sender == address {
        Proof::Silent
    } else {
        Proof::Taken(IpAddr::V4(*first))
    }
}

/// Hear the answers for `host` during `pause`: another device decides at once, so that one that
/// answers beside this computer is found too.
fn hear(socket: &UdpSocket, host: &str, address: IpAddr, pause: Duration) -> Proof {
    let mut proof = Proof::Silent;
    let mut message = vec![0u8; LONGEST_MESSAGE];
    let end = Deadline::after(pause);
    while let Some(left) = end.remaining() {
        let heard = socket
            .set_read_timeout(Some(left))
            .and_then(|()| socket.recv_from(&mut message));
        // A question that timed out or was refused has no answer: the next one may have it.
        let Ok((length, sender)) = heard else {
            continue;
        };
        let answered = answered_addresses(message.get(..length).unwrap_or_default(), host);
        match proof_of(sender.ip(), &answered, address) {
            Proof::Taken(other) => return Proof::Taken(other),
            Proof::Answered => proof = Proof::Answered,
            Proof::Silent => {}
        }
    }
    proof
}

impl NameQuestion for MulticastQuestion {
    fn prove(&self, host: &str, address: IpAddr) -> Proof {
        // A socket bound to an address sends its multicast through the interface of that address.
        let (Some(question), Ok(socket)) = (address_question(host), UdpSocket::bind(SocketAddr::new(address, 0)))
        else {
            return Proof::Silent;
        };
        let end = Deadline::after(self.limit);
        while let Some(left) = end.remaining() {
            let _sent = socket.send_to(&question, self.destination);
            let proof = hear(&socket, host, address, self.pause.min(left));
            if proof != Proof::Silent {
                return proof;
            }
        }
        Proof::Silent
    }
}
