//! The Service Control Manager of Windows (PRC-2.1, PRC-2.5, PRC-5.4). The account of a service is the
//! virtual one of its name, which exists while the service does.

use crate::error::SystemError;
use crate::foreign::read_mark;
use crate::manager::{Phase, ServiceManager, Status};
use ornis_clock::Deadline;
use ornis_module::{Hosted, Layout, Owner, Role, Service, ServiceName};
use ornis_windows::{
    Ended, NEVER_STARTED, Rights, ServiceSetup, delete_service, has_ended, set_up_service, start_service,
    stop_and_wait, view_service,
};
use std::path::Path;
use std::time::Duration;

/// The longest wait for the end of a service: the longest clean stop, 300 seconds (DLV-7.3), and
/// what the service host takes after it.
const LONGEST_STOP: Duration = Duration::from_secs(330);

/// The longest time that a command that the updater runs may take: that of its unit on Linux.
const LONGEST_COMMAND: Duration = Duration::from_secs(600);
/// The time between two looks at it.
const LOOK: Duration = Duration::from_millis(200);

/// What the service host takes at most after the clean stop of its service.
const STOP_MARGIN: Duration = Duration::from_secs(15);

/// The only privilege of a service: to go through the folders above its own (PRC-5.4).
const SERVICE: [&str; 1] = ["SeChangeNotifyPrivilege"];
/// Those of the updater: it also asks the system which account called it (ARC-1.3).
const UPDATER: [&str; 2] = ["SeChangeNotifyPrivilege", "SeImpersonatePrivilege"];
/// Those of the backup helper: to read the places of every account and to give them their owner (PRC-5.6). It knows who
/// calls without any more.
const READER: [&str; 4] = [
    "SeBackupPrivilege",
    "SeChangeNotifyPrivilege",
    "SeRestorePrivilege",
    "SeTakeOwnershipPrivilege",
];

/// The services of this computer.
#[derive(Clone, Debug)]
pub struct WindowsServices {
    layout: Layout,
}

/// The virtual account of `service`.
pub(crate) fn account(service: &ServiceName) -> String {
    format!(r"NT SERVICE\{service}")
}

impl WindowsServices {
    /// The services of this computer, for the folders `layout`.
    pub const fn new(layout: Layout) -> Self {
        Self { layout }
    }

    fn setup(&self, service: &Service) -> ServiceSetup {
        let is_of_the_system = service.role.is_of_the_system();
        let host = self.layout.program(Owner::Ornis, "ornis-service-host");
        let file = self.layout.hosted(&service.name).display().to_string();
        ServiceSetup {
            name: service.name.to_string(),
            program: if is_of_the_system {
                service.hosted.program.clone()
            } else {
                host
            },
            arguments: if is_of_the_system {
                service.hosted.arguments.clone()
            } else {
                vec!["run".to_owned(), file]
            },
            is_of_the_system,
            starts_with_the_computer: !service.role.is_on_demand(),
            privileges: match service.role {
                Role::Updater => UPDATER.to_vec(),
                Role::BackupHelper => READER.to_vec(),
                _ => SERVICE.to_vec(),
            },
            stop: Duration::from_secs(service.hosted.stop_seconds.into()) + STOP_MARGIN,
            is_seen_by_persons: service.role == Role::PausePage,
            rights: if service.role.is_a_helper() {
                Rights::Query
            } else {
                Rights::StartAndStop(account(&ServiceName::ornis()))
            },
        }
    }
}

impl ServiceManager for WindowsServices {
    fn check(&self, services: &[Service]) -> Result<(), SystemError> {
        for service in services {
            // The account of a service is that of its name: a service of another program has it.
            if view_service(service.name.as_str())?.is_some() {
                return Err(SystemError::Account(service.name.to_string()));
            }
        }
        Ok(())
    }

    fn retire(&self, _services: &[Service], _programs: &Path) -> Result<(), SystemError> {
        // Its program cannot be deleted while it runs: the system deletes what is left of it at the next
        // start of the computer (see `delete_or_set_aside`).
        Ok(())
    }

    fn say_settled(&self, is_settled: bool) -> Result<(), SystemError> {
        Ok(ornis_windows::say_settled(is_settled)?)
    }

    fn install(&self, services: &[Service]) -> Result<(), SystemError> {
        // The account of `ornis`, which the rights of the others name, exists with its service.
        let mut ordered: Vec<&Service> = services.iter().collect();
        ordered.sort_by_key(|service| service.role != Role::Ornis);
        for service in ordered {
            set_up_service(&self.setup(service))?;
        }
        Ok(())
    }

    fn remove(&self, services: &[Service]) -> Result<(), SystemError> {
        for service in services.iter().rev() {
            // The updater removes itself while it runs: it goes when it ends.
            if service.role != Role::Updater && view_service(service.name.as_str())?.is_some() {
                stop_and_wait(service.name.as_str(), LONGEST_STOP)?;
            }
            delete_service(service.name.as_str())?;
        }
        Ok(())
    }

    fn start(&self, name: &ServiceName) -> Result<(), SystemError> {
        let started = start_service(name.as_str(), &[]);
        if started.is_err() && view_service(name.as_str())?.is_some_and(|view| view.ended.is_none()) {
            // It runs already, or is about to.
            return Ok(());
        }
        Ok(started?)
    }

    fn run(&self, name: &ServiceName) -> Result<(), SystemError> {
        start_service(name.as_str(), &[])?;
        let end = Deadline::after(LONGEST_COMMAND);
        while end.remaining().is_some() {
            match self.status(name)? {
                Status {
                    phase: Phase::Stopped, ..
                } => return Ok(()),
                Status {
                    phase: Phase::Failed, ..
                } => return Err(SystemError::Tool("command")),
                _ => std::thread::sleep(LOOK),
            }
        }
        self.stop(name)?;
        Err(SystemError::Failed(std::io::ErrorKind::TimedOut, None))
    }

    fn reload(&self, _: &ServiceName) -> Result<(), SystemError> {
        Err(SystemError::Failed(std::io::ErrorKind::Unsupported, None))
    }

    fn stop(&self, name: &ServiceName) -> Result<(), SystemError> {
        Ok(stop_and_wait(name.as_str(), LONGEST_STOP)?)
    }

    fn status(&self, name: &ServiceName) -> Result<Status, SystemError> {
        let view = view_service(name.as_str())?.ok_or(SystemError::Unknown)?;
        let exit = match view.ended {
            Some(Ended::Program(code)) => i32::try_from(code).ok(),
            Some(Ended::System(_)) | None => None,
        };
        let phase = match view.ended {
            None if view.is_starting => Phase::Starting,
            None => Phase::Running,
            Some(Ended::Program(0) | Ended::System(NEVER_STARTED)) => Phase::Stopped,
            Some(_) => Phase::Failed,
        };
        Ok(Status { phase, exit })
    }

    fn has_ended(&self, name: &ServiceName) -> Result<bool, SystemError> {
        has_ended(name.as_str())?.ok_or(SystemError::Unknown)
    }

    fn memory(&self, service: &Hosted) -> Option<u64> {
        // The host of the service writes it: only its account may ask for the memory of its program.
        read_mark(&service.memory_mark())
    }

    fn allow_folder(&self, _usage: &str, _folder: &Path) -> Result<(), SystemError> {
        // A service of Windows writes wherever its account may: the folder itself gives the right.
        Ok(())
    }
}
