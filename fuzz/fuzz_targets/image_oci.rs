//! The reader of an OCI image layout archive (DLV-2.5, DLV-3.3), on any bytes: it never panics,
//! whatever the layout, its documents and its layers hold.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_image::read_image;
use std::io::Cursor;

/// The manifest digest of the committed seed `corpus/image_oci/ceyx.oci.tar`.
const MANIFEST: &str = "sha256:2a91487052462912a6b01d848e8683dcf29bbab8ea8d458ebc6c0494e7aa7926";

fuzz_target!(|data: &[u8]| {
    let _ = read_image(&mut Cursor::new(data), MANIFEST, "/usr/local/bin/ceyx");
});
