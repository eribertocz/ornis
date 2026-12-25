//! The ports of the test, checked before any step (PRT-2.11).

use crate::environment::Ports;
use ornis_ports::is_free;

/// The first port of `ports` this computer cannot listen on, in the order of PRT-2.11: 80, 443 and
/// 8443. None of them is left busy.
pub fn taken_port(ports: &Ports) -> Option<u16> {
    [ports.http, ports.https, ports.candidate]
        .into_iter()
        .find(|port| !is_free(ports.listen, *port))
}
