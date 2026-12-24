//! The choice of the responder: the system's where one that publishes the names runs, the own one
//! otherwise, and always on Windows (NET-2.1, TEC-2).

use crate::publisher::{SharedResponder, StartResponder};
use crate::{OwnAddress, OwnResponder, Responder, ResponderError};

/// The responder of the system, if one that publishes the names runs on this computer. Windows has
/// none: its DNS client answers only the computer's own name (NET-2.1).
pub fn system_responder() -> Option<Box<dyn Responder>> {
    #[cfg(target_os = "linux")]
    {
        crate::avahi::AvahiResponder::connect().map(|responder| Box::new(responder) as Box<dyn Responder>)
    }
    #[cfg(target_os = "macos")]
    {
        Some(Box::new(crate::macos::MacosResponder))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        None
    }
}

/// The responder that registers the names: the system's first, the own one where none runs
/// and on Windows (NET-2.1, PRT-4.2).
pub fn local_responder() -> Result<Box<dyn Responder>, ResponderError> {
    choose_responder(system_responder(), || {
        OwnResponder::start().map(|responder| Box::new(responder) as Box<dyn Responder>)
    })
}

/// The responder `system` when there is one; otherwise the one `start_own` starts (TEC-2).
pub fn choose_responder(
    system: Option<Box<dyn Responder>>,
    start_own: impl FnOnce() -> Result<Box<dyn Responder>, ResponderError>,
) -> Result<Box<dyn Responder>, ResponderError> {
    match system {
        Some(responder) => Ok(responder),
        None => start_own(),
    }
}

/// The responders of this computer, each on one adapter (NET-2.8): the system's where one that publishes the
/// names runs, and only otherwise the own one (NET-2.1).
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemResponders;

impl SystemResponders {
    /// Whether the own responder publishes the names here, so that its port has to be opened (NET-5.1).
    pub fn needs_own() -> bool {
        system_responder().is_none()
    }
}

impl StartResponder for SystemResponders {
    fn start(&self, own: OwnAddress) -> Result<SharedResponder, ResponderError> {
        #[cfg(target_os = "linux")]
        if let Some(avahi) = crate::avahi::AvahiResponder::connect() {
            return Ok(Box::new(avahi.on(own.index)));
        }
        #[cfg(target_os = "macos")]
        {
            let _the_system_chooses = own;
            Ok(Box::new(crate::macos::MacosResponder))
        }
        #[cfg(not(target_os = "macos"))]
        OwnResponder::on(own.address).map(|responder| Box::new(responder) as SharedResponder)
    }
}
