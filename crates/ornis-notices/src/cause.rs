//! The causes of the notices (NTC-2): what each asks, how severe it is, where it is solved and
//! for whom it is.

use crate::action_text;
use crate::disk::DiskLevel;
use crate::person::{Addressee, Person, Role};
use ornis_catalog::{Key, Message};
use ornis_clock::Zone;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// How severe a notice is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// An action is recommended (NTC-2.2).
    Attention,
    /// Data or access is at risk now (NTC-2.1): it cannot be closed without solving it.
    Severe,
}

/// Where the button of a notice leads (NTC-1.3): the console gives each its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place(&'static str);

impl Place {
    /// The stable identifier of the place, such as `backups`.
    pub const fn identifier(self) -> &'static str {
        self.0
    }
}

/// How near the end of a certificate is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CertificateLevel {
    /// It is in its last third: `notice.certificate-last-third`.
    LastThird,
    /// It ends in less than 7 days: `notice.certificate-ending`.
    Ending,
}

/// Why there is a notice. The values are names, folders and ports, never a secret or a business
/// value (NTC-1.6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Cause {
    /// A backup failed.
    BackupFailed,
    /// The restore test failed.
    RestoreTestFailed,
    /// The rescue was used.
    RescueUsed,
    /// No administrator can sign in.
    NoAdministrator,
    /// The certificate of `name` should be renewed: one cause, whose level changes (NTC-1.8).
    Certificate {
        /// The name of the certificate.
        name: String,
        /// How near its end is.
        level: CertificateLevel,
    },
    /// The certificate of the company should be replaced by a new one, which only a person can bring (NET-3.6): one
    /// cause, whose level changes.
    CompanyCertificate {
        /// How near its end is.
        level: CertificateLevel,
        /// When it ends.
        #[serde(with = "ornis_clock::instant")]
        end: SystemTime,
    },
    /// The public authority has new terms, and no certificate is renewed until a person accepts them (NET-3.9).
    CertificateTerms,
    /// The installed row was withdrawn.
    RowWithdrawn,
    /// Another device uses `name`.
    NameTaken {
        /// The name.
        name: String,
        /// The address of that device, only to be shown, when it is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        address: Option<String>,
    },
    /// Another program uses `port`.
    PortTaken {
        /// The port.
        port: u16,
        /// The name of that program, only to be shown, when it is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        program: Option<String>,
    },
    /// This computer has no address that reaches the other devices (NET-2.8).
    NoAddress,
    /// No name could be published for a while (NET-2.1).
    NamesNotPublished,
    /// An interface of this computer has a public address of IPv6 (NET-5.1).
    PublicAddress {
        /// The address, only to be shown.
        address: String,
    },
    /// The disk of `folder` has little room (PRC-8.2): one cause, whose level changes.
    DiskRoom {
        /// The folder.
        folder: String,
        /// How little room it has.
        level: DiskLevel,
    },
    /// The clock is wrong by more than 5 minutes (PRC-4.4).
    ClockMoved,
    /// A person has only one passkey.
    SecondPasskey {
        /// The person.
        person: Person,
    },
    /// There is only one administrator.
    SecondAdministrator,
    /// The seals have no outside copy.
    OutsideCopy,
    /// The backup folder has little room.
    BackupRoomLow,
    /// No other device arrived yet.
    NoDevice,
    /// The versions were not checked for 14 days.
    NoVersionCheck,
    /// A service is near its memory limit.
    MemoryNearLimit {
        /// The service.
        service: String,
    },
    /// A later row is available.
    UpgradeAvailable,
    /// The administrators should be reviewed.
    ReviewAdministrators,
    /// A backup was missed (PRC-4.2).
    BackupMissed {
        /// When the next one runs.
        #[serde(with = "ornis_clock::instant")]
        next: SystemTime,
    },
    /// The record was altered (ADM-6.5).
    RecordAltered {
        /// The first entry that fails.
        entry: u64,
    },
    /// The roles of a person differ from the record (ACS-1.10).
    RolesDiffer {
        /// The person.
        person: Person,
        /// Its name, only to be shown: two persons may have the same.
        name: String,
    },
    /// A passkey of a person was removed because it was not made from Ornis (IDP-4.11).
    PasskeyRemoved {
        /// The person.
        person: Person,
        /// Its name, only to be shown.
        name: String,
    },
    /// There are so many administrators (ACS-3.3).
    ManyAdministrators {
        /// How many.
        count: usize,
    },
    /// An administrator has not signed in for a long time (ACS-3.8).
    AdministratorAbsent {
        /// The administrator.
        person: Person,
        /// Its name, only to be shown.
        name: String,
    },
    /// An administrator registered again and waits until another one confirms it (ACS-6.5).
    AdministratorWaits {
        /// Who waits.
        person: Person,
        /// Its name, only to be shown.
        name: String,
    },
    /// An administrator did something that is confirmed: the last of what it did (ACS-3.7).
    SensitiveChange {
        /// The administrator.
        person: Person,
        /// Its name, only to be shown.
        name: String,
        /// The text of what it did, as the record shows it.
        #[serde(with = "action_text")]
        action: Key,
    },
    /// Another program answers a local call of `ornis` (ARC-1.4).
    LocalCallTaken,
    /// The backup folder cannot be reached (BKP-1.7).
    BackupFolderAbsent {
        /// The folder.
        folder: String,
    },
    /// Another folder was chosen for the backups, and it has none yet (BKP-1.8).
    BackupNoneInFolder {
        /// The folder.
        folder: String,
    },
    /// A month passed since a person last proved that the recovery key opens the backups (BKP-3.2).
    RecoveryKeyTest,
    /// The sheet of the new check code is not kept yet (BKP-2.6).
    CheckCodeNotKept,
    /// The recovery key was changed (BKP-2.11).
    RecoveryKeyChanged,
}

/// The key of a cause, its severity and its place: one row of the table of NTC-2.3.
type Row = (Key, Severity, &'static str);

impl Cause {
    const fn row(&self) -> Row {
        use Severity::{Attention, Severe};
        match self {
            Self::BackupFailed
            | Self::RestoreTestFailed
            | Self::BackupRoomLow
            | Self::BackupMissed { .. }
            | Self::BackupFolderAbsent { .. }
            | Self::BackupNoneInFolder { .. } => self.row_of_backups(),
            Self::RecoveryKeyTest | Self::CheckCodeNotKept | Self::RecoveryKeyChanged => self.row_of_backups(),
            Self::RescueUsed => (Key::NOTICE_RESCUE_USED, Severe, "people"),
            Self::NoAdministrator => (Key::NOTICE_NO_ADMINISTRATOR, Severe, "people"),
            Self::Certificate { level, .. } => match level {
                CertificateLevel::Ending => (Key::NOTICE_CERTIFICATE_ENDING, Severe, "address"),
                CertificateLevel::LastThird => (Key::NOTICE_CERTIFICATE_LAST_THIRD, Attention, "address"),
            },
            Self::CompanyCertificate { level, .. } => match level {
                CertificateLevel::Ending => (Key::NOTICE_CERTIFICATE_COMPANY_ENDING, Severe, "address"),
                CertificateLevel::LastThird => (Key::NOTICE_CERTIFICATE_COMPANY, Attention, "address"),
            },
            Self::CertificateTerms => (Key::NOTICE_CERTIFICATE_TERMS, Attention, "address"),
            Self::RowWithdrawn => (Key::NOTICE_ROW_WITHDRAWN, Severe, "versions"),
            Self::NameTaken { address, .. } => Self::row_of_a_name(address.is_some()),
            Self::PortTaken { program, .. } => Self::row_of_a_port(program.is_some()),
            Self::NoAddress => (Key::NOTICE_NO_ADDRESS, Attention, "address"),
            Self::NamesNotPublished => (Key::NOTICE_NAMES_NOT_PUBLISHED, Attention, "address"),
            Self::PublicAddress { .. } => (Key::NOTICE_PUBLIC_ADDRESS, Attention, "address"),
            Self::DiskRoom { level, .. } => match level {
                DiskLevel::AlmostFull => (Key::NOTICE_DISK_ALMOST_FULL, Severe, "disk"),
                DiskLevel::Low => (Key::NOTICE_DISK_LOW, Attention, "disk"),
            },
            Self::ClockMoved => (Key::NOTICE_CLOCK_MOVED, Severe, "clock"),
            Self::SecondPasskey { .. } => (Key::NOTICE_SECOND_PASSKEY, Attention, "account"),
            Self::SecondAdministrator => (Key::NOTICE_SECOND_ADMINISTRATOR, Attention, "people"),
            Self::OutsideCopy => (Key::NOTICE_OUTSIDE_COPY, Attention, "seals"),
            Self::NoDevice => (Key::NOTICE_NO_DEVICE, Attention, "devices"),
            Self::NoVersionCheck => (Key::NOTICE_NO_VERSION_CHECK, Attention, "versions"),
            Self::MemoryNearLimit { .. } => (Key::NOTICE_MEMORY_NEAR_LIMIT, Attention, "services"),
            Self::UpgradeAvailable => (Key::NOTICE_UPGRADE_AVAILABLE, Attention, "versions"),
            Self::ReviewAdministrators => (Key::NOTICE_REVIEW_ADMINISTRATORS, Attention, "people"),
            Self::RecordAltered { .. } => (Key::NOTICE_RECORD_ALTERED, Severe, "record"),
            Self::RolesDiffer { .. } => (Key::NOTICE_ROLES_DIFFER, Severe, "people"),
            Self::PasskeyRemoved { .. } => (Key::NOTICE_PASSKEY_REMOVED, Severe, "people"),
            Self::ManyAdministrators { .. } => (Key::NOTICE_MANY_ADMINISTRATORS, Attention, "people"),
            Self::AdministratorAbsent { .. } => (Key::NOTICE_ADMINISTRATOR_ABSENT, Attention, "people"),
            Self::AdministratorWaits { .. } => (Key::NOTICE_ADMINISTRATOR_WAITS, Severe, "people"),
            Self::SensitiveChange { .. } => (Key::NOTICE_SENSITIVE_CHANGE, Attention, "record"),
            Self::LocalCallTaken => (Key::NOTICE_LOCAL_CALL_TAKEN, Severe, "services"),
        }
    }

    /// The row of a name that another device uses, whose address is known or not.
    const fn row_of_a_name(is_known: bool) -> Row {
        let key = if is_known {
            Key::NOTICE_NAME_TAKEN_BY
        } else {
            Key::NOTICE_NAME_TAKEN
        };
        (key, Severity::Severe, "address")
    }

    /// The row of a port that another program uses, whose name is known or not.
    const fn row_of_a_port(is_known: bool) -> Row {
        let key = if is_known {
            Key::NOTICE_PORT_TAKEN_BY
        } else {
            Key::NOTICE_PORT_TAKEN
        };
        (key, Severity::Severe, "address")
    }

    /// The row of a cause of the backups; the last one is that of any other, which never asks for it.
    const fn row_of_backups(&self) -> Row {
        use Severity::{Attention, Severe};
        let (key, severity) = match self {
            Self::BackupFailed => (Key::NOTICE_BACKUP_FAILED, Severe),
            Self::RestoreTestFailed => (Key::NOTICE_RESTORE_TEST_FAILED, Severe),
            Self::BackupFolderAbsent { .. } => (Key::NOTICE_BACKUP_FOLDER_ABSENT, Severe),
            Self::BackupRoomLow => (Key::NOTICE_BACKUP_ROOM_LOW, Attention),
            Self::BackupMissed { .. } => (Key::NOTICE_BACKUP_MISSED, Attention),
            Self::BackupNoneInFolder { .. } => (Key::NOTICE_BACKUP_NONE_IN_FOLDER, Attention),
            Self::CheckCodeNotKept => (Key::NOTICE_CHECK_CODE_NOT_KEPT, Attention),
            Self::RecoveryKeyChanged => (Key::NOTICE_RECOVERY_KEY_CHANGED, Severe),
            _ => (Key::NOTICE_RECOVERY_KEY_TEST, Attention),
        };
        (key, severity, "backups")
    }

    /// The key of its text.
    pub const fn key(&self) -> Key {
        self.row().0
    }

    /// How severe it is.
    pub const fn severity(&self) -> Severity {
        self.row().1
    }

    /// Where it is solved.
    pub const fn place(&self) -> Place {
        Place(self.row().2)
    }

    /// Whether closing its notice solves it: it tells of something that is done, so the next one opens another notice
    /// (ACS-3.7).
    pub const fn ends_when_closed(&self) -> bool {
        matches!(self, Self::SensitiveChange { .. })
    }

    /// Who acts on it: the administrators, except the second passkey of a person (NTC-1.2), and the other
    /// administrators when it is about one of them.
    pub fn addressee(&self) -> Addressee {
        match self {
            Self::SecondPasskey { person } => Addressee::Person(person.clone()),
            Self::AdministratorAbsent { person, .. }
            | Self::AdministratorWaits { person, .. }
            | Self::SensitiveChange { person, .. } => Addressee::Others {
                role: Role::Administrator,
                except: person.clone(),
            },
            _ => Addressee::Role(Role::Administrator),
        }
    }

    /// Whether `other` is the same cause (NTC-1.8): the same kind, about the same certificate, name,
    /// folder, port, service or person. The level, the next backup, the entry, the name shown of a
    /// person, and the device or the program that has something may differ.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::DiskRoom { folder: one, .. }, Self::DiskRoom { folder: two, .. }) => one == two,
            (Self::Certificate { name: one, .. }, Self::Certificate { name: two, .. }) => one == two,
            (Self::NameTaken { name: one, .. }, Self::NameTaken { name: two, .. }) => one == two,
            (Self::PortTaken { port: one, .. }, Self::PortTaken { port: two, .. }) => one == two,
            (Self::RolesDiffer { person: one, .. }, Self::RolesDiffer { person: two, .. })
            | (Self::PasskeyRemoved { person: one, .. }, Self::PasskeyRemoved { person: two, .. })
            | (Self::AdministratorAbsent { person: one, .. }, Self::AdministratorAbsent { person: two, .. })
            | (Self::AdministratorWaits { person: one, .. }, Self::AdministratorWaits { person: two, .. })
            | (Self::SensitiveChange { person: one, .. }, Self::SensitiveChange { person: two, .. }) => one == two,
            (Self::ManyAdministrators { .. }, Self::ManyAdministrators { .. })
            | (Self::CompanyCertificate { .. }, Self::CompanyCertificate { .. })
            | (Self::BackupMissed { .. }, Self::BackupMissed { .. })
            | (Self::PublicAddress { .. }, Self::PublicAddress { .. })
            | (Self::RecordAltered { .. }, Self::RecordAltered { .. }) => true,
            _ => self == other,
        }
    }

    /// Its text, with the times in `zone`.
    pub fn message(&self, zone: &Zone) -> Message {
        let message = Message::new(self.key());
        match self {
            Self::Certificate { name, .. }
            | Self::RolesDiffer { name, .. }
            | Self::PasskeyRemoved { name, .. }
            | Self::AdministratorAbsent { name, .. }
            | Self::AdministratorWaits { name, .. } => message.with("name", name),
            Self::ManyAdministrators { count } => message.with("count", count.to_string()),
            Self::SensitiveChange { name, action, .. } => {
                message.with("actor", name).with_text("action", Message::new(*action))
            }
            Self::NameTaken { name, address } => {
                let message = message.with("name", name);
                address
                    .iter()
                    .fold(message, |message, address| message.with("address", address))
            }
            Self::PortTaken { port, program } => {
                let message = message.with("port", port.to_string());
                program
                    .iter()
                    .fold(message, |message, program| message.with("program", program))
            }
            Self::PublicAddress { address } => message.with("address", address),
            Self::DiskRoom { folder, .. }
            | Self::BackupFolderAbsent { folder }
            | Self::BackupNoneInFolder { folder } => message.with("folder", folder),
            Self::MemoryNearLimit { service } => message.with("service", service),
            Self::CompanyCertificate { end, .. } => message.with("date", zone.local(*end).0.to_string()),
            Self::BackupMissed { next } => message.with("time", zone.written(*next)),
            Self::RecordAltered { entry } => message.with("entry", entry.to_string()),
            _ => message,
        }
    }
}
