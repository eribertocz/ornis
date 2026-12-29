//! Operation 3 (PRC-5.2): the row of a backup. The updater reads the manifest itself and verifies who signed it: the word of
//! `ornis` alone installs nothing.

use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_backup::{MANIFEST_LIMIT, Manifest, Signer};
use ornis_local_call::{CallerKind, Stream};
use ornis_updater_files::Installed;
use serde::Deserialize;

/// Who signed the manifest of a backup (operation 3): the updater verifies each part by itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedBy {
    /// The public key, as hexadecimal digits.
    pub signer: String,
    /// The signature of exactly the bytes of the manifest, in the same way.
    pub signature: String,
    /// The check code of the sheet, which a person typed (BKP-5.1).
    pub fingerprint: String,
}

/// Everything that `stream` gives, up to the empty piece that says that nothing was cut (ARC-1.3).
fn received(stream: &mut dyn Stream) -> Result<Vec<u8>, Refusal> {
    let mut manifest = Vec::new();
    loop {
        let piece = stream.receive()?;
        if piece.is_empty() {
            return Ok(manifest);
        }
        if manifest.len() as u64 + piece.len() as u64 > MANIFEST_LIMIT {
            return Err(Refusal::Invalid);
        }
        manifest.extend(piece);
    }
}

/// The bytes that the hexadecimal digits `text` say.
fn bytes(text: &str) -> Option<Vec<u8>> {
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    let byte = |pair: &[u8; 2]| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
    rest.is_empty().then(|| pairs.iter().map(byte).collect())?
}

impl Updater {
    /// Let the backup whose manifest `stream` gives be restored over the row `installed`, which has to be the one that made it.
    pub(crate) fn restore_row(
        &self,
        (installed, caller): (&Installed, CallerKind),
        signed: &SignedBy,
        stream: &mut dyn Stream,
    ) -> Result<(), Refusal> {
        let manifest = received(stream)?;
        let signer = Signer::parse(&signed.signer).map_err(|_| Refusal::Signature)?;
        // Once an installation is complete, what `ornis` says that a person typed counts for nothing (PRC-5.2, 3).
        let is_typed = !installed.complete || caller == CallerKind::Administrator;
        let is_accepted = is_typed && signer.fingerprint().to_hex() == signed.fingerprint;
        let signature = bytes(&signed.signature).unwrap_or_default();
        if !is_accepted || !signer.has_signed(&manifest, &signature) {
            return Err(Refusal::Signature);
        }
        let row = Manifest::read(&manifest).ok_or(Refusal::Invalid)?.row;
        (row.as_str() == installed.row).then_some(()).ok_or(Refusal::OtherRow)
    }
}
