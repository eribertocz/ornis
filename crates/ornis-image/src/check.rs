//! The image against the archive of its platform and the sheet (DLV-2.5).

use crate::error::ImageError;
use crate::layout::read_image;
use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_release_files::Sha256;
use ornis_release_sheet::ImageDetails;
use std::io::{Read, Seek};

/// The names of root: the user id 0 and the name `root`.
const ROOT: [&str; 2] = ["0", "root"];

/// Whether the user of an image configuration is root: no user, an empty one, or the user `0`
/// or `root`, whatever its group.
fn is_root(user: Option<&str>) -> bool {
    let name = user.and_then(|user| user.split(':').next()).unwrap_or_default();
    name.is_empty() || ROOT.contains(&name)
}

fn mismatch(image_file: &ReleaseFileName) -> Finding {
    Finding::new(Code::ImageMismatch, Rule::DLV_2_5, image_file.clone())
}

/// `ORN_DLV_IMAGE_MISMATCH` (DLV-2.5) for an image whose program at `files[].program_path` is
/// absent or has another SHA-256 than the program of the archive of its platform, or that runs
/// as root or as a user other than `files[].user`. `archive_program` is the SHA-256 of the main
/// program in the archive; `None`, when the archive lacks it, leaves the program uncompared.
/// So is an image that is not what its digests say, or with an entry that a link leads to the
/// program (DLV-3.8). An image refused for a limit or an unsafe entry is that finding instead (DLV-14.11, DLV-3.5).
pub fn image_findings<R: Read + Seek>(
    image_file: &ReleaseFileName,
    image: &mut R,
    details: &ImageDetails,
    archive_program: Option<Sha256>,
) -> Result<Vec<Finding>, ImageError> {
    let contents = match read_image(image, details.digest.as_str(), details.program_path.as_str()) {
        Ok(contents) => contents,
        Err(ImageError::Archive(error)) => {
            return error
                .finding(image_file)
                .map(|finding| vec![finding])
                .ok_or(ImageError::Archive(error));
        }
        Err(ImageError::DigestMismatch | ImageError::DivertedEntry | ImageError::EndlessLink) => {
            return Ok(vec![mismatch(image_file)]);
        }
        Err(error) => return Err(error),
    };
    let user = contents.user.as_deref();
    let wrong_user = is_root(user) || user != Some(details.user.as_str());
    let wrong_program = archive_program.is_some_and(|program| contents.program != Some(program));
    Ok(if wrong_user || wrong_program {
        vec![mismatch(image_file)]
    } else {
        Vec::new()
    })
}
