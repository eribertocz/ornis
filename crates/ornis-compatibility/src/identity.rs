//! The signing identities of the modules (CMP-6), copied from
//! `spec/platform/compatibility-table.md`; a test compares them with that table.

use ornis_findings::Module;

/// The numeric identifier of the owner of every repository (CMP-6).
pub const OWNER_IDENTIFIER: u64 = 63_833_131;

/// What signs a release: `ornis` itself or a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Project {
    /// `ornis`.
    Ornis,
    /// A module of the platform.
    Module(Module),
}

/// The identity CMP-6 records for a project: its repository, the numeric identifier of the
/// repository and the path of its release workflow, `None` while it has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    /// The project.
    pub project: Project,
    /// `https://github.com/<owner>/<name>`.
    pub repository: &'static str,
    /// The numeric identifier of the repository.
    pub repository_identifier: u64,
    /// The path of the release workflow that signs, `None` while the project publishes none.
    pub release_workflow: Option<&'static str>,
}

impl Identity {
    /// The numeric identifier of the owner of the repository.
    pub const fn owner_identifier(&self) -> u64 {
        OWNER_IDENTIFIER
    }
}

/// The release workflow of every project that has one.
const RELEASE_WORKFLOW: &str = ".github/workflows/release.yml";

/// The identities of CMP-6, in the order of its table.
pub const IDENTITIES: [Identity; 6] = [
    Identity {
        project: Project::Ornis,
        repository: "https://github.com/eribertocz/ornis",
        repository_identifier: 1_472_578_545,
        release_workflow: Some(RELEASE_WORKFLOW),
    },
    Identity {
        project: Project::Module(Module::Mergus),
        repository: "https://github.com/eribertocz/mergus",
        repository_identifier: 1_464_808_678,
        release_workflow: Some(RELEASE_WORKFLOW),
    },
    Identity {
        project: Project::Module(Module::Menura),
        repository: "https://github.com/eribertocz/menura",
        repository_identifier: 1_459_400_766,
        release_workflow: Some(".github/workflows/release-distribution.yml"),
    },
    Identity {
        project: Project::Module(Module::Accipiter),
        repository: "https://github.com/eribertocz/accipiter",
        repository_identifier: 1_472_577_652,
        release_workflow: Some(RELEASE_WORKFLOW),
    },
    Identity {
        project: Project::Module(Module::Ceyx),
        repository: "https://github.com/eribertocz/ceyx",
        repository_identifier: 1_486_249_629,
        release_workflow: Some(RELEASE_WORKFLOW),
    },
    Identity {
        project: Project::Module(Module::Nucifraga),
        repository: "https://github.com/eribertocz/nucifraga",
        repository_identifier: 1_486_250_199,
        release_workflow: Some(RELEASE_WORKFLOW),
    },
];

/// The identity CMP-6 records for a project.
pub const fn identity(project: Project) -> &'static Identity {
    match project {
        Project::Ornis => &IDENTITIES[0],
        Project::Module(Module::Mergus) => &IDENTITIES[1],
        Project::Module(Module::Menura) => &IDENTITIES[2],
        Project::Module(Module::Accipiter) => &IDENTITIES[3],
        Project::Module(Module::Ceyx) => &IDENTITIES[4],
        Project::Module(Module::Nucifraga) => &IDENTITIES[5],
    }
}
