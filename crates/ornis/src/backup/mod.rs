//! The backups of the installation (BKP): `ornis` decides when, and the backup helper reads and encrypts. What this program
//! receives is a file that it cannot open.

mod call;
mod choosing;
mod doors;
mod installed;
pub(crate) mod keeping;
mod kept;
mod making;
mod named;
mod plan;
mod running;
pub(crate) mod steps;
mod stream;
mod testing;
mod told;
mod volumes;
mod worker;

pub use call::{AllowedBy, Answer, Ask, HelperError, NoPieces, Outcome, ask};
pub use choosing::{NotAllowed, NotChosen, WantedFolder, allow_folder};
pub use doors::{AskInstallation, BackupDoors, FOLDER_FILE, Stopped, folder_identifier};
pub(crate) use doors::{OWN_PART, failure_of};
pub use installed::{backups_of, doors_of};
pub use kept::{BACKUPS_FILE, Backups as KeptBackups, BackupsFile, Ended, KeptBackup, KeptFolder, Kind, Tested};
pub use making::{BACKUP_TASK, Backups, Keep, NotMade};
pub use named::named;
pub use plan::{Copied, How, Paused, Plan};
pub use running::{Maker, RunningBackups, Work};
pub use steps::UNFINISHED;
pub(crate) use stream::Reading;
pub use testing::NotTested;
pub use told::{told_of, told_of_test};
pub use volumes::{OWN_FOLDER, SimulatedVolumes, SystemVolumes, Unfinished, Volumes};
