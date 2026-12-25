//! A server of DNS over TCP that accepts signed updates (RFC 2136, RFC 8945), written with the same library as the client
//! and without any code of it. A test decides how it misbehaves.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use hickory_proto::op::{Message, MessageType, OpCode, ResponseCode};
use hickory_proto::rr::rdata::tsig::TsigAlgorithm;
use hickory_proto::rr::{DNSClass, Name, RData, Record, TSigResponseContext, TSigner};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const KEY: &[u8] = b"an invented key of the tests, 32";
pub const ZONE: &str = "example.com.";

/// How the server misbehaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    Good,
    /// It does what is asked and does not sign its answer.
    Unsigned,
    /// It signs with another key.
    OtherKey,
    /// Its answer is of another question.
    OtherQuestion,
    /// It says that it is no authority for the zone.
    NoAuthority,
    /// It ends the connection in the middle of its answer.
    Cut,
    /// It answers bytes that are nothing.
    Noise,
    /// It signed its answer an hour ago.
    Old,
}

type Records = Arc<Mutex<Vec<Record>>>;
type Questions = Arc<Mutex<Vec<Vec<u8>>>>;

/// A running server.
pub struct Server {
    pub address: SocketAddr,
    pub manner: Arc<Mutex<Manner>>,
    pub records: Records,
    /// The questions that arrived, whole.
    pub questions: Questions,
}

fn signer(key: &[u8]) -> TSigner {
    let name = Name::from_ascii("ornis-key.").expect("a name");
    TSigner::new(key.to_vec(), TsigAlgorithm::HmacSha256, name, 300).expect("a signer")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after the epoch")
        .as_secs()
}

/// Do the update of `question`: only one record is added or deleted at a time.
fn update(question: &Message, records: &mut Vec<Record>) -> ResponseCode {
    let zone = Name::from_ascii(ZONE).expect("a name");
    if question.queries.first().map(|query| query.name()) != Some(&zone) {
        return ResponseCode::NotAuth;
    }
    for change in &question.authorities {
        let same = |known: &Record| known.name == change.name && known.data == change.data;
        match change.dns_class {
            DNSClass::IN if records.iter().any(same) => {}
            DNSClass::IN => records.push(change.clone()),
            DNSClass::NONE => records.retain(|known| !same(known)),
            _ => return ResponseCode::FormErr,
        }
    }
    ResponseCode::NoError
}

fn answer(bytes: &[u8], manner: Manner, records: &Records) -> Option<Vec<u8>> {
    let question = Message::from_vec(bytes).ok()?;
    let mut answer = Message::new(question.metadata.id, MessageType::Response, question.metadata.op_code);
    let own = signer(KEY);
    let Ok((mac, ..)) = own.verify_message_byte(bytes, None, true) else {
        answer.metadata.response_code = ResponseCode::NotAuth;
        return answer.to_vec().ok();
    };
    let mut records = records.lock().expect("no panic");
    if question.metadata.op_code == OpCode::Update {
        answer.metadata.response_code = update(&question, &mut records);
    } else {
        let name = question.queries.first()?.name().clone();
        answer.metadata.authoritative = manner != Manner::NoAuthority;
        let found = records
            .iter()
            .filter(|record| record.name == name && matches!(record.data, RData::TXT(_)));
        answer.answers = found.cloned().collect();
    }
    if manner == Manner::OtherQuestion {
        answer.metadata.id ^= 1;
    }
    if manner != Manner::Unsigned {
        let key = if manner == Manner::OtherKey {
            b"another key of the tests, not it"
        } else {
            KEY
        };
        let time = if manner == Manner::Old { now() - 3600 } else { now() };
        let context = TSigResponseContext::new(answer.metadata.id, time, signer(key), mac, None);
        let signature = context.sign(&answer.to_vec().ok()?).expect("signed");
        answer.set_signature(signature);
    }
    answer.to_vec().ok()
}

fn serve(mut stream: TcpStream, server: &(Arc<Mutex<Manner>>, Records, Questions)) -> Option<()> {
    let mut length = [0; 2];
    stream.read_exact(&mut length).ok()?;
    let mut question = vec![0; usize::from(u16::from_be_bytes(length))];
    stream.read_exact(&mut question).ok()?;
    server.2.lock().expect("no panic").push(question.clone());
    let manner = *server.0.lock().expect("no panic");
    let mut answer = answer(&question, manner, &server.1)?;
    if manner == Manner::Noise {
        answer = vec![0xFF; 300];
    }
    let length = u16::try_from(answer.len()).ok()?;
    if manner == Manner::Cut {
        answer.truncate(answer.len() / 2);
    }
    stream.write_all(&length.to_be_bytes()).ok()?;
    stream.write_all(&answer).ok()
}

impl Server {
    /// Start one on this computer alone. It ends with the program of the tests.
    pub fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a port");
        let address = listener.local_addr().expect("an address");
        let parts = (Arc::new(Mutex::new(Manner::Good)), Records::default(), Arc::default());
        let server = Self {
            address,
            manner: Arc::clone(&parts.0),
            records: Arc::clone(&parts.1),
            questions: Arc::clone(&parts.2),
        };
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _served = serve(stream, &parts);
            }
        });
        server
    }

    pub fn behave(&self, manner: Manner) {
        *self.manner.lock().expect("no panic") = manner;
    }

    /// Every record, as the name and its value.
    pub fn values(&self) -> Vec<(String, String)> {
        let records = self.records.lock().expect("no panic");
        records
            .iter()
            .filter_map(|record| match &record.data {
                RData::TXT(text) => {
                    let value = String::from_utf8(text.txt_data.concat()).ok()?;
                    Some((record.name.to_ascii().trim_end_matches('.').to_owned(), value))
                }
                _ => None,
            })
            .collect()
    }
}
