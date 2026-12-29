//! Operation 3 (PRC-5.2): the row of a backup. The updater reads the manifest itself and verifies who signed it: the word of
//! `ornis` alone installs nothing.

use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_backup::{MANIFEST_LIMIT, Manifest, Receiving, Signer, digits};
use ornis_local_call::{CallerKind, Stream};
use ornis_release_files::Sha256;
use ornis_updater_files::Installed;
use serde::Deserialize;
use std::io::Read;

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

impl Updater {
    /// Operation 12: record the check code of a key that signs the backups.
    pub(crate) fn record_signing_key(&self, fingerprint: &str) -> Result<(), Refusal> {
        Sha256::from_lower_hex(fingerprint).ok_or(Refusal::Invalid)?;
        Ok(self.kept.record_signing_key(fingerprint)?)
    }

    /// Let the backup whose manifest `stream` gives be restored over the row `installed`, which has to be the one that made it.
    pub(crate) fn restore_row(
        &self,
        (installed, caller): (&Installed, CallerKind),
        signed: &SignedBy,
        stream: &mut dyn Stream,
    ) -> Result<(), Refusal> {
        let mut receiving = Receiving::new(|| stream.receive());
        let mut manifest = Vec::new();
        (&mut receiving).take(MANIFEST_LIMIT).read_to_end(&mut manifest)?;
        receiving.end().map_err(|_| Refusal::Invalid)?;
        let signer = Signer::parse(&signed.signer).map_err(|_| Refusal::Signature)?;
        // Once an installation is complete, what `ornis` says that a person typed counts for nothing (PRC-5.2, 3).
        let is_typed = !installed.complete || caller == CallerKind::Administrator;
        let check_code = signer.fingerprint().to_hex();
        let is_accepted = self.kept.signing_keys()?.contains(&check_code) || is_typed;
        let is_accepted = is_accepted && check_code == signed.fingerprint;
        let signature = digits::read(&signed.signature).unwrap_or_default();
        if !is_accepted || !signer.has_signed(&manifest, &signature) {
            return Err(Refusal::Signature);
        }
        let row = Manifest::read(&manifest).ok_or(Refusal::Invalid)?.row;
        (row.as_str() == installed.row).then_some(()).ok_or(Refusal::OtherRow)
    }
}
