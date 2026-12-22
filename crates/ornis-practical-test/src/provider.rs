//! Step 4 after the service starts (PRT-2.3, PRT-3.3, PRT-3.4, PRT-3.6): the candidate is ready
//! when its discovery document answers `200`; then the first administrator and its one-time link,
//! and the client of the test.

use crate::administration::{Administration, CallError, Values};
use crate::catalog::{Key, Message};
use crate::connection::CandidateApi;
use crate::http::Request;
use crate::output::Output;
use std::time::{Duration, Instant};

/// The address the candidate's readiness is read from (PRT-2.3).
pub const DISCOVERY: &str = "/.well-known/openid-configuration";
/// The pause between two readings of the readiness (PRT-2.3).
pub const READY_PAUSE: Duration = Duration::from_secs(1);
/// The longest wait for the candidate to be ready (PRT-2.3).
pub const READY_LIMIT: Duration = Duration::from_secs(60);
/// The user name of the first administrator (PRT-3.3).
pub const ADMINISTRATOR: &str = "admin";

/// Whether the candidate answered `200` to its discovery document within `limit`, asked every
/// `pause`.
pub fn wait_ready(api: &dyn CandidateApi, pause: Duration, limit: Duration) -> bool {
    let started = Instant::now();
    loop {
        if api
            .send(&Request::get(DISCOVERY))
            .is_ok_and(|answer| answer.status == 200)
        {
            return true;
        }
        if started.elapsed() + pause > limit {
            return false;
        }
        std::thread::sleep(pause);
    }
}

/// What the run found of the administrator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accounts {
    /// No administrator: the run created it, and the client.
    First,
    /// An administrator of a run before: the run created nothing, and updated the client.
    Kept,
}

/// The first administrator and the client of the test, for the run of `installation`. Every run
/// prints a new link with `practical-test.first-administrator`, kept nowhere (PRT-2.5, PRT-3.3).
pub fn prepare_accounts(
    administration: &Administration<'_>,
    installation: &str,
    output: &mut dyn Output,
) -> Result<Accounts, CallError> {
    let mut values = Values::from([
        ("installation".to_owned(), installation.to_owned()),
        ("username".to_owned(), ADMINISTRATOR.to_owned()),
    ]);
    let accounts = match administration.call("find_user", &mut values) {
        Ok(()) => Accounts::Kept,
        Err(CallError::Answer(_)) => Accounts::First,
        Err(error) => return Err(error),
    };
    if accounts == Accounts::First {
        administration.call("create_administrator", &mut values)?;
    }
    administration.call("one_time_link", &mut values)?;
    let link = administration
        .link("one_time_link", &values)
        .ok_or_else(|| CallError::Unknown("one_time_link".to_owned()))?;
    output.line(&Message::new(Key::FirstAdministrator).with("link", link));
    match accounts {
        Accounts::First => administration.call("create_client", &mut values)?,
        Accounts::Kept => update_client(administration, &mut values)?,
    }
    Ok(accounts)
}

/// Update the client of the test; create it when a run before ended without it (PRT-3.4).
fn update_client(administration: &Administration<'_>, values: &mut Values) -> Result<(), CallError> {
    match administration.call("update_client", values) {
        Err(CallError::Missing(_)) => administration.call("create_client", values),
        answered => answered,
    }
}
