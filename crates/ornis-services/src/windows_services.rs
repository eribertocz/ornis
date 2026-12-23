//! The Service Control Manager of Windows (PRC-2.1, PRC-2.5, PRC-5.4). The account of a service is the
//! virtual one of its name, which exists while the service does.

use crate::error::SystemError;
use crate::manager::{Phase, ServiceManager, Status};
use ornis_module::{Hosted, Layout, Owner, Role, Service, ServiceName};
use ornis_windows::{
    Ended, NEVER_STARTED, Rights, ServiceSetup, delete_service, set_up_service, start_service, stop_and_wait,
    view_service,
};
use std::path::Path;
use std::time::Duration;

/// The longest wait for the end of a service: the longest clean stop, 300 seconds (DLV-7.3), and
/// what the service host takes after it.
const LONGEST_STOP: Duration = Duration::from_secs(330);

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
        let is_updater = service.role == Role::Updater;
        let host = self.layout.program(Owner::Ornis, "ornis-service-host");
        let file = self.layout.hosted(&service.name).display().to_string();
        ServiceSetup {
            name: service.name.to_string(),
            program: if is_updater {
                service.hosted.program.clone()
            } else {
                host
            },
            arguments: if is_updater {
                service.hosted.arguments.clone()
            } else {
                vec!["run".to_owned(), file]
            },
            is_of_the_system: is_updater,
            starts_with_the_computer: service.role != Role::Command,
            rights: if is_updater {
                Rights::Query
            } else {
                Rights::StartAndStop(account(&ServiceName::ornis()))
            },
        }
    }
}

impl ServiceManager for WindowsServices {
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
        Ok(start_service(name.as_str(), &[])?)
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

    fn memory(&self, service: &Hosted) -> Option<u64> {
        // The host of the service writes it: only its account may ask for the memory of its program.
        std::fs::read_to_string(service.memory_mark()).ok()?.parse().ok()
    }

    fn allow_folder(&self, _usage: &str, _folder: &Path) -> Result<(), SystemError> {
        // A service of Windows writes wherever its account may: the folder itself gives the right.
        Ok(())
    }
}
