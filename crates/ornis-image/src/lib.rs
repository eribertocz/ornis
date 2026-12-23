//! The container image of a release (DLV-2.5, DLV-3.3): the OCI image layout archive
//! `<module>-<version>-<platform>.oci.tar` of a Linux platform, read through `ornis-archive`
//! within the limits of DLV-14.11 and never extracted. The program at `files[].program_path`
//! in the tree that all the layers give together (DLV-3.7), once each entry is where a container
//! engine puts it and each blob is what its descriptor says (DLV-3.8), must be, byte for byte, the program of the archive of that platform, and the image must run
//! as `files[].user`, never as root. `ornis` never runs nor rebuilds an image (PRI-1).
#![forbid(unsafe_code)]

mod blobs;
mod check;
mod error;
mod landing;
mod layers;
mod layout;
mod links;
mod missing;
mod path;
mod program;
mod tree;

pub use check::image_findings;
pub use error::ImageError;
pub use layout::{ImageContents, read_image};
pub use missing::missing_image_findings;
pub use program::archive_program_digest;
