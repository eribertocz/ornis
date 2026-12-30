//! What the program is told, by its environment: which certificate it has, where it listens and what the page says.
//!
//! `ornis` writes a part of it, so each value has a form of its own, and one that has another ends the start: nothing that is
//! not a name, an hour or a zone ever reaches the page.

use ornis_catalog::Language;
use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

/// The names of the variables.
pub mod name {
    /// The address and the port where Ceyx listens.
    pub const LISTEN: &str = "ORNIS_PAUSE_LISTEN";
    /// The file with the certificate of Ceyx and its intermediates, in PEM.
    pub const CERTIFICATE: &str = "ORNIS_PAUSE_CERTIFICATE";
    /// The file with its key, in PEM.
    pub const KEY: &str = "ORNIS_PAUSE_KEY";
    /// The language of the installation, whose text comes first.
    pub const LANGUAGE: &str = "ORNIS_PAUSE_LANGUAGE";
    /// The host of the console.
    pub const CONSOLE: &str = "ORNIS_PAUSE_CONSOLE";
    /// The hour until which a task lasts; without it, the pause is of a person, and nobody knows its end.
    pub const UNTIL: &str = "ORNIS_PAUSE_UNTIL";
    /// The zone of that hour.
    pub const ZONE: &str = "ORNIS_PAUSE_ZONE";
}

/// The variable that is missing, or whose value has another form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsError(pub &'static str);

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the setting {} is missing or not valid", self.0)
    }
}

impl std::error::Error for SettingsError {}

/// Why Ceyx is stopped, which is what the page says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// An administrator paused Ornis (PRC-3.2).
    Paused,
    /// A task goes on until an hour of a zone (ADM-3.1).
    Maintenance {
        /// The hour, as `HH:MM`.
        until: String,
        /// The zone.
        zone: String,
    },
}

/// Everything that the program is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Where it listens.
    pub listen: SocketAddr,
    /// The certificate.
    pub certificate: PathBuf,
    /// Its key.
    pub key: PathBuf,
    /// The language whose text comes first.
    pub language: Language,
    /// The host of the console.
    pub console: String,
    /// What the page says.
    pub shown: Shown,
}

/// Whether `host` is a name of the DNS: nothing of it means anything in an address or in a page.
fn is_host(host: &str) -> bool {
    let is_label = |label: &str| {
        let is_edge = |byte: Option<u8>| byte.is_some_and(|byte| byte.is_ascii_alphanumeric());
        let is_known = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        label.len() <= 63
            && is_edge(label.bytes().next())
            && is_edge(label.bytes().last())
            && label.bytes().all(is_known)
    };
    host.len() <= 253 && host.split('.').all(is_label)
}

/// Whether `hour` is one of a day, as `HH:MM`.
fn is_hour(hour: &str) -> bool {
    let number = |digits: &str, end: u8| {
        let is_two = digits.len() == 2 && digits.bytes().all(|byte| byte.is_ascii_digit());
        is_two && digits.parse::<u8>().is_ok_and(|number| number < end)
    };
    hour.split_once(':')
        .is_some_and(|(hour, minute)| number(hour, 24) && number(minute, 60))
}

/// Whether `zone` has the form of the name of a zone, or of an offset (PRC-4.3).
fn is_zone(zone: &str) -> bool {
    let is_known = |byte: u8| byte.is_ascii_alphanumeric() || b"/_+-:".contains(&byte);
    (1..=64).contains(&zone.len()) && zone.bytes().all(is_known)
}

impl Settings {
    /// The settings that `variable` gives, by their names.
    pub fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Self, SettingsError> {
        let needed = |name| variable(name).ok_or(SettingsError(name));
        let checked = |name, is_valid: fn(&str) -> bool| {
            let value = needed(name)?;
            is_valid(&value).then_some(value).ok_or(SettingsError(name))
        };
        let shown = match variable(name::UNTIL) {
            None => Shown::Paused,
            Some(_) => Shown::Maintenance {
                until: checked(name::UNTIL, is_hour)?,
                zone: checked(name::ZONE, is_zone)?,
            },
        };
        let listen = needed(name::LISTEN)?.parse();
        Ok(Self {
            listen: listen.map_err(|_| SettingsError(name::LISTEN))?,
            certificate: needed(name::CERTIFICATE)?.into(),
            key: needed(name::KEY)?.into(),
            language: Language::of_code(&needed(name::LANGUAGE)?).ok_or(SettingsError(name::LANGUAGE))?,
            console: checked(name::CONSOLE, is_host)?,
            shown,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn given() -> BTreeMap<&'static str, String> {
        let given = [
            (name::LISTEN, "127.0.0.1:443"),
            (name::CERTIFICATE, "/secrets/certificate"),
            (name::KEY, "/secrets/key"),
            (name::LANGUAGE, "es"),
            (name::CONSOLE, "tejidos-admin.local"),
            (name::UNTIL, "03:10"),
            (name::ZONE, "America/La_Paz"),
        ];
        given.map(|(name, value)| (name, value.to_owned())).into()
    }

    fn read(given: &BTreeMap<&'static str, String>) -> Result<Settings, SettingsError> {
        Settings::read(|name| given.get(name).cloned())
    }

    #[test]
    fn net_4_7_the_names_are_those_that_the_service_host_lets_through() {
        use ornis_module::page_setting as known;
        let given = [name::CONSOLE, name::LANGUAGE, name::LISTEN, name::UNTIL, name::ZONE];
        assert_eq!(given, known::GIVEN);
        assert_eq!([name::CERTIFICATE, name::KEY], [known::CERTIFICATE, known::KEY]);
    }

    #[test]
    fn net_4_4_a_pause_of_a_person_has_no_hour_and_a_task_has_its_own() {
        let mut given = given();
        let shown = read(&given).expect("settings").shown;
        let (until, zone) = ("03:10".to_owned(), "America/La_Paz".to_owned());
        assert_eq!(shown, Shown::Maintenance { until, zone });
        given.remove(name::UNTIL);
        assert_eq!(read(&given).map(|settings| settings.shown), Ok(Shown::Paused));
    }

    #[test]
    fn net_4_7_a_value_of_another_form_ends_the_start() {
        for (name, values) in [
            (name::LISTEN, vec!["", "tejidos.local:443", "127.0.0.1"]),
            (name::LANGUAGE, vec!["", "fr", "../es"]),
            (
                name::CONSOLE,
                vec![
                    "",
                    "a..b",
                    "-a.local",
                    "a.local/x",
                    "a@b.local",
                    "a.local:7443",
                    "\"><b>",
                    "ñ.local",
                ],
            ),
            (
                name::UNTIL,
                vec!["", "24:00", "3:10", "03:60", "+3:10", "03:10:00", "03:1<"],
            ),
            (name::ZONE, vec!["", "America/La Paz", "<b>", "\u{202e}"]),
        ] {
            for value in values {
                let mut given = given();
                given.insert(name, value.to_owned());
                assert_eq!(read(&given), Err(SettingsError(name)), "{name}: {value:?}");
            }
        }
        for name in given().into_keys().filter(|name| *name != name::UNTIL) {
            let mut given = given();
            given.remove(name);
            assert_eq!(read(&given), Err(SettingsError(name)));
        }
    }
}
