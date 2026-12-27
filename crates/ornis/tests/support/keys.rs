//! The keys of the invented backup helper, with the rules of the real one (BKP-2.6, BKP-2.8, BKP-2.11), which its own tests
//! prove.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_backup::{InstallationKey, RecoveryKey, SigningKey};
use ornis_random::CountingRandomness;
use serde_json::{Value, json};

/// The keys that a rotation made.
struct Waiting {
    task: String,
    installation: Option<InstallationKey>,
    signing: Option<SigningKey>,
    is_sheet_kept: bool,
    /// Whether a right backup was made with each.
    proved_by: [Vec<String>; 2],
}

/// Every key of the helper.
pub struct Keys {
    pub installation: InstallationKey,
    pub signing: SigningKey,
    /// The public half of the recovery key in use.
    pub recipient: String,
    waiting: Option<Waiting>,
    waiting_recovery: Option<(String, &'static str)>,
    /// Whether an administrator of the computer allows a new recovery key.
    pub is_allowed: bool,
    drawn: u8,
}

fn refused(reason: &str, code: Option<&str>) -> Value {
    json!({ "outcome": "refused", "reason": reason, "code": code })
}

impl Keys {
    pub fn new(recovery: &RecoveryKey) -> Self {
        Self {
            installation: InstallationKey::generate(),
            signing: SigningKey::parse(&"07".repeat(32)).expect("a key"),
            recipient: recovery.recipient().to_string(),
            waiting: None,
            waiting_recovery: None,
            is_allowed: false,
            drawn: 100,
        }
    }

    /// The keys of the next backup, and whether each is one that waits.
    pub fn next(&self) -> ((&InstallationKey, &SigningKey), [bool; 2]) {
        let waiting = self.waiting.as_ref();
        let installation = waiting.and_then(|waiting| waiting.installation.as_ref());
        let signing = waiting.filter(|waiting| waiting.is_sheet_kept);
        let signing = signing.and_then(|waiting| waiting.signing.as_ref());
        (
            (
                installation.unwrap_or(&self.installation),
                signing.unwrap_or(&self.signing),
            ),
            [installation.is_some(), signing.is_some()],
        )
    }

    /// Every key that opens and that signs, that of the next backup first.
    pub fn all(&self) -> (Vec<&InstallationKey>, Vec<&SigningKey>) {
        let ((installation, signing), [other, another]) = self.next();
        let installations = [installation].into_iter().chain(other.then_some(&self.installation));
        let signings = [signing].into_iter().chain(another.then_some(&self.signing));
        (installations.collect(), signings.collect())
    }

    /// A right backup was opened and signed by the keys at these places.
    pub fn prove(&mut self, backup: &str, places: [Option<usize>; 2]) {
        let (_, waits) = self.next();
        if let Some(waiting) = &mut self.waiting {
            for ((proved, place), waits) in waiting.proved_by.iter_mut().zip(places).zip(waits) {
                if waits && place == Some(0) {
                    proved.push(backup.to_owned());
                }
            }
        }
    }

    pub fn has_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn has_waiting_recovery(&self) -> bool {
        self.waiting_recovery.is_some()
    }

    fn describe(&self) -> Value {
        let signing = self.waiting.as_ref().and_then(|waiting| waiting.signing.as_ref());
        let mut told = json!({
            "is_confirmed": true,
            "fingerprint": self.signing.signer().fingerprint().to_hex(),
            "recipient": self.recipient,
            "is_allowed": self.is_allowed,
        });
        if let (Some(signing), Some(waiting)) = (signing, &self.waiting) {
            told["waiting_fingerprint"] = json!(signing.signer().fingerprint().to_hex());
            told["is_sheet_kept"] = json!(waiting.is_sheet_kept);
        }
        if let Some((recipient, allowed_by)) = &self.waiting_recovery {
            told["waiting_recipient"] = json!(recipient);
            told["allowed_by"] = json!(allowed_by);
        }
        told
    }

    fn make_recovery(&mut self, typed: &Value) -> Result<Value, Value> {
        let allowed_by = match typed.as_str().map(RecoveryKey::parse) {
            Some(Ok(key)) if key.recipient().to_string() == self.recipient => "key",
            Some(_) => return Err(refused("key", Some("ORN_BKP_KEY_WRONG"))),
            None if self.is_allowed => "administrator",
            None => return Err(refused("confirmed", None)),
        };
        let recovery = RecoveryKey::generate();
        self.waiting_recovery = Some((recovery.recipient().to_string(), allowed_by));
        let mut told = self.describe();
        told["recovery_key"] = json!(recovery.expose().as_str());
        Ok(told)
    }

    fn settle(&mut self, backup: &str) {
        let Some(waiting) = &mut self.waiting else { return };
        let [installation, signing] = [0, 1].map(|key| waiting.proved_by[key].iter().any(|known| known == backup));
        if let Some(key) = waiting.installation.take_if(|_| installation) {
            self.installation = key;
        }
        if let Some(key) = waiting.signing.take_if(|_| signing) {
            self.signing = key;
        }
        if waiting.installation.is_none() && waiting.signing.is_none() {
            self.waiting = None;
        }
    }

    /// The answer to `operation` of `task`, when it is one of the keys.
    pub fn answer(&mut self, task: &str, operation: &Value) -> Option<Result<Value, Value>> {
        match operation["kind"].as_str().expect("a kind") {
            "describe" => {}
            "make-recovery-key" => return Some(self.make_recovery(&operation["recovery"])),
            "forget-recovery-key" => self.waiting_recovery = None,
            "confirm-recovery-key" => {
                if let Some((recipient, _)) = self.waiting_recovery.take() {
                    (self.recipient, self.is_allowed) = (recipient, false);
                }
            }
            "make-computer-keys" => {
                if self.waiting.as_ref().is_none_or(|waiting| waiting.task != task) {
                    self.drawn += 1;
                    let signing = SigningKey::draw(&CountingRandomness::starting_at(self.drawn)).expect("a key");
                    self.waiting = Some(Waiting {
                        task: task.to_owned(),
                        installation: Some(InstallationKey::generate()),
                        signing: Some(signing),
                        is_sheet_kept: false,
                        proved_by: Default::default(),
                    });
                }
            }
            "keep-check-code" => {
                let code = operation["fingerprint"].as_str().expect("a check code");
                let waiting = self.waiting.as_mut().filter(|waiting| {
                    let signing = waiting.signing.as_ref();
                    signing.is_some_and(|signing| signing.signer().fingerprint().to_hex() == code)
                });
                match waiting {
                    Some(waiting) => waiting.is_sheet_kept = true,
                    None => return Some(Err(refused("unknown", None))),
                }
            }
            "settle-computer-keys" => self.settle(operation["backup"].as_str().expect("an instant")),
            _ => return None,
        }
        Some(Ok(self.describe()))
    }
}
