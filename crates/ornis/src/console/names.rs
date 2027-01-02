//! The assistant of names, for a device that does not find Ornis (NET-2.6). It exists only with the local authority and while
//! other devices use the installation.

use super::behind::Behind;
use super::moment::{clock, moment};
use super::operations::body;
use crate::network::address::Address;
use crate::network::{NamesAssistant, names_line, owners_of};
use ornis_authority::root_address;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_notices::Cause;
use serde::Deserialize;
use serde_json::json;
use std::net::Ipv4Addr;
use std::sync::Arc;

/// `ShownNames` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shown {
    address: Ipv4Addr,
}

impl Behind {
    /// The assistant, where it exists, and the address whose names it gives.
    fn names_assistant(&self) -> Result<(&NamesAssistant, Address), Refusal> {
        let address = Address::of(&self.configuration()?).filter(|address| address.is_for_others);
        self.names.as_ref().zip(address).ok_or(Refusal::absent())
    }
}

/// `getNames`.
pub(super) fn read(behind: &Arc<Behind>, _: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (assistant, address) = behind.names_assistant()?;
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let names = address.names(&owners_of(&behind.office));
    let own = assistant.address().map_err(|_| Refusal::failed())?;
    let lines =
        own.map(|own| json!({ "windows": names_line::windows(&names, own), "unix": names_line::unix(&names, own) }));
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "network": null,
        "address": own,
        "names": names,
        "root": root_address(&address.installation),
        "lines": lines,
        "last_arrival": assistant.arrived().map(|arrived| moment(arrived, &zone)),
    })))
}

/// `showNames`: the address is kept, and the notice that says that the computer has another one goes.
pub(super) fn show(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (assistant, _) = behind.names_assistant()?;
    let Shown { address } = body(call)?;
    if !assistant.show(address).map_err(|_| Refusal::failed())? {
        return Err(Refusal::malformed());
    }
    let cause = Cause::NamesAddressChanged {
        address: address.to_string(),
    };
    // Nobody waits for a notice that is not there.
    if behind.desk.has(&cause) {
        behind.desk.tell(crate::network::Change::Solved(cause));
    }
    Ok(Given::default())
}
