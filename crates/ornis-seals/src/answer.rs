//! The answer of a time-stamping service (RFC 3161, 2.4.2).

use crate::chain::{Refused, TrustedRoots, is_for_time_stamps, is_trusted};
use crate::question::{Digest, Question};
use crate::signed::signed;
use std::time::{Duration, SystemTime};
use x509_cert::der::asn1::{Any, ObjectIdentifier, OctetString};
use x509_cert::der::{DateTime, Decode, Encode, Tag, Tagged};

/// The most bytes of an answer.
pub const LONGEST_ANSWER: usize = 64 * 1024;

/// The states of an answer that has a time stamp: granted, and granted with a change that it says.
const GRANTED: [&[u8]; 2] = [&[0], &[1]];
const SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.1");
/// The parts of a time stamp before those that it may not have: version, policy, digest, number and instant.
const FIRST: usize = 5;

/// What a time stamp proves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Proved {
    /// The digest that existed.
    pub digest: Digest,
    /// When it did, at the latest.
    pub instant: SystemTime,
}

/// A right answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// Its instant, by the clock of the service.
    pub instant: SystemTime,
    /// The token, which anybody can check later without asking the service.
    pub token: Vec<u8>,
}

/// The content of a time stamp.
struct Content {
    digest: Digest,
    since_1970: Duration,
    nonce: Option<Vec<u8>>,
}

fn sequence(der: &[u8]) -> Option<Vec<Any>> {
    Vec::<Any>::from_der(der).ok()
}

/// The number that these two digits write.
fn two(digits: &[u8]) -> Option<u8> {
    match digits {
        [tens @ b'0'..=b'9', ones @ b'0'..=b'9'] => Some((tens - b'0') * 10 + (ones - b'0')),
        _ => None,
    }
}

/// The instant that `text` writes, `YYYYMMDDhhmmss`, a fraction or none, and `Z`. The fraction is left out.
fn instant(text: &[u8]) -> Option<Duration> {
    let text = text.strip_suffix(b"Z")?;
    let (whole, fraction) = text.split_at_checked(14)?;
    let is_fraction = |fraction: &[u8]| !fraction.is_empty() && fraction.iter().all(u8::is_ascii_digit);
    if !fraction.is_empty() && !fraction.strip_prefix(b".").is_some_and(is_fraction) {
        return None;
    }
    let mut parts = whole.chunks(2).map(two);
    let mut next = || parts.next().flatten();
    let year = u16::from(next()?) * 100 + u16::from(next()?);
    let date = DateTime::new(year, next()?, next()?, next()?, next()?, next()?);
    Some(date.ok()?.unix_duration())
}

/// The digest of the part `imprint`, which is a SHA-256.
fn digest_of(imprint: &Any) -> Option<Digest> {
    let parts = sequence(&imprint.to_der().ok()?)?;
    let [algorithm, digest] = parts.as_slice() else {
        return None;
    };
    let algorithm = sequence(&algorithm.to_der().ok()?)?;
    let algorithm = algorithm.first()?.decode_as::<ObjectIdentifier>().ok()?;
    let digest = digest.decode_as::<OctetString>().ok()?;
    let digest = digest.as_bytes().try_into().ok();
    digest.filter(|_| algorithm == SHA256)
}

impl Content {
    fn read(der: &[u8]) -> Option<Self> {
        let parts = sequence(der)?;
        let [version, _policy, imprint, _number, time] = parts.first_chunk::<FIRST>()?;
        let is_known = version.tag() == Tag::Integer && version.value() == [1] && time.tag() == Tag::GeneralizedTime;
        let mut rest = parts.iter().skip(FIRST);
        Some(Self {
            digest: digest_of(imprint).filter(|_| is_known)?,
            since_1970: instant(time.value())?,
            nonce: rest
                .find(|part| part.tag() == Tag::Integer)
                .map(|part| part.value().to_vec()),
        })
    }
}

/// What the token `token` proves, when its signature is right and of a certificate for time stamps alone. Whether anybody trusts
/// that certificate was looked at when it came, with the roots of that day.
pub fn proved(token: &[u8]) -> Result<Proved, Refused> {
    let signed = signed(token)?;
    if !is_for_time_stamps(&signed.leaf) {
        return Err(Refused::OtherPurpose);
    }
    let content = Content::read(&signed.content).ok_or(Refused::Unreadable)?;
    Ok(Proved {
        digest: content.digest,
        instant: SystemTime::UNIX_EPOCH + content.since_1970,
    })
}

/// The token of an answer that the service granted.
fn token_of(answer: &[u8]) -> Result<Vec<u8>, Refused> {
    let parts = sequence(answer).ok_or(Refused::Unreadable)?;
    let status = parts.first().and_then(|status| sequence(&status.to_der().ok()?));
    let status = status.and_then(|status| status.into_iter().next());
    let status = status.filter(|status| status.tag() == Tag::Integer);
    if !GRANTED.contains(&status.ok_or(Refused::Unreadable)?.value()) {
        return Err(Refused::NotGranted);
    }
    match parts.as_slice() {
        [_, token] => token.to_der().map_err(|_| Refused::Unreadable),
        _ => Err(Refused::Unreadable),
    }
}

/// The time stamp of `answer` to `question`, when every part of it is right and its certificate was, at the instant that it
/// says, of a chain to one of `roots`, those that this computer trusts.
pub fn answered(answer: &[u8], question: &Question, roots: &dyn TrustedRoots) -> Result<Stamp, Refused> {
    if answer.len() > LONGEST_ANSWER {
        return Err(Refused::Unreadable);
    }
    let token = token_of(answer)?;
    let signed = signed(&token)?;
    let content = Content::read(&signed.content).ok_or(Refused::Unreadable)?;
    if content.digest != *question.digest() {
        return Err(Refused::OtherDigest);
    }
    if content.nonce.as_deref() != Some(question.nonce()) {
        return Err(Refused::OtherNonce);
    }
    if !is_for_time_stamps(&signed.leaf) {
        return Err(Refused::OtherPurpose);
    }
    if !is_trusted(&signed.certificates, roots, content.since_1970) {
        return Err(Refused::Untrusted);
    }
    Ok(Stamp {
        instant: SystemTime::UNIX_EPOCH + content.since_1970,
        token,
    })
}
