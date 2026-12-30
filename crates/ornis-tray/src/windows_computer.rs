//! What a computer of Windows tells to a person without rights, and its browser.

use crate::address::console_in;
use crate::icon::{Computer, State};

/// The service of the page of a pause (NET-4.7), of which the persons of the computer may only ask what it is doing.
const PAGE: &str = "ornis-ceyx-pause-page";

/// This computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsComputer;

impl Computer for WindowsComputer {
    fn state(&self) -> Option<State> {
        // Without the service there is no installation, or none with a page.
        let page = ornis_windows::view_service(PAGE).ok()??;
        Some(if page.is_starting || page.is_running {
            State::Paused
        } else {
            State::NotPaused
        })
    }

    fn console(&self) -> Option<String> {
        let programs = ornis_windows::programs_folder().ok()?;
        console_in(&programs.join("Ornis").join("console.json"))
    }

    fn open(&self, address: &str) {
        // Without a browser there is nowhere to say it.
        let _opened = ornis_windows::open_address(address);
    }
}
