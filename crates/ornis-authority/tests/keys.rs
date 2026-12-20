//! The keys of the authority are written only with the permissions of PRC-5.4.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use support::authority;

fn scratch(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("ornis-authority-{name}-{}", std::process::id()));
    let _removed = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn prc_5_4_a_key_is_written_only_to_a_new_file() {
    let folder = scratch("new-file");
    let path = folder.join("authority").join("intermediate.key");
    let authority = authority();
    authority.intermediate.key().write_to(&path).expect("written");
    assert_eq!(
        std::fs::read_to_string(&path).expect("read"),
        authority.intermediate.key().expose_pem()
    );
    assert!(
        authority.root_key.write_to(&path).is_err(),
        "an existing file is never replaced"
    );
    std::fs::remove_dir_all(folder).expect("removed");
}

#[cfg(unix)]
#[test]
fn prc_5_4_a_key_file_has_mode_0600_in_a_folder_of_mode_0700() {
    use std::os::unix::fs::PermissionsExt;
    let folder = scratch("modes");
    let path = folder.join("authority").join("root.key");
    authority().root_key.write_to(&path).expect("written");
    let file_mode = std::fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
    let folder_mode = std::fs::metadata(folder.join("authority"))
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(file_mode, 0o600);
    assert_eq!(folder_mode, 0o700);
    std::fs::remove_dir_all(folder).expect("removed");
}
