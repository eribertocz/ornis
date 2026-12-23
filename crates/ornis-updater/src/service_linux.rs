//! The updater as a unit of systemd: its socket, and the tries of every minute.

use crate::serving::{Settling, serve_calls};
use crate::staged::Leftovers;
use crate::updater::Updater;
use ornis_local_call::SocketReceiver;
use ornis_module::ServiceName;
use ornis_services::account;
use std::sync::Arc;
use std::time::Duration;

/// How often it tries again to settle its operation (PRC-5.5).
const AGAIN: Duration = Duration::from_secs(60);
/// The exit code of a service that cannot receive.
const FAILED: u8 = 1;

/// Serve the calls of `ornis` until the updater has removed itself.
pub fn serve_here(own: Option<(Updater, Leftovers)>) -> u8 {
    let Some((updater, copies)) = own else {
        return FAILED;
    };
    let call = updater.layout.call().to_owned();
    // It makes the socket itself (PRC-5.9, 4). An account of `ornis` that is gone is one that an
    // uninstallation, not finished yet, removed.
    let receiver =
        account(ServiceName::ornis().as_str()).map(|(user, group)| SocketReceiver::listen(&call, user, group));
    let updater = Arc::new(Settling::new(updater));
    let settling = updater.clone();
    let tries = std::thread::spawn(move || {
        // `settle` already tried once, before the other services. What it could do is done.
        while !settling.try_to_start(&copies, true) {
            std::thread::sleep(AGAIN);
        }
    });
    match receiver {
        Ok(Ok(mut receiver)) => {
            serve_calls(&mut receiver, &updater);
            0
        }
        _ => {
            // Nobody can call it, but its own operation still ends.
            let _ended = tries.join();
            FAILED
        }
    }
}
