//! Every service of an installation, from the sheets of its row (PRC-1.1, PRC-2.4).

use crate::layout::{Layout, System};
use crate::memory::{memory_limits, most_processes};
use crate::name::{Owner, ServiceName};
use crate::service::{Hosted, NewCertificate};
use ornis_durable::{SERVICE_LOG_LIMIT, Version as DocumentVersion};
use ornis_findings::{Deliverer, Module};
use ornis_release_sheet::{Argument, Arguments, Placeholder, ReleaseSheet, TlsReload};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// The room of the logs of one command, taken from that of the service of its module, so that both
/// together stay under the limit of PRC-8.1.
const COMMAND_LOG_BYTES: u64 = 5_000_000;
/// The clean stop of what has no `stop_seconds`: a tool, and `ornis` itself.
const STOP_SECONDS: u16 = 30;

/// How the module of `sheet` takes a new certificate on `system`, which may have no signal for it (DLV-6.6).
fn new_certificate(sheet: &ReleaseSheet, system: System) -> Option<NewCertificate> {
    match sheet.configuration()?.bindings.tls_reload {
        TlsReload::Signal if system == System::Linux => Some(NewCertificate::Signal),
        TlsReload::Signal | TlsReload::Restart => Some(NewCertificate::Restart),
        TlsReload::None => None,
    }
}

/// What a service is in the installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The updater, with the rights of the system.
    Updater,
    /// `ornis`.
    Ornis,
    /// The issuing helper.
    IssuingHelper,
    /// The service of a module, or of a tool with `commands.serve`: it starts with the computer.
    Module,
    /// One command of a module, run on demand.
    Command,
}

/// One service, as the service manager has to know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    /// Its name.
    pub name: ServiceName,
    /// What it is.
    pub role: Role,
    /// Whose service it is.
    pub owner: Owner,
    /// What the service host runs; for the updater, which nothing hosts, its own program.
    pub hosted: Hosted,
    /// The folders that it may write: nothing else.
    pub writes: Vec<PathBuf>,
    /// The groups, besides its own, whose folders it may read or write (Linux).
    pub groups: Vec<String>,
    /// Whether another account reads one of its places: that of another module (DLV-6.8), or that of `ornis` the
    /// configuration that both write (DLV-6.11).
    pub is_read: bool,
    /// Whether it listens on a port that Linux keeps for the system, below 1024: Ceyx on 443 (NET-4.2), and
    /// `ornis` on 80 (NET-4.5).
    pub has_low_port: bool,
    /// How many seconds a command may take; `None` for one without a limit.
    pub longest_seconds: Option<u16>,
}

/// The modules of one row in one computer.
#[derive(Clone, Debug)]
pub struct Installation {
    layout: Layout,
    modules: Vec<(Module, ReleaseSheet)>,
    computer_bytes: u64,
    /// Whether the bundled provider is on; `None` when the row does not have it.
    provider: Option<bool>,
}

/// Whether the module of `sheet` has a service that runs without stopping: a tool may have only commands.
pub(crate) fn runs(sheet: &ReleaseSheet) -> bool {
    sheet.commands().start.is_some() || sheet.commands().serve.is_some()
}

impl Installation {
    /// The installation of `sheets` in a computer with so many bytes of memory. The sheet of `ornis`
    /// itself, when it is there, is left out: `ornis` is not a module.
    pub fn new(layout: Layout, sheets: Vec<ReleaseSheet>, computer_bytes: u64) -> Self {
        let mut modules: Vec<_> = sheets
            .into_iter()
            .filter_map(|sheet| match sheet.module() {
                Deliverer::Module(module) => Some((module, sheet)),
                Deliverer::Ornis => None,
            })
            .collect();
        modules.sort_by_key(|(module, _)| Module::ALL.iter().position(|known| known == module));
        Self {
            layout,
            modules,
            computer_bytes,
            provider: None,
        }
    }

    /// The same, in a row that has the bundled provider, which is on or not (IDP-4.2); `None` for a row
    /// without it.
    #[must_use]
    pub fn with_provider(self, provider: Option<bool>) -> Self {
        Self { provider, ..self }
    }

    /// Whether the bundled provider is on.
    pub fn has_provider_on(&self) -> bool {
        self.provider == Some(true)
    }

    /// The folders.
    pub const fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The modules and their sheets, in the order of the start.
    pub fn modules(&self) -> &[(Module, ReleaseSheet)] {
        &self.modules
    }

    /// The sheet of `module`.
    pub fn sheet(&self, module: Module) -> Option<&ReleaseSheet> {
        self.modules
            .iter()
            .find_map(|(known, sheet)| (*known == module).then_some(sheet))
    }

    /// Every service: the updater, `ornis`, the issuing helper, the bundled provider, the modules in the order of PRC-2.4, the tools that
    /// serve, and then the commands.
    pub fn services(&self) -> Vec<Service> {
        let mut services = vec![self.updater(), self.ornis(), self.issuing_helper()];
        let serving = |start: fn(&ReleaseSheet) -> Option<&Arguments>| {
            let modules = self.modules.iter();
            modules.filter_map(move |(module, sheet)| Some((*module, sheet, start(sheet)?)))
        };
        let limits = self.limits();
        let mut after = None;
        if self.provider.is_some() {
            // Its account and its service come with the row; nothing starts it before it is on.
            after = Some(Owner::Provider.service());
            services.extend(self.provider_services());
        }
        for (module, sheet, start) in serving(|sheet| sheet.commands().start.as_ref()) {
            let mut service = self.module(module, sheet, start, limits.get(&module).copied());
            service.hosted.after = after.replace(service.name.clone());
            services.push(service);
        }
        for (module, sheet, serve) in serving(|sheet| match sheet.commands().start {
            None => sheet.commands().serve.as_ref(),
            Some(_) => None,
        }) {
            services.push(self.module(module, sheet, serve, limits.get(&module).copied()));
        }
        for (module, sheet) in &self.modules {
            for (command, arguments) in commands(sheet) {
                services.push(self.command(*module, sheet, command, arguments));
            }
        }
        services
    }

    /// The memory limit of each module that runs without stopping (PRC-6.1).
    fn limits(&self) -> HashMap<Module, u64> {
        let running: Vec<_> = self.modules.iter().filter(|(_, sheet)| runs(sheet)).collect();
        let needs: Vec<u64> = running
            .iter()
            .map(|(_, sheet)| sheet.resources().memory_mib.get())
            .collect();
        let limits = memory_limits(&needs, self.computer_bytes);
        running.iter().map(|(module, _)| *module).zip(limits).collect()
    }

    /// What every service has.
    pub(crate) fn hosted(
        &self,
        owner: Owner,
        service: ServiceName,
        program: PathBuf,
        arguments: Vec<String>,
    ) -> Hosted {
        Hosted {
            version: DocumentVersion,
            service,
            held_as: None,
            program,
            arguments,
            probe: None,
            commands: BTreeMap::new(),
            settings: None,
            exit_codes: BTreeMap::new(),
            after: None,
            new_certificate: None,
            stop_seconds: STOP_SECONDS,
            memory_bytes: None,
            most_processes: None,
            hold: self.layout.state(Owner::Ornis).join("hold.json"),
            permission: self.layout.updater().join("permission.json"),
            unsettled: self.layout.updater().join("journal.json"),
            logs: self.layout.logs(owner),
            log_bytes: SERVICE_LOG_LIMIT,
        }
    }

    fn updater(&self) -> Service {
        let program = self.layout.program(Owner::Ornis, "ornis-updater");
        let hosted = self.hosted(Owner::Ornis, ServiceName::updater(), program, vec!["serve".to_owned()]);
        Service {
            name: hosted.service.clone(),
            role: Role::Updater,
            owner: Owner::Ornis,
            hosted,
            // It makes and removes the folders themselves, which a unit that names them would pin.
            writes: Vec::new(),
            groups: Vec::new(),
            is_read: false,
            has_low_port: false,
            longest_seconds: None,
        }
    }

    fn ornis(&self) -> Service {
        let folder = |path: PathBuf| path.display().to_string();
        let state = self.layout.state(Owner::Ornis);
        let arguments = vec![
            "run".to_owned(),
            "--configuration".to_owned(),
            folder(self.layout.configuration(Owner::Ornis)),
            "--state".to_owned(),
            folder(state.clone()),
        ];
        let program = self.layout.program(Owner::Ornis, "ornis");
        let hosted = self.hosted(Owner::Ornis, ServiceName::ornis(), program, arguments);
        let configurations = self.layout.configurations().to_owned();
        let owners = self.modules.iter().map(|(module, _)| Owner::Module(*module));
        Service {
            name: hosted.service.clone(),
            role: Role::Ornis,
            owner: Owner::Ornis,
            writes: vec![state, configurations, self.layout.staging(), hosted.logs.clone()],
            hosted,
            groups: owners
                .chain([Owner::IssuingHelper])
                .chain(self.provider.map(|_| Owner::Provider))
                .map(|owner| owner.service().to_string())
                .collect(),
            is_read: false,
            has_low_port: true,
            longest_seconds: None,
        }
    }

    /// The issuing helper (PRC-5.3): it writes only its own folder.
    fn issuing_helper(&self) -> Service {
        let owner = Owner::IssuingHelper;
        let program = self.layout.program(Owner::Ornis, "ornis-issuing-helper");
        let hosted = self.hosted(owner, owner.service(), program, vec!["serve".to_owned()]);
        Service {
            name: hosted.service.clone(),
            role: Role::IssuingHelper,
            owner,
            writes: vec![self.layout.secrets(owner), hosted.logs.clone()],
            hosted,
            groups: Vec::new(),
            is_read: false,
            has_low_port: false,
            longest_seconds: None,
        }
    }

    /// The service of `module`, which runs `start`.
    fn module(&self, module: Module, sheet: &ReleaseSheet, start: &Arguments, memory: Option<u64>) -> Service {
        let owner = Owner::Module(module);
        let mut service = self.of_module(module, sheet, owner.service(), start);
        service.has_low_port = module == Module::Ceyx;
        let hosted = &mut service.hosted;
        hosted.held_as = Some(owner.as_str().to_owned());
        hosted.probe = sheet.commands().probe.as_ref().map(|probe| self.line(owner, probe));
        hosted.stop_seconds = sheet.stop_seconds().map_or(STOP_SECONDS, |seconds| seconds.get());
        hosted.memory_bytes = memory;
        hosted.new_certificate = new_certificate(sheet, self.layout.system());
        let commands = commands(sheet);
        hosted.log_bytes = SERVICE_LOG_LIMIT.saturating_sub(COMMAND_LOG_BYTES * commands.len() as u64);
        hosted.commands = commands
            .into_iter()
            .map(|(name, arguments)| (name.to_owned(), self.line(owner, arguments)))
            .collect();
        service
    }

    /// The service of one command of `module`.
    fn command(&self, module: Module, sheet: &ReleaseSheet, name: &str, arguments: &Arguments) -> Service {
        let command = Owner::Module(module).command(name);
        let mut service = self.of_module(module, sheet, command, arguments);
        service.role = Role::Command;
        service.hosted.log_bytes = COMMAND_LOG_BYTES;
        service
    }

    /// What the service of a module and those of its commands share: the account and what it writes.
    fn of_module(&self, module: Module, sheet: &ReleaseSheet, name: ServiceName, arguments: &Arguments) -> Service {
        let owner = Owner::Module(module);
        let main = sheet.main_program().map_or(module.as_str(), |main| main.name.as_str());
        let program = self.layout.program(owner, main);
        let mut hosted = self.hosted(owner, name.clone(), program, self.line(owner, arguments));
        hosted.most_processes = Some(most_processes(self.layout.system()));
        let codes = sheet.exit_codes().iter();
        hosted.exit_codes = codes
            .map(|exit| (exit.code, exit.meaning.as_str().to_owned()))
            .collect();
        let mut writes = self.places(module, sheet);
        writes.push(self.layout.exchange(owner));
        writes.push(hosted.logs.clone());
        let read = self.read_places(sheet);
        Service {
            name,
            role: Role::Module,
            owner,
            hosted,
            writes,
            groups: read
                .into_iter()
                .filter_map(|(peer, place)| self.reader_group(peer, &place))
                .collect(),
            is_read: sheet.state().iter().any(|place| {
                place.configuration_key.is_none() || self.reader_group(module, place.name.as_str()).is_some()
            }),
            has_low_port: false,
            longest_seconds: None,
        }
    }

    /// The folder of each place of `module`.
    fn places(&self, module: Module, sheet: &ReleaseSheet) -> Vec<PathBuf> {
        let owner = Owner::Module(module);
        let folder = |place: &ornis_release_sheet::StatePlace| match place.configuration_key {
            Some(_) => self.layout.state(owner).join(place.name.as_str()),
            None => self.layout.configuration(owner),
        };
        sheet.state().iter().map(folder).collect()
    }

    /// The places of other modules of the row that `sheet` reads (DLV-6.8).
    pub(crate) fn read_places(&self, sheet: &ReleaseSheet) -> Vec<(Module, String)> {
        let Some(configuration) = sheet.configuration() else {
            return Vec::new();
        };
        let places = configuration.bindings.peer_places.iter();
        places
            .filter(|peer| self.sheet(peer.module).is_some())
            .map(|peer| (peer.module, peer.place.as_str().to_owned()))
            .collect()
    }

    /// The group whose accounts read the place `place` of `module`, when a module of the row reads
    /// it: `ornis-<module>-<number of the place>`, because the name of a group is short on Linux.
    pub(crate) fn reader_group(&self, module: Module, place: &str) -> Option<String> {
        let sheet = self.sheet(module)?;
        let number = sheet.state().iter().position(|known| known.name.as_str() == place)?;
        let is_read = self.modules.iter().any(|(_, reader)| {
            let read = self.read_places(reader);
            read.iter().any(|(peer, name)| *peer == module && name == place)
        });
        is_read.then(|| format!("{}-{number}", Owner::Module(module).service()))
    }

    /// The command line `arguments` of `owner`, its placeholders filled (DLV-5.6).
    fn line(&self, owner: Owner, arguments: &Arguments) -> Vec<String> {
        let filled = |argument: &Argument| match argument {
            Argument::Text(text) => text.clone(),
            Argument::Placeholder(Placeholder::Configuration) => {
                self.layout.configuration_file(owner).display().to_string()
            }
            Argument::Placeholder(Placeholder::Destination | Placeholder::Source) => {
                self.layout.exchange(owner).display().to_string()
            }
        };
        arguments.0.iter().map(filled).collect()
    }
}

/// The commands of `sheet` that run on demand, by name: every one but those of the service itself.
pub(crate) fn commands(sheet: &ReleaseSheet) -> Vec<(&'static str, &Arguments)> {
    let commands = sheet.commands();
    let known = [
        ("backup", commands.backup.as_ref()),
        ("check_configuration", commands.check_configuration.as_ref()),
        ("migrate", commands.migrate.as_ref()),
        ("restore", commands.restore.as_ref()),
        ("verify_backup", commands.verify_backup.as_ref()),
        ("version", Some(&commands.version)),
    ];
    known
        .into_iter()
        .filter_map(|(name, arguments)| Some((name, arguments?)))
        .collect()
}
