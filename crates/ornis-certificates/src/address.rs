//! The names of the services under an own domain (NET-4.1), and their challenge records (NET-3.7).

use std::fmt;

/// What each service has before `<address>`, by the name of its folders (PRC-5.9), in the order of NET-4.1.
pub const NAMES: [(&str, &str); 5] = [
    ("ceyx", ""),
    ("provider", "id."),
    ("accipiter", "data."),
    ("nucifraga", "ai."),
    ("ornis", "admin."),
];

/// The most bytes of a name of DNS.
const LONGEST_NAME: usize = 253;
/// The most bytes of one of its labels.
const LONGEST_LABEL: usize = 63;
/// What comes before the name of a service in its challenge record (RFC 8555, 8.4).
const CHALLENGE: &str = "_acme-challenge.";

/// The address `<address>` of an installation with an own domain or a certificate of its company: a name of DNS of
/// at least two labels, in lower case, under which every service has its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address(String);

/// Whether `text` is a label of a name of a computer.
fn is_label(text: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    let ends = !text.starts_with('-') && !text.ends_with('-');
    (1..=LONGEST_LABEL).contains(&text.len()) && ends && text.bytes().all(allowed)
}

impl Address {
    /// The address `text`, or `None` when it is not one, or leaves no room for the names of the services.
    pub fn parse(text: &str) -> Option<Self> {
        let last = text.rsplit('.').next().unwrap_or_default();
        let is_number = last.bytes().all(|byte| byte.is_ascii_digit());
        let is_name = text.contains('.') && text.split('.').all(is_label) && !is_number;
        let address = is_name.then(|| Self(text.to_owned()))?;
        address
            .names()
            .iter()
            .all(|name| name.len() <= LONGEST_NAME)
            .then_some(address)
    }

    /// The address.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name of every service, in the order of NET-4.1.
    pub fn names(&self) -> [String; 5] {
        NAMES.map(|(_, before)| format!("{before}{}", self.0))
    }

    /// The name of the service whose folders are called `owner`.
    pub fn name_of(&self, owner: &str) -> Option<String> {
        let found = NAMES.iter().find(|(known, _)| *known == owner);
        found.map(|(_, before)| format!("{before}{}", self.0))
    }

    /// Whether `name` is one of a service of this address.
    pub fn has(&self, name: &str) -> bool {
        self.names().iter().any(|known| known == name)
    }

    /// The name of the challenge record of `name`, one of a service, when `ornis` writes in `zone` (NET-3.7): that of
    /// the name itself when it is inside the zone, and otherwise one of the zone, to which the domain delegates it.
    /// `None` when it is longer than a name of DNS may be, or `name` is of no service.
    pub fn challenge(&self, name: &str, zone: &str) -> Option<Challenge> {
        self.has(name).then_some(())?;
        let own = format!("{CHALLENGE}{name}");
        // The zone may also be of that one name.
        let is_inside = own
            .strip_suffix(zone)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'));
        let record = if is_inside {
            own.clone()
        } else {
            format!("{own}.{zone}")
        };
        (own.len() <= LONGEST_NAME && record.len() <= LONGEST_NAME).then_some(Challenge { own, record })
    }
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Where the challenge of a name is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Challenge {
    /// The name that the authority asks for.
    own: String,
    /// The name of the record that is written.
    record: String,
}

impl Challenge {
    /// The name of the record that is written.
    pub fn record(&self) -> &str {
        &self.record
    }

    /// The line of the domain that delegates the challenge, ready to copy (NET-3.7); `None` when it is not delegated.
    pub fn delegation(&self) -> Option<String> {
        (self.own != self.record).then(|| format!("{}. CNAME {}.", self.own, self.record))
    }
}
