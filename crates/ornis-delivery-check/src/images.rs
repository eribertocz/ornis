//! The images of a release (DLV-2.5): the images the sheet requires, and each present image
//! read with `ornis-image` against its entry in the sheet and the main program of the archive
//! of its platform.

use crate::directory::ReleaseDirectory;
use crate::incomplete;
use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_image::{ImageError, image_findings, missing_image_findings};
use ornis_release_files::{FileKind, NamedFile, Sha256};
use ornis_release_sheet::{FileRole, ReleaseSheet};

/// The findings of the images: `ORN_DLV_MISSING_IMAGE` for every image the sheet requires and
/// the files lack, then the findings of every present image the sheet lists. `main_program`
/// gives the SHA-256 of the main program in the archive of a platform, when it holds one.
pub(crate) fn image_check(
    directory: &ReleaseDirectory,
    sheet: &ReleaseSheet,
    files: &[NamedFile],
    main_program: &dyn Fn(&NamedFile) -> Option<Sha256>,
) -> Vec<Finding> {
    let mut findings = missing_image_findings(sheet, files);
    for image in files.iter().filter(|file| matches!(file.kind(), FileKind::Image(_))) {
        findings.extend(one_image(directory, sheet, image, main_program(image)));
    }
    findings
}

/// The findings of one present image; none when the sheet does not list it as an image, which
/// the listing of DLV-5.4 reports.
fn one_image(
    directory: &ReleaseDirectory,
    sheet: &ReleaseSheet,
    image: &NamedFile,
    archive_program: Option<Sha256>,
) -> Vec<Finding> {
    let name = image.name();
    let details = sheet.files().iter().find_map(|entry| match &entry.role {
        FileRole::Image(details) if entry.name.as_str() == name => Some(details),
        _ => None,
    });
    let (Some(details), Some(file_name)) = (details, ReleaseFileName::new(name.as_str())) else {
        return Vec::new();
    };
    let mut file = match directory.open_file(&name) {
        Ok(file) => file,
        Err(_) => return vec![incomplete(file_name)],
    };
    match image_findings(&file_name, &mut file, details, archive_program) {
        Ok(findings) => findings,
        Err(
            ImageError::ManifestNotFound
            | ImageError::BlobNotFound
            | ImageError::DigestMismatch
            | ImageError::DivertedEntry
            | ImageError::EndlessLink,
        ) => {
            vec![Finding::new(Code::ImageMismatch, Rule::DLV_2_5, file_name)]
        }
        Err(ImageError::Archive(_) | ImageError::Invalid | ImageError::UnsupportedLayer) => {
            vec![incomplete(file_name)]
        }
    }
}
