//! What a person needs to install the root on another device (NET-2.4, PRT-4.1): the address
//! that serves the root, its QR code, and the fingerprint to compare.

use crate::{AuthorityError, Certificate};
use aws_lc_rs::digest::{SHA256, digest};
use ornis_names::{InstallationName, Service, ServiceName};
use qrcode::QrCode;
use qrcode::render::svg;
use std::fmt::Write;

/// The path, on Ceyx's name, where `ornis` serves the root certificate (PRT-4.1).
pub const ROOT_PATH: &str = "/root";
/// The media type of a certificate file.
pub const CERTIFICATE_TYPE: &str = "application/x-x509-ca-cert";

/// The SHA-256 of the DER of `certificate`, the fingerprint a person compares on each device.
pub fn sha256_fingerprint(certificate: &Certificate) -> [u8; 32] {
    let mut fingerprint = [0; 32];
    fingerprint.copy_from_slice(digest(&SHA256, certificate.der()).as_ref());
    fingerprint
}

/// The fingerprint as upper-case hexadecimal pairs separated by colons, `AB:CD:…`, 95
/// characters (NET-2.4).
pub fn fingerprint_text(fingerprint: &[u8; 32]) -> String {
    let mut text = String::with_capacity(95);
    for (index, byte) in fingerprint.iter().enumerate() {
        if index > 0 {
            text.push(':');
        }
        let _written = write!(text, "{byte:02X}");
    }
    text
}

/// The address that serves the root certificate: `http://<installation>.local/root` (PRT-4.1).
pub fn root_address(installation: &InstallationName) -> String {
    format!(
        "http://{}{ROOT_PATH}",
        ServiceName::new(installation, Service::Ceyx).host()
    )
}

/// The QR code that holds only the address of the root (NET-2.4), as an SVG image.
pub fn root_qr_code_svg(installation: &InstallationName) -> Result<String, AuthorityError> {
    let code = QrCode::new(root_address(installation).as_bytes()).map_err(|_| AuthorityError::QrCode)?;
    Ok(code.render::<svg::Color<'_>>().quiet_zone(true).build())
}
