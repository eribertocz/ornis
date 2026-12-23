//! The reader of an OCI image layout archive (DLV-2.5, DLV-3.3, DLV-3.7), on any bytes: it never
//! panics, whatever the layout, its documents and its layers hold. The image asked for is the
//! first digest of the bytes, which in the committed seeds is the one of `index.json`, so that
//! every seed reaches its own layers.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_image::read_image;
use std::io::Cursor;

/// The start of a digest.
const DIGEST: &[u8] = b"sha256:";
/// The length of `sha256:` and 64 hexadecimal digits.
const DIGEST_LENGTH: usize = 71;

/// The first digest of the bytes, or the empty text.
fn first_digest(data: &[u8]) -> &str {
    data.windows(DIGEST.len())
        .position(|window| window == DIGEST)
        .and_then(|start| data.get(start..start + DIGEST_LENGTH))
        .and_then(|digest| std::str::from_utf8(digest).ok())
        .unwrap_or_default()
}

fuzz_target!(|data: &[u8]| {
    let _ = read_image(&mut Cursor::new(data), first_digest(data), "/usr/local/bin/ceyx");
});
