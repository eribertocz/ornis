//! The keys of the catalog: a text exists only as one of these.

/// Declares a kind of key: its constants, each with its identifier, and the list of them all.
macro_rules! keys {
    ($(#[$documentation:meta])* $kind:ident $($name:ident = $identifier:literal;)*) => {
        $(#[$documentation])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $kind(&'static str);

        impl $kind {
            $(
                #[doc = concat!("`", $identifier, "`.")]
                pub const $name: Self = Self($identifier);
            )*

            /// Every key of this kind.
            pub const ALL: &'static [Self] = &[$(Self::$name),*];

            /// The key whose identifier is `identifier`.
            pub fn parse(identifier: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|key| key.identifier() == identifier)
            }

            /// The identifier of the key, stable between versions.
            pub const fn identifier(self) -> &'static str {
                self.0
            }
        }
    };
}

keys! {
    /// The key of one text.
    Key
    SIGN_IN_AGAIN = "sign-in.again";
    SIGN_IN_GO_ON = "sign-in.go-on";
    SIGN_IN_IDENTIFIER = "sign-in.identifier";
    TASK_FINISHED = "task.finished";
    TASK_UNDONE = "task.undone";
    SERVICE_DOWN_ENDED = "error.service-down.cause.ended";
    SERVICE_DOWN_SILENT = "error.service-down.cause.silent";
    SERVICE_DOWN_UNKNOWN = "error.service-down.cause.unknown";
    NOTICE_BACKUP_FAILED = "notice.backup-failed";
    NOTICE_RESTORE_TEST_FAILED = "notice.restore-test-failed";
    NOTICE_RESCUE_USED = "notice.rescue-used";
    NOTICE_NO_ADMINISTRATOR = "notice.no-administrator";
    NOTICE_CERTIFICATE_ENDING = "notice.certificate-ending";
    NOTICE_ROW_WITHDRAWN = "notice.row-withdrawn";
    NOTICE_NAME_TAKEN = "notice.name-taken";
    NOTICE_NAME_TAKEN_BY = "notice.name-taken-by";
    NOTICE_PORT_TAKEN = "notice.port-taken";
    NOTICE_PORT_TAKEN_BY = "notice.port-taken-by";
    NOTICE_NO_ADDRESS = "notice.no-address";
    NOTICE_NAMES_ADDRESS_CHANGED = "notice.names-address-changed";
    NOTICE_NAMES_NOT_PUBLISHED = "notice.names-not-published";
    NOTICE_PUBLIC_ADDRESS = "notice.public-address";
    NOTICE_DISK_ALMOST_FULL = "notice.disk-almost-full";
    NOTICE_CLOCK_MOVED = "notice.clock-moved";
    NOTICE_SECOND_PASSKEY = "notice.second-passkey";
    NOTICE_SECOND_ADMINISTRATOR = "notice.second-administrator";
    NOTICE_OUTSIDE_COPY = "notice.outside-copy";
    NOTICE_CERTIFICATE_LAST_THIRD = "notice.certificate-last-third";
    NOTICE_BACKUP_ROOM_LOW = "notice.backup-room-low";
    NOTICE_DISK_LOW = "notice.disk-low";
    NOTICE_NO_DEVICE = "notice.no-device";
    NOTICE_NO_VERSION_CHECK = "notice.no-version-check";
    NOTICE_MEMORY_NEAR_LIMIT = "notice.memory-near-limit";
    NOTICE_UPGRADE_AVAILABLE = "notice.upgrade-available";
    NOTICE_REVIEW_ADMINISTRATORS = "notice.review-administrators";
    NOTICE_BACKUP_MISSED = "notice.backup-missed";
    NOTICE_RECORD_ALTERED = "notice.record-altered";
    NOTICE_ROLES_DIFFER = "notice.roles-differ";
    NOTICE_PASSKEY_REMOVED = "notice.passkey-removed";
    SERVICE_DOWN_CLOCK = "error.service-down.cause.clock";
    SERVICE_PROVIDER_STARTING = "service.provider-starting";
    NOTICE_LOCAL_CALL_TAKEN = "notice.local-call-taken";
    NOTICE_BACKUP_FOLDER_ABSENT = "notice.backup-folder-absent";
    MAIL_ACTION_SUBJECT = "mail.action.subject";
    MAIL_ACTION = "mail.action";
    MAIL_ACTION_PERSON = "mail.action.person";
    MAIL_INVITATION_SUBJECT = "mail.invitation.subject";
    MAIL_INVITATION = "mail.invitation";
    MAIL_REGISTRATION_SUBJECT = "mail.registration.subject";
    MAIL_REGISTRATION = "mail.registration";
    MAIL_LINK_GUIDE = "mail.link.guide";
    NOTICE_MANY_ADMINISTRATORS = "notice.many-administrators";
    NOTICE_ADMINISTRATOR_ABSENT = "notice.administrator-absent";
    NOTICE_ADMINISTRATOR_WAITS = "notice.administrator-waits";
    NOTICE_SENSITIVE_CHANGE = "notice.sensitive-change";
    RECORD_ROLE_CHANGED = "console.record.role-changed";
    RECORD_PERSON_INVITED = "console.record.person-invited";
    RECORD_PERSON_REGISTERING = "console.record.person-registering";
    RECORD_PERSON_CONFIRMED = "console.record.person-confirmed";
    RECORD_PERSON_DEACTIVATED = "console.record.person-deactivated";
    RECORD_PERSON_ACTIVATED = "console.record.person-activated";
    RECORD_PERSON_REMOVED = "console.record.person-removed";
    RECORD_LINK_USED = "console.record.link-used";
    RECORD_LINK_CANCELLED = "console.record.link-cancelled";
    MAIL_PASSKEY_ADDED = "mail.passkey-added";
    RECORD_PASSKEY_ADDED = "console.record.passkey-added";
    RECORD_PASSKEY_REMOVED = "console.record.passkey-removed";
    RECORD_PASSKEY_REVIEWED = "console.record.passkey-reviewed";
    RECORD_ADMINISTRATORS_REVIEWED = "console.record.administrators-reviewed";
    RECORD_SETTING_CHANGED = "console.record.setting-changed";
    ITEM_BACKUP_FOLDER = "console.item.backup-folder";
    ITEM_BACKUPS_KEPT = "console.item.backups-kept";
    ITEM_OUTSIDE_COPY = "console.item.outside-copy";
    RECORD_ARCHIVE_REMOVED = "console.record.archive-removed";
    RECORD_UNINSTALL_REQUESTED = "console.record.uninstall-requested";
    RECORD_UNINSTALL = "console.record.uninstall";
    RECORD_UPGRADE = "console.record.upgrade";
    RECORD_RESTORE = "console.record.restore";
    RECORD_RESCUE = "console.record.rescue";
    RECORD_EXPOSURE_CHANGED = "console.record.exposure-changed";
    RECORD_KEY_ROTATED = "console.record.key-rotated";
    RECORD_NOT_WANTED = "console.record.not-wanted";
    RECORD_TASK_SETTLED = "console.record.task-settled";
    RECORD_REVIEWED = "console.record.reviewed";
    NOTICE_CERTIFICATE_COMPANY = "notice.certificate-company";
    NOTICE_CERTIFICATE_COMPANY_ENDING = "notice.certificate-company-ending";
    NOTICE_CERTIFICATE_TERMS = "notice.certificate-terms";
    RECORD_CERTIFICATE_LOADED = "console.record.certificate-loaded";
    RECORD_DOMAIN_PERMISSION = "console.record.domain-permission";
    RECORD_TERMS_ACCEPTED = "console.record.terms-accepted";
    NOTICE_RECOVERY_KEY_TEST = "notice.recovery-key-test";
    NOTICE_BACKUP_NONE_IN_FOLDER = "notice.backup-none-in-folder";
    NOTICE_CHECK_CODE_NOT_KEPT = "notice.check-code-not-kept";
    NOTICE_RECOVERY_KEY_CHANGED = "notice.recovery-key-changed";
    RECOVERY_KEY_ASK = "recovery-key.on-computer.ask";
    RECOVERY_KEY_ASK_PUBLIC = "recovery-key.on-computer.ask-public";
    RECOVERY_KEY_ALLOWED = "recovery-key.on-computer.done";
    RECOVERY_KEY_ANSWER = "recovery-key.on-computer.answer";
    RECOVERY_KEY_DECLINED = "recovery-key.on-computer.declined";
    RECOVERY_KEY_REFUSED = "recovery-key.on-computer.refused";
    RECOVERY_KEY_FAILED = "recovery-key.on-computer.failed";
    RECOVERY_KEY_CLOSE = "recovery-key.on-computer.close";
    RECORD_KEY_REVIEWED = "console.record.key-reviewed";
    NOTICE_OUTSIDE_COPY_STOPPED = "notice.outside-copy-stopped";
    FOLDER_NO_OWNERS = "folder.no-owners";
    RESTORE_PARTIAL_QUESTION = "restore.partial-question";
    RESTORE_PARTIAL_KEPT = "restore.partial-kept";
    FOLDER_REFUSED_NO_OWNERS = "error.folder-refused.next.no-owners";
    FOLDER_REFUSED_FAT32 = "error.folder-refused.next.fat32";
    FOLDER_REFUSED_NOT_MOUNTED = "error.folder-refused.next.not-mounted-at-start";
    GUIDE_TITLE = "page.guide.title";
    GUIDE_LEAD = "page.guide.lead";
    GUIDE_ANDROID = "page.guide.android";
    GUIDE_WINDOWS = "page.guide.windows";
    GUIDE_DOWNLOAD = "page.guide.download";
    GUIDE_DOWNLOAD_BUTTON = "page.guide.download-button";
    GUIDE_ANDROID_INSTALL = "page.guide.android.install";
    GUIDE_ANDROID_INSTALL_HOW = "page.guide.android.install-how";
    GUIDE_COMPARE = "page.guide.compare";
    GUIDE_ANDROID_COMPARE_HOW = "page.guide.android.compare-how";
    GUIDE_WINDOWS_OPEN = "page.guide.windows.open";
    GUIDE_WINDOWS_OPEN_HOW = "page.guide.windows.open-how";
    GUIDE_WINDOWS_PLACE = "page.guide.windows.place";
    GUIDE_WINDOWS_PLACE_HOW = "page.guide.windows.place-how";
    GUIDE_WINDOWS_COMPARE_HOW = "page.guide.windows.compare-how";
    GUIDE_WINDOWS_ACCEPT = "page.guide.windows.accept";
    GUIDE_WINDOWS_ACCEPT_HOW = "page.guide.windows.accept-how";
    GUIDE_INVITATION = "page.guide.invitation";
    GUIDE_INVITATION_HOW = "page.guide.invitation-how";
    GUIDE_WARNING = "page.guide.warning";
    OPENING_TEXT = "page.opening.text";
    OPENING_AGAIN = "page.opening.again";
    PAGE_PAUSED_TITLE = "page.paused.title";
    PAGE_PAUSED_NEXT = "page.paused.next";
    PAGE_PAUSED_MANAGE = "page.paused.manage";
    PAGE_PAUSED_CONSOLE = "page.paused.console";
    PAGE_MAINTENANCE_TITLE = "page.maintenance.title";
    PAGE_MAINTENANCE_ZONE = "page.maintenance.zone";
    PAGE_MAINTENANCE_NEXT = "page.maintenance.next";
    PAGE_MAINTENANCE_CONSOLE = "page.maintenance.console";
    HOME_PAUSED = "console.home.paused";
    ICON_PAUSE = "icon.pause";
    ICON_RESUME = "icon.resume";
    ICON_LAUNCHER = "icon.launcher";
}

keys! {
    /// The key of an error a person reads (EXP-4.1): the catalog holds what happened under
    /// `<key>.happened` and what to do next under `<key>.next`.
    ErrorKey
    CONFIGURATION_KEY_UNKNOWN = "error.configuration.key-unknown";
    CONFIGURATION_VALUE_INVALID = "error.configuration.value-invalid";
    CONFIGURATION_FORMAT = "error.configuration.format";
    CONFIGURATION_UNREADABLE = "error.configuration.unreadable";
    BUSY = "error.busy";
    TASK_UNSETTLED = "task.unsettled";
    TASK_UNFINISHED = "task.unfinished";
    SEALS_UNREACHABLE = "error.seals-unreachable";
    TASK_NO_ROOM = "task.no-room";
    RECOVERY_KEY_OTHER = "error.recovery-key-other";
    RECOVERY_KEY_NOT_ALLOWED = "error.recovery-key-not-allowed";
    RECOVERY_KEY_GROUP = "error.recovery-key-group";
    STATE_UNUSABLE = "error.state.unusable";
    STATE_UNKNOWN = "error.state.unknown";
    ALREADY_RUNNING = "error.already-running";
    SERVICE_DOWN = "error.service-down";
    PASSKEY_NOT_CREATED = "error.passkey-not-created";
    INSTALL_UNVERIFIED = "error.install.unverified";
    INSTALL_FOLDER_TAKEN = "error.install.folder-taken";
    INSTALL_PORT_IN_USE = "error.install.port-in-use";
    INSTALL_PORT_IN_USE_UNKNOWN = "error.install.port-in-use-unknown";
    INSTALL_SPACE = "error.install.space";
    INSTALL_SYSTEM_VERSION = "error.install.system-version";
    FOLDER_REFUSED = "error.folder-refused";
    BACKUP_INCOMPLETE = "error.backup-incomplete";
    BACKUP_FOLDER_ABSENT = "error.backup-folder-absent";
    BACKUP_TEST = "error.backup-test";
    BACKUP_ROW = "error.backup-row";
    NETWORK_PUBLIC = "error.network-public";
    NAME_UNRESOLVED = "error.name-unresolved";
    DEVICES_REFUSED = "error.devices-refused";
    RESTORE_KEY = "error.restore-key";
    RESTORE_CHECK_CODE = "error.restore-check-code";
    RESTORE_DAMAGED = "error.restore-damaged";
    RESTORE_UNREADABLE = "error.restore-unreadable";
    LAST_ADMINISTRATOR = "error.last-administrator";
    CONFIRMATION_REQUIRED = "error.confirmation-required";
    ROLE_UNKNOWN = "error.role-unknown";
    NOT_IN_GROUP = "error.not-in-group";
    LINK_USED = "error.link-used";
    LINK_EXPIRED = "error.link-expired";
    NOT_OIDC = "error.not-oidc";
    SIGN_IN_FAILED = "error.sign-in-failed";
    ISSUER_MISMATCH = "error.issuer-mismatch";
    ADDRESS_REFUSED = "error.address-refused";
    CLIENT_FAILED = "error.client-failed";
    ACME_UNREACHABLE = "error.acme.unreachable";
    ACME_REFUSED = "error.acme.refused";
    ACME_TERMS = "error.acme.terms";
    ACME_LIMIT = "error.acme.limit";
    DNS_REFUSED = "error.dns.refused";
    DNS_ABSENT = "error.dns.absent";
    CERTIFICATE_UNREADABLE = "error.certificate.unreadable";
    CERTIFICATE_OTHER_KEY = "error.certificate.other-key";
    CERTIFICATE_NAME_MISSING = "error.certificate.name-missing";
    CERTIFICATE_DATES = "error.certificate.dates";
    CERTIFICATE_CHAIN = "error.certificate.chain";
}

keys! {
    /// The key of the message of a log line, always in English.
    LogKey
    STARTED = "log.started";
    STOPPED = "log.stopped";
    WAITING = "log.waiting";
    STEP = "log.step";
    TASK_ENDED = "log.task-ended";
    OPERATION = "log.operation";
    SERVICE_HELD = "log.service-held";
    LINES_LOST = "log.lines-lost";
}
