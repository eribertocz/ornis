//! One entry of the record and its only written form, the canonical JSON of RFC 8785.

use crate::digest::EntryDigest;
use crate::later::{EntryAction, EntryTarget};
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::time::SystemTime;

/// Who changed something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Actor {
    /// A person, by the pair of ACS-1.3.
    Person {
        /// The issuer of its identity.
        issuer: String,
        /// The subject given by that issuer.
        subject: String,
    },
    /// A program of the installation.
    Program(ProgramActor),
}

/// The actors that are not a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgramActor {
    /// `ornis` itself, as the schedule asks.
    Ornis,
    /// The rescue of ADM-5.
    Rescue,
}

impl Actor {
    /// `ornis` itself.
    pub const ORNIS: Self = Self::Program(ProgramActor::Ornis);
    /// The rescue.
    pub const RESCUE: Self = Self::Program(ProgramActor::Rescue);
}

/// What was done: the actions of the table of ADM-6, stable between versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// The role of a person changed.
    #[serde(rename = "role.changed")]
    RoleChanged,
    /// A person joined.
    #[serde(rename = "person.joined")]
    PersonJoined,
    /// A person was invited (ACS-6.2).
    #[serde(rename = "person.invited")]
    PersonInvited,
    /// A new registration link was given to a person who exists (ACS-6.5).
    #[serde(rename = "person.registering")]
    PersonRegistering,
    /// Another administrator confirmed one who registered again (ACS-6.5).
    #[serde(rename = "person.confirmed")]
    PersonConfirmed,
    /// A person was deactivated.
    #[serde(rename = "person.deactivated")]
    PersonDeactivated,
    /// A person was activated again.
    #[serde(rename = "person.activated")]
    PersonActivated,
    /// A person was removed (ACS-6.3).
    #[serde(rename = "person.removed")]
    PersonRemoved,
    /// A one-time link was used (IDP-8.3).
    #[serde(rename = "link.used")]
    LinkUsed,
    /// An invitation or another link was cancelled.
    #[serde(rename = "link.cancelled")]
    LinkCancelled,
    /// A person made a second passkey (IDP-4.11).
    #[serde(rename = "passkey.added")]
    PasskeyAdded,
    /// A passkey was removed (ACS-6.4, IDP-4.11).
    #[serde(rename = "passkey.removed")]
    PasskeyRemoved,
    /// An administrator reviewed a passkey that was not made from Ornis (IDP-4.11).
    #[serde(rename = "passkey.reviewed")]
    PasskeyReviewed,
    /// An administrator reviewed who is one (ACS-3.8).
    #[serde(rename = "administrators.reviewed")]
    AdministratorsReviewed,
    /// A setting changed: `item` is its key, never its value.
    #[serde(rename = "setting.changed")]
    SettingChanged,
    /// The archive of a restore was deleted (BKP-5.2).
    #[serde(rename = "archive.removed")]
    ArchiveRemoved,
    /// Uninstalling Ornis was ordered (ADM-8.1).
    #[serde(rename = "uninstall.requested")]
    UninstallRequested,
    /// Ornis was uninstalled: its last step.
    #[serde(rename = "uninstall")]
    Uninstall,
    /// Another row was installed.
    #[serde(rename = "upgrade")]
    Upgrade,
    /// A backup was made.
    #[serde(rename = "backup")]
    Backup,
    /// A backup was restored.
    #[serde(rename = "restore")]
    Restore,
    /// The rescue was used.
    #[serde(rename = "rescue")]
    Rescue,
    /// Who can reach the installation changed.
    #[serde(rename = "exposure.changed")]
    ExposureChanged,
    /// A key was replaced.
    #[serde(rename = "key.rotated")]
    KeyRotated,
    /// An administrator reviewed the change of the recovery key (BKP-2.11).
    #[serde(rename = "key.reviewed")]
    KeyReviewed,
    /// Something offered was marked "Not wanted".
    #[serde(rename = "choice.not_wanted")]
    ChoiceNotWanted,
    /// An interrupted task was finished or undone (PRC-7.2).
    #[serde(rename = "task.settled")]
    TaskSettled,
    /// The certificate of a company was loaded (NET-3.6).
    #[serde(rename = "certificate.loaded")]
    CertificateLoaded,
    /// The permission to write in the domain changed (NET-3.8).
    #[serde(rename = "domain.permission")]
    DomainPermission,
    /// The terms of the public authority were accepted (NET-3.9).
    #[serde(rename = "terms.accepted")]
    TermsAccepted,
    /// Ornis was paused (PRC-3.2).
    #[serde(rename = "paused")]
    Paused,
    /// Ornis was resumed.
    #[serde(rename = "resumed")]
    Resumed,
    /// An administrator reviewed an altered record (ADM-6.5).
    #[serde(rename = "record.reviewed")]
    RecordReviewed,
}

/// A member of the target that is an identifier. The other two have their own types:
/// [`Target::with_outcome`], and the digest that a review holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetMember {
    /// The issuer of the identity of a person.
    Issuer,
    /// A service, a key, a backup or a choice.
    Item,
    /// The new role or choice.
    New,
    /// The old role or choice.
    Old,
    /// A role.
    Role,
    /// A row of the compatibility table.
    Row,
    /// The instant that a restore goes back to (BKP-5.2).
    Since,
    /// The subject of a person.
    Subject,
}

/// How a task ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// It ended without interruption.
    Done,
    /// It was interrupted, then finished.
    Finished,
    /// It failed or was interrupted, and was undone.
    Undone,
}

impl Outcome {
    /// The outcome that `text` is the value of.
    fn parse(text: &str) -> Option<Self> {
        let all = [Self::Done, Self::Finished, Self::Undone];
        all.into_iter().find(|outcome| outcome.as_str() == text)
    }

    /// The value of the member `outcome`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Finished => "finished",
            Self::Undone => "undone",
        }
    }
}

/// What was changed: identifiers only, never a secret or a business value (ADM-6.1). Its members
/// are declared in the byte order of their names, that of the written form.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Target {
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<EntryDigest>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issuer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    old: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outcome: Option<Outcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    row: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    since: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
}

impl Target {
    /// A target with no member yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The same target with `member` set to `value`.
    #[must_use]
    pub fn with(mut self, member: TargetMember, value: impl Into<String>) -> Self {
        let place = match member {
            TargetMember::Issuer => &mut self.issuer,
            TargetMember::Item => &mut self.item,
            TargetMember::New => &mut self.new,
            TargetMember::Old => &mut self.old,
            TargetMember::Role => &mut self.role,
            TargetMember::Row => &mut self.row,
            TargetMember::Since => &mut self.since,
            TargetMember::Subject => &mut self.subject,
        };
        *place = Some(value.into());
        self
    }

    /// The same target of a task that ended so.
    #[must_use]
    pub fn with_outcome(mut self, outcome: Outcome) -> Self {
        self.outcome = Some(outcome);
        self
    }

    /// The same target with the digest of every byte before the entry, or without it.
    pub(crate) fn with_before(mut self, before: Option<EntryDigest>) -> Self {
        self.before = before;
        self
    }

    /// The value of `member`, if the target has it.
    pub fn get(&self, member: TargetMember) -> Option<&str> {
        let value = match member {
            TargetMember::Issuer => &self.issuer,
            TargetMember::Item => &self.item,
            TargetMember::New => &self.new,
            TargetMember::Old => &self.old,
            TargetMember::Role => &self.role,
            TargetMember::Row => &self.row,
            TargetMember::Since => &self.since,
            TargetMember::Subject => &self.subject,
        };
        value.as_deref()
    }

    /// Every member and its value, in the byte order of their names.
    pub(crate) fn members(&self) -> Vec<(&'static str, String)> {
        let members = [
            ("before", self.before.map(|digest| digest.to_string())),
            ("issuer", self.issuer.clone()),
            ("item", self.item.clone()),
            ("new", self.new.clone()),
            ("old", self.old.clone()),
            ("outcome", self.outcome.map(|outcome| outcome.as_str().to_owned())),
            ("role", self.role.clone()),
            ("row", self.row.clone()),
            ("since", self.since.clone()),
            ("subject", self.subject.clone()),
        ];
        let present = members.into_iter().filter_map(|(name, value)| Some((name, value?)));
        present.collect()
    }

    /// Set the member `name` as an entry says it: the value again when this version has no such
    /// member, or an error when the member cannot have it.
    pub(crate) fn take(&mut self, name: &str, value: String) -> Result<Option<String>, &'static str> {
        let place = match name {
            "before" => {
                self.before = Some(EntryDigest::parse(&value).ok_or("not a SHA-256")?);
                return Ok(None);
            }
            "outcome" => {
                self.outcome = Some(Outcome::parse(&value).ok_or("not an outcome")?);
                return Ok(None);
            }
            "issuer" => &mut self.issuer,
            "item" => &mut self.item,
            "new" => &mut self.new,
            "old" => &mut self.old,
            "role" => &mut self.role,
            "row" => &mut self.row,
            "since" => &mut self.since,
            "subject" => &mut self.subject,
            _ => return Ok(Some(value)),
        };
        *place = Some(value);
        Ok(None)
    }

    /// How the task ended, if the target says it.
    pub const fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// The SHA-256 of every byte of the record before a review (ADM-6.6).
    pub const fn before(&self) -> Option<EntryDigest> {
        self.before
    }
}

/// What is written of a change; the record adds the number, the instant and the chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEntry {
    /// Who changed it.
    pub actor: Actor,
    /// What was done.
    pub action: Action,
    /// What was changed.
    pub target: Target,
    /// The task or the request that changed it (ARC-4.1).
    pub task: TaskIdentifier,
}

/// One entry, of this version or of a later one (ADM-6.8). Its fields are declared in the order of RFC 8785, that of their names; the written
/// form depends on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// What was done.
    pub action: EntryAction,
    /// Who did it.
    pub actor: Actor,
    /// The number of the entry: 1, 2, 3, … without gaps.
    pub entry: u64,
    /// When it was written.
    #[serde(with = "ornis_clock::instant")]
    pub instant: SystemTime,
    /// The digest of the previous entry.
    pub previous: EntryDigest,
    /// What was changed.
    pub target: EntryTarget,
    /// The identifier of the task or the request.
    #[serde(serialize_with = "write_task", deserialize_with = "read_task")]
    pub task: TaskIdentifier,
}

impl Entry {
    /// The canonical form, without a line end: the fields in order, no space, and the escapes of
    /// RFC 8785, which are those of `serde_json`. The only number is a whole one.
    pub(crate) fn written(&self) -> Vec<u8> {
        // A structure of texts and one whole number always has a JSON form.
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// The entry that `line` writes, only in its canonical form.
    pub(crate) fn read(line: &[u8]) -> Option<Self> {
        let entry: Self = serde_json::from_slice(line).ok()?;
        (entry.written() == line).then_some(entry)
    }

    /// Whether `line` is an entry from its first byte to its last, in its canonical form or not:
    /// the beginning of one never is.
    pub(crate) fn is_complete(line: &[u8]) -> bool {
        serde_json::from_slice::<Self>(line).is_ok()
    }
}

fn write_task<S: Serializer>(task: &TaskIdentifier, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(task)
}

fn read_task<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TaskIdentifier, D::Error> {
    let text = std::borrow::Cow::<str>::deserialize(deserializer)?;
    TaskIdentifier::parse(&text).ok_or_else(|| de::Error::custom("not an identifier"))
}
