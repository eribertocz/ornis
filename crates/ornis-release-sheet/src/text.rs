//! The texts of the sheet, each its own type, so that one is never taken for another. The
//! schema has already checked each form; these types only carry it.

use serde::Deserialize;

macro_rules! text {
    ($(#[$documentation:meta])* $name:ident) => {
        $(#[$documentation])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// The text as the sheet writes it.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

text!(
    /// An address of the web: `https://…`.
    Url
);
text!(
    /// `source.repository`: `https://github.com/<owner>/<module>` (DLV-4.3).
    RepositoryUrl
);
text!(
    /// `source.tag`: `v<version>` (DLV-4.2).
    Tag
);
text!(
    /// `source.commit`: 40 lower-case hexadecimal digits (DLV-4.2).
    CommitId
);
text!(
    /// `source.release_workflow`: the path of the workflow that signs (DLV-4.3).
    WorkflowPath
);
text!(
    /// `files[].name`: the name of a release file (DLV-3.2).
    FileName
);
text!(
    /// `files[].image_digest`: `sha256:` and 64 hexadecimal digits (DLV-2.5).
    ImageDigest
);
text!(
    /// `files[].program_path`: an absolute path inside an image (DLV-2.5).
    ProgramPath
);
text!(
    /// `files[].user`: `<uid>:<gid>` (DLV-2.5).
    ImageUser
);
text!(
    /// A configuration key in dotted form, such as `server.port` (DLV-6.6).
    ConfigurationKey
);
text!(
    /// `configuration.schema`: a path in the archive (DLV-6.2).
    ArchivePath
);
text!(
    /// A role a module publishes for the mapping of groups (DLV-6.7).
    RoleName
);
text!(
    /// `exit_codes[].meaning` (DLV-7.6).
    ExitMeaning
);
text!(
    /// `state[].name`: unique in the sheet (DLV-9.1).
    StateName
);
text!(
    /// The name of a contract of a module (DLV-5.8).
    ContractName
);
text!(
    /// An advisory identifier (DLV-13.3).
    AdvisoryId
);
