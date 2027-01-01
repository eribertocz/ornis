//! The bundled provider as a service of the installation (IDP-4.2, IDP-4.3, IDP-4.7): its program comes with
//! the row, and nothing else of it exists until the updater turns it on.

use crate::layout::{Layout, System};
use crate::name::Owner;
use crate::role::{Role, Service};
use crate::service::{HostedSettings, NewCertificate};
use crate::services::Installation;
use ornis_durable::Version;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The name of its program, without `.exe`.
pub const PROVIDER_PROGRAM: &str = "pocket-id";
/// The version of the document of its settings.
pub const SETTINGS_VERSION: u32 = 1;

/// The names of its secret files.
pub mod provider_secret {
    /// The key with which it protects its data. The updater makes it, once.
    pub const ENCRYPTION_KEY: &str = "provider.encryption-key";
    /// Its administration key, only while a preparation lasts (IDP-4.4).
    pub const PREPARATION_KEY: &str = "provider.preparation-key";
    /// Its certificate.
    pub const CERTIFICATE: &str = "provider.tls.certificate";
    /// The key of that.
    pub const CERTIFICATE_KEY: &str = "provider.tls.key";
    /// The authorities that it trusts, for the sign-out notices (IDP-7.8).
    pub const AUTHORITIES: &str = "provider.tls.authorities";
}

/// The names of the secret files of `ornis` that it gives itself: the updater writes them, because `ornis` writes
/// in no secret folder (PRC-5.7).
pub mod own_secret {
    /// That of its client in the bundled provider (IDP-4.8).
    pub const PROVIDER_CLIENT: &str = "provider-client-secret";
    /// The login codes that nobody used nor voided yet (IDP-8.5).
    pub const LOGIN_CODES: &str = "login-codes.json";
    /// The password of the mail server (CFG-2).
    pub const MAIL_PASSWORD: &str = "mail-password";
    /// The account in the public authority, with its key (PRC-7.13).
    pub const ACME_ACCOUNT: &str = "acme-account.json";
    /// Every one.
    pub const ALL: [&str; 4] = [PROVIDER_CLIENT, LOGIN_CODES, MAIL_PASSWORD, ACME_ACCOUNT];
}

/// The places of its state: the one in use, the one that a renewal fills, and the one that it takes away
/// (PRC-5.2, operation 11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderPlace {
    /// The folder in use.
    Current,
    /// The new one, until it takes the place of the other.
    New,
    /// The old one, until the new one answers.
    Old,
}

impl ProviderPlace {
    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::New => "new",
            Self::Old => "old",
        }
    }
}

/// The names of the settings that `ornis` may give, in byte order: no other reaches the program, so nothing
/// that changes how it is loaded can (IDP-4.7).
pub const PROVIDER_SETTINGS: [&str; 43] = [
    "ALLOW_INSECURE_CALLBACK_URLS",
    "ALLOW_OWN_ACCOUNT_EDIT",
    "ALLOW_USER_SIGNUPS",
    "ANALYTICS_DISABLED",
    "APPEARANCE",
    "APP_NAME",
    "APP_URL",
    "BACKGROUND_IMAGE_PATH",
    "CIMD_URL_ALLOWLIST",
    "CLUSTER_PORT",
    "DEVICE_LOGIN_ENABLED",
    "DISABLE_RATE_LIMITING",
    "EMAILS_VERIFIED",
    "EMAIL_LOGIN_CODES",
    "EMAIL_LOGIN_CODES_FOR_ADMINS",
    "ENABLED_FEATURES",
    "FAVICON_PATH",
    "FIDO_CMDS_URL",
    "FIDO_MDS_URL",
    "HOST",
    "ICON_LIBRARY_URL",
    "LDAP_ENABLED",
    "LOGO_DARK_PATH",
    "LOGO_LIGHT_PATH",
    "OUTBOUND_ALLOWED_HOSTS_APPLICATION_IMAGE",
    "OUTBOUND_ALLOWED_HOSTS_BACKCHANNEL_LOGOUT",
    "OUTBOUND_ALLOWED_HOSTS_CLIENT_LOGO",
    "OUTBOUND_ALLOWED_HOSTS_CLIENT_METADATA",
    "OUTBOUND_ALLOWED_HOSTS_FEDERATED_JWKS",
    "OUTBOUND_ALLOWED_HOSTS_LDAP_PICTURE",
    "OUTBOUND_ALLOWED_HOSTS_SCIM",
    "PORT",
    "REQUIRE_USER_EMAIL",
    "SESSION_DURATION",
    "SMTP_ENABLED",
    "SSL_CERT_FILE",
    "STATIC_API_KEY_FILE",
    "TLS_CERT_FILE",
    "TLS_KEY_FILE",
    "TRUST_PROXY",
    "UI_CONFIG_DISABLED",
    "VERSION_CHECK_DISABLED",
    "WEBAUTHN_USER_VERIFICATION",
];

/// The document of its settings, which `ornis` writes in the configuration of the provider and the service
/// host reads at each start (IDP-4.7). It holds no secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderSettings {
    /// The version of the document.
    pub version: Version<SETTINGS_VERSION>,
    /// The value of each setting.
    pub settings: BTreeMap<String, String>,
}

impl Layout {
    /// The folder `place` of the state of the provider.
    pub fn provider_place(&self, place: ProviderPlace) -> PathBuf {
        self.state(Owner::Provider).join(place.as_str())
    }

    /// The secret file `name` of the provider.
    pub fn provider_secret(&self, name: &str) -> PathBuf {
        self.secrets(Owner::Provider).join(name)
    }

    /// The file of its settings.
    pub fn provider_settings(&self) -> PathBuf {
        self.configuration(Owner::Provider).join("provider.json")
    }
}

/// The name of its command that makes another signing key, the only one that no renewal of its folder runs.
pub const ROTATE_KEY: &str = "rotate_key";

/// How many seconds a copy of its data may take: then it is ended, and the renewal undone.
const LONGEST_COPY: u16 = 150;

impl Installation {
    /// What the provider has whatever `ornis` says: the folder `place`, and the key of its data.
    fn own_settings(&self, place: ProviderPlace) -> BTreeMap<String, String> {
        let (layout, state) = (self.layout(), self.layout().provider_place(place));
        let paths = [
            ("CACHE_PATH", state.join("cache")),
            ("DB_CONNECTION_STRING", state.join("data")),
            (
                "ENCRYPTION_KEY_FILE",
                layout.provider_secret(provider_secret::ENCRYPTION_KEY),
            ),
            ("UPLOAD_PATH", state.join("uploads")),
        ];
        paths
            .map(|(name, path)| (name.to_owned(), path.display().to_string()))
            .into()
    }

    fn provider_with(&self, place: ProviderPlace, arguments: Vec<String>) -> Service {
        let owner = Owner::Provider;
        let layout = self.layout();
        let mut hosted = self.hosted(
            owner,
            owner.service(),
            layout.program(owner, PROVIDER_PROGRAM),
            arguments,
        );
        hosted.settings = Some(HostedSettings {
            file: layout.provider_settings(),
            names: PROVIDER_SETTINGS.map(str::to_owned).into(),
            own: self.own_settings(place),
        });
        Service {
            name: hosted.service.clone(),
            role: Role::Module,
            owner,
            writes: vec![
                layout.provider_place(place),
                layout.exchange(owner),
                hosted.logs.clone(),
            ],
            hosted,
            groups: Vec::new(),
            is_read: false,
            has_low_port: false,
            only_reads: Vec::new(),
            longest_seconds: None,
        }
    }

    /// The service of the provider, and those of its commands: the copy of its data to a file, from the file to a new
    /// folder, and another key in the place of the one that signs its tokens, for which it has to be stopped (SEC-5.1).
    pub(crate) fn provider_services(&self) -> [Service; 4] {
        let owner = Owner::Provider;
        let file = self.layout().exchange(owner).join("data.zip").display().to_string();
        let mut service = self.provider_with(ProviderPlace::Current, Vec::new());
        service.hosted.held_as = Some(owner.as_str().to_owned());
        service.hosted.probe = Some(vec!["healthcheck".to_owned()]);
        // It reads its certificate only when it starts.
        service.hosted.new_certificate = Some(NewCertificate::Restart);
        let command = |name: &str, place, arguments: &[&str]| {
            let arguments = arguments.iter().map(|argument| (*argument).to_owned());
            let mut command = self.provider_with(place, arguments.collect());
            command.name = owner.command(name);
            command.hosted.service = command.name.clone();
            command.role = Role::Command;
            command.longest_seconds = Some(LONGEST_COPY);
            command
        };
        [
            service,
            command("export", ProviderPlace::Current, &["export", "--path", &file]),
            command("import", ProviderPlace::New, &["import", "--yes", "--path", &file]),
            command(
                ROTATE_KEY,
                ProviderPlace::Current,
                // The tokens that the earlier key signed are not taken any more: somebody may have it.
                &["key-rotate", "--yes", "--discard-old-keys"],
            ),
        ]
    }
}

/// The name of the file of its program on `system`.
pub fn provider_program(system: System) -> String {
    match system {
        System::Linux => PROVIDER_PROGRAM.to_owned(),
        System::Windows => format!("{PROVIDER_PROGRAM}.exe"),
    }
}
