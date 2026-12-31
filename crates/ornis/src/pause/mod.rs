//! The pause of Ornis (PRC-3): what an administrator stops until it resumes it, and the page that answers in the name of Ceyx
//! while it is stopped, in a pause and in every task that stops it (ADM-3.1, NET-4.4).

mod following;
mod kept;
mod office_page;
mod page;
mod tasks;

pub(crate) use following::CEYX;
pub use kept::{PAUSE_FILE, paused};
pub use office_page::OfficePage;
pub(crate) use office_page::renew_page;
pub use page::{NotShown, Page, Shown, SimulatedPage};
pub use tasks::{PAUSE_TASK, Pauses, RESUME_TASK};
