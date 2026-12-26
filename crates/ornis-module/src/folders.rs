//! The folders of an installation and who may do what in each (PRC-5.4, PRC-5.9).

use crate::layout::Layout;
use crate::name::{Owner, ServiceName};
use crate::provider::ProviderPlace;
use crate::services::{Installation, commands, runs};
use ornis_findings::Module;
use ornis_release_sheet::ReleaseSheet;
use std::path::PathBuf;

/// What a folder is for, which decides its owner and its permissions on each system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Of the system, for programs: everybody reads it and only the system writes it.
    Programs,
    /// Of the system, and only it writes it. Whoever has a folder below goes through it.
    Shared,
    /// Of the system alone: nobody else opens it nor a file of it.
    Private,
    /// The state of `ornis`, which only `ornis` opens.
    OwnState,
    /// The staging folder, where only `ornis` writes.
    Staging,
    /// The folder of the places of a module: of the system, and the module goes through it. With
    /// `true`, another module goes through it too, to a place that it reads.
    Places(bool),
    /// A place that only its module opens, or that the accounts of a group also read.
    Place(Option<String>),
    /// The secrets of an owner, which reads them and never writes them.
    Secrets,
    /// The secrets that their owner makes itself, and that no other account opens (PRC-5.3).
    OwnSecrets,
    /// The configuration of a module, which `ornis` writes and only that module reads.
    Configuration,
    /// The logs of an owner, which only it writes and only `ornis` reads.
    Logs,
    /// The folder of the backups that a command reads or writes: only its module opens it, not even
    /// `ornis`, because it holds a copy of the state.
    Exchange,
}

/// One folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// Its path.
    pub path: PathBuf,
    /// Whose it is.
    pub owner: Owner,
    /// What it is for.
    pub purpose: Purpose,
    /// The services of its owner, whose accounts are apart on Windows.
    pub accounts: Vec<ServiceName>,
    /// The services of other modules that read it.
    pub readers: Vec<ServiceName>,
    /// Whether it is a configuration that its module writes too, because it is one of its places
    /// (DLV-9.6).
    pub is_written: bool,
}

/// The services of `module`: its own, when it has one that runs without stopping, and those of its commands. On Windows
/// an account exists only with its service.
fn accounts(module: Module, sheet: &ReleaseSheet) -> Vec<ServiceName> {
    let owner = Owner::Module(module);
    let own = runs(sheet).then(|| owner.service());
    own.into_iter()
        .chain(commands(sheet).into_iter().map(|(name, _)| owner.command(name)))
        .collect()
}

/// The folder `path` of `ornis`.
fn of_ornis(path: PathBuf, purpose: Purpose) -> Folder {
    Folder {
        path,
        owner: Owner::Ornis,
        purpose,
        accounts: vec![ServiceName::ornis()],
        readers: Vec::new(),
        is_written: false,
    }
}

/// The folders of the helpers, which do for `ornis` what it has no right to do.
fn helper_folders(layout: &Layout) -> Vec<Folder> {
    let of_the_issuing_helper = [
        (layout.secrets(Owner::IssuingHelper), Purpose::OwnSecrets),
        (layout.logs(Owner::IssuingHelper), Purpose::Logs),
    ];
    let folders = of_the_issuing_helper.map(|(path, purpose)| Folder {
        owner: Owner::IssuingHelper,
        accounts: vec![Owner::IssuingHelper.service()],
        ..of_ornis(path, purpose)
    });
    let of_the_backups = [layout.secrets(Owner::BackupHelper), layout.logs(Owner::BackupHelper)];
    let of_the_backups = of_the_backups.map(|path| Folder {
        owner: Owner::BackupHelper,
        ..of_ornis(path, Purpose::Private)
    });
    folders.into_iter().chain(of_the_backups).collect()
}

/// Every folder of `installation`, each after the one that holds it.
pub fn folders_of(installation: &Installation) -> Vec<Folder> {
    let layout = installation.layout();
    let programs = [layout.programs_parent(), layout.programs().to_owned()];
    // On Windows the folder of the data holds all the others: whoever makes them in this order never
    // needs one that is not made yet.
    let shared = [
        layout.data().to_owned(),
        layout.configurations().to_owned(),
        layout.states(),
        layout.all_secrets(),
        layout.exchanges(),
        layout.all_logs().to_owned(),
    ];
    let programs = programs.map(|path| of_ornis(path, Purpose::Programs));
    let shared = shared.map(|path| of_ornis(path, Purpose::Shared));
    let mut folders: Vec<Folder> = programs.into_iter().chain(shared).collect();
    folders.extend([
        of_ornis(layout.updater(), Purpose::Private),
        of_ornis(layout.staging(), Purpose::Staging),
        of_ornis(layout.state(Owner::Ornis), Purpose::OwnState),
        of_ornis(layout.configuration(Owner::Ornis), Purpose::Configuration),
        of_ornis(layout.secrets(Owner::Ornis), Purpose::Secrets),
        of_ornis(layout.logs(Owner::Ornis), Purpose::Logs),
        // Where it leaves the copy of its record for the backup helper (BKP-1.11).
        of_ornis(layout.exchange(Owner::Ornis), Purpose::Exchange),
    ]);
    folders.extend(helper_folders(layout));
    if installation.has_provider_on() {
        folders.extend(provider_folders(installation.layout()));
    }
    for (module, sheet) in installation.modules() {
        folders.extend(of_module(installation, *module, sheet));
    }
    folders
}

/// The folders of the bundled provider, each after the one that holds it. They exist only while it is on
/// (IDP-4.2), the old place only during a renewal.
pub fn provider_folders(layout: &Layout) -> Vec<Folder> {
    let owner = Owner::Provider;
    let place = |place| (layout.provider_place(place), Purpose::Place(None));
    let folders = [
        (layout.configuration(owner), Purpose::Configuration),
        (layout.secrets(owner), Purpose::Secrets),
        (layout.exchange(owner), Purpose::Exchange),
        (layout.logs(owner), Purpose::Logs),
        (layout.state(owner), Purpose::Places(false)),
        place(ProviderPlace::Current),
        place(ProviderPlace::New),
    ];
    let accounts = vec![owner.service(), owner.command("export"), owner.command("import")];
    let folder = |(path, purpose)| Folder {
        path,
        owner,
        purpose,
        accounts: accounts.clone(),
        readers: Vec::new(),
        is_written: false,
    };
    folders.map(folder).into()
}

/// The folders of one module.
fn of_module(installation: &Installation, module: Module, sheet: &ReleaseSheet) -> Vec<Folder> {
    let (layout, owner) = (installation.layout(), Owner::Module(module));
    let accounts = accounts(module, sheet);
    let folder = |path: PathBuf, purpose, readers| Folder {
        path,
        owner,
        purpose,
        accounts: accounts.clone(),
        readers,
        is_written: false,
    };
    let readers = |place: &str| -> Vec<ServiceName> {
        let modules = installation.modules().iter();
        let reads = modules.filter(|(_, reader)| {
            let read = installation.read_places(reader);
            read.iter().any(|(peer, name)| *peer == module && name == place)
        });
        reads
            .flat_map(|(reader, sheet)| self::accounts(*reader, sheet))
            .collect()
    };
    let all_readers: Vec<ServiceName> = sheet
        .state()
        .iter()
        .flat_map(|place| readers(place.name.as_str()))
        .collect();
    let mut folders = vec![
        Folder {
            is_written: sheet.state().iter().any(|place| place.configuration_key.is_none()),
            ..folder(layout.configuration(owner), Purpose::Configuration, Vec::new())
        },
        folder(layout.secrets(owner), Purpose::Secrets, Vec::new()),
        folder(layout.exchange(owner), Purpose::Exchange, Vec::new()),
        folder(layout.logs(owner), Purpose::Logs, Vec::new()),
        folder(
            layout.state(owner),
            Purpose::Places(!all_readers.is_empty()),
            all_readers,
        ),
    ];
    for place in sheet.state().iter().filter(|place| place.configuration_key.is_some()) {
        let name = place.name.as_str();
        let group = installation.reader_group(module, name);
        let path = layout.state(owner).join(name);
        folders.push(folder(path, Purpose::Place(group), readers(name)));
    }
    folders
}
