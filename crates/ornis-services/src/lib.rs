//! The doors of the office door (ARC-2.2), each an interface with the implementation of each system
//! and one in memory for the tests:
//!
//! - [`ServiceManager`]: systemd or the Service Control Manager, with the accounts of the services
//!   (PRC-2.1, PRC-2.5, PRC-5.4);
//! - [`Ground`]: the folders of an installation with their permissions, and its secret files
//!   (PRC-5.7, PRC-5.9);
//! - [`Rows`]: the programs of each row and the stable path (PRC-5.1).
//!
//! [`read_foreign`] reads a file of an account with fewer rights, which could be anything.
#![forbid(unsafe_code)]

mod chosen;
mod computer;
mod disk_rows;
mod error;
mod foreign;
mod ground;
#[cfg(target_os = "linux")]
mod linux_chosen;
#[cfg(target_os = "linux")]
mod linux_files;
#[cfg(target_os = "linux")]
mod linux_ground;
#[cfg(target_os = "linux")]
mod linux_mounts;
#[cfg(target_os = "linux")]
mod linux_open_folder;
#[cfg(target_os = "linux")]
mod linux_reading;
#[cfg(target_os = "linux")]
mod linux_removal;
mod manager;
#[cfg(any(target_os = "linux", windows))]
mod open_folder;
#[cfg(windows)]
mod readable;
mod rows;
mod shared_folder;
mod simulated;
mod simulated_ground;
mod simulated_rows;
#[cfg(target_os = "linux")]
mod systemd;
mod unit;
#[cfg(windows)]
mod windows_chosen;
#[cfg(windows)]
mod windows_ground;
#[cfg(windows)]
mod windows_open_folder;
#[cfg(windows)]
mod windows_services;

pub use chosen::{is_hidden_from_ornis, is_in_a_disk, may_be_chosen, system_folders};
pub use computer::{Computer, OldSystem, SimulatedComputer, ThisComputer, layout_here, memory_here};
pub use disk_rows::DiskRows;
pub use error::{SystemError, Unfit};
pub use foreign::{FOREIGN_LIMIT, open_foreign, read_foreign, read_mark};
pub use ground::{Ground, Inside};
#[cfg(target_os = "linux")]
pub use linux_ground::LinuxGround;
#[cfg(target_os = "linux")]
pub use linux_mounts::{Mount, mount_of};
#[cfg(target_os = "linux")]
pub use linux_open_folder::{Given, OpenFolder, give_folder};
pub use manager::{Phase, ServiceManager, Status};
#[cfg(any(target_os = "linux", windows))]
pub use open_folder::{NameKind, Named, OpenFile};
#[cfg(windows)]
pub use ornis_windows::updater_has_settled;
#[cfg(windows)]
pub use readable::ReadableDisk;
pub use rows::{Part, RowFiles, Rows};
pub use shared_folder::SharedFolder;
pub use simulated::{Power, SimulatedServices, SystemFault};
pub use simulated_ground::SimulatedGround;
pub use simulated_rows::SimulatedRows;
#[cfg(target_os = "linux")]
pub use systemd::{Systemd, account, group, updater_has_settled};
pub use unit::{HELPER_OPEN_FILES, unit};

/// Whether the updater has settled since the computer started: this system has no office door, and so no
/// updater.
#[cfg(not(any(target_os = "linux", windows)))]
pub const fn updater_has_settled() -> bool {
    false
}

#[cfg(windows)]
pub use windows_ground::WindowsGround;
#[cfg(windows)]
pub use windows_open_folder::OpenFolder;
#[cfg(windows)]
pub use windows_services::WindowsServices;
