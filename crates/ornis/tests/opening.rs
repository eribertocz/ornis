//! Opening an installation of invented modules from this computer to other devices (NET-1.6): each check with its code, and every
//! fault and every cut, after which either everybody reaches it or only this computer does.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/callers.rs"]
mod callers;
#[path = "support/backups.rs"]
mod support;

use ornis::identity::{OfficeProvider, ProviderHost};
use ornis::network::checks::SimulatedComputer;
use ornis::opening::{NotOpened, OpeningDoors, Openings};
use ornis_durable::Fault;
use ornis_findings::Module;
use ornis_firewall::NetworkCategory;
use ornis_module::{Owner, Values, configuration_of};
use ornis_notices::{Board, Cause};
use ornis_record::Actor;
use ornis_services::SystemFault;
use ornis_task::TaskError;
use serde_json::Value;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::Arc;
use support::{World, every_form, put, read};

/// A person wrote it: its comments and its order stay.
const HERE: &str =
    "# Ours.\nlanguage = \"es\"\n\n[installation]\nname = \"tejidos\" # the name\n\n[backup]\ndaily_kept = 5\n";
/// Those of NET-4.2, that of the root and that of the names.
const PORTS: [u64; 7] = [443, 8443, 9443, 10443, 7443, 80, 5353];

fn eva() -> Actor {
    Actor::Person {
        issuer: "https://identity.example".into(),
        subject: "eva".into(),
    }
}

/// The installation of `world`, whose configuration is in memory.
struct Opened {
    world: World,
    configuration: ornis_durable::SimulatedDisk,
    computer: SimulatedComputer,
    root: ornis_authority::Certificate,
}

impl Opened {
    /// One for this computer alone, whose configuration is `text`.
    fn new(test: &str, text: &str) -> Self {
        let world = every_form(test);
        let configuration = ornis_durable::SimulatedDisk::new();
        put(&configuration, "ornis.toml", text.as_bytes());
        let layout = world.installation.layout();
        let values = Values {
            listen_address: "127.0.0.1".into(),
            listen_port: 8443,
            public_url: "https://tejidos.local".into(),
            issuers: Vec::new(),
            roles: [("office".to_owned(), "viewer".to_owned())].into(),
            peers: [].into(),
            language: "es".into(),
        };
        for (module, _) in world.installation.modules() {
            let file = layout.configuration_file(Owner::Module(*module));
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
            let written = configuration_of(&world.installation, *module, &values).expect("bound");
            std::fs::write(file, written.expect("a configuration").whole()).expect("written");
        }
        std::fs::create_dir_all(layout.provider_settings().parent().expect("a folder")).expect("a folder");
        let opened = Self {
            world,
            configuration,
            computer: SimulatedComputer::default(),
            root: callers::root_of(&callers::installation()),
        };
        let settings = [("HOST", "127.0.0.1"), ("PORT", "8443")].map(|(name, value)| (name.into(), value.into()));
        opened.provider().configure(settings.into()).expect("written");
        opened.computer.told().address = Some(Ipv4Addr::LOCALHOST.into());
        opened
    }

    fn provider(&self) -> OfficeProvider {
        OfficeProvider::new(self.world.backups().doors.office)
    }

    /// The openings of a new start of `ornis`.
    fn openings(&self) -> Openings {
        Openings {
            doors: OpeningDoors {
                backups: self.world.backups().doors,
                issuing: callers::helper(&self.root),
                configuration: Arc::new(self.configuration.clone()),
                computer: Arc::new(self.computer.clone()),
            },
        }
    }

    fn open(&self) -> Result<(), NotOpened> {
        let engine = self.world.engine();
        self.openings().open(&engine, eva())
    }

    fn file(&self, module: Module) -> PathBuf {
        self.world
            .installation
            .layout()
            .configuration_file(Owner::Module(module))
    }

    /// Everything that says where something listens, and what else an opening changes.
    fn everything(&self) -> BTreeMap<String, String> {
        let modules = [Module::Accipiter, Module::Ceyx, Module::Nucifraga];
        let modules = modules.map(|module| {
            let text = std::fs::read_to_string(self.file(module)).expect("readable");
            (module.as_str().to_owned(), text)
        });
        let own = read(&self.configuration, "ornis.toml").expect("a file");
        let settings = self.provider().settings().expect("settings");
        let ports = self.world.computer().ports.clone();
        let is_expected = {
            let mut board = Board::read(&self.world.state).expect("read");
            let before = format!("{board:?}");
            board.solved(&Cause::NoDevice);
            before != format!("{board:?}")
        };
        let others = [
            ("ornis", String::from_utf8(own).expect("text")),
            ("provider", format!("{settings:?}")),
            ("ports", format!("{ports:?}")),
            ("expects a device", is_expected.to_string()),
            ("stopped", format!("{:?}", self.world.stopped())),
        ];
        let others = others.map(|(name, text)| (name.to_owned(), text));
        modules.into_iter().chain(others).collect()
    }

    /// `before` as an opening leaves it, whose configuration is then `text`.
    fn opened(before: &BTreeMap<String, String>, text: &str) -> BTreeMap<String, String> {
        let mut opened = before.clone();
        for (name, what) in &mut opened {
            *what = match name.as_str() {
                "ornis" => text.to_owned(),
                "ports" => format!("{PORTS:?}"),
                "expects a device" => true.to_string(),
                _ => what.replace("127.0.0.1", "0.0.0.0"),
            };
        }
        opened
    }

    /// The last entry of the record.
    fn recorded(&self) -> Value {
        let record = read(&self.world.state, "record.jsonl").expect("a record");
        let last = record.split(|byte| *byte == b'\n').rfind(|line| !line.is_empty());
        serde_json::from_slice(last.expect("an entry")).expect("JSON")
    }
}

/// `HERE` for other devices.
fn for_others() -> String {
    HERE.replace("# the name\n", "# the name\ndevices = \"other_devices\"\n")
}

#[test]
fn net_1_6_the_same_installation_opens_to_other_devices_with_the_firewall_first() {
    let installed = Opened::new("opening", HERE);
    let before = installed.everything();
    assert_eq!(installed.open(), Ok(()));
    assert_eq!(installed.everything(), Opened::opened(&before, &for_others()));
    let done = installed.world.done();
    let services = ["provider", "accipiter", "ceyx", "nucifraga"].map(|name| format!("ornis-{name}"));
    let stops = services.iter().rev().map(|name| format!("stop {name}"));
    let starts = services.iter().map(|name| format!("start {name}"));
    let firewall = ["open 7 ports".to_owned()].into_iter();
    assert_eq!(done, firewall.chain(stops).chain(starts).collect::<Vec<_>>());
    let recorded = installed.recorded();
    assert_eq!(recorded["action"], "exposure.changed");
    assert_eq!(recorded["target"]["old"], "this_computer");
    assert_eq!(recorded["target"]["new"], "other_devices");
    assert_eq!(recorded["target"]["outcome"], "done");
    assert_eq!(installed.open(), Err(NotOpened::Already));
}

#[test]
fn net_1_6_the_page_of_ceyx_says_until_when_and_a_pause_goes_on() {
    let installed = Opened::new("opening-page", HERE);
    assert_eq!(installed.open(), Ok(()));
    let shown = installed.world.page.history();
    assert!(
        matches!(shown[..], [Some(ornis::pause::Shown::Maintenance { .. }), None]),
        "{shown:?}"
    );
    let installed = Opened::new("opening-paused", HERE);
    let engine = installed.world.engine();
    let pauses = ornis::pause::Pauses {
        doors: installed.world.backups().doors,
    };
    assert_eq!(pauses.pause(&engine, &pauses, eva()), Ok(true));
    let stopped = installed.world.stopped();
    assert_eq!(installed.open(), Ok(()));
    assert_eq!(installed.world.stopped(), stopped, "only an administrator ends it");
    assert!(pauses.since().expect("read").is_some());
}

#[test]
fn net_1_6_case_7b_and_ins_5_2_each_check_that_fails_gives_its_code_and_leaves_everything_as_it_was() {
    type Breaks = fn(&Opened);
    let breaks: [(&str, Breaks); 3] = [
        ("ORN_INS_NETWORK_PUBLIC", |installed| {
            installed.computer.told().category = Some(NetworkCategory::Public)
        }),
        ("ORN_INS_NAME_UNRESOLVED", |installed| {
            installed.computer.told().address = None
        }),
        ("ORN_INS_FIREWALL_REFUSES", |installed| {
            installed.world.computer().refuses_devices = true
        }),
    ];
    for (code, breaks) in breaks {
        let installed = Opened::new("opening-refused", HERE);
        let before = installed.everything();
        breaks(&installed);
        let refused = installed.open().expect_err("refused");
        let codes = refused.failures().into_iter().map(|failure| match failure {
            ornis_task::Failure::Error(error) => error.code().expect("a code").to_owned(),
            other => format!("{other:?}"),
        });
        let codes: Vec<String> = codes.collect();
        assert!(
            !codes.is_empty() && codes.iter().all(|found| found == code),
            "{codes:?}"
        );
        assert_eq!(installed.everything(), before, "{code}");
        assert!(!installed.world.done().iter().any(|done| done.starts_with("stop")));
    }
}

#[test]
fn net_1_6_under_a_domain_only_what_is_installed_needs_a_name_that_leads_here() {
    let text = format!("{HERE}[address]\nkind = \"domain\"\ndomain = \"bi.example.com\"\n");
    let installed = Opened::new("opening-domain", &text);
    let here = IpAddr::from([192, 168, 1, 7]);
    installed.computer.told().address = Some(here);
    let unresolved = installed.openings().doors.found().expect("read").unresolved;
    assert!(
        unresolved.contains(&"admin.bi.example.com".to_owned()),
        "{unresolved:?}"
    );
    installed.computer.told().own = Some(here);
    let before = installed.everything();
    assert_eq!(installed.open(), Ok(()));
    let expected = text.replace("# the name\n", "# the name\ndevices = \"other_devices\"\n");
    let mut opened = Opened::opened(&before, &expected);
    // Without a local authority there is neither a root to serve nor a name to publish.
    opened.insert("ports".to_owned(), format!("{:?}", &PORTS[..5]));
    assert_eq!(installed.everything(), opened);
}

#[test]
fn net_1_6_without_an_address_or_a_configuration_nothing_is_opened() {
    for text in ["language = \"es\"\n", "[installation]\nname = 5\n"] {
        let installed = Opened::new("opening-unnamed", text);
        let before = installed.everything();
        let refused = installed.open();
        assert!(refused.is_err() && refused != Err(NotOpened::Already), "{refused:?}");
        assert_eq!(installed.everything(), before);
    }
}

/// What breaks one call, and its name.
type Break = (&'static str, fn(&Opened, usize));

const BREAKS: [Break; 9] = [
    ("cut nothing", |installed, call| {
        installed.world.state.fault_at(call, Fault::CutAfter(0))
    }),
    ("cut part", |installed, call| {
        installed.world.state.fault_at(call, Fault::CutAfter(10))
    }),
    ("cut whole", |installed, call| {
        installed.world.state.fault_at(call, Fault::CutAfter(usize::MAX))
    }),
    ("fail", |installed, call| {
        installed.world.state.fault_at(call, Fault::Fail)
    }),
    ("configuration cut", |installed, call| {
        installed.configuration.fault_at(call, Fault::CutAfter(10))
    }),
    ("configuration full", |installed, call| {
        installed.configuration.fault_at(call, Fault::FillAfter(10))
    }),
    ("service fails", |installed, call| {
        installed.world.power.fault_at(call, SystemFault::Fail)
    }),
    ("cut before", |installed, call| {
        installed.world.power.fault_at(call, SystemFault::CutBefore)
    }),
    ("cut after", |installed, call| {
        installed.world.power.fault_at(call, SystemFault::CutAfter)
    }),
];

/// Break each call in turn with the break `name`.
fn break_every_call((name, breaks): Break) {
    let folder = format!("opening-{}", name.replace(' ', "-"));
    let mut seen = [0, 0];
    for call in 0.. {
        let installed = Opened::new(&folder, HERE);
        let before = installed.everything();
        breaks(&installed, call);
        let done = installed.open();
        // The computer works again, and `ornis` starts.
        installed.world.power.start_again();
        installed.world.state.start_again();
        installed.world.state.make_room();
        installed.configuration.start_again();
        installed.configuration.make_room();
        let engine = installed.world.engine();
        installed.openings().settle(&engine).expect("settled");
        let context = format!("{name}, call {call}: {done:?}");
        for file in ["hold.json", "task.json"] {
            assert!(read(&installed.world.state, file).is_none(), "{context}: {file}");
        }
        let after = installed.everything();
        let is_open = after["ports"] != "[]";
        seen[usize::from(is_open)] += 1;
        let expected = if is_open {
            Opened::opened(&before, &for_others())
        } else {
            before
        };
        assert_eq!(after, expected, "{context}");
        // Nobody is told that it is open when it is not, nor the opposite.
        assert!(done != Ok(()) || is_open, "{context}");
        assert!(
            !matches!(done, Err(NotOpened::Task(TaskError::Undone(_)))) || !is_open,
            "{context}"
        );
        // Past the last call nothing breaks any more.
        if done == Ok(()) && call > 60 {
            break;
        }
    }
    assert!(seen.iter().all(|count| *count > 0), "{name} {seen:?}");
}

#[test]
fn arc_2_3_and_arc_4_4_an_opening_broken_anywhere_is_done_or_undone() {
    std::thread::scope(|scope| {
        for of_one in BREAKS {
            scope.spawn(move || break_every_call(of_one));
        }
    });
}
