//! What a person wrote in the configuration of the computer of a console, and what the updater left of its services.

use super::restores::rotating::backups::put;
use super::restores::{ISSUER, Running, World};
use super::signing::Provider;
use ornis::console::{Bundled, Entrance, OfCompany};
use ornis::identity::CompanyAdministrators;
use ornis_access::Mapping;
use ornis_configuration::{Configuration, Devices, with_devices};
use ornis_durable::{Disk, FileName, SimulatedDisk};
use serde_json::json;
use std::sync::Arc;

/// Say in the configuration that other devices open `ornis` too.
pub fn open_to_others(world: &World) {
    let file = FileName::new("ornis.toml").expect("a name");
    let before = world.configuration.read(&file).expect("read").expect("there");
    let after = with_devices(&before, Some(Devices::OtherDevices));
    put(&world.configuration, "ornis.toml", &after.expect("valid"));
}

/// Add `text` at the end of the configuration.
fn configure(world: &World, text: &str) {
    let file = FileName::new("ornis.toml").expect("a name");
    let mut content = world.configuration.read(&file).expect("read").expect("there");
    content.extend_from_slice(text.as_bytes());
    put(&world.configuration, "ornis.toml", &content);
}

/// Name a mail server in the configuration.
pub fn send_mail(world: &World) {
    configure(
        world,
        "\n[mail]\nserver = \"mail.example.com\"\nsender = \"ornis@example.com\"\n",
    );
}

/// Give the installation an own domain, whose certificate every device trusts.
pub fn with_domain(world: &World) {
    configure(
        world,
        "\n[address]\nkind = \"domain\"\ndomain = \"ornis.example.com\"\n",
    );
}

/// The provider of a company, whose administrators are the group `admins`.
pub const COMPANY: &str = "https://login.example.com";
const CLIENT: &str = "the-console";

/// Name the provider of a company in the configuration.
pub fn of_a_company(world: &World) {
    let identity = format!("\n[identity]\nissuer = \"{COMPANY}\"\nconsole_client = \"{CLIENT}\"\n");
    configure(world, &identity);
}

/// Who signs persons in to the console at `origin`, by the configuration of `world`, and the provider where they do it.
pub fn entrance_of(world: &World, running: &Running, origin: &str) -> (Box<dyn Entrance>, Provider) {
    let clock = Arc::new(world.rotating.computer.clock.clone());
    let configuration = Configuration::of_folder(&world.configuration).expect("a configuration");
    if configuration.identity.issuer.is_none() {
        let provider = Provider::new(ISSUER, ornis_identity::CONSOLE_CLIENT, clock.clone());
        let entrance = Bundled::new(running.people(), Arc::new(provider.clone()), origin, clock);
        return (Box::new(entrance), provider);
    }
    let provider = Provider::new(COMPANY, CLIENT, clock.clone());
    provider.known().claims = [("groups".to_owned(), json!(["admins"]))].into();
    let administrators = CompanyAdministrators::open(Arc::new(SimulatedDisk::new())).expect("opened");
    let way = || Arc::new(provider.clone());
    let entrance = OfCompany::new(
        ((way(), way()), COMPANY.to_owned()),
        (CLIENT.to_owned(), origin),
        (Mapping::new("admins".to_owned()), administrators),
        (clock.clone(), clock),
    );
    (Box::new(entrance), provider)
}

/// Whether the configuration of `world` names a mail server.
pub fn has_mail(world: &World) -> bool {
    let configuration = Configuration::of_folder(&world.configuration).expect("a configuration");
    configuration.mail.server.is_some()
}

/// Write what the updater leaves of each service, and that every one is ready.
pub fn host_services(world: &World) {
    let computer = &world.rotating.computer;
    for service in computer.installation.services() {
        let file = computer.installation.layout().hosted(&service.name);
        let made = std::fs::create_dir_all(file.parent().expect("a folder"));
        let hosted = serde_json::to_vec(&service.hosted).expect("JSON");
        made.and_then(|()| std::fs::write(file, hosted)).expect("written");
        if let Some(settings) = &service.hosted.settings {
            let made = std::fs::create_dir_all(settings.file.parent().expect("a folder"));
            let written = br#"{"version":1,"settings":{}}"#;
            made.and_then(|()| std::fs::write(&settings.file, written))
                .expect("written");
        }
        let mark = service.hosted.ready_mark();
        let made = std::fs::create_dir_all(mark.parent().expect("a folder"));
        made.and_then(|()| std::fs::write(mark, b"")).expect("written");
    }
}
