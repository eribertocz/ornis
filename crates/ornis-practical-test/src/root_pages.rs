//! The root pages (PRT-4.1, NET-2.4): the root certificate as a file at
//! `http://<installation>.local/root`, the only plain HTTP address, and at
//! `http://<installation>.local/` the QR code of that address and the fingerprint.

use crate::result_page::escape;
use crate::server::{Answering, Handler, answer};
use ornis_authority::{Certificate, ROOT_PATH, fingerprint_text, sha256_fingerprint};
use std::sync::Arc;

/// The media type of a certificate file.
pub const CERTIFICATE_TYPE: &str = "application/x-x509-ca-cert";

/// The page of `/`: the QR code and the fingerprint, and nothing else.
pub fn root_page(qr_code_svg: &str, root: &Certificate) -> String {
    let fingerprint = fingerprint_text(&sha256_fingerprint(root));
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"></head><body>{qr_code_svg}<p id=\"fingerprint\">{}</p></body></html>",
        escape(&fingerprint)
    )
}

/// The handler of the root pages.
pub fn root_handler(root: &Certificate, qr_code_svg: &str) -> Handler {
    let certificate = Arc::new(root.der().to_vec());
    let page = Arc::new(root_page(qr_code_svg, root));
    Arc::new(move |request| {
        let response = match (request.method().as_str(), request.uri().path()) {
            ("GET", ROOT_PATH) => answer(200, CERTIFICATE_TYPE, certificate.as_slice()),
            ("GET", "/") => answer(200, "text/html; charset=utf-8", page.as_bytes()),
            _ => answer(404, "text/plain", Vec::new()),
        };
        Box::pin(async move { response }) as Answering
    })
}
