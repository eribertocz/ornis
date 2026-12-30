//! The images of the icon.

/// The icon in one size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Image {
    /// The pixels of each side.
    pub side: usize,
    /// Four bytes for each pixel: red, green, blue, and how opaque it is.
    pub rgba: &'static [u8],
}

/// The icon in every size, the smallest first.
pub const IMAGES: &[Image] = include!(concat!(env!("OUT_DIR"), "/images.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    /// The pixel at `x`, `y`, each from 0 to 1.
    fn pixel(image: &Image, x: f64, y: f64) -> [u8; 4] {
        let place = |part: f64| (part * image.side as f64) as usize;
        let at = 4 * (place(y) * image.side + place(x));
        image.rgba[at..at + 4].try_into().expect("a pixel")
    }

    #[test]
    fn exp_7_7_the_icon_is_the_official_one_in_real_pixels() {
        for image in IMAGES {
            assert_eq!(image.rgba.len(), 4 * image.side * image.side);
            // Its corners are cut round, and its ground is whole at the middle of each edge.
            assert_eq!(pixel(image, 0.0, 0.0)[3], 0, "{}", image.side);
            assert_eq!(pixel(image, 0.5, 0.0), [0x04, 0x36, 0x6B, 0xFF], "{}", image.side);
        }
        let largest = IMAGES.last().expect("an image");
        // The body, the wing, the eye and the beak, which looks to the right.
        for (x, y, color) in [
            (0.45, 0.30, [0xED, 0xF4, 0xFE]),
            (0.45, 0.45, [0x63, 0xAA, 0xEC]),
            (0.58, 0.36, [0x06, 0x27, 0x4E]),
            (0.75, 0.42, [0xFE, 0x84, 0x3D]),
        ] {
            assert_eq!(pixel(largest, x, y)[..3], color, "{x} {y}");
        }
    }
}
