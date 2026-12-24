//! What the helper does with a request.

use crate::kept::{Kept, KeptAuthority};
use crate::message::{Answer, Ask, Asker, Authority, Outcome, Request, parse};
use ornis_authority::{
    AuthorityError, AuthorityLifetimes, Certificate, Intermediate, RecoveryKey, RecoveryRecipient, SealedKey,
    SecretKey, create_authority, renew_intermediate,
};
use ornis_catalog::{LogKey, log_message};
use ornis_clock::{Clock, instant};
use ornis_durable::{DocumentError, Level, Log, LogLine, Version};
use ornis_names::InstallationName;
use ornis_random::TaskIdentifier;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

/// Why the helper did not do what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The message is none that this caller may send.
    Invalid,
    /// The label is not one of NET-2.1.
    Name,
    /// There is no authority yet.
    Absent,
    /// The authority is that of another installation (PRC-5.3).
    Another,
    /// The root key is sealed already.
    Sealed,
    /// The root key is not sealed yet.
    Open,
    /// The open root key is not there: only a new authority helps.
    Lost,
    /// This is not a recovery key, or not the right one.
    RecoveryKey,
    /// The request of a leaf is not one for a name of the installation.
    Request,
    /// What the helper keeps could not be read or written.
    Kept(DocumentError),
    /// A key or a certificate could not be made.
    Signing,
}

impl From<DocumentError> for Refusal {
    fn from(error: DocumentError) -> Self {
        Self::Kept(error)
    }
}

impl From<AuthorityError> for Refusal {
    fn from(error: AuthorityError) -> Self {
        match error {
            AuthorityError::RecoveryKey => Self::RecoveryKey,
            AuthorityError::RequestRefused
            | AuthorityError::NameOutsideInstallation
            | AuthorityError::AddressRefused => Self::Request,
            AuthorityError::Unreadable => Self::Kept(DocumentError::Format),
            _ => Self::Signing,
        }
    }
}

impl Refusal {
    /// How the request ended, and the word for it.
    const fn told(self) -> (Outcome, &'static str) {
        match self {
            Self::Invalid => (Outcome::Refused, "invalid"),
            Self::Name => (Outcome::Refused, "name"),
            Self::Absent => (Outcome::Refused, "absent"),
            Self::Another => (Outcome::Refused, "another-installation"),
            Self::Sealed => (Outcome::Refused, "sealed"),
            Self::Open => (Outcome::Refused, "not-sealed"),
            Self::Lost => (Outcome::Refused, "root-key-lost"),
            Self::RecoveryKey => (Outcome::Refused, "recovery-key"),
            Self::Request => (Outcome::Refused, "request"),
            Self::Kept(_) => (Outcome::Failed, "kept"),
            Self::Signing => (Outcome::Failed, "signing"),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kept(error) => write!(formatter, "kept, {error}"),
            other => formatter.write_str(other.told().1),
        }
    }
}

/// The helper: its folder, its clock and its log. One request at a time.
pub struct Helper {
    kept: Mutex<Kept>,
    clock: Arc<dyn Clock + Send + Sync>,
    log: Arc<dyn Log>,
}

/// The parts of an authority that was read.
struct Read {
    installation: InstallationName,
    root: Certificate,
    kept: KeptAuthority,
}

/// The authority in `kept`.
fn read(kept: &Kept) -> Result<Read, Refusal> {
    const DAMAGED: Refusal = Refusal::Kept(DocumentError::Format);
    let authority = kept.authority()?.ok_or(Refusal::Absent)?;
    Ok(Read {
        installation: InstallationName::parse(&authority.installation).map_err(|_| DAMAGED)?,
        root: Certificate::from_pem(&authority.root)?,
        kept: authority,
    })
}

impl Read {
    /// The root key, opened with the recovery key `typed`.
    fn opened(&self, typed: &str) -> Result<SecretKey, Refusal> {
        let sealed = self.kept.sealed_root_key.clone().ok_or(Refusal::Open)?;
        Ok(SealedKey::from_text(sealed)?.open(&RecoveryKey::parse(typed)?)?)
    }

    fn told(self) -> Authority {
        Authority {
            installation: self.kept.installation,
            root: self.kept.root,
            sealed: self.kept.sealed_root_key,
        }
    }
}

impl Helper {
    /// The helper that keeps its authority in `kept`.
    pub fn new(kept: Kept, clock: Arc<dyn Clock + Send + Sync>, log: Arc<dyn Log>) -> Self {
        Self {
            kept: Mutex::new(kept),
            clock,
            log,
        }
    }

    /// Put in order what a power cut left: no open root key stays but that of an authority that is not sealed
    /// yet. It runs before the first request, and an answer waits for it.
    pub fn start(&self) -> Result<(), Refusal> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let done = Self::put_in_order(&kept);
        self.say(None, "start", done.err());
        done
    }

    fn put_in_order(kept: &Kept) -> Result<(), Refusal> {
        match read(kept) {
            Ok(read) if read.kept.sealed_root_key.is_none() => Ok(kept.erase_root_keys(Some(&read.root))?),
            Ok(_) | Err(Refusal::Absent) => Ok(kept.erase_root_keys(None)?),
            // One that cannot be read may still need its key.
            Err(refusal) => Err(refusal),
        }
    }

    /// Answer one message of `asker`. What is not exactly a request of its list does nothing.
    pub fn answer(&self, asker: Asker, message: &[u8]) -> Vec<u8> {
        let Some(Request { task, operation, .. }) = parse(asker, message) else {
            self.say(None, "none", Some(Refusal::Invalid));
            return Answer::not_done(Outcome::Refused, Refusal::Invalid.told().1).written();
        };
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        // What an earlier failure left goes first: while an open root key cannot be erased, nothing is answered but
        // that failure (NET-2.9). Only a new authority goes on, in the place of one that cannot be read.
        let done = match Self::put_in_order(&kept) {
            Err(refusal) if !matches!(operation, Ask::CreateAgain { .. }) => Err(refusal),
            _ => self.operate(&kept, &operation),
        };
        self.say(Some(task), operation.name(), done.as_ref().err().copied());
        let answer = done.unwrap_or_else(|refusal| {
            let (outcome, reason) = refusal.told();
            Answer::not_done(outcome, reason)
        });
        answer.written()
    }

    /// Write the line of a request: its name and how it ended, never what the message held.
    fn say(&self, task: Option<TaskIdentifier>, operation: &str, refusal: Option<Refusal>) {
        let level = if refusal.is_some() { Level::Warn } else { Level::Info };
        let outcome = refusal.map_or_else(|| "done".to_owned(), |refusal| refusal.to_string());
        let values = [("operation", operation.to_owned()), ("outcome", outcome)];
        self.log.write(&LogLine {
            timestamp: instant::written(self.clock.now()),
            level,
            message: log_message(LogKey::OPERATION, &values),
            task: task.map(|task| task.to_string()),
        });
    }

    fn operate(&self, kept: &Kept, operation: &Ask) -> Result<Answer, Refusal> {
        match operation {
            Ask::Describe {} => {}
            Ask::Create { installation } => self.create(kept, installation, false)?,
            Ask::CreateAgain { installation } => self.create(kept, installation, true)?,
            Ask::Seal { recipient } => Self::seal(kept, recipient)?,
            Ask::SealAgain { recovery, recipient } => {
                let read = read(kept)?;
                let sealed = read
                    .opened(recovery.text())?
                    .seal(&RecoveryRecipient::parse(recipient)?)?;
                Self::write_sealed(kept, read, &sealed)?;
            }
            Ask::RenewIntermediate { recovery } => {
                let read = read(kept)?;
                let key = read.opened(recovery.text())?;
                let life = AuthorityLifetimes::INSTALLATION.intermediate;
                let new = renew_intermediate(&read.installation, &read.root, &key, life, self.clock.as_ref())?;
                kept.write_authority(&KeptAuthority {
                    intermediate: new.certificate().pem().to_owned(),
                    intermediate_key: new.key().expose_pem().into(),
                    ..read.kept
                })?;
            }
            Ask::Sign { request } => return self.sign(kept, request),
        }
        Ok(Answer::done(Some(read(kept)?.told()), None))
    }

    /// Make the authority of `installation`; `again`, also in the place of another.
    fn create(&self, kept: &Kept, installation: &str, again: bool) -> Result<(), Refusal> {
        let installation = InstallationName::parse(installation).map_err(|_| Refusal::Name)?;
        if !again && let Some(authority) = kept.authority()? {
            // The same again, after a cut for example, is done already.
            let is_same = authority.installation == installation.as_str();
            return if is_same { Ok(()) } else { Err(Refusal::Another) };
        }
        let new = create_authority(&installation, AuthorityLifetimes::INSTALLATION, self.clock.as_ref())?;
        // The key first: a document never names a root whose key is not there.
        kept.write_root_key(&new.root, &new.root_key)?;
        kept.write_authority(&KeptAuthority {
            version: Version,
            installation: installation.to_string(),
            root: new.root.pem().to_owned(),
            intermediate: new.intermediate.certificate().pem().to_owned(),
            intermediate_key: new.intermediate.key().expose_pem().into(),
            sealed_root_key: None,
        })?;
        Ok(kept.erase_root_keys(Some(&new.root))?)
    }

    /// Seal the open root key, and erase it once the sealed copy is on the disk.
    fn seal(kept: &Kept, recipient: &str) -> Result<(), Refusal> {
        let read = read(kept)?;
        if read.kept.sealed_root_key.is_some() {
            return Err(Refusal::Sealed);
        }
        let recipient = RecoveryRecipient::parse(recipient)?;
        let key = kept.root_key(&read.root)?.ok_or(Refusal::Lost)?;
        let sealed = key.seal(&recipient)?;
        Self::write_sealed(kept, read, &sealed)
    }

    fn write_sealed(kept: &Kept, read: Read, sealed: &SealedKey) -> Result<(), Refusal> {
        kept.write_authority(&KeptAuthority {
            sealed_root_key: Some(sealed.as_str().to_owned()),
            ..read.kept
        })?;
        Ok(kept.erase_root_keys(None)?)
    }

    fn sign(&self, kept: &Kept, request: &str) -> Result<Answer, Refusal> {
        let read = read(kept)?;
        let key = SecretKey::from_pem(read.kept.intermediate_key.text().to_owned());
        let intermediate = Intermediate::restore(&read.installation, &read.kept.intermediate, key)?;
        let (_, chain) = intermediate.sign_request(request, self.clock.as_ref())?;
        Ok(Answer::done(Some(read.told()), Some(chain)))
    }
}
