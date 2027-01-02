//! The settings of the bundled provider, which are its whole configuration (IDP-4.7): what `ornis` does not
//! use is off, and no screen or call can turn it on.

use crate::brand::{BRAND, IMAGES, settings_of};
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;
use std::path::Path;

/// The release whose settings these are.
pub const RELEASE: &str = "3.3.0";
/// The settings that every installation has.
const FIXED: [(&str, &str); 28] = [
    ("UI_CONFIG_DISABLED", "true"),
    ("ALLOW_USER_SIGNUPS", "disabled"),
    ("EMAIL_LOGIN_CODES", "disabled"),
    ("EMAIL_LOGIN_CODES_FOR_ADMINS", "false"),
    ("DEVICE_LOGIN_ENABLED", "false"),
    ("SMTP_ENABLED", "false"),
    ("REQUIRE_USER_EMAIL", "false"),
    ("EMAILS_VERIFIED", "false"),
    ("ALLOW_OWN_ACCOUNT_EDIT", "false"),
    ("LDAP_ENABLED", "false"),
    ("CIMD_URL_ALLOWLIST", "[]"),
    ("ENABLED_FEATURES", "[]"),
    ("WEBAUTHN_USER_VERIFICATION", "required"),
    ("SESSION_DURATION", "1440"),
    ("ANALYTICS_DISABLED", "true"),
    ("VERSION_CHECK_DISABLED", "true"),
    ("FIDO_MDS_URL", "disabled"),
    ("FIDO_CMDS_URL", "disabled"),
    ("ICON_LIBRARY_URL", "disabled"),
    ("OUTBOUND_ALLOWED_HOSTS_CLIENT_LOGO", "none"),
    ("OUTBOUND_ALLOWED_HOSTS_CLIENT_METADATA", "none"),
    ("OUTBOUND_ALLOWED_HOSTS_SCIM", "none"),
    ("OUTBOUND_ALLOWED_HOSTS_FEDERATED_JWKS", "none"),
    ("OUTBOUND_ALLOWED_HOSTS_LDAP_PICTURE", "none"),
    ("OUTBOUND_ALLOWED_HOSTS_APPLICATION_IMAGE", "none"),
    ("ALLOW_INSECURE_CALLBACK_URLS", "false"),
    ("DISABLE_RATE_LIMITING", "false"),
    ("TRUST_PROXY", "false"),
];
/// The settings that [`Settings::environment`] gives with a value of the installation.
const OF_THE_INSTALLATION: [&str; 11] = [
    "APP_URL",
    "CACHE_PATH",
    "CLUSTER_PORT",
    "DB_CONNECTION_STRING",
    "ENCRYPTION_KEY",
    "HOST",
    "OUTBOUND_ALLOWED_HOSTS_BACKCHANNEL_LOGOUT",
    "PORT",
    "TLS_CERT_FILE",
    "TLS_KEY_FILE",
    "UPLOAD_PATH",
];
/// The one that is there only in a preparation (IDP-4.4).
const OF_A_PREPARATION: &str = "STATIC_API_KEY";
/// The settings that are never set: what each one brings is not used, or its value of the release is right.
const NEVER_SET: [&str; 80] = [
    "ALLOWED_FRAME_ANCESTORS",
    "ALLOW_DOWNGRADE",
    "APP_ENV",
    "AUDIT_LOG_RETENTION_DAYS",
    "AUDIT_LOG_STREAM_AUTH_HEADER",
    "AUDIT_LOG_STREAM_FORMAT",
    "AUDIT_LOG_STREAM_KEY",
    "AUDIT_LOG_STREAM_URL",
    "AUTO_CREATE_CLIENT_SECRET",
    "CLOUDFLARE_LOCATION_HEADERS",
    "CLUSTER_ADDRESS",
    "DEFAULT_PROFILE_PICTURE_PATH",
    "DISMISS_SQLITE_STORAGE_WARNING",
    "EMAIL_LOGO_PATH",
    "EMAIL_VERIFICATION",
    "FILE_BACKEND",
    "FONT_PATH",
    "FRANCIS_CA",
    "FRANCIS_HOST_JWT_FILE",
    "FRANCIS_HOST_PSK",
    "FRANCIS_RUNTIME_ADDRESS",
    "GEOLITE_DB_PATH",
    "GEOLITE_DB_URL",
    "HA_ENABLED",
    "HOME_PAGE_URL",
    "INTERNAL_APP_URL",
    "LDAP_ADMIN_GROUP_NAME",
    "LDAP_ALLOW_PROFILE_PICTURE_OVERRIDE",
    "LDAP_ATTRIBUTE_GROUP_MEMBER",
    "LDAP_ATTRIBUTE_GROUP_NAME",
    "LDAP_ATTRIBUTE_GROUP_UNIQUE_IDENTIFIER",
    "LDAP_ATTRIBUTE_USER_DISPLAY_NAME",
    "LDAP_ATTRIBUTE_USER_EMAIL",
    "LDAP_ATTRIBUTE_USER_FIRST_NAME",
    "LDAP_ATTRIBUTE_USER_LANGUAGE",
    "LDAP_ATTRIBUTE_USER_LAST_NAME",
    "LDAP_ATTRIBUTE_USER_PROFILE_PICTURE",
    "LDAP_ATTRIBUTE_USER_UNIQUE_IDENTIFIER",
    "LDAP_ATTRIBUTE_USER_USERNAME",
    "LDAP_BASE",
    "LDAP_BIND_DN",
    "LDAP_BIND_PASSWORD",
    "LDAP_SKIP_CERT_VERIFY",
    "LDAP_SOFT_DELETE_USERS",
    "LDAP_URL",
    "LDAP_USER_GROUP_SEARCH_FILTER",
    "LDAP_USER_SEARCH_FILTER",
    "LOCAL_IPV6_RANGES",
    "LOG_JSON",
    "LOG_LEVEL",
    "LOG_QUERY_ARGS",
    "MAXMIND_LICENSE_KEY",
    "PROXY_PROTOCOL",
    "S3_ACCESS_KEY_ID",
    "S3_BUCKET",
    "S3_DISABLE_DEFAULT_INTEGRITY_CHECKS",
    "S3_ENDPOINT",
    "S3_FORCE_PATH_STYLE",
    "S3_REGION",
    "S3_SECRET_ACCESS_KEY",
    "SIGNUP_DEFAULT_CUSTOM_CLAIMS",
    "SIGNUP_DEFAULT_USER_GROUP_IDS",
    "SMTP_FROM",
    "SMTP_HOST",
    "SMTP_PASSWORD",
    "SMTP_PORT",
    "SMTP_SKIP_CERT_VERIFY",
    "SMTP_TLS",
    "SMTP_USER",
    "SYSTEMD_SOCKET",
    "TLS_CERT",
    "TLS_KEY",
    "TRUSTED_PLATFORM",
    "UNIX_SOCKET",
    "UNIX_SOCKET_MODE",
    "WEBAUTHN_ALLOW_SYNCED_PASSKEYS",
    "WEBAUTHN_ATTESTATION",
    "WEBAUTHN_AUTHENTICATOR_ATTACHMENT",
    "OTEL_EXPORTER_OTLP_ENDPOINT",
    "OTEL_TRACES_EXPORTER",
];
/// The optional parts of the release, all off (`ENABLED_FEATURES`).
const OPTIONAL_PARTS: [&str; 8] = [
    "ldap",
    "scim",
    "customClaims",
    "apis",
    "apiKeys",
    "cimd",
    "federatedCredentials",
    "claimMappings",
];

/// The settings of the provider of one installation.
#[derive(Clone, Debug)]
pub struct Settings<'a> {
    /// Its address, without a final `/`: its issuer (IDP-6.4).
    pub address: &'a str,
    /// Where it listens: only the loopback in a preparation (IDP-4.4).
    pub listens_on: IpAddr,
    /// The port of that address.
    pub port: u16,
    /// The free port over UDP that `ornis` chose for what the provider says to itself.
    pub own_port: u16,
    /// The names that receive its sign-out notices (IDP-7.8).
    pub notified: BTreeSet<String>,
    /// The folder of its state.
    pub state: &'a Path,
    /// The files of its encryption key, its certificate and the key of that.
    pub encryption_key: &'a Path,
    /// Its certificate.
    pub certificate: &'a Path,
    /// The key of its certificate.
    pub certificate_key: &'a Path,
    /// The roots that it trusts for the notices, when they are those of the local authority.
    pub roots: Option<&'a Path>,
    /// The file of the administration key, only in a preparation.
    pub preparation_key: Option<&'a Path>,
    /// The folder of the images of its pages ([`IMAGES`](crate::IMAGES)). It does not start when one of them is not there.
    pub images: Option<&'a Path>,
}

impl Settings<'_> {
    /// Every environment variable of the service.
    pub fn environment(&self) -> BTreeMap<String, String> {
        let path = |path: &Path| path.display().to_string();
        let notified = if self.notified.is_empty() {
            "none".to_owned()
        } else {
            self.notified.iter().cloned().collect::<Vec<_>>().join(",")
        };
        let own = [
            ("APP_URL", self.address.to_owned()),
            ("CACHE_PATH", path(&self.state.join("cache"))),
            ("CLUSTER_PORT", self.own_port.to_string()),
            ("DB_CONNECTION_STRING", path(&self.state.join("data"))),
            ("ENCRYPTION_KEY_FILE", path(self.encryption_key)),
            ("HOST", self.listens_on.to_string()),
            ("OUTBOUND_ALLOWED_HOSTS_BACKCHANNEL_LOGOUT", notified),
            ("PORT", self.port.to_string()),
            ("TLS_CERT_FILE", path(self.certificate)),
            ("TLS_KEY_FILE", path(self.certificate_key)),
            ("UPLOAD_PATH", path(&self.state.join("uploads"))),
        ];
        let fixed = FIXED
            .into_iter()
            .chain(BRAND)
            .map(|(name, value)| (name, value.to_owned()));
        let roots = self.roots.map(|roots| ("SSL_CERT_FILE", path(roots)));
        let key = self.preparation_key.map(|key| ("STATIC_API_KEY_FILE", path(key)));
        let all = fixed.chain(own).chain(roots).chain(key);
        let images = self.images.map(settings_of).unwrap_or_default();
        all.map(|(name, value)| (name.to_owned(), value))
            .chain(images)
            .collect()
    }
}

/// The settings and the optional parts of a release that nobody decided about yet, in byte order: a release
/// with one is not admitted to a row (IDP-4.7). `program` is the program of the release.
pub fn undecided(program: &[u8]) -> BTreeSet<String> {
    let known: BTreeSet<&str> = FIXED
        .iter()
        .chain(&BRAND)
        .map(|(name, _)| *name)
        .chain(OF_THE_INSTALLATION)
        .chain([OF_A_PREPARATION])
        .chain(IMAGES.iter().map(|image| image.setting))
        .chain(NEVER_SET)
        .collect();
    let settings = tagged(program, b"env:\"", b"\"");
    let settings = settings.into_iter().filter(|name| !known.contains(name.as_str()));
    let parts = tagged(
        program,
        b"Optional features whose pages the admin UI shows, out of ",
        b", replacing",
    );
    let parts = parts
        .iter()
        .flat_map(|list| list.split(", ").flat_map(|part| part.split(" and ")));
    let parts = parts.filter(|part| !OPTIONAL_PARTS.contains(part)).map(str::to_owned);
    settings.chain(parts).collect()
}

/// How many settings the program of a release declares.
pub fn declared(program: &[u8]) -> usize {
    tagged(program, b"env:\"", b"\"").len()
}

/// The longest text between the marks of [`tagged`].
const LONGEST_TAG: usize = 400;

/// Every text of `program` between `before` and the next `after`, of characters that a name or a list has.
fn tagged(program: &[u8], before: &[u8], after: &[u8]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = program;
    while let Some(at) = position(rest, before) {
        rest = &rest[at + before.len()..];
        let window = &rest[..rest.len().min(LONGEST_TAG)];
        let text = position(window, after).and_then(|end| std::str::from_utf8(&window[..end]).ok());
        let is_plain = |text: &&str| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || "_, ".contains(letter))
        };
        found.extend(text.filter(is_plain).map(str::to_owned));
    }
    found
}

/// Where `searched` is in `bytes` first.
fn position(bytes: &[u8], searched: &[u8]) -> Option<usize> {
    let first = *searched.first()?;
    let mut from = 0;
    loop {
        let at = from + bytes.get(from..)?.iter().position(|byte| *byte == first)?;
        if bytes[at..].starts_with(searched) {
            return Some(at);
        }
        from = at + 1;
    }
}
