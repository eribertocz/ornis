//! When the page of a pause is there: exactly while Ceyx is stopped by a pause or by a task (NET-4.4). A page that fails stops
//! nothing, and is tried again at each look.

use super::kept::paused;
use super::page::Shown;
use crate::backup::BackupDoors;
use ornis_durable::{Disk, FileName, read_document};
use ornis_findings::Module;
use ornis_random::TaskIdentifier;
use ornis_task::JOURNAL_FILE;
use serde::Deserialize;
use std::time::SystemTime;

/// The name of Ceyx in the hold.
pub(crate) const CEYX: &str = Module::Ceyx.as_str();

/// The end of a task, as its journal says it.
#[derive(Deserialize)]
struct Going {
    #[serde(with = "ornis_clock::instant")]
    expected_end: SystemTime,
}

/// When the task that goes on should end.
fn expected_end(disk: &dyn Disk) -> Option<SystemTime> {
    let going: Option<Going> = read_document(disk, &FileName::new(JOURNAL_FILE)?).ok()?;
    going.map(|going| going.expected_end)
}

impl BackupDoors {
    /// Whether an administrator paused Ceyx; `None` when nobody can say it.
    fn is_ceyx_paused(&self) -> Option<bool> {
        let pause = paused(self.kept.state()).ok()?;
        Some(pause.is_some_and(|pause| pause.services.contains(CEYX)))
    }

    /// Show the page while `task` has Ceyx stopped: that of the pause of a person when there is one, and otherwise that of the
    /// task, with its hour.
    pub(crate) fn show_page(&self, task: TaskIdentifier) {
        let shown = match self.is_ceyx_paused() {
            Some(true) => Some(Shown::Paused),
            Some(false) => expected_end(self.kept.state()).map(|until| Shown::Maintenance { until }),
            None => None,
        };
        if let Some(shown) = shown {
            let _tried_again = self.page.show(task, shown);
        }
    }

    /// End the page before Ceyx starts, which has the same port.
    pub(crate) fn hide_page(&self, task: TaskIdentifier) {
        let _tried_again = self.page.hide(task);
    }

    /// Have the page as it has to be while no task holds anything: there in a pause, whatever ended it, and not otherwise.
    pub(crate) fn keep_page(&self, task: TaskIdentifier) {
        match self.is_ceyx_paused() {
            Some(true) => self.show_page(task),
            Some(false) => self.hide_page(task),
            None => {}
        }
    }
}
