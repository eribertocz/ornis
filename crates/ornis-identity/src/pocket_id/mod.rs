//! Pocket ID 3, the bundled provider (IDP-4.1): the one adapter of IDP-4.4, over its published
//! administration interface. `ornis` never uses its door for assistants, whose tool `search_docs` downloads a
//! page.

mod answers;
mod people;
mod preparation;
mod secrets;
mod way;

pub use people::{PocketId, SecretSource};
pub use preparation::PocketIdPreparation;
pub use way::Way;

use crate::encoding::percent_encode;

/// The path of the persons.
const USERS: &str = "/api/admin/users";
/// The path of the groups.
const GROUPS: &str = "/api/admin/user-groups";

/// The path of the person `subject`, which may hold any character of ASCII.
fn of_user(subject: &str) -> String {
    format!("{USERS}/{}", percent_encode(subject))
}

#[cfg(test)]
mod tests {
    use super::answers::moment;
    use crate::door::ProviderError;
    use std::time::{Duration, SystemTime};

    #[test]
    fn idp_4_11_the_instants_of_the_provider_are_read_with_any_fraction() {
        let second = SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_169_533);
        assert_eq!(moment("2026-12-25T03:32:13Z"), Ok(second));
        assert_eq!(
            moment("2026-12-25T03:32:13.366077234Z"),
            Ok(second + Duration::from_millis(366))
        );
        assert_eq!(
            moment("2026-12-25T03:32:13.5Z"),
            Ok(second + Duration::from_millis(500))
        );
        for other in [
            "",
            "2026-12-25",
            "2026-12-25T03:32:13",
            "2026-12-25T03:32:13+00:00",
            "2026-12-25T03:32:13.Z",
            "x.5Z",
        ] {
            assert_eq!(moment(other), Err(ProviderError::Unintelligible), "{other}");
        }
    }
}
