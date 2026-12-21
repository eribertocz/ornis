//! The service host (PRC-2.1, PRT-2.7): the program of a service that runs one program in a job
//! object and ends it on the stop request. The program is the first argument the service is
//! started with.

use super::job::Job;
use std::ffi::OsString;
use std::io;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;
use windows_service::service::{
    ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult, ServiceStatusHandle};
use windows_service::{define_windows_service, service_dispatcher};

define_windows_service!(service_entry, service_main);

/// Run this process as the service `name`: it returns when the service has stopped.
pub fn run_service_host(name: &str) -> io::Result<()> {
    service_dispatcher::start(name, service_entry).map_err(|_| io::Error::other("service dispatcher"))
}

/// The service: its arguments are its name and the program it runs.
fn service_main(arguments: Vec<OsString>) {
    let _hosted = host(&arguments);
}

/// Report `state` and the controls accepted to the Service Control Manager.
fn report(status: &ServiceStatusHandle, state: ServiceState, exit: u32) -> io::Result<()> {
    let accepted = if state == ServiceState::Running {
        ServiceControlAccept::STOP
    } else {
        ServiceControlAccept::empty()
    };
    status
        .set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: accepted,
            exit_code: ServiceExitCode::Win32(exit),
            checkpoint: 0,
            wait_hint: Duration::from_secs(10),
            process_id: None,
        })
        .map_err(|_| io::Error::other("service status"))
}

/// Run the program of the service in a job until it ends or the service is asked to stop.
fn host(arguments: &[OsString]) -> io::Result<()> {
    let name = arguments.first().cloned().unwrap_or_default();
    let (stop, stopped) = channel();
    let status = service_control_handler::register(&name, move |control| match control {
        ServiceControl::Stop => {
            let _sent = stop.send(());
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })
    .map_err(|_| io::Error::other("service control handler"))?;
    let Some(program) = arguments.get(1) else {
        return report(&status, ServiceState::Stopped, 87);
    };
    let job = Job::new()?;
    let mut child = std::process::Command::new(program).spawn()?;
    job.assign(&child)?;
    report(&status, ServiceState::Running, 0)?;
    loop {
        match stopped.recv_timeout(Duration::from_millis(500)) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) if child.try_wait()?.is_some() => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    let _ended = job.terminate();
    let _waited = child.wait();
    report(&status, ServiceState::Stopped, 0)
}
