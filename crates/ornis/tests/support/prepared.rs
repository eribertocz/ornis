//! The provider in memory while a preparation runs: its key is the one that its service has.
#![allow(dead_code, reason = "test support, not used whole by every test program")]

use super::host::SimulatedHost;
use ornis::identity::{ProviderHost, ProviderPhase};
use ornis_identity::{Answered, Plan, Preparation, ProviderError, Secret, SimulatedProvider, WhichSecret};

/// The provider in a preparation.
pub struct Prepared {
    pub host: SimulatedHost,
    pub provider: SimulatedProvider,
    pub key: Secret,
}

impl Prepared {
    /// Refuse a call when the service does not have this key, or answers others too.
    fn is_open(&self) -> Answered<()> {
        let is_right = self.host.key().as_deref() == Some(self.key.expose());
        let is_closed = self.host.setting("HOST").as_deref() == Some("127.0.0.1");
        let is_open = is_right && is_closed && self.host.phase() == ProviderPhase::Ready;
        is_open.then_some(()).ok_or(ProviderError::Refused(401))
    }
}

impl Preparation for Prepared {
    fn close(&self) -> Answered<()> {
        self.provider.close()
    }

    fn prepare(&self, plan: &Plan) -> Answered<()> {
        self.is_open()?;
        self.provider.prepare(plan)
    }

    fn add_secret(&self, client: &str, secret: &Secret) -> Answered<()> {
        self.is_open()?;
        self.host.counted(|| self.provider.add_secret(client, secret))
    }

    fn keep_secret(&self, client: &str, kept: WhichSecret) -> Answered<()> {
        self.is_open()?;
        self.host.counted(|| self.provider.keep_secret(client, kept))
    }

    fn takes_secret(&self, client: &str, secret: &Secret) -> Answered<bool> {
        self.is_open()?;
        self.host.counted(|| self.provider.takes_secret(client, secret))
    }
}
