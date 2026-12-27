//! The signing identities of the modules (CMP-6): the data of this crate is the table of
//! `spec/platform/compatibility-table.md`, so that the two never drift.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_compatibility::{IDENTITIES, OWNER_IDENTIFIER, Project, identity};
use ornis_findings::Module;
use std::path::Path;

/// The rows of the table of CMP-6, each cell without its backticks and its notes in brackets.
fn specification_rows() -> (u64, Vec<[String; 4]>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/platform/compatibility-table.md");
    let text = std::fs::read_to_string(path).expect("the specification is readable");
    let section = text
        .split("## CMP-6")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("the section CMP-6");
    let owner = section
        .split("Owner identifier of every repository: `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .expect("the owner identifier")
        .parse()
        .expect("a number");
    let rows = section
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let cells: Vec<String> = line
                .trim_matches('|')
                .split('|')
                .map(|cell| {
                    let cell = cell.split(" [").next().unwrap_or_default().trim();
                    cell.trim_matches('`').to_owned()
                })
                .collect();
            [cells[0].clone(), cells[1].clone(), cells[2].clone(), cells[3].clone()]
        })
        .collect();
    (owner, rows)
}

fn name(project: Project) -> &'static str {
    match project {
        Project::Ornis => "ornis",
        Project::Module(module) => module.as_str(),
    }
}

#[test]
fn cmp_6_the_identities_are_those_of_the_specification() {
    let (owner, rows) = specification_rows();
    assert_eq!(owner, OWNER_IDENTIFIER);
    assert_eq!(rows.len(), IDENTITIES.len());
    for (row, identity) in rows.iter().zip(IDENTITIES) {
        assert_eq!(row[0], name(identity.project));
        assert_eq!(row[1], identity.repository);
        assert_eq!(row[2], identity.repository_identifier.to_string());
        let workflow = if row[3].starts_with("None yet") {
            None
        } else {
            Some(row[3].as_str())
        };
        assert_eq!(workflow, identity.release_workflow, "{}", row[0]);
        assert_eq!(identity.owner_identifier(), OWNER_IDENTIFIER);
    }
}

#[test]
fn cmp_6_every_project_has_its_own_identity() {
    assert_eq!(identity(Project::Ornis).project, Project::Ornis);
    for module in Module::ALL {
        let found = identity(Project::Module(module));
        assert_eq!(found.project, Project::Module(module));
        assert!(found.repository.ends_with(&format!("/{}", module.as_str())));
    }
    assert_eq!(
        identity(Project::Module(Module::Menura)).release_workflow,
        Some(".github/workflows/release-distribution.yml")
    );
    assert_eq!(
        identity(Project::Module(Module::Nucifraga)).release_workflow,
        Some(".github/workflows/release.yml")
    );
}
