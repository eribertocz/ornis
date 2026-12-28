//! A time-stamping service of the tests, with keys of its own: it signs right answers, and any other one that a test asks for.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_seals::NoAnswer;
use rcgen::PKCS_ECDSA_P256_SHA256;
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, CertifiedIssuer, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    SigningKey,
};
use std::time::{Duration, SystemTime};

/// Any DER with this tag and content.
pub fn tagged(tag: u8, content: &[u8]) -> Vec<u8> {
    let length = content.len();
    let length = match length {
        0..=127 => vec![length as u8],
        128..=255 => vec![0x81, length as u8],
        _ => vec![0x82, (length >> 8) as u8, length as u8],
    };
    [vec![tag], length, content.to_vec()].concat()
}

fn sequence(parts: &[Vec<u8>]) -> Vec<u8> {
    tagged(0x30, &parts.concat())
}

fn integer(content: &[u8]) -> Vec<u8> {
    tagged(0x02, content)
}

const SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const SHA1: &[u8] = &[0x2B, 0x0E, 0x03, 0x02, 0x1A];
const SIGNED_DATA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x02];
const TIME_STAMP: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x10, 0x01, 0x04];
const CONTENT_TYPE: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x03];
const MESSAGE_DIGEST: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x04];
const SIGNING_CERTIFICATE_V2: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x10, 0x02, 0x2F];
const ECDSA_WITH_SHA256: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02];

fn kind(oid: &[u8]) -> Vec<u8> {
    tagged(0x06, oid)
}

fn algorithm(oid: &[u8]) -> Vec<u8> {
    sequence(&[kind(oid)])
}

fn sha256(content: &[u8]) -> Vec<u8> {
    aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, content)
        .as_ref()
        .to_vec()
}

/// What a test changes of a right answer.
#[derive(Clone, Debug)]
pub struct Wish {
    /// The status, 0 when it is granted.
    pub status: u8,
    /// Another digest than that of the question.
    pub digest: Option<[u8; 32]>,
    /// Another nonce, or none.
    pub nonce: Option<Option<Vec<u8>>>,
    /// The instant, as the service writes it.
    pub instant: String,
    /// Whether the certificates are in it.
    pub has_certificates: bool,
    /// The certificate that the signed attributes name, when it is another one.
    pub bound_to: Option<Vec<u8>>,
    /// Whether the content is changed once it was signed.
    pub is_altered: bool,
    /// Whether the digest of the signature is a SHA-1.
    pub is_weak: bool,
}

/// The service.
pub struct Authority {
    root: CertifiedIssuer<'static, KeyPair>,
    key: KeyPair,
    leaf: Certificate,
}

/// The purpose of a certificate for time stamps.
pub fn time_stamps() -> ExtendedKeyUsagePurpose {
    ExtendedKeyUsagePurpose::Other(vec![1, 3, 6, 1, 5, 5, 7, 3, 8])
}

/// `instant` in the form of a time stamp.
pub fn written(instant: SystemTime) -> String {
    let seconds = instant
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("after 1970")
        .as_secs();
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // The civil date of a number of days, of the calendar of ISO 8601.
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * part + 2) / 5 + 1;
    let month = if part < 10 { part + 3 } else { part - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (rest / 3_600, rest / 60 % 60, rest % 60);
    format!("{year:04}{month:02}{day:02}{hour:02}{minute:02}{second:02}Z")
}

impl Wish {
    /// A right answer at `instant`.
    pub fn at(instant: SystemTime) -> Self {
        Self {
            status: 0,
            digest: None,
            nonce: None,
            instant: written(instant),
            has_certificates: true,
            bound_to: None,
            is_altered: false,
            is_weak: false,
        }
    }
}

impl Authority {
    /// One whose certificate is for time stamps alone.
    pub fn new() -> Self {
        Self::with(vec![time_stamps()])
    }

    /// One whose certificate is for `purposes`.
    pub fn with(purposes: Vec<ExtendedKeyUsagePurpose>) -> Self {
        let mut root = CertificateParams::default();
        root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let root = CertifiedIssuer::self_signed(root, KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).expect("a key"))
            .expect("a root");
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).expect("a key");
        let mut leaf = CertificateParams::default();
        leaf.extended_key_usages = purposes;
        let leaf = leaf.signed_by(&key, &root).expect("a certificate");
        Self { root, key, leaf }
    }

    /// The root that a computer has to trust, in DER.
    pub fn root(&self) -> Vec<u8> {
        self.root.der().to_vec()
    }

    /// The answer to `question`, as `wish` wants it.
    pub fn answer(&self, question: &[u8], wish: &Wish) -> Vec<u8> {
        let digest = wish
            .digest
            .map_or_else(|| question[24..56].to_vec(), |digest| digest.to_vec());
        let nonce = wish.nonce.clone().unwrap_or_else(|| Some(question[58..66].to_vec()));
        let imprint = sequence(&[algorithm(SHA256), tagged(0x04, &digest)]);
        let mut parts = vec![integer(&[1]), kind(&[0x2A, 0x03]), imprint, integer(&[7])];
        parts.push(tagged(0x18, wish.instant.as_bytes()));
        // The accuracy, one second.
        parts.push(sequence(&[integer(&[1])]));
        parts.extend(nonce.map(|nonce| integer(&nonce)));
        let content = sequence(&parts);
        let status = sequence(&[integer(&[wish.status])]);
        if wish.status > 1 {
            return sequence(&[status]);
        }
        sequence(&[status, self.token(&content, wish)])
    }

    fn token(&self, content: &[u8], wish: &Wish) -> Vec<u8> {
        let leaf = self.leaf.der().to_vec();
        let bound = sha256(wish.bound_to.as_ref().unwrap_or(&leaf));
        let bound = sequence(&[sequence(&[sequence(&[tagged(0x04, &bound)])])]);
        let attribute = |oid, value: Vec<u8>| sequence(&[kind(oid), tagged(0x31, &value)]);
        let mut attributes = [
            attribute(CONTENT_TYPE, kind(TIME_STAMP)),
            attribute(MESSAGE_DIGEST, tagged(0x04, &sha256(content))),
            attribute(SIGNING_CERTIFICATE_V2, bound),
        ];
        attributes.sort();
        let attributes = attributes.concat();
        let signature = self.key.sign(&tagged(0x31, &attributes)).expect("signed");
        let named = self.root_name_and_number(&leaf);
        let strong = if wish.is_weak { SHA1 } else { SHA256 };
        let signer = sequence(&[
            integer(&[1]),
            named,
            algorithm(strong),
            tagged(0xA0, &attributes),
            algorithm(ECDSA_WITH_SHA256),
            tagged(0x04, &signature),
        ]);
        let mut content = content.to_vec();
        if wish.is_altered {
            // The last letter of the number of the time stamp.
            let number = content
                .windows(3)
                .position(|bytes| bytes == [0x02, 0x01, 0x07])
                .expect("a number");
            content[number + 2] = 8;
        }
        let content = sequence(&[kind(TIME_STAMP), tagged(0xA0, &tagged(0x04, &content))]);
        let certificates = tagged(0xA0, &leaf);
        let data = sequence(&[
            integer(&[3]),
            tagged(0x31, &algorithm(SHA256)),
            content,
            if wish.has_certificates {
                certificates
            } else {
                Vec::new()
            },
            tagged(0x31, &signer),
        ]);
        sequence(&[kind(SIGNED_DATA), tagged(0xA0, &data)])
    }

    /// How a signature names the certificate `leaf`: its issuer and its number.
    fn root_name_and_number(&self, leaf: &[u8]) -> Vec<u8> {
        use x509_cert::der::{Decode, Encode};
        let leaf = x509_cert::Certificate::from_der(leaf).expect("a certificate");
        let leaf = leaf.tbs_certificate();
        let name = leaf.issuer().to_der().expect("a name");
        sequence(&[name, leaf.serial_number().to_der().expect("a number")])
    }

    /// A right answer to `question` now, as a service gives it.
    pub fn right(&self, question: &[u8], now: SystemTime) -> Result<Vec<u8>, NoAnswer> {
        Ok(self.answer(question, &Wish::at(now)))
    }
}

/// An instant of the tests.
pub fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}
