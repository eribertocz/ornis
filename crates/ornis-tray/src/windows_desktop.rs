//! The icon in the notification area of Windows, with its menu.

use crate::icon::{Desktop, Entry, IconError, Shown};
use crate::image::IMAGES;
use ornis_windows::{OnlyOne, follow_messages};
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// The name of this program in the session of the person.
const NAME: &str = "ornis-icon";
/// The side of the image that Windows makes smaller for its area, in pixels.
const SIDE: usize = 32;

/// The desktop of a session of Windows.
pub struct WindowsDesktop {
    entries: [MenuItem; 2],
    menu: Menu,
    icon: Option<TrayIcon>,
    _only_one: OnlyOne,
}

/// `label` as a menu writes it: an ampersand alone would name a key of the keyboard.
fn written(label: &str) -> String {
    label.replace('&', "&&")
}

/// The identifier of `entry` in the menu.
const fn identifier(entry: Entry) -> &'static str {
    match entry {
        Entry::Pause => "pause",
        Entry::Resume => "resume",
    }
}

impl WindowsDesktop {
    /// The desktop of this session. With the icon already there, there is nothing to do.
    pub fn connect() -> Result<Self, IconError> {
        let only_one = OnlyOne::of_session(NAME).ok().flatten().ok_or(IconError::Over)?;
        let entries = Entry::ALL.map(|entry| MenuItem::with_id(identifier(entry), "", false, None));
        let menu = Menu::new();
        for entry in &entries {
            menu.append(entry).map_err(|_| IconError::Over)?;
        }
        Ok(Self {
            entries,
            menu,
            icon: None,
            _only_one: only_one,
        })
    }

    /// The icon with the words `title`; an error while the desktop has no area for it, as at the start of a session.
    fn made(&self, title: &str) -> Result<TrayIcon, IconError> {
        let image = IMAGES.iter().find(|image| image.side == SIDE);
        let image = image.ok_or(IconError::NoIcons)?;
        let side = u32::try_from(image.side).map_err(|_| IconError::NoIcons)?;
        let icon = Icon::from_rgba(image.rgba.to_vec(), side, side).map_err(|_| IconError::NoIcons)?;
        let made = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip(title)
            .with_menu(Box::new(self.menu.clone()))
            .with_menu_on_left_click(true)
            .build();
        made.map_err(|_| IconError::NoIcons)
    }
}

/// The entry that the person chose, when there is one.
fn chosen_now() -> Option<Entry> {
    let event = MenuEvent::receiver().try_recv().ok()?;
    let mut entries = Entry::ALL.into_iter();
    entries.find(|entry| event.id() == identifier(*entry))
}

impl Desktop for WindowsDesktop {
    fn show(&mut self, shown: &Shown) -> Result<(), IconError> {
        for (entry, (label, is_open)) in self.entries.iter().zip(&shown.entries) {
            entry.set_text(written(label));
            entry.set_enabled(*is_open);
        }
        if let Some(icon) = &self.icon {
            return icon.set_tooltip(Some(&shown.title)).map_err(|_| IconError::NoIcons);
        }
        self.icon = Some(self.made(&shown.title)?);
        Ok(())
    }

    fn chosen(&mut self, longest: Duration) -> Result<Option<Entry>, IconError> {
        let began = Instant::now();
        loop {
            if let Some(entry) = chosen_now() {
                return Ok(Some(entry));
            }
            let left = longest.saturating_sub(began.elapsed());
            if !follow_messages(left) {
                return Err(IconError::Over);
            }
            if left.is_zero() {
                return Ok(chosen_now());
            }
        }
    }
}
