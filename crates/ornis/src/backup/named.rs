//! What the name of a file of the folder of a person says (BKP-2.1, BKP-5.2).

use super::Kind;
use ornis_backup::{BackupInstant, archive_name, backup_name};

/// The beginnings of the names of a backup and of an archive, and their end.
const BACKUP: &str = "ornis-backup-";
const ARCHIVE: &str = "ornis-archive-";
const END: &str = ".age";

/// What the name `file` of a folder is, and its instant; `None` for any other name.
pub fn named(file: &str) -> Option<(Kind, BackupInstant)> {
    let (kind, rest) = match file.strip_prefix(BACKUP) {
        Some(rest) => (Kind::Backup, rest),
        None => (Kind::Archive, file.strip_prefix(ARCHIVE)?),
    };
    let compact = rest.strip_suffix(END)?;
    let is_plain = compact.len() == 16 && compact.is_ascii();
    let part = |from: usize, to: usize| is_plain.then(|| compact.get(from..to)).flatten();
    let text = format!(
        "{}-{}-{}T{}:{}:{}Z",
        part(0, 4)?,
        part(4, 6)?,
        part(6, 8)?,
        part(9, 11)?,
        part(11, 13)?,
        part(13, 15)?
    );
    let instant = BackupInstant::read(&text)?;
    let name = if kind == Kind::Backup {
        backup_name(instant)
    } else {
        archive_name(instant)
    };
    (name == file).then_some((kind, instant))
}

#[cfg(test)]
mod tests {
    use super::named;
    use crate::backup::Kind;

    #[test]
    fn bkp_5_1_only_the_exact_name_of_a_backup_is_one() {
        assert_eq!(
            named("ornis-backup-20261223T063000Z.age").map(|(kind, _)| kind),
            Some(Kind::Backup)
        );
        assert_eq!(
            named("ornis-archive-20261223T063000Z.age").map(|(kind, _)| kind),
            Some(Kind::Archive)
        );
        for wrong in [
            "",
            "ornis-backup-.age",
            "ornis-backup-20261323T063000Z.age",
            "ornis-backup-20261223T063000Z.age.tmp",
            "ornis-backup-20261223t063000z.age",
            "ornis-backup-2026122ñT06300Z.age",
            "../ornis-backup-20261223T063000Z.age",
            "ornis-unfinished.age",
        ] {
            assert!(named(wrong).is_none(), "{wrong}");
        }
    }
}
