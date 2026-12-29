//! New keys of the backups (SEC-5.1, BKP-2.6, BKP-2.11). Each waits beside the one in use and changes nothing until it takes
//! its place, in one write: a cut at any point leaves one whole set in force.
//!
//! `ornis` may have been taken over, so nothing here is its word: a new recovery key needs the one in use or an
//! administrator of the computer, and a key of the computer is forgotten only after the helper itself checked a backup
//! that was made with the new one.

use crate::helper::Helper;
use crate::kept::{AllowedBy, KeptKeys, KeptRecovery, WaitingKey, WaitingKeys, WaitingRecovery};
use crate::message::{Told, Typed};
use crate::refusal::Refusal;
use ornis_backup::{BackupError, InstallationKey, RecoveryKey, SigningKey};
use ornis_clock::instant;
use ornis_durable::{DocumentError, Version};
use ornis_random::TaskIdentifier;
use std::time::{Duration, SystemTime};
use zeroize::Zeroizing;

/// How long an administrator of the computer allows a new recovery key [Default].
const ALLOWED: Duration = Duration::from_secs(15 * 60);

impl KeptKeys {
    /// Whether an administrator allows a new recovery key at `now`. One of later than that is of a clock that went back:
    /// it would be allowed for longer.
    fn is_allowed(&self, now: SystemTime) -> bool {
        let until = self.allowed_until.as_deref().and_then(instant::read);
        until.is_some_and(|until| until.duration_since(now).is_ok_and(|left| left <= ALLOWED))
    }

    /// Put each key that the backup of the instant `backup` proved in force: the earlier one is forgotten. Whether there was any.
    fn settle(&mut self, backup: &str) -> bool {
        let Some(waiting) = &mut self.waiting else { return false };
        let mut is_any = false;
        for (waiting, in_use) in [
            (&mut waiting.installation, &mut self.installation_key),
            (&mut waiting.signing, &mut self.signing_key),
        ] {
            let is_proved = |waiting: &mut WaitingKey| waiting.proved_by.iter().any(|known| known == backup);
            if let Some(proved) = waiting.take_if(is_proved) {
                *in_use = proved.key;
                is_any = true;
            }
        }
        is_any
    }
}

impl WaitingKey {
    const fn new(key: Zeroizing<String>, is_used: bool) -> Self {
        Self {
            key,
            is_used,
            proved_by: Vec::new(),
        }
    }
}

impl Helper {
    /// Make a recovery key and give it this one time. While no person confirmed the first one it replaces it; after that it
    /// waits, and only with the key in use, `typed`, or with an administrator (BKP-2.11).
    pub(crate) fn make_recovery_key(&self, typed: Option<&Typed>) -> Result<Told, Refusal> {
        let (_turn, kept) = self.parts.kept.to_change()?;
        let recovery = RecoveryKey::generate();
        let recipient = recovery.recipient().to_string();
        let changed = match kept {
            Some(kept) if kept.recovery.is_confirmed => KeptKeys {
                waiting_recovery: Some(WaitingRecovery {
                    allowed_by: self.allowed_by(&kept, typed)?,
                    recipient,
                }),
                ..kept
            },
            kept => self.first(kept, recipient)?,
        };
        self.parts.kept.write(&changed)?;
        // Without an answer now, the next start or the next backup asks again.
        let _asked_again = self.record_keys();
        Ok(Told {
            recovery_key: Some(recovery.expose()),
            ..self.told(Some(&changed))?
        })
    }

    /// The first recovery key of the public half `recipient`; with the first of all, the keys of the computer too.
    fn first(&self, kept: Option<KeptKeys>, recipient: String) -> Result<KeptKeys, Refusal> {
        let recovery = KeptRecovery {
            recipient,
            is_confirmed: false,
        };
        if let Some(kept) = kept {
            return Ok(KeptKeys { recovery, ..kept });
        }
        Ok(KeptKeys {
            version: Version,
            installation_key: InstallationKey::generate().expose(),
            signing_key: self.draw_signing_key()?,
            recovery,
            waiting: None,
            waiting_recovery: None,
            allowed_until: None,
        })
    }

    fn draw_signing_key(&self) -> Result<Zeroizing<String>, Refusal> {
        let drawn = SigningKey::draw(self.parts.randomness.as_ref());
        Ok(drawn.map_err(|_| DocumentError::Format)?.expose())
    }

    /// Who allows a new recovery key beside that of `kept`.
    fn allowed_by(&self, kept: &KeptKeys, typed: Option<&Typed>) -> Result<AllowedBy, Refusal> {
        let Some(typed) = typed else {
            let is_allowed = kept.is_allowed(self.parts.clock.now());
            return is_allowed.then_some(AllowedBy::Administrator).ok_or(Refusal::Confirmed);
        };
        let recipient = RecoveryKey::parse(&typed.text())?.recipient().to_string();
        let is_it = recipient == kept.recovery.recipient;
        Ok(is_it.then_some(AllowedBy::Key).ok_or(BackupError::Key)?)
    }

    /// A person confirmed the recovery key: the one that waits is in force, or the first one is. Again, it changes nothing.
    pub(crate) fn confirm_recovery_key(&self) -> Result<Told, Refusal> {
        let (_turn, kept) = self.parts.kept.to_change()?;
        let mut kept = kept.ok_or(Refusal::NoRecoveryKey)?;
        if let Some(waiting) = kept.waiting_recovery.take() {
            kept.recovery.recipient = waiting.recipient;
            // The permission was for one key.
            kept.allowed_until = None;
        } else if kept.recovery.is_confirmed {
            return self.told(Some(&kept));
        }
        kept.recovery.is_confirmed = true;
        self.parts.kept.write(&kept)?;
        self.told(Some(&kept))
    }

    /// Forget the recovery key that waits: the one in use stays.
    pub(crate) fn forget_recovery_key(&self) -> Result<(), Refusal> {
        self.change(|kept| Ok(kept.waiting_recovery.take().is_some()))
    }

    /// Allow one new recovery key for a while. It is asked only by an administrator of the computer.
    pub(crate) fn allow_new_recovery_key(&self) -> Result<(), Refusal> {
        let until = instant::written(self.parts.clock.now() + ALLOWED);
        self.change(|kept| {
            if !kept.recovery.is_confirmed {
                return Err(Refusal::NoRecoveryKey);
            }
            kept.allowed_until = Some(until);
            Ok(true)
        })
    }

    /// Make a new installation key and a new signing key for `task`, once. The first is used from the next backup on.
    pub(crate) fn make_computer_keys(&self, task: TaskIdentifier) -> Result<Told, Refusal> {
        let signing = self.draw_signing_key()?;
        self.change(|kept| {
            let task = task.to_string();
            if kept.waiting.as_ref().is_some_and(|waiting| waiting.task == task) {
                return Ok(false);
            }
            kept.waiting = Some(WaitingKeys {
                task,
                installation: Some(WaitingKey::new(InstallationKey::generate().expose(), true)),
                signing: Some(WaitingKey::new(signing, false)),
            });
            Ok(true)
        })?;
        let _asked_again = self.record_keys();
        self.describe()
    }

    /// A person said that the sheet of the check code `fingerprint` is kept: the next backup is signed with its key.
    pub(crate) fn keep_check_code(&self, fingerprint: &str) -> Result<(), Refusal> {
        self.change(|kept| {
            let waiting = kept.waiting.as_mut().and_then(|waiting| waiting.signing.as_mut());
            let waiting = waiting.ok_or(Refusal::Unknown)?;
            // The person may have looked at the sheet of an earlier rotation.
            if fingerprint_of(&waiting.key)? != fingerprint {
                return Err(Refusal::Unknown);
            }
            Ok(!std::mem::replace(&mut waiting.is_used, true))
        })
    }

    /// Note that the backup of the instant `backup` was whole and right, that the keys at these places opened and signed: the first is the one that waits,
    /// when there are two.
    pub(crate) fn prove(&self, backup: &str, opened_by: Option<usize>, signed_by: usize) -> Result<(), Refusal> {
        self.change(|kept| {
            let Some(waiting) = &mut kept.waiting else {
                return Ok(false);
            };
            let mut is_new = false;
            for (waiting, place) in [
                (&mut waiting.installation, opened_by),
                (&mut waiting.signing, Some(signed_by)),
            ] {
                let proved = waiting.as_mut().filter(|waiting| waiting.is_used && place == Some(0));
                if let Some(proved) = proved.filter(|proved| proved.proved_by.iter().all(|known| known != backup)) {
                    proved.proved_by.push(backup.to_owned());
                    is_new = true;
                }
            }
            Ok(is_new)
        })
    }

    /// Put the keys that the backup of the instant `backup` proved in force, once `ornis` keeps that one. With another, nothing.
    pub(crate) fn settle_computer_keys(&self, backup: &str) -> Result<(), Refusal> {
        self.change(|kept| Ok(kept.settle(backup)))
    }

    /// Do `change` to the keys, and write them when it says that it changed something.
    fn change(&self, change: impl FnOnce(&mut KeptKeys) -> Result<bool, Refusal>) -> Result<(), Refusal> {
        let (_turn, kept) = self.parts.kept.to_change()?;
        let mut kept = kept.ok_or(Refusal::NoRecoveryKey)?;
        if change(&mut kept)? {
            self.parts.kept.write(&kept)?;
        }
        Ok(())
    }

    /// Which keys there are, without any of them.
    pub(crate) fn describe(&self) -> Result<Told, Refusal> {
        self.told(self.parts.kept.document()?.as_ref())
    }

    fn told(&self, kept: Option<&KeptKeys>) -> Result<Told, Refusal> {
        let Some(kept) = kept else {
            return Ok(Told {
                is_confirmed: Some(false),
                ..Told::default()
            });
        };
        let waiting = kept.waiting.as_ref().and_then(|waiting| waiting.signing.as_ref());
        Ok(Told {
            is_confirmed: Some(kept.recovery.is_confirmed),
            recipient: Some(kept.recovery.recipient.clone()),
            fingerprint: Some(fingerprint_of(&kept.signing_key)?),
            waiting_fingerprint: waiting.map(|waiting| fingerprint_of(&waiting.key)).transpose()?,
            is_sheet_kept: waiting.map(|waiting| waiting.is_used),
            waiting_recipient: kept.waiting_recovery.as_ref().map(|waiting| waiting.recipient.clone()),
            allowed_by: kept.waiting_recovery.as_ref().map(|waiting| waiting.allowed_by),
            is_allowed: Some(kept.is_allowed(self.parts.clock.now())),
            ..Told::default()
        })
    }
}

/// The check code of the signing key `key`.
fn fingerprint_of(key: &str) -> Result<String, Refusal> {
    let key = SigningKey::parse(key).map_err(|_| DocumentError::Format)?;
    Ok(key.signer().fingerprint().to_hex())
}
