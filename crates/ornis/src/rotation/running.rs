//! The two tasks (SEC-5.3, BKP-2.11), and what each asks before it begins.

use super::backup_keys::{BackupKeys, ConfirmRecoveryKey, WaitingRecoveryKey};
use super::certificates::{Certificates, Change as OfAuthority, wrong_key};
use super::clients::{ClientSecrets, EndSessions, ProviderKeys, SigningKey};
use super::pause::ModulesPause;
use super::permission::DomainKey;
use super::recovery::NewRecoveryKey;
use super::steps::PartStep;
use crate::backup::{AllowedBy, Answer, Ask, BackupDoors, Plan};
use crate::domain::DomainPermission;
use crate::identity::Authorized;
use crate::network::Change;
use crate::network::address::Address;
use crate::network::issuing_call::Permission;
use ornis_access::ConfirmedAction;
use ornis_catalog::ErrorMessage;
use ornis_key_rotation::{KeyError, Order as Parts, Pause};
use ornis_local_call::Caller;
use ornis_module::Owner;
use ornis_names::Service;
use ornis_notices::Cause;
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Actor, Target, TargetMember};
use ornis_task::{Assistant, Assistants, Engine, Failure, Parameters, Step, TaskError};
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

/// What a rotation takes from the rest of this computer.
#[derive(Clone)]
pub struct Rotations {
    /// The modules, the backup helper and the updater.
    pub backups: BackupDoors,
    /// The way to the issuing helper.
    pub issuing: Arc<dyn Caller>,
    /// The address of the installation, when it has a local authority.
    pub address: Option<Address>,
    /// The permission of an own domain.
    pub permission: DomainPermission,
    /// Whether the certificates come from a public authority, with that permission.
    pub is_public: bool,
    /// The bundled provider, when it is in use.
    pub provider: Option<Arc<ProviderKeys>>,
}

/// What a person gives to "Rotate keys".
#[derive(Default)]
pub struct Order {
    /// The recovery key in use, scanned or typed: with a local authority nothing begins without it (NET-2.9).
    pub recovery: Option<Zeroizing<String>>,
    /// Whether the root changes too, which every device then has to trust.
    pub with_root: bool,
    /// The new permission of the domain, whose key the person made in the DNS server.
    pub permission: Option<Permission>,
}

/// What an order changes besides what every rotation does. The journal has it, so that a start builds the same steps.
#[derive(Clone)]
struct Wanted {
    has_root: bool,
    has_permission: bool,
    /// The digest of the keys that the provider published before the rotation: after a cut they say whether its key changed.
    published: Option<String>,
}

impl Wanted {
    fn of(order: &Order, provider: Option<&ProviderKeys>) -> Self {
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

/// What only a person changes, and did not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StillToChange {
    /// The key of the permission of the domain, in the DNS server.
    DomainPermission,
    /// The secrets of the clients in the provider of the company.
    CompanyClients,
}

/// A rotation that ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rotated {
    /// Its task.
    pub task: TaskIdentifier,
    /// The new check code, for its sheet (BKP-2.6): the console shows it until a person says that it is kept.
    pub check_code: Option<String>,
    /// What a person still has to change.
    pub still: Vec<StillToChange>,
    /// The notices that change.
    pub changes: Vec<Change>,
}

/// Why a rotation did not end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRotated {
    /// The action was not confirmed (ACS-3.5).
    Unconfirmed,
    /// There is no confirmed recovery key yet, or its holder or the provider does not answer: nothing changed.
    NotReady,
    /// The group is not the one that was asked: what a person reads. Nothing changed.
    WrongGroup(ErrorMessage),
    /// Something that it needs is not right: nothing changed.
    Refused(Vec<Failure>),
    /// The task did not end: whether everything is as before, the error says it.
    Task(TaskError),
}

fn allowed_text(allowed_by: AllowedBy) -> &'static str {
    match allowed_by {
        AllowedBy::Key => "allowed-by-key",
        AllowedBy::Administrator => "allowed-by-administrator",
    }
}

/// The steps of `parts`, and the position of the first one that a cut does not undo.
fn steps(parts: Parts) -> (Vec<Box<dyn Step>>, usize) {
    let (parts, finish_from) = parts.end();
    let steps = parts.into_iter().map(|part| Box::new(PartStep(part)) as Box<dyn Step>);
    (steps.collect(), finish_from)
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
    fn describe(&self) -> Option<Answer> {
        let task = TaskIdentifier::draw(self.backups.randomness.as_ref()).ok()?;
        self.backups.ask(task, &Ask::Describe {}).ok()
    }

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

    fn pause(&self, starts_provider: bool) -> Option<Arc<dyn Pause>> {
        let provider = self.provider.as_ref().filter(|_| starts_provider);
        Some(Arc::new(ModulesPause {
            services: Plan::services_of(&(self.backups.installation)()?),
            doors: self.backups.clone(),
            provider: provider.map(|provider| provider.run.clone()),
        }))
    }

    /// The assistant of "Rotate keys" with `order`, where the public half of the recovery key in use is `in_use`. After a cut
    /// there is no order: what can come back is only undone, and the rest needs nothing of it.
    fn of_keys(&self, wanted: Wanted, order: Order, in_use: String) -> Option<Assistant> {
        let mut parts = Parts::new(Some(self.pause(false)?));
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
        let (steps, finish_from) = steps(parts);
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
    fn of_recovery_key(
        &self,
        recipient: String,
        allowed_by: AllowedBy,
        in_use: Option<(Zeroizing<String>, String)>,
    ) -> Option<Assistant> {
        // With a new root every service reads another certificate, and only its start does that.
        let is_lost = allowed_by == AllowedBy::Administrator && self.address.is_some();
        let pause = if is_lost { Some(self.pause(true)?) } else { None };
        let mut parts = Parts::new(pause);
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
        let (steps, finish_from) = steps(parts);
        let allowed_by = allowed_text(allowed_by);
        Some(Assistant {
            identifier: RECOVERY_TASK,
            parameters: Parameters::from([
                (RECIPIENT.to_owned(), recipient),
                (ALLOWED_BY.to_owned(), allowed_by.to_owned()),
            ]),
            action: Action::KeyRotated,
            target: Target::new()
                .with(TargetMember::Item, "recovery-key")
                .with(TargetMember::New, allowed_by),
            steps,
            room: Vec::new(),
            expected: EXPECTED,
            finish_from,
        })
    }

    /// What only a person changes, and `order` does not bring.
    fn still(&self, order: &Order) -> Vec<StillToChange> {
        let domain = self.is_public && order.permission.is_none();
        let company = self.provider.is_none();
        let domain = domain.then_some(StillToChange::DomainPermission);
        domain
            .into_iter()
            .chain(company.then_some(StillToChange::CompanyClients))
            .collect()
    }

    /// Change every key at once (SEC-5.3), for who is `authorized`: when it returns an error other than of a task that goes on
    /// by itself, every key is as before.
    pub fn rotate(
        &self,
        (engine, assistants): (&Engine, &dyn Assistants),
        authorized: Authorized,
        order: Order,
    ) -> Result<Rotated, NotRotated> {
        let actor = authorized.actor_of(ConfirmedAction::RotateKeys);
        let actor = actor.map_err(|_| NotRotated::Unconfirmed)?;
        let known = self.describe().filter(|told| told.is_confirmed == Some(true));
        let in_use = known.and_then(|told| told.recipient).ok_or(NotRotated::NotReady)?;
        if self.address.is_some() && order.recovery.is_none() {
            let KeyError(message) = wrong_key();
            return Err(NotRotated::Refused(message.into_iter().map(Failure::Error).collect()));
        }
        let (wanted, still) = (Wanted::of(&order, self.provider.as_deref()), self.still(&order));
        if self.provider.is_some() && wanted.published.is_none() {
            return Err(NotRotated::NotReady);
        }
        let assistant = self.of_keys(wanted, order, in_use).ok_or(NotRotated::NotReady)?;
        let task = self.run((engine, assistants), &assistant, actor)?;
        let told = self.describe();
        Ok(Rotated {
            task,
            changes: told.iter().map(super::check_code_notice).collect(),
            check_code: told.and_then(|told| told.waiting_fingerprint),
            still,
        })
    }

    /// Run `assistant`. The modules that a pause stopped start again, unless the task still holds them.
    fn run(
        &self,
        (engine, assistants): (&Engine, &dyn Assistants),
        assistant: &Assistant,
        actor: Actor,
    ) -> Result<TaskIdentifier, NotRotated> {
        let ran = engine.run(assistants, assistant, actor);
        self.backups.start_paused();
        ran.map_err(|error| match error {
            TaskError::Refused(failures) => NotRotated::Refused(failures),
            error => NotRotated::Task(error),
        })
    }

    /// Put `new`, whose group a person typed, in force.
    pub(super) fn change_recovery_key(
        &self,
        (engine, assistants): (&Engine, &dyn Assistants),
        new: &NewRecoveryKey,
    ) -> Result<Rotated, NotRotated> {
        let known = self.describe().and_then(|told| told.recipient);
        let in_use = new.in_use.clone().zip(known);
        let assistant = self.of_recovery_key(new.recipient.clone(), new.allowed_by, in_use);
        let assistant = assistant.ok_or(NotRotated::NotReady)?;
        let task = self.run((engine, assistants), &assistant, new.actor.clone())?;
        Ok(Rotated {
            task,
            check_code: None,
            still: Vec::new(),
            changes: vec![Change::Happened(Cause::RecoveryKeyChanged)],
        })
    }

    /// A person said that the sheet of `check_code` is kept: the next backup is signed with its key (BKP-2.6). The notices that
    /// change; none when that code is not the one that waits, or its holder does not answer.
    pub fn keep_check_code(&self, check_code: &str) -> Option<Vec<Change>> {
        let task = TaskIdentifier::draw(self.backups.randomness.as_ref()).ok()?;
        let fingerprint = check_code.to_owned();
        self.backups.ask(task, &Ask::KeepCheckCode { fingerprint }).ok()?;
        Some(self.look())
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
