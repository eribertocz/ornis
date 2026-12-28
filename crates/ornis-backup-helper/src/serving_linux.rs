//! The helper as a service of Linux: its socket, which only `ornis` opens, and the one of an administrator.

use crate::helper::Helper;
use crate::serving::serve_calls;
use ornis_local_call::{CallerKind, SocketReceiver};
use ornis_module::{Layout, ServiceName};

/// The administrator of the computer, and its group.
const ROOT: u32 = 0;

/// Serve the calls of `layout` until the service manager ends the program; `false` when it could not begin.
pub fn serve_here(helper: &Helper, layout: &Layout) -> bool {
    // The log says what could not be emptied, which is of its module alone.
    let _said = helper.start();
    let ornis = ornis_services::account(ServiceName::ornis().as_str());
    let listen = |(user, group)| SocketReceiver::listen(layout.backup_call(), user, group).ok();
    let administrators = SocketReceiver::listen(layout.backup_administrator_call(), ROOT, ROOT);
    let (Some(mut ornis), Ok(mut administrators)) = (ornis.ok().and_then(listen), administrators) else {
        return false;
    };
    // A backup takes long, and an administrator does not wait for it.
    std::thread::scope(|scope| {
        scope.spawn(|| serve_calls(&mut administrators, CallerKind::Administrator, helper));
        serve_calls(&mut ornis, CallerKind::Account, helper);
    });
    true
}
