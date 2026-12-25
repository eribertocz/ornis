//! The door of the DNS server of the customer (NET-3.7): one record is added, read or deleted, over TCP and with a
//! signature of both sides (RFC 2136, RFC 8945). It is the only connection of this program (ARC-1.2).

use crate::permission::Checked;
use hickory_proto::op::{Message, MessageType, OpCode, Query, ResponseCode};
use hickory_proto::rr::rdata::TXT;
use hickory_proto::rr::rdata::tsig::TsigAlgorithm;
use hickory_proto::rr::{DNSClass, Name, RData, Record, RecordType, TSigVerifier, TSigner};
use ornis_clock::Clock;
use ornis_configuration::{Configuration, DnsKeyAlgorithm};
use ornis_outbound::{Destination, Endpoint, List, OtherHosts, Outbound, Request, Stream, tls_of_roots};
use ornis_random::Randomness;
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The longest time of one question and its answer, the connection included.
const LONGEST_EXCHANGE: Duration = Duration::from_secs(15);
/// How far the clocks of both sides may differ, in seconds (RFC 8945, 10).
const FUDGE: u16 = 300;
/// How many seconds another server may remember the record.
const TTL: u32 = 60;

/// Why the server did not do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsError {
    /// It did not answer in time.
    Unreachable,
    /// It refused, or its answer has no valid signature.
    Refused,
}

impl fmt::Display for DnsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unreachable => "dns-unreachable",
            Self::Refused => "dns-refused",
        })
    }
}

/// A server of DNS that takes updates. A record is always one TXT value: no call changes any other.
pub trait DnsServer: Send + Sync {
    /// Add `value` to the values of `record`; the same again changes nothing.
    fn add(&self, permission: &Checked, record: &str, value: &str) -> Result<(), DnsError>;

    /// Whether the server itself answers `value` among those of `record`.
    fn has(&self, permission: &Checked, record: &str, value: &str) -> Result<bool, DnsError>;

    /// Delete `value` from those of `record`, and no other; one that is not there is deleted.
    fn remove(&self, permission: &Checked, record: &str, value: &str) -> Result<(), DnsError>;
}

/// The server at `address.dns_server`.
pub struct SignedDns {
    clock: Arc<dyn Clock + Send + Sync>,
    randomness: Arc<dyn Randomness + Send + Sync>,
}

/// What does not come from the server, but from a part that cannot be written: nothing is sent.
fn unwritable<E>(_: E) -> DnsError {
    DnsError::Refused
}

fn name(text: &str) -> Result<Name, DnsError> {
    Name::from_ascii(format!("{text}.")).map_err(unwritable)
}

fn txt(record: &str, value: &str) -> Result<Record, DnsError> {
    let data = RData::TXT(TXT::try_new([value.as_bytes()].into_iter()).map_err(unwritable)?);
    Ok(Record::from_rdata(name(record)?, TTL, data))
}

/// The key of `permission`, which signs.
fn signer(permission: &Checked) -> Result<TSigner, DnsError> {
    let algorithm = match permission.algorithm {
        DnsKeyAlgorithm::HmacSha256 => TsigAlgorithm::HmacSha256,
        DnsKeyAlgorithm::HmacSha512 => TsigAlgorithm::HmacSha512,
    };
    let key_name = name(permission.key_name.as_str())?;
    // The library takes a copy and frees it without overwriting it: nothing that it offers reaches that copy. It lives
    // for one exchange; every other one of this program is wiped (PRC-5.7).
    TSigner::new(permission.key.to_vec(), algorithm, key_name, FUDGE).map_err(unwritable)
}

/// Whether the library may look for the signature of `bytes`, which anybody may have written: it adds the numbers of two
/// lists, supposes that only one signature is there, and counts back from its time, before or without a check.
fn may_be_signed(bytes: &[u8]) -> bool {
    let number = |at: usize| Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]));
    let fits = number(6).zip(number(8)).and_then(|(one, other)| one.checked_add(other));
    let message = Message::from_vec(bytes).ok().filter(|_| fits.is_some());
    let signature = message.as_ref().and_then(Message::signature);
    signature.is_some_and(|signature| signature.data.time >= u64::from(signature.data.fudge))
}

/// The answer `bytes` to the question `identifier`, when its signature is that of the server.
fn read(bytes: &[u8], identifier: u16, op_code: OpCode, verifier: &mut TSigVerifier) -> Result<Message, DnsError> {
    if !may_be_signed(bytes) {
        return Err(DnsError::Refused);
    }
    let answer = verifier.verify(bytes).map_err(|_| DnsError::Refused)?.into_message();
    let head = &answer.metadata;
    let is_it = head.id == identifier && head.message_type == MessageType::Response && head.op_code == op_code;
    is_it.then_some(answer).ok_or(DnsError::Refused)
}

/// Read `bytes`, on any of them, as the answer to a question that was signed: for the fuzz target. Whether it is one, or
/// how many values it has once nobody asks who signed it.
pub fn reads_an_answer(bytes: &[u8]) -> (bool, usize) {
    let question = || {
        let key = TSigner::new(vec![1; 32], TsigAlgorithm::HmacSha256, name("key").ok()?, FUDGE).ok()?;
        let mut question = Message::new(1, MessageType::Query, OpCode::Query);
        question.finalize(&key, 1_800_000_000).ok()?
    };
    let is_one = question().is_some_and(|mut verifier| read(bytes, 1, OpCode::Query, &mut verifier).is_ok());
    let count = Message::from_vec(bytes).map_or(0, |message| values(&message).count());
    (is_one, count)
}

/// The values of the TXT records of `answer`, each joined as one text.
fn values(answer: &Message) -> impl Iterator<Item = Vec<u8>> {
    answer.answers.iter().filter_map(|record| match &record.data {
        RData::TXT(text) => Some(text.txt_data.concat()),
        _ => None,
    })
}

/// Send `question` over `stream` with its length before it, as TCP carries it, and read the answer (RFC 1035, 4.2.2).
async fn ask(mut stream: Box<dyn Stream>, question: &[u8]) -> std::io::Result<Vec<u8>> {
    let length = u16::try_from(question.len()).map_err(|_| std::io::ErrorKind::InvalidInput)?;
    let mut sent = length.to_be_bytes().to_vec();
    sent.extend_from_slice(question);
    stream.write_all(&sent).await?;
    stream.flush().await?;
    let mut answer = vec![0; usize::from(stream.read_u16().await?)];
    stream.read_exact(&mut answer).await?;
    Ok(answer)
}

impl SignedDns {
    /// One that signs with the time of `clock`.
    pub fn new(clock: Arc<dyn Clock + Send + Sync>, randomness: Arc<dyn Randomness + Send + Sync>) -> Self {
        Self { clock, randomness }
    }

    fn message(&self, op_code: OpCode, name: Name, kind: RecordType) -> Result<Message, DnsError> {
        let mut identifier = [0; 2];
        self.randomness.fill(&mut identifier).map_err(unwritable)?;
        let mut message = Message::new(u16::from_be_bytes(identifier), MessageType::Query, op_code);
        message.metadata.recursion_desired = false;
        message.add_query(Query::query(name, kind));
        Ok(message)
    }

    /// Sign `message`, send it to the server and read its answer, whatever its code is.
    fn exchange(&self, permission: &Checked, mut message: Message) -> Result<Message, DnsError> {
        let now = self
            .clock
            .now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(unwritable)?;
        let verifier = message
            .finalize(&signer(permission)?, now.as_secs())
            .map_err(unwritable)?;
        let mut verifier = verifier.ok_or(DnsError::Refused)?;
        let question = message.to_vec().map_err(unwritable)?;
        let answer = self.over_tcp(permission, &question).ok_or(DnsError::Unreachable)?;
        read(&answer, message.metadata.id, message.metadata.op_code, &mut verifier)
    }

    /// Through the one door of the outbound connections, whose list has only this server (CFG-3, row 4).
    fn over_tcp(&self, permission: &Checked, question: &[u8]) -> Option<Vec<u8>> {
        let endpoint = Endpoint {
            host: permission.server.host.clone(),
            port: permission.server.port,
        };
        let others = OtherHosts {
            dns_provider: vec![endpoint.clone()],
            ..OtherHosts::default()
        };
        // Without a proxy: this program reaches the server of the customer and no other host (ARC-1.2).
        let configuration = Configuration::parse(b"").ok()?;
        let list = List::new(&configuration, others);
        let outbound = Outbound::new(&configuration, list, tls_of_roots(&[]).ok()?);
        let request = Request {
            destination: Destination::DnsProvider,
            endpoint,
            action: None,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        let exchanging = async { ask(outbound.open(&request).await.ok()?, question).await.ok() };
        runtime.block_on(async { tokio::time::timeout(LONGEST_EXCHANGE, exchanging).await.ok()? })
    }

    /// Send the update that holds only `change`.
    fn update(&self, permission: &Checked, change: Record) -> Result<(), DnsError> {
        let mut message = self.message(OpCode::Update, name(permission.zone.as_str())?, RecordType::SOA)?;
        message.add_authority(change);
        let answer = self.exchange(permission, message)?;
        (answer.metadata.response_code == ResponseCode::NoError)
            .then_some(())
            .ok_or(DnsError::Refused)
    }
}

impl DnsServer for SignedDns {
    fn add(&self, permission: &Checked, record: &str, value: &str) -> Result<(), DnsError> {
        self.update(permission, txt(record, value)?)
    }

    fn has(&self, permission: &Checked, record: &str, value: &str) -> Result<bool, DnsError> {
        let question = self.message(OpCode::Query, name(record)?, RecordType::TXT)?;
        let answer = self.exchange(permission, question)?;
        match answer.metadata.response_code {
            // Only what the server itself has counts, never what it remembers of another one.
            ResponseCode::NoError if answer.metadata.authoritative => {
                Ok(values(&answer).any(|found| found == value.as_bytes()))
            }
            ResponseCode::NoError | ResponseCode::NXDomain => Ok(false),
            _ => Err(DnsError::Refused),
        }
    }

    fn remove(&self, permission: &Checked, record: &str, value: &str) -> Result<(), DnsError> {
        let mut gone = txt(record, value)?;
        // This one value, and no other of the same name (RFC 2136, 2.5.4).
        (gone.dns_class, gone.ttl) = (DNSClass::NONE, 0);
        self.update(permission, gone)
    }
}
