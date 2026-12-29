//! The local call that the updater answers (ARC-1.3): its closed list of operations (PRC-5.2). The
//! schemas are in `contract/`. An unknown version, operation or field is refused.

use ornis_clock::instant;
use ornis_durable::Version;
use ornis_local_call::CallerKind;
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Deserializer, Serialize, de};
use std::fmt;
use std::time::SystemTime;
use zeroize::Zeroizing;

/// The most bytes of a secret or of a certificate.
const SECRET_LIMIT: usize = 64 * 1024;

/// What `ornis` asks for.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// The version of the call.
    pub version: Version<1>,
    /// The identifier of the task that asks, present in every line that it causes (ARC-4.1).
    #[serde(deserialize_with = "read_task")]
    pub task: TaskIdentifier,
    /// The operation.
    pub operation: Operation,
}

/// The operations of PRC-5.2, in its order.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Operation {
    /// 1: apply a later row of the staging folder.
    ApplyRow {
        /// The row.
        row: String,
    },
    /// 2: return to the previous row.
    ReturnRow {},
    /// 3: install the row of a backup, whose manifest comes as a stream.
    RestoreRow(SignedBy),
    /// 4: prepare the address.
    PrepareAddress(Address),
    /// 5: uninstall.
    Uninstall {},
    /// 6: start, stop or restart a service.
    Service {
        /// The name of the service in the service manager.
        service: String,
        /// What to do with it.
        action: Action,
    },
    /// 7: write one secret or one certificate of a module.
    WriteSecret {
        /// The name of the module.
        module: String,
        /// What to write.
        secret: Secret,
    },
    /// 8: allow a folder for backups or seals.
    AllowFolder {
        /// The folder that a person chose.
        folder: String,
        /// What it is for.
        usage: Usage,
    },
    /// 9: turn the bundled provider on or off.
    Provider {
        /// Whether it is on.
        on: bool,
    },
    /// 10: open held services for `ornis` only; with no service, end that.
    OpenForOrnis {
        /// The names of the modules.
        services: Vec<String>,
    },
    /// 11: renew the folder of the bundled provider.
    RenewProvider {},
}

/// Who signed the manifest of a backup (operation 3): the updater verifies each part by itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedBy {
    /// The public key, as hexadecimal digits.
    pub signer: String,
    /// The signature of exactly the bytes of the manifest, in the same way.
    pub signature: String,
    /// The check code of the sheet, which a person typed (BKP-5.1).
    pub fingerprint: String,
}

/// What operation 4 needs: the updater checks each part by itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    /// The label of the installation, never a name.
    pub installation: String,
    /// The root of the local authority as PEM; without one, the one that it trusted is removed.
    pub root: Option<String>,
    /// The ranges of the devices that may arrive.
    pub ranges: Vec<String>,
    /// The ports that they reach: those of NET-4.2 and NET-4.5, and 5353 for the names of other
    /// devices. Without any, and without a root, everything of the address is removed.
    pub ports: Vec<u16>,
    /// Whether the installation is open to the internet (NET-5.2).
    pub exposed: bool,
}

/// What operation 6 does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    /// Ask for its start, without waiting until it is ready.
    Start,
    /// Stop it, and wait until it has ended.
    Stop,
    /// Both.
    Restart,
    /// Let it read its certificate again without an end (DLV-6.6).
    Reload,
}

/// What a folder of a person is for (PRC-5.2, operation 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Usage {
    /// The backups.
    Backups,
    /// The copy outside of the seals.
    Seals,
}

impl Usage {
    /// The name of the usage.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Backups => "backups",
            Self::Seals => "seals",
        }
    }

    /// The folder that it makes inside the one chosen.
    pub const fn folder(self) -> &'static str {
        match self {
            Self::Backups => "ornis-backups",
            Self::Seals => "ornis-seals",
        }
    }
}

/// What operation 7 writes (PRC-5.7).
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Secret {
    /// Make a generated secret again. It never leaves the updater.
    Generated {
        /// Its key in the release sheet.
        key: String,
    },
    /// The client secret of the module in one issuer.
    Client {
        /// The identifier of the issuer entry.
        issuer: String,
        /// The secret.
        value: SecretText,
    },
    /// Another client secret, in a rotation (SEC-5.3): the one that is there is kept until the same task ends it.
    RotatedClient {
        /// The identifier of the issuer entry; none for the client of `ornis` itself in the bundled provider.
        #[serde(deserialize_with = "Option::deserialize")]
        issuer: Option<String>,
        /// The secret.
        value: SecretText,
    },
    /// Bring back the client secrets that this same task replaced.
    UndoRotated {},
    /// Forget them: the new ones work.
    SettleRotated {},
    /// A leaf of the local authority, whose key the updater makes (NET-2.7). The module `ornis` is the
    /// console.
    Leaf {
        /// Whether it is made also before two thirds of the life of the one that is there have passed.
        again: bool,
    },
    /// A secret that `ornis` gives to itself or to the bundled provider, one of a closed list of names; without
    /// a value, the one that is there is deleted.
    Given {
        /// Its name.
        key: String,
        /// The secret.
        #[serde(deserialize_with = "Option::deserialize")]
        value: Option<SecretText>,
    },
    /// The certificate of a company and its key (NET-3.6), in the place of the console, from which every other service
    /// has it.
    Certificate {
        /// The address of the installation, which the certificate has to be for.
        address: String,
        /// The certificate, as PEM.
        certificate: SecretText,
        /// Its key, as PEM.
        key: SecretText,
    },
    /// Undo that: the certificate that the console had before comes back, when the one that is there is this one.
    PreviousCertificate {
        /// The address of the installation.
        address: String,
        /// The SHA-256 of the one that was loaded, in hexadecimal.
        loaded: String,
    },
    /// The certificate of the company that the console has, for this module too.
    SameCertificate {
        /// The address of the installation.
        address: String,
    },
    /// The request for a certificate of a public authority, whose key the updater makes (NET-3.9).
    Request {
        /// The address of the installation.
        address: String,
    },
    /// What the authority answered to that request.
    Issued {
        /// The address of the installation.
        address: String,
        /// The certificate, as PEM.
        certificate: String,
    },
    /// Nothing is written: which certificate is there.
    InPlace {
        /// The address of the installation.
        address: String,
    },
}

/// A text that is never shown (PRI-6), and is overwritten when it is dropped, also one that is refused.
#[derive(Clone, Deserialize)]
#[serde(try_from = "Zeroizing<String>")]
pub struct SecretText(Zeroizing<String>);

impl TryFrom<Zeroizing<String>> for SecretText {
    type Error = &'static str;

    fn try_from(text: Zeroizing<String>) -> Result<Self, Self::Error> {
        if text.is_empty() || text.len() > SECRET_LIMIT || text.contains('\0') {
            // The error does not say what the text was.
            Err("not a secret")
        } else {
            Ok(Self(text))
        }
    }
}

impl SecretText {
    /// The text, only to be written in its place or read as a certificate or a key.
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretText")
    }
}

impl Operation {
    /// Whether `caller` may ask for it (PRC-5.2): the whole list, so that a new operation is not there without a decision.
    pub const fn is_open_to(&self, caller: CallerKind) -> bool {
        match self {
            // Whoever controls `ornis` would delete the installation and its evidence with one message.
            Self::Uninstall {} => matches!(caller, CallerKind::Administrator),
            // `ornis` restores, and an administrator rescues.
            Self::RestoreRow(_) => true,
            Self::ApplyRow { .. }
            | Self::ReturnRow {}
            | Self::PrepareAddress(_)
            | Self::Service { .. }
            | Self::WriteSecret { .. }
            | Self::AllowFolder { .. }
            | Self::Provider { .. }
            | Self::OpenForOrnis { .. }
            | Self::RenewProvider {} => matches!(caller, CallerKind::Account),
        }
    }

    /// The name of the operation in the log.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::ApplyRow { .. } => "apply-row",
            Self::ReturnRow {} => "return-row",
            Self::RestoreRow(_) => "restore-row",
            Self::PrepareAddress(_) => "prepare-address",
            Self::Uninstall {} => "uninstall",
            Self::Service { .. } => "service",
            Self::WriteSecret { .. } => "write-secret",
            Self::AllowFolder { .. } => "allow-folder",
            Self::Provider { .. } => "provider",
            Self::OpenForOrnis { .. } => "open-for-ornis",
            Self::RenewProvider {} => "renew-provider",
        }
    }
}

fn read_task<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TaskIdentifier, D::Error> {
    let text = String::deserialize(deserializer)?;
    TaskIdentifier::parse(&text).ok_or_else(|| de::Error::custom("not an identifier"))
}

/// The request of `message`, or `None` when it is not one: nothing more is said, because the answer
/// goes to whoever wrote it.
pub fn parse(message: &[u8]) -> Option<Request> {
    serde_json::from_slice(message).ok()
}

/// How an operation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It is done.
    Done,
    /// It is not one of the list, or a check refused it: nothing changed.
    Refused,
    /// The system failed in the middle.
    Failed,
}

/// From when until when a certificate is valid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Period {
    /// The first moment, in UTC.
    pub from: String,
    /// The last one.
    pub until: String,
}

impl Period {
    /// From `from` until `until`.
    pub fn new(from: SystemTime, until: SystemTime) -> Self {
        Self {
            from: instant::written(from),
            until: instant::written(until),
        }
    }
}

/// The answer to every message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Answer {
    version: Version<1>,
    /// How it ended.
    pub outcome: Outcome,
    /// Why it was refused, or what failed: one word, for a program.
    pub reason: Option<&'static str>,
    /// The code of the registry, when it has one.
    pub code: Option<&'static str>,
    /// The address that has a name of the installation, with `ORN_NET_NAME_TAKEN`.
    pub address: Option<String>,
    /// What an operation that was done tells besides.
    #[serde(flatten)]
    pub told: Told,
}

/// What an operation that was done tells besides.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Told {
    /// How long the certificate lasts, for an operation about one.
    pub certificate: Option<Period>,
    /// Whether this operation made it, so that its service has to read it; only for a leaf.
    pub is_new: bool,
    /// How long the one lasted that it replaced.
    pub before: Option<Period>,
    /// That certificate with its intermediates, in PEM, when it is of a company or of a public authority.
    pub chain: Option<String>,
    /// The request to carry to a public authority, in PEM.
    pub request: Option<String>,
    /// After an address was prepared, whether rules that a person wrote refuse the devices that it lets in (INS-5.2);
    /// none where nobody can say it.
    pub refused_by_others: Option<bool>,
    /// After a folder was allowed, whether its disk keeps who owns each file: without that, the person reads it before
    /// the folder is used.
    pub keeps_owners: Option<bool>,
}

impl Answer {
    /// The answer of an operation that ended.
    pub const fn new(outcome: Outcome, reason: Option<&'static str>, code: Option<&'static str>, told: Told) -> Self {
        Self {
            version: Version,
            outcome,
            reason,
            code,
            address: None,
            told,
        }
    }

    /// The answer as it travels.
    pub fn written(&self) -> Vec<u8> {
        // A structure of texts always has a JSON form.
        serde_json::to_vec(self).unwrap_or_default()
    }
}
