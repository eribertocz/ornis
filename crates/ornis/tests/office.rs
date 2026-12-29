//! The office door as `ornis` uses it: the calls to the updater (ARC-1.3, ARC-1.4), the services that do
//! not answer (PRC-2.6), their memory (PRC-6.1) and the configurations (DLV-6.6).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;
mod support;

use ornis::memory_watch::MemoryWatch;
use ornis::office::{Office, OfficeError, is_unsettled};
use ornis::service_watch::{DownCause, ServiceWatch, Services};
use ornis::updater_call::{Action, Operation, Outcome, Secret, UpdaterError, Usage, ask, follow};
use ornis_catalog::{Catalogs, Language};
use ornis_clock::{Clock, FixedClock, ManualClock, Zone};
use ornis_findings::Module;
use ornis_local_call::{CallError, Caller, Pieces, Receiver, simulated_line};
use ornis_module::{BindingError, Installation, Layout, NotMerged, Owner, ServiceName, Values, folders_of};
use ornis_notices::{Board, Cause, Severity};
use ornis_random::TaskIdentifier;
use ornis_release_sheet::SheetReader;
use ornis_services::{Phase, ServiceManager, SimulatedServices, Status};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::{Program, folders, notices};

const SERVICE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service-1-1.json");
const REQUEST: &str = include_str!("../../ornis-updater/contract/request-1.schema.json");
const ANSWERS: &str = include_str!("../../ornis-updater/contract/examples/answer-1.json");
const ACCIPITER: Owner = Owner::Module(Module::Accipiter);

fn task() -> TaskIdentifier {
    TaskIdentifier::parse("000102030405060708090a0b0c0d0e0f").expect("an identifier")
}

/// An updater that keeps what it is asked and gives always the same answer.
struct Heard {
    messages: Mutex<Vec<Value>>,
    answer: Result<Vec<u8>, CallError>,
}

impl Heard {
    fn new(answer: Result<&str, CallError>) -> Arc<Self> {
        Arc::new(Self {
            messages: Mutex::default(),
            answer: answer.map(|answer| answer.as_bytes().to_vec()),
        })
    }

    fn messages(&self) -> Vec<Value> {
        self.messages.lock().expect("no panic").clone()
    }
}

impl Caller for Heard {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let message = serde_json::from_slice(message).expect("JSON");
        self.messages.lock().expect("no panic").push(message);
        self.answer.clone()
    }

    fn call_with(&self, message: &[u8], _: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        self.call(message)
    }
}

const DONE: &str = r#"{"version":1,"outcome":"done","reason":null,"code":null,"address":null,"certificate":null,"refused_by_others":null}"#;

#[test]
fn arc_1_3_every_call_of_ornis_is_of_the_schema_of_the_updater() {
    let schema: Value = serde_json::from_str(REQUEST).expect("JSON");
    let updater = Heard::new(Ok(DONE));
    let text = String::from;
    let secret = |secret| Operation::WriteSecret {
        module: text("accipiter"),
        secret,
    };
    let service = |action| Operation::Service {
        service: text("ornis-ceyx"),
        action,
    };
    for operation in [
        Operation::RestoreRow {
            signer: "0".repeat(64),
            signature: "0".repeat(128),
            fingerprint: "0".repeat(64),
        },
        Operation::Uninstall {},
        service(Action::Start),
        service(Action::Stop),
        service(Action::Restart),
        service(Action::Reload),
        secret(Secret::Generated { key: text("a.b") }),
        secret(Secret::Leaf { again: true }),
        Operation::PrepareAddress {
            installation: text("tejidos"),
            root: None,
            ranges: vec![text("100.64.0.0/10")],
            ports: vec![443],
            exposed: false,
        },
        secret(Secret::Client {
            issuer: text("bundled"),
            value: text("x"),
        }),
        secret(Secret::Certificate {
            address: text("ornis.example.com"),
            certificate: text("x"),
            key: text("y"),
        }),
        secret(Secret::PreviousCertificate {
            address: text("ornis.example.com"),
            loaded: "0".repeat(64),
        }),
        secret(Secret::SameCertificate {
            address: text("ornis.example.com"),
        }),
        secret(Secret::Request {
            address: text("ornis.example.com"),
        }),
        secret(Secret::Issued {
            address: text("ornis.example.com"),
            certificate: text("x"),
        }),
        secret(Secret::InPlace {
            address: text("ornis.example.com"),
        }),
        Operation::AllowFolder {
            folder: text("/mnt"),
            usage: Usage::Backups,
        },
        Operation::AllowFolder {
            folder: text("/mnt"),
            usage: Usage::Seals,
        },
        Operation::OpenForOrnis {
            services: vec![text("ceyx")],
        },
        Operation::OpenForOrnis { services: Vec::new() },
    ] {
        assert_eq!(ask(updater.as_ref(), task(), &operation), Ok(()));
        // What it holds is never shown (PRI-6).
        assert!(!format!("{operation:?}").contains("bundled"));
    }
    for message in updater.messages() {
        assert!(schema::is_valid(&schema, &message), "{message}");
        assert_eq!(message["task"], task().to_string());
    }
}

#[test]
fn arc_1_3_every_answer_of_the_updater_is_read_and_no_other() {
    let answers: Vec<Value> = serde_json::from_str(ANSWERS).expect("JSON");
    let ask_for = |answer: &str| ask(Heard::new(Ok(answer)).as_ref(), task(), &Operation::Uninstall {});
    assert_eq!(ask_for(&answers[0].to_string()), Ok(()));
    let refused = ask_for(&answers[1].to_string()).expect_err("refused");
    let UpdaterError::Refused(refused) = refused else {
        unreachable!("{refused:?}")
    };
    assert_eq!(
        (refused.outcome, refused.code.as_deref()),
        (Outcome::Refused, Some("ORN_PRC_FOLDER_REFUSED"))
    );
    for wrong in [
        "",
        "{}",
        &DONE.replace(":1", ":2"),
        &DONE.replace("done", "well"),
        &DONE.replace("null}", "null,\"x\":1}"),
    ] {
        assert_eq!(ask_for(wrong), Err(UpdaterError::Answer), "{wrong}");
    }
}

#[test]
fn arc_1_4_case_9b_another_program_in_place_of_the_updater_is_a_severe_notice() {
    let (caller, mut receiver) = simulated_line(("ornis", "root"), ("another", "ornis"));
    let asked = ask(&caller, task(), &Operation::Uninstall {});
    assert_eq!(asked, Err(UpdaterError::Call(CallError::Taken)));
    drop(caller);
    assert_eq!(
        receiver.serve_next(&mut |_| unreachable!("nothing was sent")),
        Err(CallError::Absent)
    );
    let now = FixedClock::at_unix_seconds(1_800_000_000).now();
    let mut board = Board::default();
    follow(&mut board, &asked, now);
    let mut expected = Board::default();
    expected.found(Cause::LocalCallTaken, now);
    assert_eq!(board, expected);
    assert_eq!(Cause::LocalCallTaken.severity(), Severity::Severe);
    // A call without an answer says nothing; the updater itself again solves it.
    follow(&mut board, &Err(UpdaterError::Call(CallError::Absent)), now);
    assert_eq!(board, expected);
    follow(&mut board, &Ok(()), now);
    assert_eq!(board, Board::default());
}

/// Two invented services in a folder of the tests, and their manager in memory.
struct World {
    root: PathBuf,
    installation: Installation,
    manager: SimulatedServices,
    clock: ManualClock,
}

impl World {
    fn new(test: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("office-{test}"));
        let _earlier = std::fs::remove_dir_all(&root);
        let layout = Layout::linux(&root);
        let reader = SheetReader::new().expect("a schema");
        let sheet = |module: &str| {
            reader
                .read(SERVICE.replace("accipiter", module).as_bytes())
                .expect("a sheet")
        };
        let installation = Installation::new(layout.clone(), vec![sheet("accipiter"), sheet("ceyx")], 1);
        for folder in folders_of(&installation) {
            std::fs::create_dir_all(folder.path).expect("a folder");
        }
        std::fs::create_dir_all(layout.current().join("services")).expect("a folder");
        for service in installation.services() {
            let hosted = serde_json::to_vec(&service.hosted).expect("JSON");
            std::fs::write(layout.hosted(&service.name), hosted).expect("written");
        }
        let manager = SimulatedServices::default();
        manager.install(&installation.services()).expect("installed");
        Self {
            root,
            installation,
            manager,
            clock: ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now()),
        }
    }

    fn services(&self) -> Services {
        Services {
            layout: Layout::linux(&self.root),
            manager: Arc::new(self.manager.clone()),
        }
    }

    fn office(&self, updater: Arc<dyn Caller>) -> Office {
        Office {
            services: self.services(),
            updater,
        }
    }

    fn becomes(&self, owner: Owner, phase: Phase, exit: Option<i32>) {
        self.manager.becomes(&owner.service(), Status { phase, exit });
    }

    /// Let the host of `owner` say that its service is ready.
    fn is_ready(&self, owner: Owner) {
        let services = self.installation.services();
        let service = services
            .iter()
            .find(|service| service.name == owner.service())
            .expect("a service");
        std::fs::write(service.hosted.ready_mark(), "1").expect("written");
    }
}

#[test]
fn prc_2_6_case_3b_a_service_that_does_not_answer_in_2_minutes_is_down_and_no_other() {
    let world = World::new("down");
    let (mut watch, services, clock) = (ServiceWatch::default(), world.services(), world.clock.clone());
    let mut look = |after: u64| {
        clock.advance(Duration::from_secs(after));
        let new = watch.look(&services, &clock, &clock);
        let down: Vec<_> = watch
            .down()
            .iter()
            .map(|down| (down.module.clone(), down.cause.clone()))
            .collect();
        (new.len(), down)
    };
    let silent = ("accipiter".to_owned(), DownCause::Silent);
    // Nobody started them, or they are held.
    assert_eq!(look(600), (0, vec![]));
    world.becomes(ACCIPITER, Phase::Running, None);
    world.becomes(Owner::Module(Module::Ceyx), Phase::Running, None);
    world.is_ready(Owner::Module(Module::Ceyx));
    assert_eq!(look(0), (0, vec![]));
    assert_eq!(look(119), (0, vec![]));
    // Told once, and seen while it lasts.
    assert_eq!(look(1), (1, vec![silent.clone()]));
    assert_eq!(look(60), (0, vec![silent]));
    world.is_ready(ACCIPITER);
    assert_eq!(look(60), (0, vec![]));
    // Its manager no longer restarts it: at once, with what its sheet says of the code.
    world.becomes(ACCIPITER, Phase::Failed, Some(2));
    let ended = DownCause::Ended {
        code: 2,
        meaning: "Start-up failed".into(),
    };
    assert_eq!(look(0), (1, vec![("accipiter".into(), ended)]));
    for exit in [Some(99), Some(-1), Some(0), None] {
        world.becomes(ACCIPITER, Phase::Failed, exit);
        assert_eq!(look(0).1, [("accipiter".to_owned(), DownCause::Unknown)], "{exit:?}");
    }
}

/// IDP-4.7: the provider has 3 minutes, `ornis` brings it back meanwhile, and a clock that went back is said.
#[test]
fn idp_4_7_case_5r_the_provider_has_three_minutes_and_the_clock_is_a_cause() {
    let world = World::new("provider");
    let provider = Owner::Provider;
    let installation = Installation::new(Layout::linux(&world.root), Vec::new(), 1).with_provider(Some(true));
    let services = installation.services();
    let service = services.iter().find(|service| service.name == provider.service());
    let service = service.expect("the provider");
    world.manager.install(&services).expect("installed");
    let file = Layout::linux(&world.root).hosted(&service.name);
    std::fs::write(file, serde_json::to_vec(&service.hosted).expect("JSON")).expect("written");
    let (mut watch, clock) = (ServiceWatch::default(), world.clock.clone());
    let mut look = |after: u64, phase, is_behind| {
        clock.advance(Duration::from_secs(after));
        world.becomes(provider, phase, Some(1));
        watch.clock_is_behind(is_behind);
        let new = watch.look(&world.services(), &clock, &clock);
        let cause = new.first().map(|down| (down.module.clone(), down.cause.clone()));
        (cause, watch.is_provider_starting())
    };
    // One that is off is no service of this installation.
    assert_eq!(look(0, Phase::Failed, false), (None, false));
    let settings = &service.hosted.settings.as_ref().expect("settings").file;
    std::fs::create_dir_all(settings.parent().expect("a folder")).expect("made");
    std::fs::write(settings, "{}").expect("written");
    assert_eq!(look(1000, Phase::Failed, false), (None, true));
    assert_eq!(look(179, Phase::Starting, true), (None, true));
    let clock = ("provider".to_owned(), DownCause::Clock);
    assert_eq!(look(1, Phase::Failed, true), (Some(clock), false));
    assert_eq!(look(60, Phase::Stopped, true), (None, false));
    assert_eq!(look(60, Phase::Failed, false), (None, true));
    let unknown = ("provider".to_owned(), DownCause::Unknown);
    assert_eq!(look(180, Phase::Failed, false), (Some(unknown), false));
}

#[test]
fn prc_2_6_the_text_says_the_service_since_when_the_cause_and_the_way_out() {
    let world = World::new("text");
    world.becomes(ACCIPITER, Phase::Failed, Some(2));
    let mut watch = ServiceWatch::default();
    let down = watch.look(&world.services(), &world.clock, &world.clock);
    let (catalogs, zone) = (
        Catalogs::read().expect("the catalogs"),
        Zone::named("America/Bogota").expect("a zone"),
    );
    let line = |language: &str| {
        let catalog = catalogs
            .of(Language::of_code(language).expect("a language"))
            .expect("a catalog");
        catalog.render_error(&down[0].message(catalog, &zone)).line()
    };
    assert_eq!(
        line("en"),
        "Accipiter has not answered since 2027-01-15 03:00 (America/Bogota). It ended with the code 2: \"Start-up failed\". \
         Start it again. If it still does not answer, create the diagnostic report and send it to whoever helps you. \
         [ORN_PRC_SERVICE_DOWN]"
    );
    assert!(line("es").starts_with(
        "Accipiter no responde desde 2027-01-15 03:00 (America/Bogota). Terminó con el código 2: «Start-up failed»."
    ));
}

#[test]
fn prc_6_1_a_service_over_90_percent_of_its_limit_for_5_minutes_has_a_notice() {
    let world = World::new("memory");
    let services = world.services();
    let services_of_it = world.installation.services();
    let accipiter = services_of_it
        .iter()
        .find(|service| service.name == ACCIPITER.service());
    let limit = accipiter
        .and_then(|service| service.hosted.memory_bytes)
        .expect("a limit");
    let (mut watch, mut board) = (MemoryWatch::default(), Board::default());
    let mut look = |used: u64, after: u64| {
        world.manager.uses(&ACCIPITER.service(), used);
        world.clock.advance(Duration::from_secs(after));
        watch.look(&services, &mut board, &world.clock, &world.clock);
        board != Board::default()
    };
    let near = limit / 10 * 9 + 10;
    assert!(!look(near, 0));
    assert!(!look(near, 299));
    // Under the mark for a moment: the 5 minutes begin again.
    assert!(!look(limit / 2, 0));
    assert!(!look(near, 0));
    assert!(!look(limit, 299));
    assert!(look(near, 1));
    assert!(!look(limit / 10 * 9, 60));
}

fn values() -> Values {
    Values {
        listen_address: "127.0.0.1".into(),
        listen_port: 8443,
        public_url: "https://accipiter.example.local".into(),
        issuers: Vec::new(),
        roles: [("office".to_owned(), "viewer".to_owned())].into(),
        peers: [].into(),
        language: "es".into(),
    }
}

#[test]
fn dlv_6_6_and_prc_5_9_the_configuration_of_a_module_is_written_whole_for_it_alone() {
    let world = World::new("configure");
    let office = world.office(Heard::new(Ok(DONE)));
    let file = office.layout().configuration_file(ACCIPITER);
    // What an earlier try left does not stop it, and it is replaced when it is written again.
    std::fs::write(file.with_extension("new"), "half").expect("written");
    for _ in 0..2 {
        assert_eq!(
            office.configure(&world.installation, Module::Accipiter, &values()),
            Ok(())
        );
    }
    let written = std::fs::read_to_string(&file).expect("readable");
    assert!(written.contains("port = 8443"), "{written}");
    assert!(!file.with_extension("new").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Its group is that of the module.
        assert_eq!(file.metadata().expect("readable").permissions().mode() & 0o777, 0o640);
    }
    let mut wrong = values();
    wrong.roles.insert("office".into(), "owner".into());
    let refused = office.configure(&world.installation, Module::Accipiter, &wrong);
    assert_eq!(refused, Err(OfficeError::Binding(BindingError::Role("owner".into()))));
    assert_eq!(std::fs::read_to_string(&file).expect("readable"), written);
}

/// An installation whose Ceyx has the folder of its configuration as one of its places (DLV-9.6), and its file.
fn shared(world: &World) -> (Installation, PathBuf) {
    let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", "ceyx")).expect("JSON");
    sheet["state"][0] =
        serde_json::json!({ "name": "project", "role": "durable", "configuration_key": null, "places": ["directory"] });
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    let sheet = SheetReader::new().expect("a schema").read(&bytes).expect("a sheet");
    let layout = Layout::linux(&world.root);
    let file = layout.configuration_file(Owner::Module(Module::Ceyx));
    (Installation::new(layout, vec![sheet], 1), file)
}

/// Case 15p, on the disk: what the bytes are is tried in `crates/ornis-module/tests/shared.rs`.
#[test]
fn dlv_6_11_case_15p_and_case_15s_only_the_keys_of_ornis_change_and_only_while_the_module_is_stopped() {
    let world = World::new("shared");
    let office = world.office(Heard::new(Ok(DONE)));
    let (installation, file) = shared(&world);
    let configure = |port| {
        let values = Values {
            listen_port: port,
            ..values()
        };
        office.configure(&installation, Module::Ceyx, &values)
    };
    // The first time there is no file yet.
    assert_eq!(configure(8443), Ok(()));
    let own = std::fs::read_to_string(&file).expect("readable");
    let text = format!("# Of the module.\nname = 'office'  # its own\n{own}\n[mine]\nx = 1");
    std::fs::write(&file, &text).expect("written");
    let read = || std::fs::read_to_string(&file).expect("readable");
    let written_at = || file.metadata().and_then(|file| file.modified()).expect("readable");
    let before = written_at();
    assert_eq!(configure(8443), Ok(()));
    assert_eq!((read(), written_at()), (text.clone(), before), "not even written again");
    assert_eq!(configure(9443), Ok(()));
    assert_eq!(read(), text.replacen("8443", "9443", 1));
    let folder = std::fs::read_dir(file.parent().expect("a folder")).expect("readable");
    assert_eq!(folder.count(), 1, "nothing is left beside it");
    // Never while the module, or a command of it, may write there.
    for service in [
        Owner::Module(Module::Ceyx).service(),
        Owner::Module(Module::Ceyx).command("backup"),
    ] {
        world.manager.install(&installation.services()).expect("installed");
        let becomes = |phase, exit| world.manager.becomes(&service, Status { phase, exit });
        for phase in [Phase::Running, Phase::Starting] {
            becomes(phase, None);
            assert_eq!(configure(7443), Err(OfficeError::Running), "{service} {phase:?}");
        }
        // It failed, and the system is about to start it again by itself.
        becomes(Phase::Failed, Some(1));
        world.manager.starts_again(std::slice::from_ref(&service));
        assert_eq!(configure(7443), Err(OfficeError::Running), "{service} starts again");
        world.manager.starts_again(&[]);
        assert_eq!(configure(9443), Ok(()), "{service} does not");
        becomes(Phase::Stopped, None);
    }
    assert_eq!(read(), text.replacen("8443", "9443", 1));
}

/// Case 15q.
#[test]
fn dlv_6_11_case_15q_no_link_is_followed_and_what_cannot_be_read_stays_as_it_is() {
    let world = World::new("hostile");
    let office = world.office(Heard::new(Ok(DONE)));
    let (installation, file) = shared(&world);
    let configure = || office.configure(&installation, Module::Ceyx, &values());
    for (content, expected) in [
        (&b"port ="[..], Some(NotMerged::NotToml)),
        (b"a = \"\xff\"", Some(NotMerged::NotToml)),
        (&[b'#'; 2 << 20], None),
    ] {
        std::fs::write(&file, content).expect("written");
        let refused = configure();
        let is_expected = match expected {
            Some(expected) => refused == Err(OfficeError::Shared(expected)),
            None => matches!(refused, Err(OfficeError::System(_))),
        };
        assert!(is_expected, "{refused:?}");
        assert_eq!(std::fs::read(&file).expect("readable"), content);
    }
    std::fs::remove_file(&file).expect("removed");
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let system = world.root.join("a file of the system");
        std::fs::write(&system, "x = 1\n").expect("written");
        let is_untouched = || std::fs::read_to_string(&system).expect("readable") == "x = 1\n";
        symlink(&system, &file).expect("a link");
        assert!(matches!(configure(), Err(OfficeError::System(_))));
        assert!(is_untouched() && file.is_symlink(), "neither followed nor changed");
        std::fs::remove_file(&file).expect("removed");
        // One in the place of the unfinished copy goes, and what it leads to stays.
        let beside = file.with_file_name(".new-ceyx.toml");
        symlink(&system, &beside).expect("a link");
        assert_eq!(configure(), Ok(()));
        assert!(is_untouched() && !file.is_symlink() && !beside.is_symlink());
        // The folder itself.
        let folder = file.parent().expect("a folder");
        std::fs::remove_dir_all(folder).expect("removed");
        symlink(&world.root, folder).expect("a link");
        assert!(matches!(configure(), Err(OfficeError::System(_))));
        assert!(!world.root.join("ceyx.toml").exists());
    }
}

/// The part of case 15q about a key that the module changed.
#[test]
fn dlv_6_11_case_15q_a_key_that_the_module_changed_has_its_value_again() {
    let world = World::new("changed");
    let office = world.office(Heard::new(Ok(DONE)));
    let (installation, file) = shared(&world);
    let configure = || office.configure(&installation, Module::Ceyx, &values());
    configure().expect("written");
    let right = std::fs::read_to_string(&file).expect("readable");
    std::fs::write(&file, right.replacen("8443", "1", 1)).expect("written");
    assert_eq!(configure(), Ok(()));
    assert_eq!(std::fs::read_to_string(&file).expect("readable"), right);
}

#[test]
fn prc_2_5_on_linux_the_updater_starts_a_service_and_on_windows_ornis_does() {
    let world = World::new("act");
    let updater = Heard::new(Ok(DONE));
    let mut office = world.office(updater.clone());
    let service = ACCIPITER.service();
    office.act(task(), &service, Action::Restart).expect("asked");
    assert_eq!(updater.messages()[0]["operation"]["service"], "ornis-accipiter");
    assert_eq!(world.manager.status(&service).expect("known").phase, Phase::Stopped);
    office.services.layout = Layout::windows(&world.root, &world.root);
    office.act(task(), &service, Action::Restart).expect("done");
    assert_eq!(updater.messages().len(), 1);
    assert_eq!(world.manager.status(&service).expect("known").phase, Phase::Running);
    let unknown = ServiceName::try_from("ornis-x".to_owned()).expect("a name");
    assert!(office.act(task(), &unknown, Action::Start).is_err());
}

#[test]
fn prc_5_5_case_3e_and_prc_2_6_the_program_tells_what_is_wrong_and_goes_on() {
    let world = World::new("told");
    let office = world.office(Heard::new(Ok(DONE)));
    assert!(!is_unsettled(office.layout()));
    std::fs::write(office.layout().updater().join("journal.json"), "").expect("written");
    assert!(is_unsettled(office.layout()));
    world.becomes(ACCIPITER, Phase::Failed, Some(2));
    let folders = folders("office", Some(""));
    let mut program = Program::new();
    program.office = Some(office);
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().start_paused(true).build().expect("a runtime");
    let (code, shown) = runtime.block_on(async {
        let stop = tokio::time::sleep(Duration::from_secs(150));
        program.run(&folders, "es", stop).await
    });
    assert_eq!(code, 0, "{shown}");
    assert_eq!(shown.lines().count(), 2, "each once: {shown}");
    // The lines of the log are always in English.
    let messages = program.messages();
    let has = |start: &str| messages.iter().any(|message| message.starts_with(start));
    assert!(
        has("The task ornis-updater could not be undone completely."),
        "{messages:?}"
    );
    assert!(has("Accipiter has not answered since 2027-01-15"), "{messages:?}");
    assert_eq!(notices(&folders), [Cause::OutsideCopy]); // nobody chose one yet (BKP-4.4)
}
