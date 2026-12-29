//! One person of the bundled provider, as `ornis` remembers it.

use crate::role::{Assignment, ProductRole};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::SystemTime;

/// The most characters of a name that a person writes.
pub const LONGEST_NAME: usize = 100;

/// The subject that the provider gave to a person: with the issuer, its identity (ACS-1.3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Subject(String);

/// A text that is not a subject.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotASubject;

impl fmt::Display for NotASubject {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not a subject")
    }
}

impl std::error::Error for NotASubject {}

impl Subject {
    /// The subject, as the provider writes it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Subject {
    type Error = NotASubject;

    /// At most 255 characters of ASCII (OpenID Connect Core, 2), none of them of control.
    fn try_from(text: String) -> Result<Self, NotASubject> {
        let valid = (1..=255).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_graphic());
        valid.then_some(Self(text)).ok_or(NotASubject)
    }
}

impl From<Subject> for String {
    fn from(subject: Subject) -> Self {
        subject.0
    }
}

impl fmt::Display for Subject {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A passkey that was made through a link of `ornis` or its page of the second passkey (IDP-4.11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownPasskey {
    /// Its identifier in the provider.
    pub identifier: String,
    /// The issuer where it was made: a passkey works only at its own address (ACS-6.5).
    pub issuer: String,
}

/// How far a person came.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    /// It was invited and has no passkey yet: it is in no group (IDP-4.5).
    Invited,
    /// It has registered.
    Active,
    /// It used a new registration link and is in no group until its passkey exists (IDP-4.5).
    Registering,
}

/// The one passkey that a link, or the page of the second passkey, admits (IDP-4.11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Admission {
    /// Since when: an earlier passkey is not of it.
    #[serde(with = "ornis_clock::instant")]
    pub since: SystemTime,
    /// Until when. A second passkey before it takes the first with it.
    #[serde(with = "ornis_clock::instant")]
    pub until: SystemTime,
    /// The passkey that it admitted.
    pub passkey: Option<String>,
    /// Whether the sessions that its code opened were ended already, because the time of the code ended.
    pub is_over: bool,
}

/// What the provider still has to be told about a person. It stays until the provider has done all of
/// it, whatever cut or failure comes between, and is done again from its beginning (ACS-4.1).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    /// It has to be made first: the provider does not have it yet.
    pub makes: bool,
    /// The person leaves its group and its sessions end before it has another one.
    pub closes: bool,
    /// Every session ends with a notice to each module, although the group stays (ACS-4.1, 2).
    pub renews: bool,
    /// These passkeys are removed.
    pub passkeys: Vec<String>,
}

/// One person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    /// Its subject. It is never given to another person (ACS-1.3).
    pub subject: Subject,
    /// Its name, only to be shown.
    pub name: String,
    /// Its user name in the provider, which `ornis` made from its name (ACS-6.6).
    pub user_name: String,
    /// Its mail address, only to write to it.
    pub mail: Option<String>,
    /// Its roles.
    pub role: Assignment,
    /// How far it came.
    pub standing: Standing,
    /// Whether another administrator has to confirm that it is an administrator again (ACS-6.5).
    pub waits: bool,
    /// Whether it is deactivated.
    pub is_deactivated: bool,
    /// Whether it was removed. What is left keeps the name of who the record names (ACS-6.3).
    pub is_removed: bool,
    /// The passkeys that `ornis` knows.
    pub passkeys: Vec<KnownPasskey>,
    /// The passkey that may come now.
    pub admission: Option<Admission>,
    /// What the provider still has to be told.
    pub pending: Option<Pending>,
    /// Whether the provider says something else of it than this record: a severe notice for as long as it lasts
    /// (ACS-1.10).
    pub differs: bool,
    /// When it was added.
    #[serde(with = "ornis_clock::instant")]
    pub added: SystemTime,
    /// When it last signed in, once it did.
    #[serde(with = "optional_instant")]
    pub signed_in: Option<SystemTime>,
}

impl Person {
    /// Whether it holds `role`, confirmed.
    pub fn holds(&self, role: ProductRole) -> bool {
        !self.is_removed && !self.is_deactivated && !self.waits && self.role.holds(role)
    }

    /// Whether it is an active administrator at `issuer` (ACS-3.1): not deactivated, with a passkey that
    /// works there. One that the provider could not be brought to is out of its group, so it counts for nobody.
    pub fn is_active_administrator(&self, issuer: &str) -> bool {
        self.holds(ProductRole::Administrator)
            && !(self.differs && self.pending.is_some())
            && self.standing != Standing::Invited
            && self.passkeys.iter().any(|passkey| passkey.issuer == issuer)
    }

    /// The group that it should be in now: none until its passkey is known (IDP-4.5) and while it waits.
    pub fn group(&self) -> Option<Assignment> {
        let enters = self.standing == Standing::Active && !self.waits && !self.is_deactivated && !self.is_removed;
        enters.then_some(self.role)
    }

    /// Whether `ornis` knows the passkey `identifier` of it.
    pub fn knows(&self, identifier: &str) -> bool {
        self.passkeys.iter().any(|passkey| passkey.identifier == identifier)
    }

    /// It is deactivated from now on.
    pub(crate) fn is_deactivated_now(&mut self) {
        self.is_deactivated = true;
        self.admission = None;
        self.owes().closes = true;
        // Its registration ended with it: with another passkey it is as it was before.
        if self.standing == Standing::Registering && !self.passkeys.is_empty() {
            self.standing = Standing::Active;
        }
    }

    /// It is removed from now on. Its name stays for the record (ACS-6.3).
    pub(crate) fn is_removed_now(&mut self) {
        self.is_removed = true;
        self.mail = None;
        self.admission = None;
        self.passkeys.clear();
        self.owes().closes = true;
    }

    /// Its passkey `identifier` is removed, and what was open with it ends.
    pub(crate) fn loses_passkey(&mut self, identifier: &str) {
        self.passkeys.retain(|passkey| passkey.identifier != identifier);
        let owed = self.owes();
        owed.passkeys.push(identifier.to_owned());
        owed.renews = true;
    }

    /// What the provider has to be told, to be added to.
    pub(crate) fn owes(&mut self) -> &mut Pending {
        self.pending.get_or_insert_default()
    }
}

/// An instant that may be missing, in the form of `ornis_clock::instant`.
pub(crate) mod optional_instant {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::SystemTime;

    #[derive(Serialize, Deserialize)]
    struct Written(#[serde(with = "ornis_clock::instant")] SystemTime);

    pub fn serialize<S: Serializer>(instant: &Option<SystemTime>, serializer: S) -> Result<S::Ok, S::Error> {
        instant.map(Written).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<SystemTime>, D::Error> {
        Ok(Option::<Written>::deserialize(deserializer)?.map(|written| written.0))
    }
}
