//! The two tasks (SEC-5.3, BKP-2.11), and what each asks before it begins.

use super::assistants::Wanted;
use super::certificates::wrong_key;
use super::clients::ProviderKeys;
use super::recovery::NewRecoveryKey;
use crate::backup::{Answer, Ask, BackupDoors};
use crate::domain::DomainPermission;
use crate::identity::Authorized;
use crate::network::Change;
use crate::network::address::Address;
use crate::network::issuing_call::Permission;
use ornis_access::ConfirmedAction;
use ornis_catalog::ErrorMessage;
use ornis_key_rotation::KeyError;
use ornis_local_call::Caller;
use ornis_random::TaskIdentifier;
use ornis_record::Actor;
use ornis_task::{Assistant, Assistants, Engine, Failure, TaskError};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use zeroize::Zeroizing;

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
    /// The folders of before that still have backups for the earlier recovery key, which opens them: nobody deletes them, because
    /// their disk may not be there.
    pub earlier_folders: Vec<PathBuf>,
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

impl Rotations {
    fn describe(&self) -> Option<Answer> {
        let task = TaskIdentifier::draw(self.backups.randomness.as_ref()).ok()?;
        self.backups.ask(task, &Ask::Describe {}).ok()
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
            earlier_folders: Vec::new(),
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

    /// The folders, but the one in use, with a backup that was made for the recovery key of before.
    fn earlier_folders(&self) -> Vec<PathBuf> {
        let kept = self.backups.kept.now();
        let in_use = kept.folder.as_ref().map(|folder| &folder.path);
        let earlier = kept.backups.iter().filter(|backup| backup.recovery.is_some());
        let earlier: BTreeSet<&PathBuf> = earlier.map(|backup| &backup.folder).collect();
        earlier
            .into_iter()
            .filter(|folder| Some(*folder) != in_use)
            .cloned()
            .collect()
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
            changes: Vec::new(),
            earlier_folders: self.earlier_folders(),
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
