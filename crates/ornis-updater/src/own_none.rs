//! A system without the office door (INS-1.7).

use crate::updater::Updater;
use ornis_durable::Log;
use ornis_module::Layout;
use std::sync::Arc;

/// The updater of this computer: there is none.
pub fn updater_here(_layout: Layout, _log: Arc<dyn Log>) -> Option<Updater> {
    None
}
