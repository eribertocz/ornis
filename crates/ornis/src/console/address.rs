//! The address, its certificate and the way to add a device (NET-2.4), and the opening to other devices (NET-1.6).

use super::backing::told;
use super::behind::Behind;
use super::drawn::code;
use super::ended::{Ended, Made};
use super::moment::{clock, moment};
use crate::network::address::Address;
use crate::network::issuing_call::{self, Ask};
use crate::opening::NotOpened;
use ornis_access::ConfirmedAction;
use ornis_authority::{Certificate, fingerprint_text, renewal_due, root_address, sha256_fingerprint};
use ornis_configuration::{Configuration, Devices};
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_module::Owner;
use ornis_names::Service;
use ornis_notices::Cause;
use ornis_random::TaskIdentifier;
use ornis_record::Actor;
use serde_json::{Value, json};
use std::sync::Arc;

/// The file of the certificate of the console, which is one of those of the address.
const CERTIFICATE: &str = "console.tls.certificate";
/// Where the guide of a device is (NET-4.5).
const GUIDE: &str = "/guide";

impl Behind {
    /// The configuration as its file has it now.
    pub(super) fn configuration(&self) -> Result<Configuration, Refusal> {
        self.settings.now().map_err(|_| Refusal::failed())
    }

    /// Who can open the installation (`Address.devices`).
    pub(super) fn devices(&self) -> Result<&'static str, Refusal> {
        Ok(match self.configuration()?.installation.devices {
            Devices::ThisComputer => "only_this_computer",
            Devices::OtherDevices => "others",
        })
    }

    /// A new identifier, for something that the console asks of another program.
    pub(super) fn draw(&self) -> Result<TaskIdentifier, Refusal> {
        TaskIdentifier::draw(self.doors.randomness.as_ref()).map_err(|_| Refusal::failed())
    }

    /// The address and the root that each device installs: none with a public or company certificate, nor while only this computer
    /// uses the installation.
    fn root(&self) -> Result<Option<(Address, Certificate)>, Refusal> {
        let address = Address::of(&self.configuration()?).filter(|address| address.is_for_others);
        let (Some(address), Some(issuing)) = (address, &self.issuing) else {
            return Ok(None);
        };
        let told = issuing_call::ask(issuing.as_ref(), self.draw()?, &Ask::Describe {});
        let told = told.map_err(|_| Refusal::failed())?.ok_or(Refusal::failed())?;
        let root = Certificate::from_pem(&told.root).map_err(|_| Refusal::failed())?;
        Ok(Some((address, root)))
    }

    /// The guide that prepares a device, with the fingerprint that proves what it installs (`Invitation.guide`).
    pub(super) fn guide(&self) -> Result<Option<Value>, Refusal> {
        let Some((address, root)) = self.root()? else {
            return Ok(None);
        };
        let guide = format!("http://{}{GUIDE}", address.host_of(Service::Ceyx));
        Ok(Some(json!({
            "address": guide,
            "code": code(&guide)?,
            "fingerprint": fingerprint_text(&sha256_fingerprint(&root)),
        })))
    }

    /// Whether the notices of this person ask for something of a certificate.
    fn asks_of_a_certificate(&self, call: &Call) -> bool {
        let board = self.desk.board();
        let seen = board.seen_by(&Self::viewer(&call.person));
        seen.iter()
            .any(|notice| super::home::is_of_a_certificate(&notice.cause))
    }

    fn written_certificate(&self, call: &Call) -> Result<Value, Refusal> {
        let secrets = self.office.layout().secrets(Owner::Ornis);
        let chain = std::fs::read_to_string(secrets.join(CERTIFICATE)).map_err(|_| Refusal::failed())?;
        let validity = Certificate::from_pem(&chain).map_err(|_| Refusal::failed())?.validity();
        let zone = self.doors.zone.zone();
        Ok(json!({
            "state": if self.asks_of_a_certificate(call) { "attention" } else { "current" },
            "until": moment(validity.not_after, &zone),
            "renews": moment(renewal_due(validity), &zone),
        }))
    }
}

/// `getAddress`.
pub(super) fn read(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let configuration = behind.configuration()?;
    let root = behind.root()?.map(|(address, root)| {
        let at = root_address(&address.installation);
        Ok::<Value, Refusal>(json!({
            "until": moment(root.validity().not_after, &zone),
            "fingerprint": fingerprint_text(&sha256_fingerprint(&root)),
            "code": code(&at)?,
            "address": at,
        }))
    });
    let is_for_others = configuration.installation.devices == Devices::OtherDevices;
    // Its notice is on the board until the first one arrives (INS-5.5), also when a person closed it. This board is a copy.
    let mut board = behind.desk.board();
    let is_awaited = board.close(&Cause::NoDevice, &Behind::viewer(&call.person)).is_ok();
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "address": behind.facts.dashboards,
        "devices": behind.devices()?,
        "network": null,
        "certificate": behind.written_certificate(call)?,
        "root": root.transpose()?,
        "internet": if is_for_others && configuration.network.internet { "open" } else { "closed" },
        "arrived": is_for_others && !is_awaited,
    })))
}

/// How an opening that ended so is told.
fn ended(opened: &Result<(), NotOpened>) -> Ended {
    match opened {
        Ok(()) => Ended::Finished(Made::default()),
        Err(error) => {
            let why = error.failures().first().map(|failure| told(failure));
            Ended::Failed(Box::new(why.unwrap_or(Refusal::failed())))
        }
    }
}

/// `openToDevices`: the program ends what follows the installation, opens it, and reads everything again.
pub(super) fn open(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let fresh = fresh.ok_or(Refusal::unconfirmed())?;
    can_open(behind, call)?;
    // Held until the task is marked as begun: two orders of one instant never begin both (ADM-7.1).
    let alone = behind.alone()?;
    let action = ConfirmedAction::OpenToDevices;
    let authorized = behind.entrance.authorize(action, &call.person, fresh)?;
    let task = behind.draw()?;
    let actor: Actor = Behind::actor(&call.person);
    behind.tasks.begin((task, "devices"), actor, None);
    drop(alone);
    let tasks = behind.tasks.clone();
    let tell = move |opened: &Result<(), NotOpened>| tasks.end(task, ended(opened));
    if behind.openings.order(authorized, task, Box::new(tell)).is_err() {
        behind.tasks.forget(task);
        return Err(Refusal::unconfirmed());
    }
    behind.begun(task, call)
}

/// Whether `openToDevices` is confirmed: always, for an installation of only this computer.
pub(super) fn can_open(behind: &Arc<Behind>, _: &Call) -> Result<bool, Refusal> {
    let is_closed = behind.configuration()?.installation.devices == Devices::ThisComputer;
    is_closed.then_some(true).ok_or(Refusal::absent())
}
