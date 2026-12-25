//! The login codes of the provider that are neither used nor voided (IDP-8.5), in the secret folder of
//! `ornis` that only its account reads. One that `ornis` could not void before it stopped is voided later.

use ornis_access::Subject;
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Version, read_document, replace_document};
use ornis_identity::Secret;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The file of the codes.
pub const CODES_FILE: &str = "login-codes.json";
/// How long a code lives.
pub const CODE_LENGTH: Duration = Duration::from_secs(300);
/// How long before its end a code is voided: one that ended by itself works again when the clock goes back.
pub const VOIDED_BEFORE: Duration = Duration::from_secs(30);

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    subject: Subject,
    code: String,
    #[serde(with = "ornis_clock::instant")]
    expires: SystemTime,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: Version<1>,
    codes: Vec<Kept>,
}

/// One code that is open, or that would be if the clock went back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenCode {
    /// Whose session it opens.
    pub subject: Subject,
    /// The code.
    pub code: Secret,
    /// When it ends.
    pub expires: SystemTime,
}

/// The codes of one installation.
pub struct Codes {
    disk: Arc<dyn Disk>,
    file: FileName,
    document: Document,
    /// The codes that were seen after their end.
    ended: BTreeSet<String>,
}

impl Codes {
    /// The codes of the secret folder `disk`.
    pub fn open(disk: Arc<dyn Disk>) -> Result<Self, DocumentError> {
        let file = FileName::new(CODES_FILE).ok_or(DiskError::Refused)?;
        let empty = Document {
            version: Version,
            codes: Vec::new(),
        };
        let document = read_document(disk.as_ref(), &file)?.unwrap_or(empty);
        Ok(Self {
            disk,
            file,
            document,
            ended: BTreeSet::new(),
        })
    }

    fn keep(&mut self, codes: Vec<Kept>) -> Result<(), DiskError> {
        let document = Document {
            version: Version,
            codes,
        };
        let kept = replace_document(self.disk.as_ref(), &self.file, &document);
        kept.map_err(|error| match error {
            DocumentError::Disk(error) => error,
            DocumentError::Format => DiskError::Refused,
        })?;
        self.document = document;
        Ok(())
    }

    /// Keep `code` of `subject`, before anybody receives it.
    pub fn add(&mut self, subject: &Subject, code: &Secret, expires: SystemTime) -> Result<(), DiskError> {
        let mut codes = self.document.codes.clone();
        codes.push(Kept {
            subject: subject.clone(),
            code: code.expose().to_owned(),
            expires,
        });
        self.keep(codes)
    }

    /// `code` was used or voided.
    pub fn forget(&mut self, code: &Secret) -> Result<(), DiskError> {
        let mut codes = self.document.codes.clone();
        codes.retain(|kept| kept.code != code.expose());
        self.keep(codes)
    }

    /// Note which codes ended by themselves at `now`.
    pub fn note_ended(&mut self, now: SystemTime) {
        let ended = self.document.codes.iter().filter(|kept| kept.expires <= now);
        let ended: Vec<String> = ended.map(|kept| kept.code.clone()).collect();
        self.ended
            .retain(|code| self.document.codes.iter().any(|kept| kept.code == *code));
        self.ended.extend(ended);
    }

    /// Whether `code` was seen after its end.
    pub fn has_ended(&self, code: &OpenCode) -> bool {
        self.ended.contains(code.code.expose())
    }

    /// Every code of `subject`.
    pub fn of(&self, subject: &Subject) -> Vec<OpenCode> {
        let codes = self.all().into_iter();
        codes.filter(|code| code.subject == *subject).collect()
    }

    /// Every code.
    pub fn all(&self) -> Vec<OpenCode> {
        let codes = self.document.codes.iter().map(|kept| OpenCode {
            subject: kept.subject.clone(),
            code: Secret::new(kept.code.clone()),
            expires: kept.expires,
        });
        codes.collect()
    }
}

impl OpenCode {
    /// Whether it has to be voided at `now`: its end is near, and it still works.
    pub fn is_due(&self, now: SystemTime) -> bool {
        now < self.expires && now + VOIDED_BEFORE >= self.expires
    }
}
