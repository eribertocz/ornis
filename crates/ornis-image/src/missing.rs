//! A release without the image DLV-2.5 requires.

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_release_files::{FileKind, ImagePlatform, NamedFile, Platform};
use ornis_release_sheet::{DeliveryKind, ReleaseSheet};

/// Whether the release must publish images: a `service`, and a `tool` with `commands.serve`.
fn needs_images(sheet: &ReleaseSheet) -> bool {
    match sheet.kind() {
        DeliveryKind::Service => true,
        DeliveryKind::Tool => sheet.commands().serve.is_some(),
    }
}

/// `ORN_DLV_MISSING_IMAGE` (DLV-2.5) for every Linux platform whose image is not among the
/// files, naming the expected image: `linux-x86-64` always, and `linux-arm64` when the sheet
/// publishes that archive, for a `service` and for a `tool` with `commands.serve`.
pub fn missing_image_findings(sheet: &ReleaseSheet, files: &[NamedFile]) -> Vec<Finding> {
    if !needs_images(sheet) {
        return Vec::new();
    }
    let published = |platform: &ImagePlatform| {
        *platform == ImagePlatform::LinuxX64 || sheet.platforms().contains(&Platform::LinuxArm64)
    };
    [ImagePlatform::LinuxX64, ImagePlatform::LinuxArm64]
        .into_iter()
        .filter(published)
        .map(|platform| NamedFile::new(sheet.module(), sheet.version().clone(), FileKind::Image(platform)))
        .filter(|image| !files.contains(image))
        .filter_map(|image| ReleaseFileName::new(image.name()))
        .map(|image| Finding::new(Code::MissingImage, Rule::DLV_2_5, image))
        .collect()
}
