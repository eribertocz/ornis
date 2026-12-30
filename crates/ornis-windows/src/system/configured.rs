//! The services of an installation in the Service Control Manager (PRC-2.1, PRC-2.5): how each
//! starts, who may start and stop it, and what it is doing.

use super::accounts::{sid_of_account, wide};
use super::descriptor::Descriptor;
use super::hosted::NEVER_STARTED;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows_service::service::{
    Service, ServiceAccess, ServiceAction, ServiceActionType, ServiceErrorControl, ServiceExitCode,
    ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo, ServiceStartType, ServiceState, ServiceType,
};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_sys::Win32::Foundation::{ERROR_SERVICE_DOES_NOT_EXIST, ERROR_SERVICE_NOT_ACTIVE};
use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION};
use windows_sys::Win32::System::Services::{
    ChangeServiceConfig2W, SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO, SERVICE_REQUIRED_PRIVILEGES_INFOW,
    SetServiceObjectSecurity,
};

/// How long the manager waits before it starts a service again.
const AGAIN: Duration = Duration::from_secs(2);
/// How long a service has to work for its failures to be forgotten.
const FORGOTTEN: Duration = Duration::from_secs(120);
/// How many times the manager starts a service again before it gives up.
const TIMES: usize = 5;
/// The time between two looks at a service that stops.
const LOOK: Duration = Duration::from_millis(100);
/// The time between two looks at one that may start again: less than a program needs to start and end.
const SHORT_LOOK: Duration = Duration::from_millis(5);
/// How much later than its delay the manager may start one again.
const LATE: Duration = Duration::from_secs(1);

/// Who may start and stop a service besides the administrators.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rights {
    /// Nobody: every service of the computer may only ask what it is doing.
    Query,
    /// This account, which may also ask for its settings.
    StartAndStop(String),
}

/// A service as it has to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSetup {
    /// Its name.
    pub name: String,
    /// Its program.
    pub program: PathBuf,
    /// The arguments of the program.
    pub arguments: Vec<String>,
    /// Whether it runs as the system, and not with the virtual account of its name.
    pub is_of_the_system: bool,
    /// Whether it starts with the computer, and again after a failure.
    pub starts_with_the_computer: bool,
    /// Who may start and stop it.
    pub rights: Rights,
    /// Whether whoever uses this computer may ask what it is doing, and nothing else (PRC-3.1).
    pub is_seen_by_persons: bool,
    /// The only privileges of the system that its process keeps, by their names (PRC-5.4).
    pub privileges: Vec<&'static str>,
    /// How long the end of the computer waits for it to stop (PRC-2.1).
    pub stop: Duration,
}

/// What the manager says of a service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceView {
    /// Whether it is about to run.
    pub is_starting: bool,
    /// Whether it runs, also while it stops.
    pub is_running: bool,
    /// What it reported when it ended: a code of its program, or one of the system.
    pub ended: Option<Ended>,
}

/// How a service ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// With this code of its program; 0 is a clean stop.
    Program(u32),
    /// With this error of the system; [`NEVER_STARTED`](super::hosted::NEVER_STARTED) is one.
    System(u32),
}

/// The error of the system inside `error`.
pub fn failed(error: windows_service::Error) -> io::Error {
    match error {
        windows_service::Error::Winapi(error) => error,
        _ => io::Error::other("service control manager"),
    }
}

fn open(name: &str, access: ServiceAccess) -> io::Result<Service> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(failed)?;
    manager.open_service(name, access).map_err(failed)
}

/// Whether `error` says that there is no such service.
fn is_absent(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST.cast_signed())
}

/// Make the service `setup`, or give an existing one these settings.
pub fn set_up_service(setup: &ServiceSetup) -> io::Result<()> {
    let info = ServiceInfo {
        name: OsString::from(&setup.name),
        display_name: OsString::from(&setup.name),
        service_type: ServiceType::OWN_PROCESS,
        start_type: if setup.starts_with_the_computer {
            ServiceStartType::AutoStart
        } else {
            ServiceStartType::OnDemand
        },
        error_control: ServiceErrorControl::Normal,
        executable_path: setup.program.clone(),
        launch_arguments: setup.arguments.iter().map(OsString::from).collect(),
        dependencies: Vec::new(),
        account_name: (!setup.is_of_the_system).then(|| OsString::from(format!(r"NT SERVICE\{}", setup.name))),
        account_password: None,
    };
    let service = match open(&setup.name, ServiceAccess::ALL_ACCESS) {
        Err(error) if is_absent(&error) => {
            let access = ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE;
            let manager = ServiceManager::local_computer(None::<&str>, access).map_err(failed)?;
            manager
                .create_service(&info, ServiceAccess::ALL_ACCESS)
                .map_err(failed)?
        }
        existing => {
            let existing = existing?;
            existing.change_config(&info).map_err(failed)?;
            existing
        }
    };
    if setup.starts_with_the_computer {
        start_again_after_a_failure(&service)?;
    }
    keep_only(&service, &setup.privileges)?;
    service.set_preshutdown_timeout(setup.stop).map_err(failed)?;
    let descriptor = Descriptor::parse(&list_of(&setup.rights, setup.is_seen_by_persons)?)?;
    let what = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
    // SAFETY: the service is open with every right, and the descriptor lives until the call returns.
    if unsafe { SetServiceObjectSecurity(service.raw_handle(), what, descriptor.get()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Let the process of `service` keep only `privileges`: the manager takes every other from it.
fn keep_only(service: &Service, privileges: &[&str]) -> io::Result<()> {
    // Each name with its zero, and one more at the end.
    let mut names: Vec<u16> = privileges.iter().flat_map(|name| wide(name)).chain([0]).collect();
    let mut required = SERVICE_REQUIRED_PRIVILEGES_INFOW {
        pmszRequiredPrivileges: names.as_mut_ptr(),
    };
    let information = (&raw mut required).cast();
    // SAFETY: the service is open with every right; `required` is the structure of the kind given, and it
    // and the names live until the call returns.
    let changed = unsafe {
        ChangeServiceConfig2W(
            service.raw_handle(),
            SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO,
            information,
        )
    };
    if changed == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Start it again a few times, also when it ended by itself with a code that is not 0.
fn start_again_after_a_failure(service: &Service) -> io::Result<()> {
    let again = ServiceAction {
        action_type: ServiceActionType::Restart,
        delay: AGAIN,
    };
    // The last action is repeated for ever, so the last one is none.
    let none = ServiceAction {
        action_type: ServiceActionType::None,
        delay: Duration::ZERO,
    };
    let mut actions = vec![again; TIMES];
    actions.push(none);
    let actions = ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(FORGOTTEN),
        reboot_msg: None,
        command: None,
        actions: Some(actions),
    };
    service.update_failure_actions(actions).map_err(failed)?;
    service.set_failure_actions_on_non_crash_failures(true).map_err(failed)
}

/// The list of who may do what with a service: the system and the administrators everything, and
/// every service (`S-1-5-80-0`) only ask what it is doing, as whoever is in a session of this computer when persons see it.
fn list_of(rights: &Rights, is_seen_by_persons: bool) -> io::Result<String> {
    const EVERYTHING: &str = "CCDCLCSWRPWPDTLOCRSDRCWDWO";
    let mut list = format!("D:P(A;;{EVERYTHING};;;SY)(A;;{EVERYTHING};;;BA)(A;;LCLO;;;S-1-5-80-0)");
    if is_seen_by_persons {
        list += "(A;;LC;;;IU)";
    }
    if let Rights::StartAndStop(account) = rights {
        // Ask for its settings and its state, start and stop: never change it nor its rights.
        list += &format!("(A;;CCLCLORPWP;;;{})", sid_of_account(account)?);
    }
    Ok(list)
}

/// What the service `name` is doing, or `None` when it does not exist.
pub fn view_service(name: &str) -> io::Result<Option<ServiceView>> {
    let service = match open(name, ServiceAccess::QUERY_STATUS) {
        Err(error) if is_absent(&error) => return Ok(None),
        other => other?,
    };
    let status = service.query_status().map_err(failed)?;
    let ended = match status.exit_code {
        ServiceExitCode::Win32(0) => Ended::Program(0),
        ServiceExitCode::ServiceSpecific(code) => Ended::Program(code),
        ServiceExitCode::Win32(code) => Ended::System(code),
    };
    let is_stopped = status.current_state == ServiceState::Stopped;
    let is_starting = status.current_state == ServiceState::StartPending;
    Ok(Some(ServiceView {
        is_starting,
        is_running: !is_stopped && !is_starting,
        ended: is_stopped.then_some(ended),
    }))
}

/// Whether the service `name` has ended and the manager does not start it again by itself, or `None` when it does not
/// exist. The manager does not say whether it is about to: after a failure this looks until the time after which it would
/// have.
pub fn has_ended(name: &str) -> io::Result<Option<bool>> {
    let Some(view) = view_service(name)? else {
        return Ok(None);
    };
    match view.ended {
        None => return Ok(Some(false)),
        Some(Ended::Program(0) | Ended::System(NEVER_STARTED)) => return Ok(Some(true)),
        Some(_) => {}
    }
    let service = open(name, ServiceAccess::QUERY_STATUS | ServiceAccess::QUERY_CONFIG)?;
    let actions = service.get_failure_actions().map_err(failed)?.actions;
    let starts = actions.into_iter().flatten();
    let delays = starts.filter(|action| action.action_type == ServiceActionType::Restart);
    let Some(longest) = delays.map(|action| action.delay).max() else {
        return Ok(Some(true));
    };
    let began = Instant::now();
    while began.elapsed() < longest + LATE {
        if service.query_status().map_err(failed)?.current_state != ServiceState::Stopped {
            return Ok(Some(false));
        }
        std::thread::sleep(SHORT_LOOK);
    }
    Ok(Some(true))
}

/// Ask the service `name` to stop, and wait at most `wait` until it has. One that does not run has
/// already stopped.
pub fn stop_and_wait(name: &str, wait: Duration) -> io::Result<()> {
    let service = open(name, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP)?;
    let started = Instant::now();
    loop {
        if service.query_status().map_err(failed)?.current_state == ServiceState::Stopped {
            return Ok(());
        }
        // One that is starting does not take the request yet: it is asked again.
        match service.stop().map_err(failed) {
            Err(error) if error.raw_os_error() == Some(ERROR_SERVICE_NOT_ACTIVE.cast_signed()) => return Ok(()),
            _asked_or_not_yet => {}
        }
        if started.elapsed() > wait {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(LOOK);
    }
}

/// Delete the service `name`, which has stopped. One that does not exist is already deleted.
pub fn delete_service(name: &str) -> io::Result<()> {
    match open(name, ServiceAccess::DELETE) {
        Err(error) if is_absent(&error) => Ok(()),
        service => service?.delete().map_err(failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prc_3_1_the_persons_of_the_computer_only_ask_what_the_page_of_a_pause_is_doing() {
        let hidden = list_of(&Rights::Query, false).expect("a list");
        let seen = list_of(&Rights::Query, true).expect("a list");
        // SERVICE_QUERY_STATUS alone, to whoever is in a session.
        assert_eq!(seen, format!("{hidden}(A;;LC;;;IU)"));
        assert!(Descriptor::parse(&seen).is_ok());
    }
}
