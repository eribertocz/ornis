//! The icon of a desktop of Linux: the protocol StatusNotifierItem over the bus of the session, with its menu as
//! `com.canonical.dbusmenu`. The desktops that show icons beside the clock speak both.

use crate::icon::{Desktop, Entry, IconError, Shown};
use crate::image::IMAGES;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::runtime::Runtime;
use zbus::object_server::SignalEmitter;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, connection, fdo, interface};

/// The name of this program on the bus of the session: only one has it.
const NAME: &str = "io.github.eribertocz.ornis.Icon";
/// What shows the icons of the session.
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
/// Its object.
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
/// The object of the icon.
const ITEM_PATH: &str = "/StatusNotifierItem";
/// The object of its menu.
const MENU_PATH: &str = "/StatusNotifierItem/Menu";
/// How long one call to the desktop may take.
const LIMIT: Duration = Duration::from_secs(5);

/// What is shown now, which both objects read.
#[derive(Clone)]
struct Now(Arc<Mutex<(u32, Shown)>>);

impl Now {
    fn get(&self) -> MutexGuard<'_, (u32, Shown)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An image as the protocol has it: its sides, and its pixels as opacity, red, green and blue.
type Pixmap = (i32, i32, Vec<u8>);

fn pixmaps() -> Vec<Pixmap> {
    let images = IMAGES.iter().filter_map(|image| {
        let side = i32::try_from(image.side).ok()?;
        let pixels = image.rgba.as_chunks().0.iter();
        let pixels = pixels.flat_map(|[red, green, blue, opaque]| [*opaque, *red, *green, *blue]);
        Some((side, side, pixels.collect()))
    });
    images.collect()
}

/// The icon on the bus.
struct Item {
    now: Now,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        "ornis"
    }

    #[zbus(property)]
    fn title(&self) -> String {
        self.now.get().1.title.clone()
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Pixmap> {
        pixmaps()
    }

    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Pixmap>, String, String) {
        (String::new(), Vec::new(), self.now.get().1.title.clone(), String::new())
    }

    /// The icon has nothing but its menu.
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(MENU_PATH).unwrap_or_default()
    }

    #[zbus(signal)]
    async fn new_title(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// The properties of an entry of the menu.
type Properties = HashMap<String, OwnedVariant>;
/// An entry of the menu with those below it.
type Layout = (i32, Properties, Vec<OwnedVariant>);

/// The menu on the bus. The entry 0 is the menu itself, and the others are those of [`Entry::ALL`] from 1 on.
struct Menu {
    now: Now,
    chosen: Mutex<Sender<Entry>>,
}

/// The number of the entry at `position`.
fn number_of(position: usize) -> i32 {
    i32::try_from(position).map_or(i32::MAX, |position| position.saturating_add(1))
}

/// `value` as the bus carries it.
fn variant<'value>(value: impl Into<Variant<'value>>) -> Option<OwnedVariant> {
    OwnedVariant::try_from(value.into()).ok()
}

impl Menu {
    /// The properties of the entry `number`; none for one that does not exist.
    fn properties(&self, number: i32) -> Option<Properties> {
        if number == 0 {
            let submenu = variant("submenu")?;
            return Some(HashMap::from([("children-display".to_owned(), submenu)]));
        }
        let shown = &self.now.get().1;
        let mut entries = shown.entries.iter().enumerate();
        let (_, (label, is_open)) = entries.find(|(position, _)| number_of(*position) == number)?;
        Some(HashMap::from([
            // An underline would name a key of the keyboard.
            ("label".to_owned(), variant(label.replace('_', "__"))?),
            ("enabled".to_owned(), variant(*is_open)?),
        ]))
    }

    fn layout(&self, number: i32, depth: i32) -> Option<Layout> {
        let below = if number == 0 && depth != 0 { Entry::ALL.len() } else { 0 };
        let below = (0..below).filter_map(|position| {
            let below = self.layout(number_of(position), 0)?;
            variant(Variant::from(below))
        });
        Some((number, self.properties(number)?, below.collect()))
    }

    /// Tell that the person chose the entry `number`, when it can be chosen.
    fn choose(&self, number: i32, event: &str) {
        let shown = self.now.get().1.clone();
        let entries = Entry::ALL.into_iter().zip(shown.entries).enumerate();
        let mut open = entries.filter(|(position, (_, (_, is_open)))| *is_open && number_of(*position) == number);
        if let (Some((_, (entry, _))), "clicked") = (open.next(), event) {
            let chosen = self.chosen.lock().unwrap_or_else(PoisonError::into_inner);
            let _received = chosen.send(entry);
        }
    }
}

fn no_entry() -> fdo::Error {
    fdo::Error::InvalidArgs("no such entry".to_owned())
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }

    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_layout(&self, parent: i32, depth: i32, _names: Vec<String>) -> fdo::Result<(u32, Layout)> {
        let layout = self.layout(parent, depth).ok_or_else(no_entry)?;
        Ok((self.now.get().0, layout))
    }

    fn get_group_properties(&self, numbers: Vec<i32>, _names: Vec<String>) -> Vec<(i32, Properties)> {
        let all = 0..=number_of(Entry::ALL.len() - 1);
        let numbers = if numbers.is_empty() { all.collect() } else { numbers };
        let known = numbers.into_iter();
        // One question of a desktop is answered with as many entries as there are.
        let known = known.filter_map(|number| Some((number, self.properties(number)?)));
        known.take(Entry::ALL.len() + 1).collect()
    }

    fn get_property(&self, number: i32, name: &str) -> fdo::Result<OwnedVariant> {
        let mut properties = self.properties(number).ok_or_else(no_entry)?;
        properties.remove(name).ok_or_else(no_entry)
    }

    fn event(&self, number: i32, event: &str, _data: OwnedVariant, _time: u32) {
        self.choose(number, event);
    }

    fn event_group(&self, events: Vec<(i32, String, OwnedVariant, u32)>) -> Vec<i32> {
        let first = events.iter().find(|(_, event, ..)| event == "clicked");
        first
            .into_iter()
            .for_each(|(number, event, ..)| self.choose(*number, event));
        Vec::new()
    }

    /// Whether the menu has to be asked for again before it is shown: a signal already said so.
    fn about_to_show(&self, _number: i32) -> bool {
        false
    }

    fn about_to_show_group(&self, _numbers: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }

    #[zbus(signal)]
    async fn layout_updated(emitter: &SignalEmitter<'_>, revision: u32, parent: i32) -> zbus::Result<()>;
}

/// The desktop of a session of Linux.
pub struct LinuxDesktop {
    runtime: Runtime,
    connection: Connection,
    now: Now,
    chosen: Receiver<Entry>,
    /// Who shows the icon now, by its own name on the bus: one that starts again has another.
    shown_by: Option<String>,
}

impl LinuxDesktop {
    /// The desktop of this session, whose bus is that of the environment. Without a bus, or with the icon already there,
    /// there is nothing to do.
    pub fn connect() -> Result<Self, IconError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(|_| IconError::Over)?;
        let (sender, chosen) = channel();
        let nothing = Shown {
            title: String::new(),
            entries: [(String::new(), false), (String::new(), false)],
        };
        let now = Now(Arc::new(Mutex::new((0, nothing))));
        let menu = Menu {
            now: now.clone(),
            chosen: Mutex::new(sender),
        };
        let connecting = connection::Builder::session()
            .name(NAME)
            .allow_name_replacements(false)
            .replace_existing_names(false)
            .serve_at(ITEM_PATH, Item { now: now.clone() })
            .serve_at(MENU_PATH, menu)
            .build();
        let connected = runtime.block_on(async { tokio::time::timeout(LIMIT, connecting).await });
        let connection = connected.map_err(|_| IconError::Over)?.map_err(|_| IconError::Over)?;
        Ok(Self {
            runtime,
            connection,
            now,
            chosen,
            shown_by: None,
        })
    }

    /// Do `work` with the bus, within its time; none when the bus or the desktop did not answer.
    fn within<T>(&self, work: impl Future<Output = zbus::Result<T>>) -> Option<T> {
        let done = self.runtime.block_on(async { tokio::time::timeout(LIMIT, work).await });
        done.ok()?.ok()
    }

    /// Who shows the icons of the session now.
    fn watcher(&self) -> Option<String> {
        let bus = ("org.freedesktop.DBus", "/org/freedesktop/DBus");
        let asked = self
            .connection
            .call_method(Some(bus.0), bus.1, Some(bus.0), "GetNameOwner", &WATCHER);
        self.within(asked)?.body().deserialize().ok()
    }

    /// Give the icon to who shows them now, unless it already has it.
    fn register(&mut self) -> Result<(), IconError> {
        if self.connection.is_closed() {
            return Err(IconError::Over);
        }
        let watcher = self.watcher();
        if watcher.is_none() || watcher != self.shown_by {
            self.shown_by = None;
            let watcher = watcher.ok_or(IconError::NoIcons)?;
            let (path, method) = (WATCHER_PATH, "RegisterStatusNotifierItem");
            let asked = self
                .connection
                .call_method(Some(watcher.as_str()), path, Some(WATCHER), method, &NAME);
            self.within(asked).ok_or(IconError::NoIcons)?;
            self.shown_by = Some(watcher);
        }
        Ok(())
    }
}

impl Desktop for LinuxDesktop {
    fn show(&mut self, shown: &Shown) -> Result<(), IconError> {
        let revision = {
            let mut now = self.now.get();
            *now = (now.0.wrapping_add(1), shown.clone());
            now.0
        };
        self.register()?;
        let told = async {
            let of = |path| SignalEmitter::new(&self.connection, path);
            let item = of(ITEM_PATH)?;
            Item::new_title(&item).await?;
            Item::new_tool_tip(&item).await?;
            Menu::layout_updated(&of(MENU_PATH)?, revision, 0).await
        };
        self.within(told).ok_or(IconError::NoIcons)
    }

    fn chosen(&mut self, longest: Duration) -> Result<Option<Entry>, IconError> {
        self.register()?;
        match self.chosen.recv_timeout(longest) {
            Ok(entry) => Ok(Some(entry)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(IconError::Over),
        }
    }
}
