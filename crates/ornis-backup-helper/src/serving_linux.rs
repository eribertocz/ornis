//! The helper as a service of Linux: its socket, which only `ornis` opens.

use crate::helper::Helper;
use ornis_local_call::{CallError, Receiver, SocketReceiver};
use ornis_module::ServiceName;
use std::path::Path;
use std::time::Duration;

/// How long it rests after a failure of the system, which would come again at once.
const REST: Duration = Duration::from_secs(1);

/// Serve the calls at `call` until the service manager ends the program; `false` when it could not begin.
pub fn serve_here(helper: &Helper, call: &Path) -> bool {
    if helper.start().is_err() {
        // Its manager starts it again: until the folders are empty, no module finds what a cut left there.
        return false;
    }
    let ornis = ornis_services::account(ServiceName::ornis().as_str());
    let Some(mut receiver) = ornis
        .ok()
        .and_then(|(user, group)| SocketReceiver::listen(call, user, group).ok())
    else {
        return false;
    };
    loop {
        let served = receiver.serve_next_with(&mut |_, message, stream| helper.answer(message, stream));
        if let Err(CallError::Failed(_)) = served {
            std::thread::sleep(REST);
        }
    }
}
