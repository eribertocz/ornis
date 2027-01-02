//! The doors of Windows that have no safe wrapper (TEC-3), each behind a safe interface: the
//! service host and the services of the Service Control Manager, job objects, explicit file
//! permissions, the environment of a service in the registry, the elevation of the process,
//! the user interface language (PRT-2.6 to PRT-2.9), what the icon of a person needs of its desktop (PRC-3.1), the named pipe of a
//! local call and the account of each of its ends (ARC-1.3, ARC-1.4), the free room of a disk (PRC-8.2) and a rename that is on the disk when it
//! returns (PRC-7.7). On other systems it is empty.
#![deny(unsafe_code)]

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "the one module of this crate that calls the system interfaces of Windows (TEC-3)"
)]
mod system;

#[cfg(windows)]
pub use system::accounts::{own_sid, sid_of_account};
#[cfg(windows)]
pub use system::adapters::{Adapter, AdapterKind, adapters};
#[cfg(windows)]
pub use system::configured::{
    Ended, Rights, ServiceSetup, ServiceView, delete_service, has_ended, set_up_service, stop_and_wait, view_service,
};
#[cfg(windows)]
pub use system::console::{SEPARATE_GROUP, have_console, send_break};
#[cfg(windows)]
pub use system::desktop::{OnlyOne, follow_messages, open_address};
#[cfg(windows)]
pub use system::disk::{HeldFile, delete_or_set_aside, disk_room, rename_durably};
#[cfg(windows)]
pub use system::elevation::{is_elevated_administrator, run_as_administrator};
#[cfg(windows)]
pub use system::every_file::{file_privileges_in_use, open_any, put_file_privileges_out_of_use};
#[cfg(windows)]
pub use system::firewall_rules::firewall_rules;
#[cfg(windows)]
pub use system::folders::{
    Allowed, allow, data_folder, give_to_the_system, let_services_read, owner_of, programs_folder, windows_folder,
};
#[cfg(windows)]
pub use system::host::run_service_host;
#[cfg(windows)]
pub use system::hosted::{NEVER_STARTED, Running, run_service};
#[cfg(windows)]
pub use system::job::{Job, JobLimits};
#[cfg(windows)]
pub use system::language::user_interface_language;
#[cfg(windows)]
pub use system::listening::{RunningServices, listening_processes, process_program, service_of_process, service_title};
#[cfg(windows)]
pub use system::memory::computer_memory;
#[cfg(windows)]
pub use system::permissions::{Access, Grant, protect};
#[cfg(windows)]
pub use system::pinned::{
    DiskFormat, PinnedFile, PinnedFolder, change_time_of, is_in_a_local_disk, lets, names_of, path_of,
};
#[cfg(windows)]
pub use system::pipe::{Accepted, PipeCallers, PipeEnd, PipeInstance};
#[cfg(windows)]
pub use system::registry::{say_settled, set_service_environment, smart_app_control, updater_has_settled};
#[cfg(windows)]
pub use system::removal::remove_tree;
#[cfg(windows)]
pub use system::roots::{bring_root_of, distrust_roots, root_certificates, trust_root};
#[cfg(windows)]
pub use system::services::{install_service, remove_service, service_process, start_service};
#[cfg(windows)]
pub use system::volume::{disks_of, sleeps_plugged_in};
