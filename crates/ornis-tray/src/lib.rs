//! The icon beside the clock (PRC-3.1): it says whether Ornis is paused, and it opens the page of the pause in the console,
//! where the person signs in. It pauses nothing by itself: it runs with the account of a person, holds no session and no
//! secret, and opens no connection to the network. Where the desktop shows no icon, the launcher opens the same page.
#![forbid(unsafe_code)]

mod address;
mod icon;
mod image;
#[cfg(target_os = "linux")]
mod linux_computer;
#[cfg(target_os = "linux")]
mod linux_desktop;
mod simulated;
#[cfg(windows)]
mod windows_computer;
#[cfg(windows)]
mod windows_desktop;

pub use address::console_in;
pub use icon::{Computer, Desktop, Entry, IconError, LOOK, Shown, State, follow, is_console, open};
pub use image::{IMAGES, Image};
#[cfg(target_os = "linux")]
pub use linux_computer::LinuxComputer;
#[cfg(target_os = "linux")]
pub use linux_desktop::LinuxDesktop;
pub use simulated::{Event, SimulatedComputer, SimulatedDesktop};
#[cfg(windows)]
pub use windows_computer::WindowsComputer;
#[cfg(windows)]
pub use windows_desktop::WindowsDesktop;
