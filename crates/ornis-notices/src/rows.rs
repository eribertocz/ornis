//! The row of each cause in the table of NTC-2: its text, how severe it is and where it is solved.

use crate::cause::{Cause, CertificateLevel, Severity};
use crate::disk::DiskLevel;
use ornis_catalog::Key;

/// The key of a cause, its severity and its place: one row of the table of NTC-2.3.
pub(crate) type Row = (Key, Severity, &'static str);

impl Cause {
    pub(crate) const fn row(&self) -> Row {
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
            Self::NoAddress | Self::NamesNotPublished | Self::NamesAddressChanged { .. } => self.row_of_the_network(),
            Self::PublicAddress { .. } => self.row_of_the_network(),
            Self::DiskRoom { level, .. } => match level {
                DiskLevel::AlmostFull => (Key::NOTICE_DISK_ALMOST_FULL, Severe, "disk"),
                DiskLevel::Low => (Key::NOTICE_DISK_LOW, Attention, "disk"),
            },
            Self::ClockMoved => (Key::NOTICE_CLOCK_MOVED, Severe, "clock"),
            Self::SecondPasskey { .. } => (Key::NOTICE_SECOND_PASSKEY, Attention, "account"),
            Self::SecondAdministrator => (Key::NOTICE_SECOND_ADMINISTRATOR, Attention, "people"),
            Self::OutsideCopy | Self::OutsideCopyStopped { .. } => self.row_of_seals(),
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

    /// The row of a cause of the addresses and of the names; the last one is that of any other, which never asks for it.
    const fn row_of_the_network(&self) -> Row {
        let (key, place) = match self {
            Self::NoAddress => (Key::NOTICE_NO_ADDRESS, "address"),
            Self::NamesNotPublished => (Key::NOTICE_NAMES_NOT_PUBLISHED, "address"),
            Self::NamesAddressChanged { .. } => (Key::NOTICE_NAMES_ADDRESS_CHANGED, "names"),
            _ => (Key::NOTICE_PUBLIC_ADDRESS, "address"),
        };
        (key, Severity::Attention, place)
    }

    /// The row of a cause of the outside copy of the seals.
    const fn row_of_seals(&self) -> Row {
        let key = match self {
            Self::OutsideCopy => Key::NOTICE_OUTSIDE_COPY,
            _ => Key::NOTICE_OUTSIDE_COPY_STOPPED,
        };
        (key, Severity::Attention, "seals")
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
}
