//! The calls of the helper, one after the other: each call has its own receiver, which says of whom it is.

use crate::helper::Helper;
use ornis_local_call::{CallError, CallerKind, Receiver};
use std::time::Duration;

/// How long it rests after a failure of the system, which would come again at once.
const REST: Duration = Duration::from_secs(1);

/// Serve the calls of `receiver` for ever, all of them of `caller`: the receiver lets no other one in.
pub fn serve_calls(receiver: &mut dyn Receiver, caller: CallerKind, helper: &Helper) {
    loop {
        let served = receiver.serve_next_with(&mut |_, message, stream| helper.answer(caller, message, stream));
        if let Err(CallError::Failed(_)) = served {
            std::thread::sleep(REST);
        }
    }
}
