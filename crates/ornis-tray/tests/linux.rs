//! The icon of Linux against an invented panel, on a bus of the session that is of this test alone.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_tray::{Desktop, Entry, IconError, LinuxDesktop, Shown};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::{Connection, Message, OwnedVariant, connection, interface};

/// The names of who gave an icon to the panel.
type Given = Arc<Mutex<Vec<String>>>;

struct Panel {
    given: Given,
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Panel {
    fn register_status_notifier_item(&self, service: &str) {
        self.given.lock().expect("the list").push(service.to_owned());
    }
}

/// The bus, which ends with the test.
struct Bus(Child, String);

impl Bus {
    fn start() -> Self {
        let mut bus = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--nopidfile", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("a bus");
        let mut address = String::new();
        let output = bus.stdout.as_mut().expect("its output");
        BufReader::new(output).read_line(&mut address).expect("its address");
        Self(bus, address.trim().to_owned())
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ended = self.0.kill();
        let _waited = self.0.wait();
    }
}

fn shown(title: &str, is_paused: bool) -> Shown {
    Shown {
        title: title.to_owned(),
        entries: [("Pause_Ornis".to_owned(), !is_paused), ("Resume".to_owned(), is_paused)],
    }
}

/// What the panel asks of the icon.
struct Asker {
    runtime: tokio::runtime::Runtime,
    connection: Connection,
}

const ICON: &str = "io.github.eribertocz.ornis.Icon";
const MENU: (&str, &str) = ("/StatusNotifierItem/Menu", "com.canonical.dbusmenu");

type Entries = Vec<(i32, HashMap<String, OwnedVariant>)>;

impl Asker {
    fn panel(address: &str, given: &Given) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build();
        let runtime = runtime.expect("a runtime");
        let panel = Panel { given: given.clone() };
        let connection = connection::Builder::address(address)
            .name("org.kde.StatusNotifierWatcher")
            .serve_at("/StatusNotifierWatcher", panel)
            .build();
        let connection = runtime.block_on(connection).expect("a panel");
        Self { runtime, connection }
    }

    fn call<B: serde::Serialize + zbus::DynamicType>(&self, object: (&str, &str), method: &str, body: &B) -> Message {
        let asked = self
            .connection
            .call_method(Some(ICON), object.0, Some(object.1), method, body);
        self.runtime.block_on(asked).expect("an answer")
    }

    fn property(&self, interface: &str, name: &str) -> OwnedVariant {
        let object = ("/StatusNotifierItem", "org.freedesktop.DBus.Properties");
        let answer = self.call(object, "Get", &(interface, name));
        answer.body().deserialize().expect("a value")
    }

    /// End, and wait until the bus knows it.
    fn end(self) {
        let released = self.connection.release_name("org.kde.StatusNotifierWatcher");
        assert!(self.runtime.block_on(released).expect("an answer"));
    }

    /// The label of each entry, and whether it can be chosen.
    fn entries(&self) -> Vec<(String, bool)> {
        let asked = (vec![1, 2], Vec::<String>::new());
        let entries: Entries = self
            .call(MENU, "GetGroupProperties", &asked)
            .body()
            .deserialize()
            .expect("entries");
        let entries = entries.into_iter().map(|(_, mut properties)| {
            let mut take = |name: &str| properties.remove(name).expect("a property");
            let label = String::try_from(take("label")).expect("a text");
            (label, bool::try_from(take("enabled")).expect("a flag"))
        });
        entries.collect()
    }

    fn choose(&self, number: i32) {
        let nothing = OwnedVariant::try_from(zbus::Variant::from(0)).expect("a value");
        self.call(MENU, "Event", &(number, "clicked", nothing, 0_u32));
    }
}

#[test]
fn prc_3_1_and_arc_2_2_the_icon_of_linux_with_its_menu_in_a_real_session() {
    let bus = Bus::start();
    // The desktop reads the bus of the session from its environment, which only a new process can have.
    if std::env::var("ORNIS_TEST_BUS").is_err() {
        let own = std::env::current_exe().expect("this program");
        let status = Command::new(own)
            .args([
                "--exact",
                "prc_3_1_and_arc_2_2_the_icon_of_linux_with_its_menu_in_a_real_session",
            ])
            .env("ORNIS_TEST_BUS", "1")
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.1)
            .status();
        assert!(status.expect("ran").success());
        return;
    }
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").expect("the bus");
    let mut desktop = LinuxDesktop::connect().expect("a session");
    assert_eq!(
        desktop.show(&shown("Ornis", false)),
        Err(IconError::NoIcons),
        "no panel yet"
    );
    assert!(
        matches!(LinuxDesktop::connect(), Err(IconError::Over)),
        "one icon in a session"
    );
    let given = Given::default();
    let panel = Asker::panel(&address, &given);
    assert_eq!(desktop.show(&shown("Ornis", false)), Ok(()));
    assert_eq!(*given.lock().expect("the list"), [ICON]);
    let title =
        |panel: &Asker| String::try_from(panel.property("org.kde.StatusNotifierItem", "Title")).expect("a text");
    assert_eq!(title(&panel), "Ornis");
    let pixmaps = panel.property("org.kde.StatusNotifierItem", "IconPixmap");
    let pixmaps: Vec<(i32, i32, Vec<u8>)> = pixmaps.try_into().expect("images");
    assert!(
        pixmaps
            .iter()
            .all(|(width, height, pixels)| width == height && pixels.len() as i32 == 4 * width * height)
    );
    assert_eq!(pixmaps[0].2[..1], [0], "its first corner is transparent");
    // An underline is a letter, and not the mark of a key.
    assert_eq!(
        panel.entries(),
        [("Pause__Ornis".to_owned(), true), ("Resume".to_owned(), false)]
    );
    panel.choose(1);
    assert_eq!(desktop.chosen(Duration::from_secs(5)), Ok(Some(Entry::Pause)));
    // One that is closed, and one that does not exist.
    panel.choose(2);
    panel.choose(9);
    assert_eq!(desktop.chosen(Duration::from_millis(200)), Ok(None));
    assert_eq!(desktop.show(&shown("Ornis is paused", true)), Ok(()));
    assert_eq!(
        (title(&panel), panel.entries()[1].1),
        ("Ornis is paused".to_owned(), true)
    );
    // The panel ends, and another one starts: it receives the icon again.
    panel.end();
    assert_eq!(desktop.chosen(Duration::ZERO), Err(IconError::NoIcons));
    let panel = Asker::panel(&address, &given);
    assert_eq!(desktop.show(&shown("Ornis is paused", true)), Ok(()));
    assert_eq!(given.lock().expect("the list").len(), 2);
    assert_eq!(title(&panel), "Ornis is paused");
}
