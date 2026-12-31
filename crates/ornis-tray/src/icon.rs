//! What the icon does, whatever the desktop (PRC-3.1): it follows the state of Ornis, and each of its entries opens the page
//! of the pause in the console. The doors are what the desktop and the computer give.

use ornis_catalog::{Catalog, Key, Message};
use std::fmt;
use std::time::Duration;

/// How often the state is looked at.
pub const LOOK: Duration = Duration::from_secs(2);
/// The port of the console (NET-4.2).
const CONSOLE_PORT: u16 = 7443;
/// The page of the pause in the console.
const PAUSE_PAGE: &str = "/pause";

/// What is known of Ornis from outside, without a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The page of a pause is served in the place of Ceyx.
    Paused,
    /// It is not: that says nothing of whether everything works.
    NotPaused,
}

/// An entry of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// "Pause Ornis".
    Pause,
    /// "Resume".
    Resume,
}

impl Entry {
    /// Every entry, in the order of the menu.
    pub const ALL: [Self; 2] = [Self::Pause, Self::Resume];

    /// Whether it can be chosen in `state`; both can when nobody knows it, because the console does.
    pub const fn is_open(self, state: Option<State>) -> bool {
        !matches!(
            (self, state),
            (Self::Pause, Some(State::Paused)) | (Self::Resume, Some(State::NotPaused))
        )
    }

    const fn key(self) -> Key {
        match self {
            Self::Pause => Key::ICON_PAUSE,
            Self::Resume => Key::ICON_RESUME,
        }
    }
}

/// What the desktop shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The words of the icon.
    pub title: String,
    /// The words of each entry, and whether it can be chosen, in the order of [`Entry::ALL`].
    pub entries: [(String, bool); 2],
}

impl Shown {
    /// What is shown in `state`, with the words of `catalog`.
    pub fn of(state: Option<State>, catalog: &Catalog) -> Self {
        let title = match state {
            Some(State::Paused) => catalog.render(&Message::new(Key::HOME_PAUSED)),
            Some(State::NotPaused) | None => "Ornis".to_owned(),
        };
        let entries = Entry::ALL.map(|entry| (catalog.render(&Message::new(entry.key())), entry.is_open(state)));
        Self { title, entries }
    }
}

/// Why the desktop does not show the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconError {
    /// This desktop shows no icons beside the clock: the launcher does the same.
    NoIcons,
    /// The session of the person has another one already, or it ended.
    Over,
}

impl fmt::Display for IconError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoIcons => formatter.write_str("this desktop shows no icons"),
            Self::Over => formatter.write_str("the icon is already there, or the session ended"),
        }
    }
}

impl std::error::Error for IconError {}

/// The desktop of the person.
pub trait Desktop {
    /// Show the icon as `shown`, in the place of what it showed before. A desktop without icons may have them later.
    fn show(&mut self, shown: &Shown) -> Result<(), IconError>;

    /// Wait at most `longest` for an entry that the person chooses.
    fn chosen(&mut self, longest: Duration) -> Result<Option<Entry>, IconError>;
}

/// What this computer tells to a person without rights.
pub trait Computer {
    /// Whether Ornis is paused, when somebody can say it.
    fn state(&self) -> Option<State>;

    /// The host of the console, once the installation has an address.
    fn console(&self) -> Option<String>;

    /// Open `address` in the browser of the person.
    fn open(&self, address: &str);
}

/// Whether `host` is that of a console (NET-4.1): `<installation>-admin.local`, or `admin.<address>` under an own address. The
/// file that gives it is of the system; the browser of a person is given nothing else all the same.
pub fn is_console(host: &str) -> bool {
    let is_label = |label: &&str| {
        let is_known = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.bytes().all(is_known)
    };
    let labels: Vec<&str> = host.split('.').collect();
    let has_the_form = match labels[..] {
        [name, "local"] => name.strip_suffix("-admin").is_some_and(|name| !name.is_empty()),
        ["admin", _, _, ..] => true,
        _ => false,
    };
    has_the_form && host.len() <= 253 && labels.iter().all(is_label)
}

/// Open the page of the pause; whether there is one.
pub fn open(computer: &dyn Computer) -> bool {
    let host = computer.console().filter(|host| is_console(host));
    let Some(host) = host else { return false };
    computer.open(&format!("https://{host}:{CONSOLE_PORT}{PAUSE_PAGE}"));
    true
}

/// Show the icon and follow the state, for as long as the session of the person lasts.
pub fn follow(desktop: &mut dyn Desktop, computer: &dyn Computer, catalog: &Catalog) -> IconError {
    let mut before = None;
    loop {
        let shown = Shown::of(computer.state(), catalog);
        if before.as_ref() != Some(&shown) {
            match desktop.show(&shown) {
                Ok(()) => before = Some(shown),
                Err(IconError::NoIcons) => before = None,
                Err(IconError::Over) => return IconError::Over,
            }
        }
        match desktop.chosen(LOOK) {
            Ok(Some(_)) => {
                open(computer);
            }
            Ok(None) => {}
            // A desktop that starts again shows it again.
            Err(IconError::NoIcons) => before = None,
            Err(IconError::Over) => return IconError::Over,
        }
    }
}
