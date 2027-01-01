//! The folder of the backups and how many are kept (BKP-1.8): the only keys that the console changes of them.

use crate::problem::ConfigurationError;
use crate::written::{Place, with_keys};
use std::path::Path;
use toml_edit::Value;

/// The key of the folder, as the record names it.
pub const BACKUP_FOLDER: &str = "backup.folder";
/// The key of the number of daily backups.
pub const BACKUP_DAILY: &str = "backup.daily_kept";
/// The key of the number of weekly ones.
pub const BACKUP_WEEKLY: &str = "backup.weekly_kept";

const FOLDER: Place = ("backup", "folder");
const DAILY: Place = ("backup", "daily_kept");
const WEEKLY: Place = ("backup", "weekly_kept");

/// The file `bytes` whose backups go to `folder`, when there is one, and that keeps `daily` and `weekly` of them, when they are
/// given. The rest is byte for byte as it was, its comments too.
pub fn with_backup(
    bytes: &[u8],
    folder: Option<&Path>,
    (daily, weekly): (Option<u32>, Option<u32>),
) -> Result<Vec<u8>, ConfigurationError> {
    let folder = folder.map(|folder| (FOLDER, Some(Value::from(folder.display().to_string()))));
    let number = |place: Place, number: Option<u32>| number.map(|number| (place, Some(Value::from(i64::from(number)))));
    let keys = [folder, number(DAILY, daily), number(WEEKLY, weekly)];
    with_keys(bytes, keys.into_iter().flatten().collect())
}
