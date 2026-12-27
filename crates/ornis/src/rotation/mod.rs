//! The rotation of the keys (SEC-5) and of the recovery key (BKP-2.11): what `ornis` asks of each program that holds one,
//! as steps of the one engine. It never has the key of the signature, that of the installation nor one of the authority;
//! a client secret and a recovery key pass through its memory once.

mod assistants;
mod backup_keys;
mod certificates;
mod clients;
mod installed;
mod pause;
mod permission;
mod recovery;
mod running;
mod steps;
mod told;

pub use assistants::{RECOVERY_TASK, ROTATION_TASK};
pub use backup_keys::{BackupKeys, ConfirmRecoveryKey, WaitingRecoveryKey};
pub use certificates::{Certificates, Change};
pub use clients::{BUNDLED_ENTRY, ClientPlace, ClientSecrets, EndSessions, ProviderKeys, SigningKey, client_places};
pub use installed::rotations_of;
pub use pause::ModulesPause;
pub use permission::DomainKey;
pub use recovery::{Allowed, NewRecoveryKey, NotAllowed};
pub use running::{NotRotated, Order, Rotated, Rotations, StillToChange};
pub use told::check_code_notice;
