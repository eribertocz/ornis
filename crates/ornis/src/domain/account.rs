//! The account of the installation in the public authority (NET-3.9, PRC-7.13): `acme-account.json`, in the secret folder
//! of `ornis`, because its key is in it.

use ornis_acme::Account;
use ornis_configuration::HttpsAddress;
use ornis_durable::{Disk, DocumentError, FileName, Version, read_document, replace_document};
use ornis_module::own_secret::ACME_ACCOUNT;
use ornis_record::Actor;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::SystemTime;
use zeroize::Zeroizing;

/// The document of the account.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptAccount {
    version: Version<1>,
    directory: String,
    address: String,
    key: Zeroizing<String>,
    /// The address of the terms that were accepted; `None` when the authority had none.
    terms: Option<String>,
    accepted_by: Actor,
    #[serde(with = "ornis_clock::instant")]
    accepted: SystemTime,
}

impl fmt::Debug for KeptAccount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "KeptAccount({})", self.address)
    }
}

/// Who accepted which terms, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    /// The address of the terms, if the authority has any.
    pub terms: Option<String>,
    /// The administrator.
    pub by: Actor,
    /// When.
    #[serde(with = "ornis_clock::instant")]
    pub at: SystemTime,
}

fn file() -> Result<FileName, DocumentError> {
    FileName::new(ACME_ACCOUNT).ok_or(DocumentError::Format)
}

impl KeptAccount {
    /// `account` of the authority of `directory`, whose terms somebody accepted.
    pub fn new(directory: &HttpsAddress, account: Account, acceptance: Acceptance) -> Self {
        Self {
            version: Version,
            directory: directory.as_str().to_owned(),
            address: account.address,
            key: account.key,
            terms: acceptance.terms,
            accepted_by: acceptance.by,
            accepted: acceptance.at,
        }
    }

    /// The account that the secret folder `secrets` has with the authority of `directory`; one with another authority is
    /// none.
    pub fn read(secrets: &dyn Disk, directory: &HttpsAddress) -> Result<Option<Self>, DocumentError> {
        let kept: Option<Self> = read_document(secrets, &file()?)?;
        Ok(kept.filter(|kept| kept.directory == directory.as_str()))
    }

    /// Keep it in the secret folder.
    pub fn keep(&self, secrets: &dyn Disk) -> Result<(), DocumentError> {
        replace_document(secrets, &file()?, self)
    }

    /// As the authority knows it.
    pub fn account(&self) -> Account {
        Account {
            address: self.address.clone(),
            key: self.key.clone(),
        }
    }

    /// Who accepted its terms.
    pub fn acceptance(&self) -> Acceptance {
        Acceptance {
            terms: self.terms.clone(),
            by: self.accepted_by.clone(),
            at: self.accepted,
        }
    }

    /// Have no account in the secret folder `secrets`.
    pub fn forget(secrets: &dyn Disk) -> Result<(), DocumentError> {
        secrets.remove(&file()?).map_err(DocumentError::Disk)
    }

    /// The address of the terms that were accepted.
    pub fn terms(&self) -> Option<&str> {
        self.terms.as_deref()
    }

    /// When they were accepted.
    pub const fn accepted(&self) -> SystemTime {
        self.accepted
    }
}
