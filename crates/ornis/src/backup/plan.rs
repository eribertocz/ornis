//! What a backup does with each module, from its release sheet alone (BKP-1.4, DLV-10.8).

use ornis_module::{Hosted, Installation, Owner, Role, ServiceName};
use ornis_release_sheet::{BackupMethod, BackupWhile};

/// How the state of a module comes to its exchange folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Its command, in the state of its service that its sheet says.
    Command(BackupWhile),
    /// The backup helper copies its places while it is stopped.
    Copy,
}

/// A module that has something to back up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    /// Whose it is.
    pub owner: Owner,
    /// How.
    pub how: How,
}

/// A service that a pause stops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paused {
    /// The name of its module, by which it is held.
    pub module: String,
    /// What the service manager knows of it.
    pub hosted: Hosted,
}

/// What a backup of this installation does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The modules with something to back up, in the order of the row.
    pub modules: Vec<Copied>,
    /// The services that a pause stops, in the order in which they start; none when no module needs it.
    pub services: Vec<Paused>,
}

impl Plan {
    /// The plan of `installation`.
    pub fn of(installation: &Installation) -> Self {
        let modules = installation.modules().iter().filter_map(|(module, sheet)| {
            let how = match sheet.backup() {
                BackupMethod::None => return None,
                BackupMethod::Commands => How::Command(sheet.backup_while().unwrap_or_default()),
                BackupMethod::StoppedCopy => How::Copy,
            };
            Some(Copied {
                owner: Owner::Module(*module),
                how,
            })
        });
        let modules: Vec<Copied> = modules.collect();
        let needs_pause = modules
            .iter()
            .any(|module| matches!(module.how, How::Copy | How::Command(BackupWhile::Stopped)));
        // The bundled provider goes on: it exports its data while it runs (BKP-1.11).
        let services = needs_pause.then(|| Self::services_of(installation));
        Self {
            modules,
            services: services.unwrap_or_default(),
        }
    }

    /// The services of the modules of `installation`, in the order in which they start.
    pub fn services_of(installation: &Installation) -> Vec<Paused> {
        let of_modules =
            |service: &ornis_module::Service| service.role == Role::Module && matches!(service.owner, Owner::Module(_));
        let services = installation.services().into_iter().filter(of_modules);
        let services = services.filter_map(|service| {
            Some(Paused {
                module: service.hosted.held_as.clone()?,
                hosted: service.hosted,
            })
        });
        services.collect()
    }

    /// Whether it stops Ornis meanwhile (EXP-2.3).
    pub const fn pauses(&self) -> bool {
        !self.services.is_empty()
    }

    /// The service that the pause stops of the module `owner`.
    pub(super) fn paused(&self, owner: Owner) -> Option<&Paused> {
        self.services.iter().find(|service| service.module == owner.as_str())
    }

    /// The commands that a backup runs, which a cut may leave running.
    pub(super) fn commands(&self) -> Vec<ServiceName> {
        let commands = self.modules.iter().flat_map(|module| {
            let backup = matches!(module.how, How::Command(_)).then(|| module.owner.command("backup"));
            backup.into_iter().chain([module.owner.command("verify_backup")])
        });
        commands.collect()
    }
}
