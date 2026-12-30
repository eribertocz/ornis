//! The updater: what it holds, and which operation does what (PRC-5.2).

use crate::leaf::LeafIssuer;
use crate::message::{Action, Answer, Operation, Outcome, Request, Secret, Told, parse};
use crate::network::NetworkDoors;
use crate::refusal::Refusal;
use crate::rotated::End;
use crate::secrets::folder_of;
use ornis_catalog::{LogKey, log_message};
use ornis_certificates::TrustedRoots;
use ornis_clock::{Clock, instant};
use ornis_durable::{Level, Log, LogLine};
use ornis_findings::{Module, Version};
use ornis_local_call::{CallerKind, Stream};
use ornis_module::{Installation, Layout, Owner, Service, ServiceName, System};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_services::{Computer, Ground, Rows, ServiceManager};
use ornis_updater_files::{Installed, Kept};
use std::sync::Arc;

/// The updater of one computer, with every door that it uses.
pub struct Updater {
    /// The folders.
    pub layout: Layout,
    /// What it keeps.
    pub kept: Kept,
    /// The service manager.
    pub manager: Arc<dyn ServiceManager>,
    /// The folders and the secret files.
    pub ground: Arc<dyn Ground>,
    /// The programs.
    pub rows: Arc<dyn Rows>,
    /// The firewall, the trust, the names of this computer and its ports.
    pub network: NetworkDoors,
    /// What phase 1 reads of the computer.
    pub computer: Arc<dyn Computer>,
    /// Who signs the leaves.
    pub issuer: Arc<dyn LeafIssuer>,
    /// The roots that this computer trusts, for the certificates that `ornis` does not sign.
    pub roots: Arc<dyn TrustedRoots>,
    /// The source of the generated secrets.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The clock of the lines.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The log.
    pub log: Arc<dyn Log>,
    /// The bytes of memory of the computer (PRC-6.1).
    pub computer_bytes: u64,
}

impl Updater {
    /// Answer one message of `caller`. What is not exactly a request of the list, or not one for `caller`, does nothing.
    /// `stream` is the large content beside it, which only operation 3 has.
    pub fn answer(&self, caller: CallerKind, message: &[u8], stream: &mut dyn Stream) -> Vec<u8> {
        self.answered(caller, message, stream).0
    }

    /// The same, and whether the operation was done.
    pub(crate) fn answered(&self, caller: CallerKind, message: &[u8], stream: &mut dyn Stream) -> (Vec<u8>, bool) {
        let Some(Request { task, operation, .. }) = parse(message) else {
            self.say(None, "none", &Err(Refusal::Invalid));
            return (Refusal::Invalid.answer().written(), false);
        };
        let done = if operation.is_open_to(caller) {
            self.operate((task, caller), &operation, stream)
        } else {
            Err(Refusal::WrongCaller)
        };
        let (done, answer) = match done {
            Ok(told) => (Ok(()), Answer::new(Outcome::Done, None, None, told)),
            Err(refusal) => (Err(refusal.clone()), refusal.answer()),
        };
        self.say(Some(task), operation.name(), &done);
        (answer.written(), done.is_ok())
    }

    /// Write the line of an operation: its name and how it ended, never what the message held.
    pub fn say(&self, task: Option<TaskIdentifier>, operation: &str, done: &Result<(), Refusal>) {
        let (level, outcome) = match done {
            Ok(()) => (Level::Info, "done".to_owned()),
            Err(refusal) => (Level::Warn, refusal.to_string()),
        };
        let values = [("operation", operation.to_owned()), ("outcome", outcome)];
        self.log.write(&LogLine {
            timestamp: instant::written(self.clock.now()),
            level,
            message: log_message(LogKey::OPERATION, &values),
            task: task.map(|task| task.to_string()),
        });
    }

    fn operate(
        &self,
        (task, caller): (TaskIdentifier, CallerKind),
        operation: &Operation,
        stream: &mut dyn Stream,
    ) -> Result<Told, Refusal> {
        // Until its own operation is settled, the programs may be half replaced (PRC-5.5).
        if self.kept.journal()?.is_some() || self.kept.renewal()?.is_some() {
            return Err(Refusal::Unsettled);
        }
        let installed = self.kept.installed()?.ok_or(Refusal::NotInstalled)?;
        let done = match operation {
            Operation::ApplyRow { .. } | Operation::ReturnRow {} => Err(Refusal::NotInThisVersion),
            Operation::RestoreRow(signed) => self.restore_row((&installed, caller), signed, stream),
            Operation::PrepareAddress(address) => {
                self.prepare(task, address)?;
                return Ok(Told {
                    refused_by_others: self.others_refuse(),
                    ..Told::default()
                });
            }
            Operation::Uninstall {} => self.uninstall(&task.to_string()),
            Operation::Service { service, action } => self.act(&installed, service, *action),
            Operation::WriteSecret {
                module,
                secret: secret @ (Secret::Generated { .. } | Secret::Client { .. } | Secret::Given { .. }),
            } => self.write_secret(&installed, module, secret),
            Operation::WriteSecret {
                module,
                secret: Secret::RotatedClient { issuer, value },
            } => self.rotate_client(&installed, task, (module, issuer.as_deref()), value),
            Operation::WriteSecret {
                module,
                secret: Secret::UndoRotated {},
            } => self.end_rotation(&installed, task, module, End::Undo),
            Operation::WriteSecret {
                module,
                secret: Secret::SettleRotated {},
            } => self.end_rotation(&installed, task, module, End::Settle),
            Operation::WriteSecret { module, secret } => {
                return self.give_certificate(&installed, task, module, secret);
            }
            Operation::AllowFolder { folder, usage } => return self.allow_folder(&installed, folder, *usage),
            Operation::Provider { on } => self.turn_provider(&installed, *on),
            Operation::RenewProvider {} => self.renew_provider(&installed, task),
            Operation::RecordSigningKey { fingerprint } => self.record_signing_key(fingerprint),
            Operation::OpenForOrnis { services } => self.open_for_ornis(&installed, task, services),
        };
        done.map(|()| Told::default())
    }

    /// Do what `secret` says with the certificate of `module`. When it is Ceyx, whose name the page of a pause answers, that page
    /// reads it too, and nothing else of it (NET-4.7).
    fn give_certificate(
        &self,
        installed: &Installed,
        task: TaskIdentifier,
        module: &str,
        secret: &Secret,
    ) -> Result<Told, Refusal> {
        let told = self.write_certificate(installed, task, module, secret)?;
        let owner = Owner::Module(Module::Ceyx);
        if module == owner.as_str() {
            let installation = self.installation(installed)?;
            let folder = folder_of(&installation, owner)?;
            for place in installation.pause_page_certificate() {
                self.ground
                    .open_secret(&folder, &place.key, &ServiceName::pause_page())?;
            }
        }
        Ok(told)
    }

    /// The installation of the installed row, from the sheets that were verified with it.
    pub(crate) fn installation(&self, installed: &Installed) -> Result<Installation, Refusal> {
        let row = Version::parse(&installed.row).ok_or(Refusal::NotInstalled)?;
        let sheets = self.rows.sheets(&row)?;
        let installation = Installation::new(self.layout.clone(), sheets, self.computer_bytes);
        Ok(installation.with_provider(self.has_provider(installed).then_some(installed.provider)))
    }

    /// Whether the installed row brings the bundled provider.
    pub(crate) fn has_provider(&self, installed: &Installed) -> bool {
        Version::parse(&installed.row).is_some_and(|row| self.rows.has_provider(&row))
    }

    /// Operation 6: only a service that the updater itself wrote, and never its own nor that of a helper (PRC-2.5).
    fn act(&self, installed: &Installed, name: &str, action: Action) -> Result<(), Refusal> {
        if self.layout.system() != System::Linux {
            // There `ornis` has the right over each of its services.
            return Err(Refusal::NotOnThisSystem);
        }
        let services = self.installation(installed)?.services();
        let known = |service: &&Service| service.name.as_str() == name && !service.role.is_a_helper();
        let service = services.iter().find(known).ok_or(Refusal::Unknown)?;
        if action == Action::Reload {
            return Ok(self.manager.reload(&service.name)?);
        }
        if matches!(action, Action::Stop | Action::Restart) {
            self.manager.stop(&service.name)?;
        }
        if matches!(action, Action::Start | Action::Restart) {
            self.manager.start(&service.name)?;
        }
        Ok(())
    }
}
