//! The brand of the pages of the bundled provider (IDP-3.2): the official drawings as they are (EXP-7.7), and the colors of the page.

use std::collections::BTreeMap;
use std::path::Path;

/// The name of its pages, and the colors of the design tokens: that of an action, and those of the page and of what is on it in
/// each theme. The form is a card on the ground, because with the other form the provider gives the ground a grey of its own.
pub(crate) const BRAND: [(&str, &str); 2] = [
    ("APP_NAME", "Ornis"),
    (
        "APPEARANCE",
        r##"{"primary":"#1463c9","signInLayout":"card","surfaces":{"light":{"background":"#f6f7f9","sidebar":"#f6f7f9","surface":"#ffffff"},"dark":{"background":"#0e1116","sidebar":"#0e1116","surface":"#16191d"}}}"##,
    ),
];

/// A picture of one clear pixel. The provider always shows one over its ground, and no picture has the color of the page in both
/// themes: through this one that color is seen.
const CLEAR: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\
    \x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\
    \x00\x00\x0b\x49\x44\x41\x54\x78\xda\x63\x60\x00\x02\x00\x00\x05\x00\
    \x01\xe9\xfa\xdc\xd8\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

/// An image of the pages.
pub struct Image {
    /// The setting that has its path.
    pub setting: &'static str,
    /// The name of its file.
    pub file: &'static str,
    /// What the file has.
    pub content: &'static [u8],
}

/// Every image that the provider has of `ornis`.
pub const IMAGES: [Image; 4] = [
    Image {
        setting: "BACKGROUND_IMAGE_PATH",
        file: "clear.png",
        content: CLEAR,
    },
    Image {
        setting: "FAVICON_PATH",
        file: "ornis-mark-small.svg",
        content: include_bytes!("../../../spec/behavior/brand/ornis-mark-small.svg"),
    },
    Image {
        setting: "LOGO_DARK_PATH",
        file: "ornis-mark-dark.svg",
        content: include_bytes!("../../../spec/behavior/brand/ornis-mark-dark.svg"),
    },
    Image {
        setting: "LOGO_LIGHT_PATH",
        file: "ornis-mark.svg",
        content: include_bytes!("../../../spec/behavior/brand/ornis-mark.svg"),
    },
];

/// The settings of the images that are in `folder`.
pub(crate) fn settings_of(folder: &Path) -> BTreeMap<String, String> {
    let setting = |image: &Image| (image.setting.to_owned(), folder.join(image.file).display().to_string());
    IMAGES.iter().map(setting).collect()
}
