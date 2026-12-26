//! What has a name in a folder that is held open.

/// What a name of a folder is, before it is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameKind {
    /// A folder.
    Folder,
    /// A regular file.
    File,
    /// A link, a device, a pipe or a socket.
    Other,
}
