//! The keys of the bundled provider in a rotation (SEC-5.1): the secrets of its clients, the key that signs its tokens, and
//! the sessions that a copied key may have made. It answers only this computer meanwhile (IDP-4.4).

use crate::identity::{MakePreparation, ProviderRun, client_secret};
use crate::updater_call::{Operation, Secret as Given, ask_for};
use ornis_compatibility::Row;
use ornis_durable::Disk;
use ornis_identity::{ADMINISTRATION_CLIENT, IdentityProvider, Preparation, Secret, WhichSecret};
use ornis_key_rotation::{Changed, Done, Finished, KeyError};
use ornis_local_call::Caller;
use ornis_module::{Installation, Owner};
use ornis_random::{Randomness, TaskIdentifier};
use std::sync::{Arc, Mutex, PoisonError};
use zeroize::Zeroizing;

/// The entry of the bundled provider in the configuration of each module (DLV-12.2).
pub const BUNDLED_ENTRY: &str = "bundled";

/// What went wrong is no error that a person corrects.
const FAILED: KeyError = KeyError(None);

fn failed<E>(_: E) -> KeyError {
    FAILED
}

/// Where the secret of one client is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientPlace {
    /// The identifier of the client in the provider.
    pub client: String,
    /// The service that has its secret, by the name of its folders.
    pub owner: String,
    /// The entry of the provider in the configuration of that service; none for the client of `ornis` itself.
    pub entry: Option<String>,
}

/// The clients of `installation`, whose row is `row`, that have a secret: one for each module that takes it, and that of
/// `ornis` last, with which the provider is asked afterwards (IDP-4.8).
pub fn client_places(installation: &Installation, row: Option<&Row>) -> Vec<ClientPlace> {
    let of_module = |module: &ornis_findings::Module, sheet: &ornis_release_sheet::ReleaseSheet| {
        let keys = sheet.configuration()?.bindings.issuer_keys.as_ref()?;
        keys.client_secret.as_ref()?;
        row?.client(*module)?;
        Some(ClientPlace {
            client: module.as_str().to_owned(),
            owner: module.as_str().to_owned(),
            entry: Some(BUNDLED_ENTRY.to_owned()),
        })
    };
    let modules = installation.modules().iter();
    let modules = modules.filter_map(|(module, sheet)| of_module(module, sheet));
    let own = ClientPlace {
        client: ADMINISTRATION_CLIENT.to_owned(),
        owner: Owner::Ornis.as_str().to_owned(),
        entry: None,
    };
    modules.chain([own]).collect()
}

/// The provider while its keys change.
pub struct ProviderKeys {
    /// The provider as a service.
    pub run: Arc<ProviderRun>,
    /// The provider in a preparation.
    pub preparation: MakePreparation,
    /// The provider as the client of `ornis`.
    pub provider: Arc<dyn IdentityProvider>,
    /// The way to the updater, which writes each secret and keeps the earlier one.
    pub updater: Arc<dyn Caller>,
    /// The secret folder of `ornis`, to be read.
    pub secrets: Arc<dyn Disk>,
    /// Where the secrets come from.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The clients with a secret.
    pub clients: Vec<ClientPlace>,
    /// The administration key while this program has the provider in a preparation.
    pub key: Mutex<Option<Secret>>,
}

impl ProviderKeys {
    /// The provider in a preparation, started so when it is not yet. After a cut nobody has its key: it has another one.
    fn prepared(&self, task: TaskIdentifier) -> Result<Box<dyn Preparation>, KeyError> {
        let mut key = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = key.as_ref() {
            return Ok((self.preparation)(key.clone()));
        }
        let drawn = Secret::draw(self.randomness.as_ref()).map_err(failed)?;
        self.run.host().give_key(task, Some(&drawn)).map_err(failed)?;
        self.run.restart(task, true).map_err(failed)?;
        *key = Some(drawn.clone());
        Ok((self.preparation)(drawn))
    }

    /// The preparation is over, or nobody knows how it is: the next call begins one again.
    fn leave(&self) {
        *self.key.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Do `act` with the provider in a preparation. When it fails, the next try starts it again.
    fn with(&self, task: TaskIdentifier, act: impl FnOnce(&dyn Preparation) -> Done) -> Done {
        let done = self.prepared(task).and_then(|preparation| act(preparation.as_ref()));
        if done.is_err() {
            self.leave();
        }
        done
    }

    /// Let the provider answer only this computer, with an administration key of its own.
    pub(crate) fn prepare(&self, task: TaskIdentifier) -> Done {
        self.prepared(task).map(drop)
    }

    /// Let the provider answer everybody again, once its page of the first administrator is closed (IDP-4.10).
    pub(crate) fn open(&self, task: TaskIdentifier) -> Done {
        self.leave();
        self.run.host().give_key(task, None).map_err(failed)?;
        self.run.restart(task, false).map_err(failed)
    }

    fn write(&self, task: TaskIdentifier, owner: &str, secret: Given) -> Done {
        let module = owner.to_owned();
        let operation = Operation::WriteSecret { module, secret };
        ask_for(self.updater.as_ref(), task, &operation)
            .map(drop)
            .map_err(failed)
    }

    /// Keep one secret of each client in the provider, and end the same with the updater.
    fn end(&self, task: TaskIdentifier, kept: WhichSecret, ended: &Given) -> Done {
        for place in &self.clients {
            self.write(task, &place.owner, ended.clone())?;
        }
        self.with(task, |preparation| {
            let mut clients = self.clients.iter();
            clients.try_for_each(|place| preparation.keep_secret(&place.client, kept).map_err(failed))?;
            let is_closed = self.provider.is_closed().map_err(failed)?;
            is_closed.then_some(()).ok_or(FAILED)
        })
    }
}

/// The secret of every client.
pub struct ClientSecrets(pub Arc<ProviderKeys>);

impl ClientSecrets {
    /// Keep the new secrets alone, while the provider still answers only this computer.
    pub(crate) fn keep(&self, task: TaskIdentifier) -> Done {
        self.0.end(task, WhichSecret::Latest, &Given::SettleRotated {})
    }
}

impl Changed for ClientSecrets {
    fn identifier(&self) -> &'static str {
        "client-secrets"
    }

    fn check(&self, _: TaskIdentifier) -> Vec<KeyError> {
        // Without it `ornis` was never a client: the provider was not prepared.
        let own = client_secret(self.0.secrets.as_ref());
        let is_client = own.is_ok_and(|own| own.is_some());
        (!is_client).then_some(FAILED).into_iter().collect()
    }

    /// Each secret is in the provider before its file, beside the earlier one, and is tried while it is in the memory.
    fn change(&self, task: TaskIdentifier) -> Done {
        let keys = &self.0;
        keys.with(task, |preparation| {
            for place in &keys.clients {
                let secret = Secret::draw(keys.randomness.as_ref()).map_err(failed)?;
                preparation.add_secret(&place.client, &secret).map_err(failed)?;
                let taken = preparation.takes_secret(&place.client, &secret).map_err(failed)?;
                taken.then_some(()).ok_or(FAILED)?;
                let given = Given::RotatedClient {
                    issuer: place.entry.clone(),
                    value: Zeroizing::new(secret.expose().to_owned()),
                };
                keys.write(task, &place.owner, given)?;
            }
            Ok(())
        })
    }

    /// The file of `ornis` has its new secret, and the provider takes it.
    fn verify(&self, task: TaskIdentifier) -> Done {
        let keys = &self.0;
        let own = client_secret(keys.secrets.as_ref()).map_err(failed)?.ok_or(FAILED)?;
        keys.with(task, |preparation| {
            let taken = preparation.takes_secret(ADMINISTRATION_CLIENT, &own).map_err(failed)?;
            taken.then_some(()).ok_or(FAILED)
        })
    }

    fn undo(&self, task: TaskIdentifier) -> Done {
        self.0.end(task, WhichSecret::Earliest, &Given::UndoRotated {})?;
        self.0.open(task)
    }

    fn forget(&self, task: TaskIdentifier) -> Done {
        self.keep(task)?;
        self.0.open(task)
    }
}

/// The key that signs the tokens. The provider has no way back to the earlier one.
pub struct SigningKey {
    /// The provider.
    pub keys: Arc<ProviderKeys>,
    /// The digest of the keys that it published before the rotation.
    pub before: Option<String>,
}

impl SigningKey {
    /// Whether the provider, started for this computer only, publishes the keys of before.
    fn is_as_before(&self, task: TaskIdentifier) -> Result<bool, KeyError> {
        let mut published = None;
        self.keys.with(task, |_| {
            published = Some(self.keys.run.published_keys().map_err(failed)?);
            Ok(())
        })?;
        Ok(published == self.before)
    }
}

impl Finished for SigningKey {
    fn identifier(&self) -> &'static str {
        "provider-key"
    }

    /// The keys that the provider publishes say whether it was done, and not how its command ended.
    fn finish(&self, task: TaskIdentifier) -> Done {
        self.keys.leave();
        let _ended = self.keys.run.rotate_key(task);
        let is_as_before = self.is_as_before(task)?;
        (!is_as_before).then_some(()).ok_or(FAILED)
    }

    fn did_nothing(&self, task: TaskIdentifier) -> bool {
        self.is_as_before(task).unwrap_or(false)
    }
}

/// Every session and every refresh token of every person: a copied key may have made one (SEC-5.3).
pub struct EndSessions(pub Arc<ProviderKeys>);

impl Finished for EndSessions {
    fn identifier(&self) -> &'static str {
        "end-sessions"
    }

    fn finish(&self, task: TaskIdentifier) -> Done {
        let provider = &self.0.provider;
        self.0.with(task, |_| {
            let accounts = provider.accounts().map_err(failed)?;
            let mut accounts = accounts.iter();
            accounts.try_for_each(|account| provider.end_sessions(&account.subject).map_err(failed))
        })
    }
}
