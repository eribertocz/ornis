//! The two messages of a question for a name (RFC 1035, RFC 6762): the question of type A, and the
//! addresses an answer gives. An answer comes from the network: whatever its bytes are, reading it
//! gives the records it holds up to the first one that is damaged.

use std::net::Ipv4Addr;

/// The length of the header of a message.
const HEADER_LENGTH: usize = 12;
/// The type of a record of an IPv4 address.
const TYPE_A: u16 = 1;
/// The class of the records of the Internet.
const CLASS_IN: u16 = 1;
/// The top bit of a class: of a question, it asks for a unicast answer; of a record, it flushes
/// the caches (RFC 6762, 5.4 and 10.2).
const TOP_BIT: u16 = 0x8000;
/// The bit of the header that an answer has and a question does not.
const ANSWER_BIT: u16 = 0x8000;
/// The longest label.
const LABEL_LENGTH: usize = 63;
/// The most labels and pointers a name is followed through, so that no name loops.
const NAME_PARTS: usize = 64;

/// The question of type A for `host`, such as `office.local`, asking for a unicast answer; none
/// when a label of `host` is empty or too long.
pub fn address_question(host: &str) -> Option<Vec<u8>> {
    let mut message = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in host.split('.') {
        if label.is_empty() || label.len() > LABEL_LENGTH {
            return None;
        }
        message.push(u8::try_from(label.len()).ok()?);
        message.extend(label.as_bytes());
    }
    message.push(0);
    message.extend(TYPE_A.to_be_bytes());
    message.extend((CLASS_IN | TOP_BIT).to_be_bytes());
    Some(message)
}

/// The number of two bytes at `offset`.
fn number(message: &[u8], offset: usize) -> Option<u16> {
    let bytes = message.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes(bytes.try_into().ok()?))
}

/// The name at `offset`, in lower case, and the offset after it.
fn name(message: &[u8], offset: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = Vec::new();
    let mut position = offset;
    let mut after = None;
    for _ in 0..NAME_PARTS {
        let length = usize::from(*message.get(position)?);
        if length == 0 {
            return Some((labels.join("."), after.unwrap_or(position + 1)));
        }
        if length > LABEL_LENGTH {
            after = after.or(Some(position + 2));
            position = usize::from(number(message, position)? & 0x3FFF);
        } else {
            let label = message.get(position + 1..position + 1 + length)?;
            labels.push(String::from_utf8_lossy(label).to_ascii_lowercase());
            position += 1 + length;
        }
    }
    None
}

/// The record at `offset`: its address when it is one of type A for `host`, and the offset after
/// the record.
fn record(message: &[u8], offset: usize, host: &str) -> Option<(Option<Ipv4Addr>, usize)> {
    let (owner, fields) = name(message, offset)?;
    let kind = number(message, fields)?;
    let class = number(message, fields + 2)? & !TOP_BIT;
    let data = fields + 10;
    let after = data + usize::from(number(message, fields + 8)?);
    let value = message.get(data..after)?;
    let address = <[u8; 4]>::try_from(value).ok().map(Ipv4Addr::from);
    let wanted = owner.eq_ignore_ascii_case(host) && kind == TYPE_A && class == CLASS_IN;
    Some((address.filter(|_| wanted), after))
}

/// Every address `message` gives for `host`; none when it is not an answer.
pub fn answered_addresses(message: &[u8], host: &str) -> Vec<Ipv4Addr> {
    let mut found = Vec::new();
    let count = |offset| number(message, offset).unwrap_or(0);
    if count(2) & ANSWER_BIT == 0 {
        return found;
    }
    let mut offset = HEADER_LENGTH;
    for _ in 0..count(4) {
        let Some((_, after)) = name(message, offset) else {
            return found;
        };
        offset = after + 4;
    }
    let records = u32::from(count(6)) + u32::from(count(8)) + u32::from(count(10));
    for _ in 0..records {
        let Some((address, after)) = record(message, offset, host) else {
            return found;
        };
        found.extend(address);
        offset = after;
    }
    found
}
