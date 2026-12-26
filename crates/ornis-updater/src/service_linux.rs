//! The updater as a unit of systemd: its socket, and the tries of every minute.

use crate::serving::{Settling, serve_calls};
use crate::staged::Leftovers;
use crate::updater::Updater;
use ornis_clock::Deadline;
use ornis_local_call::SocketReceiver;
use ornis_module::ServiceName;
use ornis_services::account;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// How often it tries again what it could not do (PRC-5.5).
const AGAIN: Duration = Duration::from_secs(60);
/// The time between two looks at what the updater has done.
const LOOK: Duration = Duration::from_millis(200);
/// How long the answer to the uninstallation may take to leave.
const LAST_ANSWER: Duration = Duration::from_secs(10);
/// The exit code of a service that has no updater.
const FAILED: u8 = 1;

/// Its socket, which it makes itself (PRC-5.9, 4). There is none without the account of `ornis`, which
/// an uninstallation that is not finished yet may have removed.
fn listen(call: &Path) -> Option<SocketReceiver> {
    let (user, group) = account(ServiceName::ornis().as_str()).ok()?;
    SocketReceiver::listen_also_to_administrators(call, user, group).ok()
}

/// Serve its calls until the updater has removed itself.
pub fn serve_here(own: Option<(Updater, Leftovers)>) -> u8 {
    let Some((updater, copies)) = own else {
        return FAILED;
    };
    let call = updater.layout.call().to_owned();
    let updater = Arc::new(Settling::new(updater));
    let mut calls = None;
    let mut next = Deadline::after(Duration::ZERO);
    loop {
        if next.remaining().is_none() {
            if calls.is_none() {
                let serving = updater.clone();
                calls =
                    listen(&call).map(|mut receiver| std::thread::spawn(move || serve_calls(&mut receiver, &serving)));
            }
            // `settle` already tried once, before the other services.
            updater.try_to_start(&copies, true);
            next = Deadline::after(AGAIN);
        }
        if updater.is_uninstalled() {
            let end = Deadline::after(LAST_ANSWER);
            while calls.as_ref().is_some_and(|calls| !calls.is_finished()) && end.remaining().is_some() {
                std::thread::sleep(LOOK);
            }
            return 0;
        }
        std::thread::sleep(LOOK);
    }
}
