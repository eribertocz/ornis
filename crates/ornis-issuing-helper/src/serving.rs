//! The two calls of the helper on this computer, each open to one account (PRC-5.9).

use crate::helper::Helper;
use crate::message::Asker;
use ornis_local_call::{CallError, Receiver};
use ornis_module::Layout;
use std::sync::Arc;
use std::time::Duration;

/// How long it rests after a failure of the system, which would come again at once.
const REST: Duration = Duration::from_secs(1);

/// How often it looks for challenge records that nobody uses.
const SWEEP: Duration = Duration::from_secs(60);

/// The receiver of the calls of `asker`.
#[cfg(target_os = "linux")]
fn listen(layout: &Layout, asker: Asker) -> Option<Box<dyn Receiver>> {
    use ornis_module::Owner;
    // Its own group opens the socket: `ornis` is of that group, and the updater is the system.
    let (_, group) = ornis_services::account(Owner::IssuingHelper.service().as_str()).ok()?;
    let user = match asker {
        Asker::Ornis => ornis_services::account(Owner::Ornis.service().as_str()).ok()?.0,
        Asker::Updater => 0,
    };
    let receiver = ornis_local_call::SocketReceiver::listen(layout.issuing_call(is_ornis(asker)), user, group);
    Some(Box::new(receiver.ok()?))
}

/// The receiver of the calls of `asker`.
#[cfg(windows)]
fn listen(layout: &Layout, asker: Asker) -> Option<Box<dyn Receiver>> {
    /// The account of the system, with which the updater runs.
    const SYSTEM: &str = "S-1-5-18";
    let account = match asker {
        Asker::Ornis => ornis_windows::sid_of_account(r"NT SERVICE\ornis").ok()?,
        Asker::Updater => SYSTEM.to_owned(),
    };
    let name = layout.issuing_call(is_ornis(asker)).display().to_string();
    Some(Box::new(ornis_local_call::PipeReceiver::listen(&name, &account).ok()?))
}

fn is_ornis(asker: Asker) -> bool {
    asker == Asker::Ornis
}

/// Answer the calls of `asker` for ever. One that fails is only that call.
fn serve(receiver: &mut dyn Receiver, helper: &Helper, asker: Asker) {
    loop {
        if let Err(CallError::Failed(_)) = receiver.serve_next(&mut |message| helper.answer(asker, message)) {
            std::thread::sleep(REST);
        }
    }
}

/// Serve both calls until the service manager ends the program; `false` when it could not begin.
pub fn serve_here(helper: Helper, layout: &Layout) -> bool {
    if helper.start().is_err() {
        // Its manager starts it again: meanwhile nothing is signed.
        return false;
    }
    let (Some(mut of_ornis), Some(mut of_updater)) = (listen(layout, Asker::Ornis), listen(layout, Asker::Updater))
    else {
        return false;
    };
    let helper = Arc::new(helper);
    let sweeping = helper.clone();
    let _swept = std::thread::spawn(move || {
        loop {
            sweeping.sweep();
            std::thread::sleep(SWEEP);
        }
    });
    let other = helper.clone();
    let _served = std::thread::spawn(move || serve(of_updater.as_mut(), &other, Asker::Updater));
    serve(of_ornis.as_mut(), &helper, Asker::Ornis);
    true
}
