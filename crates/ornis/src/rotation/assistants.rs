//! The two tasks of a rotation: their steps, and what the journal keeps so that a start builds them again.

use super::backup_keys::{BackupKeys, ConfirmRecoveryKey, WaitingRecoveryKey};
use super::certificates::{Certificates, Change as OfAuthority};
use super::clients::{ClientSecrets, EndSessions, ProviderKeys, SigningKey};
use super::pause::ModulesPause;
use super::permission::DomainKey;
use super::running::{Order, Rotations};
use super::steps::{PartStep, Remember};
use crate::backup::{AllowedBy, Plan};
use crate::identity::RECOVERY_KEY;
use ornis_key_rotation::{Order as Parts, Pause};
use ornis_module::Owner;
use ornis_names::Service;
use ornis_record::{Action, Target, TargetMember};
use ornis_task::{Assistant, Assistants, Parameters, Step};
use std::sync::Arc;
use std::time::Duration;
use zeroize::Zeroizing;

/// The identifier of the task "Rotate keys".
pub const ROTATION_TASK: &str = "rotate-keys";
/// The identifier of the task "Rotate the recovery key".
pub const RECOVERY_TASK: &str = "rotate-recovery-key";
/// How long each should take: the provider starts several times.
const EXPECTED: Duration = Duration::from_secs(5 * 60);
/// What the journal keeps of the first: whether the root changes too, and whether there is a new permission of the domain.
const ROOT: &str = "root";
const PERMISSION: &str = "permission";
/// The parameter with the digest of the keys of the provider.
const PUBLISHED: &str = "published_keys";
/// And of the second: the public half of the new recovery key, and who allowed it.
const RECIPIENT: &str = "recipient";
const ALLOWED_BY: &str = "allowed_by";

/// What an order changes besides what every rotation does. The journal has it, so that a start builds the same steps.
#[derive(Clone)]
pub(super) struct Wanted {
    has_root: bool,
    has_permission: bool,
    /// The digest of the keys that the provider published before the rotation: after a cut they say whether its key changed.
    pub(super) published: Option<String>,
}

impl Wanted {
    pub(super) fn of(order: &Order, provider: Option<&ProviderKeys>) -> Self {
        Self {
            has_root: order.with_root,
            has_permission: order.permission.is_some(),
            published: provider.and_then(|provider| provider.run.published_keys().ok()),
        }
    }

    fn read(parameters: &Parameters) -> Option<Self> {
        let is = |name| parameters.get(name)?.parse().ok();
        Some(Self {
            has_root: is(ROOT)?,
            has_permission: is(PERMISSION)?,
            published: parameters.get(PUBLISHED).cloned(),
        })
    }

    fn parameters(&self) -> Parameters {
        let known = [(ROOT, self.has_root), (PERMISSION, self.has_permission)];
        let known = known.map(|(name, value)| (name, value.to_string())).into_iter();
        let published = self.published.iter().map(|published| (PUBLISHED, published.clone()));
        known
            .chain(published)
            .map(|(name, value)| (name.to_owned(), value))
            .collect()
    }
}

fn allowed_text(allowed_by: AllowedBy) -> &'static str {
    match allowed_by {
        AllowedBy::Key => "allowed-by-key",
        AllowedBy::Administrator => "allowed-by-administrator",
    }
}

/// The steps of `parts`, after the one that writes which modules run when they pause, and the position of the first one that a cut
/// does not undo.
fn steps(parts: Parts, pause: Option<ModulesPause>) -> (Vec<Box<dyn Step>>, usize) {
    let (parts, finish_from) = parts.end();
    let first = pause.map(|pause| Box::new(Remember(pause)) as Box<dyn Step>);
    let finish_from = finish_from + usize::from(first.is_some());
    let parts = parts.into_iter().map(|part| Box::new(PartStep(part)) as Box<dyn Step>);
    (first.into_iter().chain(parts).collect(), finish_from)
}

/// What changes of the authority when its root key is sealed to `recipient`: with the key `in_use`, or with a new root when
/// that is lost; and the public half of the one in use.
fn seal_of(recipient: &str, is_lost: bool, in_use: Option<(Zeroizing<String>, String)>) -> (OfAuthority, String) {
    let recipient = recipient.to_owned();
    match in_use {
        _ if is_lost => (OfAuthority::Lost { recipient }, String::new()),
        Some((recovery, in_use)) => (OfAuthority::Seal { recovery, recipient }, in_use),
        None => (OfAuthority::Left, String::new()),
    }
}

impl Rotations {
    /// The local authority, whose `change` is this one, sealed to `in_use`.
    fn certificates(&self, change: OfAuthority, in_use: String, has_new_leaves: bool) -> Option<Certificates> {
        let modules = (self.backups.installation)()?;
        let modules = modules.modules().iter().map(|(module, _)| module.as_str().to_owned());
        let provider = self.provider.iter().map(|_| Owner::Provider.as_str().to_owned());
        let owners = modules.chain(provider).chain([Owner::Ornis.as_str().to_owned()]);
        Some(Certificates {
            issuing: self.issuing.clone(),
            updater: self.backups.office.updater.clone(),
            address: self.address.clone()?,
            owners: owners.filter(|owner| Service::of_owner(owner).is_some()).collect(),
            in_use,
            provider: self.provider.as_ref().map(|provider| provider.run.clone()),
            change,
            has_new_leaves,
        })
    }

    fn pause(&self, starts_provider: bool) -> Option<ModulesPause> {
        let provider = self.provider.as_ref().filter(|_| starts_provider);
        Some(ModulesPause {
            services: Plan::services_of(&(self.backups.installation)()?),
            doors: self.backups.clone(),
            provider: provider.map(|provider| provider.run.clone()),
        })
    }

    /// The assistant of "Rotate keys" with `order`, where the public half of the recovery key in use is `in_use`. After a cut
    /// there is no order: what can come back is only undone, and the rest needs nothing of it.
    pub(super) fn of_keys(&self, wanted: Wanted, order: Order, in_use: String) -> Option<Assistant> {
        let pause = self.pause(false)?;
        let mut parts = Parts::new(Some(Arc::new(pause.clone())));
        if wanted.has_permission {
            let (door, given) = (self.permission.clone(), order.permission);
            parts.change(Arc::new(DomainKey { door, given }));
        }
        let change = match order.recovery {
            Some(recovery) if wanted.has_root => OfAuthority::Root { recovery },
            Some(recovery) => OfAuthority::Intermediate { recovery },
            None => OfAuthority::Left,
        };
        if self.address.is_some() {
            parts.change(Arc::new(self.certificates(change, in_use, true)?));
        }
        if let Some(provider) = &self.provider {
            parts.change(Arc::new(ClientSecrets(provider.clone())));
            parts.finish(Arc::new(SigningKey {
                keys: provider.clone(),
                before: wanted.published.clone(),
            }));
            parts.finish(Arc::new(EndSessions(provider.clone())));
        }
        parts.finish(Arc::new(BackupKeys(self.backups.clone())));
        let (steps, finish_from) = steps(parts, Some(pause));
        let item = if wanted.has_root { "keys-and-root" } else { "keys" };
        Some(Assistant {
            identifier: ROTATION_TASK,
            parameters: wanted.parameters(),
            action: Action::KeyRotated,
            target: Target::new().with(TargetMember::Item, item),
            steps,
            room: Vec::new(),
            expected: EXPECTED,
            finish_from,
        })
    }

    /// The assistant that puts the recovery key of the public half `recipient` in force. After a cut nobody has the key
    /// `in_use` any more.
    pub(super) fn of_recovery_key(
        &self,
        recipient: String,
        allowed_by: AllowedBy,
        in_use: Option<(Zeroizing<String>, String)>,
    ) -> Option<Assistant> {
        // With a new root every service reads another certificate, and only its start does that.
        let is_lost = allowed_by == AllowedBy::Administrator && self.address.is_some();
        let pause = if is_lost { Some(self.pause(true)?) } else { None };
        let paused = pause.clone().map(|pause| Arc::new(pause) as Arc<dyn Pause>);
        let mut parts = Parts::new(paused);
        parts.change(Arc::new(WaitingRecoveryKey {
            doors: self.backups.clone(),
            recipient: recipient.clone(),
        }));
        parts.finish_from_here();
        if self.address.is_some() {
            let (change, in_use) = seal_of(&recipient, is_lost, in_use);
            parts.change(Arc::new(self.certificates(change, in_use, is_lost)?));
        }
        parts.finish(Arc::new(ConfirmRecoveryKey {
            doors: self.backups.clone(),
            recipient: recipient.clone(),
        }));
        let (steps, finish_from) = steps(parts, pause);
        let allowed_by = allowed_text(allowed_by);
        Some(Assistant {
            identifier: RECOVERY_TASK,
            parameters: Parameters::from([
                (RECIPIENT.to_owned(), recipient),
                (ALLOWED_BY.to_owned(), allowed_by.to_owned()),
            ]),
            action: Action::KeyRotated,
            target: Target::new()
                .with(TargetMember::Item, RECOVERY_KEY)
                .with(TargetMember::New, allowed_by),
            steps,
            room: Vec::new(),
            expected: EXPECTED,
            finish_from,
        })
    }
}

impl Assistants for Rotations {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        match identifier {
            ROTATION_TASK => self.of_keys(Wanted::read(parameters)?, Order::default(), String::new()),
            RECOVERY_TASK => {
                let known = [AllowedBy::Key, AllowedBy::Administrator].into_iter();
                let allowed_by = parameters.get(ALLOWED_BY)?;
                let allowed_by = known.into_iter().find(|known| allowed_text(*known) == allowed_by)?;
                self.of_recovery_key(parameters.get(RECIPIENT)?.clone(), allowed_by, None)
            }
            _ => None,
        }
    }
}
