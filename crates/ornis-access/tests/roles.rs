//! The roles, their scopes and their groups (ACS-1).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_access::{
    Assignment, Clients, ProductRole, Scope, UnknownRole, company_ceiling, is_of_scopes, role_mapping, scope_ceiling,
    written,
};
use ornis_findings::Code;

#[test]
fn acs_1_1_there_are_exactly_four_roles_and_any_other_is_refused() {
    let keys = ProductRole::ALL.map(ProductRole::key);
    assert_eq!(keys, ["reader", "author", "administrator", "auditor"]);
    for role in ProductRole::ALL {
        assert_eq!(ProductRole::of_key(role.key()), Ok(role));
    }
    for other in ["", "Reader", "owner", "reader ", "ornis-reader", "administrators"] {
        assert_eq!(ProductRole::of_key(other), Err(UnknownRole), "{other}");
    }
    assert_eq!(UnknownRole.code(), Code::RoleUnknown);
}

#[test]
fn acs_1_2_auditor_is_added_and_never_implied() {
    for role in [ProductRole::Reader, ProductRole::Author, ProductRole::Administrator] {
        assert!(!Assignment::new(role, false).holds(ProductRole::Auditor), "{role:?}");
        let both = Assignment::new(role, true);
        assert_eq!(both.roles(), [role, ProductRole::Auditor]);
        assert!(!both.scopes().is_empty());
    }
    assert_eq!(Assignment::new(ProductRole::Auditor, true), Assignment::Auditor);
    assert_eq!(Assignment::Auditor.roles(), [ProductRole::Auditor]);
}

#[test]
fn acs_1_4_each_role_has_the_scopes_of_the_table() {
    let table = [
        ("reader", "accipiter:discover accipiter:query accipiter:export"),
        (
            "author",
            "accipiter:discover accipiter:query accipiter:export accipiter:background",
        ),
        (
            "administrator",
            "accipiter:discover accipiter:query accipiter:export accipiter:background accipiter:operate accipiter:admin",
        ),
        ("auditor", "accipiter:discover accipiter:audit"),
    ];
    for (key, scopes) in table {
        let role = ProductRole::of_key(key).expect("a role of the table");
        assert_eq!(written(role.scopes()), scopes);
    }
}

/// Case 9d: the groups, alone and with Auditor, with the scopes of both.
#[test]
fn acs_1_8_acs_1_9_case_9d_seven_groups_each_with_the_exact_scopes() {
    let audited = |scopes: &str| format!("{scopes} accipiter:audit");
    let (reader, author) = (
        "accipiter:discover accipiter:query accipiter:export",
        "accipiter:discover accipiter:query accipiter:export accipiter:background",
    );
    let administrator = format!("{author} accipiter:operate accipiter:admin");
    let expected = [
        ("ornis-reader", reader.to_owned()),
        ("ornis-author", author.to_owned()),
        ("ornis-administrator", administrator.clone()),
        ("ornis-auditor", "accipiter:discover accipiter:audit".to_owned()),
        ("ornis-reader-auditor", audited(reader)),
        ("ornis-author-auditor", audited(author)),
        ("ornis-administrator-auditor", audited(&administrator)),
    ];
    let groups = Assignment::ALL.map(|assignment| (assignment.group(), written(&assignment.scopes())));
    assert_eq!(groups, expected.map(|(group, scopes)| (group.to_owned(), scopes)));
}

#[test]
fn acs_1_6_a_group_that_is_not_of_ornis_is_no_role() {
    for assignment in Assignment::ALL {
        assert_eq!(Assignment::of_group(&assignment.group()), Some(assignment));
    }
    for other in [
        "finance-admin",
        "ornis-",
        "ornis-owner",
        "reader",
        "ORNIS-READER",
        "ornis-reader-",
        "ornis-setup",
    ] {
        assert_eq!(Assignment::of_group(other), None, "{other}");
    }
}

/// Case 9c: an Accipiter that does not read the claim has the ceiling of Reader, within what the clients ask for.
#[test]
fn acs_1_8_acs_1_11_case_9c_the_ceiling_is_what_the_clients_ask_and_that_of_reader_without_the_claim() {
    use Scope::{Admin, Audit, Discover, Query};
    assert_eq!(scope_ceiling(true, &[Query, Discover, Query]), [Discover, Query]);
    assert_eq!(
        scope_ceiling(true, &[Admin, Audit, Discover]),
        [Discover, Admin, Audit],
        "with a client for administering it"
    );
    assert_eq!(scope_ceiling(false, &[Admin, Audit, Discover]), [Discover]);
    assert_eq!(scope_ceiling(false, &Scope::ALL), ProductRole::Reader.scopes());
    assert_eq!(scope_ceiling(true, &[]), []);
}

/// Case 9i: whatever a client asks for.
#[test]
fn acs_1_11_case_9i_the_ceiling_of_a_company_never_has_a_scope_that_changes_or_watches_the_installation() {
    use Scope::{Background, Discover, Export, Query};
    assert_eq!(company_ceiling(&Scope::ALL), [Discover, Query, Export, Background]);
    assert_eq!(company_ceiling(&[Query, Discover]), [Discover, Query]);
}

/// Cases 9d and 9h: for each role and each client, the scopes that are of both.
#[test]
fn acs_1_11_case_9d_case_9h_each_token_has_the_scopes_of_the_role_that_its_client_asks_for() {
    let clients = |clients: &[(&str, &[Scope])]| {
        let clients = clients.iter();
        Clients::new(clients.map(|(client, scopes)| ((*client).to_owned(), scopes.to_vec())))
    };
    let two = clients(&[
        ("manager", &[Scope::Audit, Scope::Admin, Scope::Discover]),
        ("viewer", &[Scope::Query, Scope::Discover]),
        ("console", &[]),
    ]);
    let (both, discover) = ("accipiter:discover accipiter:query", "accipiter:discover");
    let table = [
        (Assignment::Reader, discover, both),
        (Assignment::Author, discover, both),
        (Assignment::Administrator, "accipiter:discover accipiter:admin", both),
        (Assignment::Auditor, "accipiter:discover accipiter:audit", discover),
        (Assignment::ReaderAuditor, "accipiter:discover accipiter:audit", both),
        (Assignment::AuthorAuditor, "accipiter:discover accipiter:audit", both),
        (
            Assignment::AdministratorAuditor,
            "accipiter:discover accipiter:admin accipiter:audit",
            both,
        ),
    ];
    for (role, manager, viewer) in table {
        assert_eq!(two.scopes("manager", role).as_deref(), Some(manager), "{role}");
        assert_eq!(two.scopes("viewer", role).as_deref(), Some(viewer), "{role}");
        assert_eq!((two.scopes("console", role), two.scopes("other", role)), (None, None));
        let claims = [("ornis_scopes_manager", manager), ("ornis_scopes_viewer", viewer)];
        let claims = claims.map(|(claim, scopes)| (claim.to_owned(), scopes.to_owned()));
        assert_eq!(two.claims(role), claims);
    }
    // A client whose scopes are none of the role has no claim.
    let auditing = clients(&[("audits", &[Scope::Audit])]);
    assert_eq!(auditing.claims(Assignment::Administrator), []);
    assert_eq!(auditing.claims(Assignment::Auditor).len(), 1);
}

#[test]
fn acs_1_8_acs_1_10_a_claim_that_may_give_scopes_is_known_by_its_name() {
    for claim in ["ornis_scopes", "ornis_scopes_ceyx", "ornis_scopes_"] {
        assert!(is_of_scopes(claim), "{claim}");
    }
    for claim in ["", "groups", "ornis_scope", "ornis_scopesx", "my_ornis_scopes"] {
        assert!(!is_of_scopes(claim), "{claim}");
    }
}

#[test]
fn acs_1_7_a_module_without_an_auditor_gives_it_no_role() {
    let published = ["viewer", "reader", "author", "administrator"].map(str::to_owned);
    let mapping = role_mapping(&published);
    let role = |group: &str| {
        let found = mapping.iter().find(|(known, _)| known == group);
        found.map(|(_, role)| role.as_str())
    };
    assert_eq!(role("ornis-auditor"), None);
    assert_eq!(role("ornis-reader"), Some("reader"));
    assert_eq!(role("ornis-author-auditor"), Some("author"));
    assert_eq!(role("ornis-administrator-auditor"), Some("administrator"));
    assert_eq!(mapping.len(), 6);
    let with_auditor = [&published[..], &["auditor".to_owned()]].concat();
    assert_eq!(role_mapping(&with_auditor).len(), 7);
}

#[test]
fn acs_4_3_only_a_change_that_takes_nothing_away_is_a_raise() {
    use Assignment::{Administrator, Auditor, Author, AuthorAuditor, Reader, ReaderAuditor};
    for (old, new) in [
        (Reader, Author),
        (Reader, Administrator),
        (Author, AuthorAuditor),
        (Auditor, ReaderAuditor),
        (Reader, Reader),
    ] {
        assert!(old.only_adds(new), "{old} {new}");
    }
    for (old, new) in [
        (Author, Reader),
        (Administrator, Author),
        (ReaderAuditor, Reader),
        (Reader, Auditor),
        (AuthorAuditor, Administrator),
    ] {
        assert!(!old.only_adds(new), "{old} {new}");
    }
}
