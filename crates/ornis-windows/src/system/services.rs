//! The services of the Service Control Manager (PRT-2.7): install one under its virtual account,
//! start it with the program it hosts, stop it and remove it.

use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};
use windows_service::service::{
    ServiceAccess, ServiceErrorControl, ServiceInfo, ServiceStartType, ServiceState, ServiceType,
};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

/// A failure of the Service Control Manager.
fn failed(_error: windows_service::Error) -> io::Error {
    io::Error::other("service control manager")
}

/// The manager of the local computer.
fn manager(access: ServiceManagerAccess) -> io::Result<ServiceManager> {
    ServiceManager::local_computer(None::<&str>, access).map_err(failed)
}

/// Install the service `name`, started on demand, that runs `program` with `arguments` under the
/// virtual account `NT SERVICE\<name>`.
pub fn install_service(name: &str, program: &Path, arguments: &[&str]) -> io::Result<()> {
    let info = ServiceInfo {
        name: OsString::from(name),
        display_name: OsString::from(name),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::OnDemand,
        error_control: ServiceErrorControl::Normal,
        executable_path: program.to_path_buf(),
        launch_arguments: arguments.iter().map(OsString::from).collect(),
        dependencies: Vec::new(),
        account_name: Some(OsString::from(format!(r"NT SERVICE\{name}"))),
        account_password: None,
    };
    let manager = manager(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    manager
        .create_service(&info, ServiceAccess::QUERY_STATUS)
        .map(drop)
        .map_err(failed)
}

/// Start the service `name`, giving it `arguments`.
pub fn start_service(name: &str, arguments: &[&str]) -> io::Result<()> {
    let manager = manager(ServiceManagerAccess::CONNECT)?;
    let service = manager.open_service(name, ServiceAccess::START).map_err(failed)?;
    service.start(arguments).map_err(failed)
}

/// The process of the running service `name`, if it runs.
pub fn service_process(name: &str) -> io::Result<Option<u32>> {
    let manager = manager(ServiceManagerAccess::CONNECT)?;
    let service = manager
        .open_service(name, ServiceAccess::QUERY_STATUS)
        .map_err(failed)?;
    Ok(service.query_status().map_err(failed)?.process_id)
}

/// Stop the service `name` if it exists and runs, waiting up to `wait` for it to stop, then
/// remove it. A service that does not exist is already removed.
pub fn remove_service(name: &str, wait: Duration) -> io::Result<()> {
    let manager = manager(ServiceManagerAccess::CONNECT)?;
    let access = ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE;
    let Ok(service) = manager.open_service(name, access) else {
        return Ok(());
    };
    if service.query_status().map_err(failed)?.current_state != ServiceState::Stopped {
        let _stopping = service.stop();
        let started = Instant::now();
        while service.query_status().map_err(failed)?.current_state != ServiceState::Stopped {
            if started.elapsed() > wait {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    service.delete().map_err(failed)
}
