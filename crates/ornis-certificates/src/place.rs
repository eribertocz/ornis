//! The files of the certificate of one service, in its secret folder (PRC-5.7): how a pair takes the place of the one
//! before, so that no cut nor failure leaves a service without a pair that works, and the key of a request while its
//! certificate is asked for (NET-3.9).

use crate::address::Address;
use crate::check::{Accepted, Expected, Invalid, check, installed};
use crate::pem::public_key;
use crate::roots::TrustedRoots;
use rcgen::{CertificateParams, DistinguishedName, KeyPair, PKCS_ECDSA_P256_SHA256};
use std::fmt;
use std::io;
use std::time::SystemTime;
use zeroize::{Zeroize, Zeroizing};

/// What follows the name of a file that waits to take the place of the one before.
const NEXT: &str = ".next";
/// What follows the name of the key while its certificate is asked for.
const ASKED: &str = ".asked";

/// What follows the name of a file that was in use before the certificate of now was loaded.
const BEFORE: &str = ".before";
/// What follows the name of the certificate in the file that says which task loaded it: only that one undoes it.
const TASK: &str = ".task";

/// The secret folder of a service, as the program that writes it sees it.
pub trait SecretFolder {
    /// Why a file was not read or written.
    type Error: From<io::Error>;

    /// The text of the file `name`, or `None` when there is none.
    fn read(&self, name: &str) -> Result<Option<String>, Self::Error>;

    /// Write `files`, each a name and its content: every one is whole beside the old one before the first takes its
    /// place.
    fn write(&self, files: &[(&str, &str)]) -> Result<(), Self::Error>;

    /// Delete the file `name`, if it is there.
    fn remove(&self, name: &str) -> Result<(), Self::Error>;
}

/// Why a certificate was not put in its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPlaced<E, I = Invalid> {
    /// It does not serve: what was there stays.
    Invalid(I),
    /// A file could not be read or written.
    Folder(E),
}

impl<E> From<Invalid> for NotPlaced<E> {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid(invalid)
    }
}

/// The names of the three files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Files {
    /// The certificate and its intermediates.
    pub certificate: String,
    /// Its key.
    pub key: String,
    /// The authorities that the service trusts, when it has such a file.
    pub authorities: Option<String>,
}

/// A certificate that is in its place.
#[derive(Clone, PartialEq, Eq)]
pub struct InPlace {
    /// The leaf and its intermediates, in PEM.
    pub chain: String,
    /// Its first moment.
    pub not_before: SystemTime,
    /// Its last one.
    pub not_after: SystemTime,
    key: Zeroizing<String>,
}

impl fmt::Debug for InPlace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("InPlace")
    }
}

impl InPlace {
    /// Its key, only to be written in the folder of another service of the same installation.
    pub fn expose_key(&self) -> &str {
        &self.key
    }
}

/// The place of the certificate of one service.
pub struct Place<'folder, F> {
    folder: &'folder F,
    files: Files,
}

/// A chain and its key, as two files hold them.
type Pair = (String, Zeroizing<String>);

/// Whether `pair` is a certificate and its own key, whoever it is for.
fn is_whole((chain, key): &Pair) -> bool {
    crate::check::is_of_key(chain, key)
}

impl<'folder, F: SecretFolder> Place<'folder, F> {
    /// The place `files` of `folder`.
    pub const fn new(folder: &'folder F, files: Files) -> Self {
        Self { folder, files }
    }

    fn key(&self, name: &str) -> Result<Option<Zeroizing<String>>, F::Error> {
        Ok(self.folder.read(name)?.map(Zeroizing::new))
    }

    /// The pair whose files have `ending` after their names.
    fn pair(&self, ending: &str) -> Result<Option<Pair>, F::Error> {
        let key = self.key(&format!("{}{ending}", self.files.key))?;
        let chain = self.folder.read(&format!("{}{ending}", self.files.certificate))?;
        Ok(chain.zip(key))
    }

    /// The authorities whose file has `ending` after its name, when the service has such a file.
    fn authorities(&self, ending: &str) -> Result<Option<String>, F::Error> {
        let name = self.files.authorities.as_ref().map(|name| format!("{name}{ending}"));
        name.map_or(Ok(None), |name| self.folder.read(&name))
    }

    /// Put the files of `pair` with `ending` after their names.
    fn write(&self, (chain, key): &Pair, authorities: Option<&str>, ending: &str) -> Result<(), F::Error> {
        let names = [&self.files.key, &self.files.certificate].map(|name| format!("{name}{ending}"));
        let mut files = vec![(names[0].as_str(), key.as_str()), (names[1].as_str(), chain.as_str())];
        let own = self.files.authorities.as_ref().map(|name| format!("{name}{ending}"));
        files.extend(own.as_deref().zip(authorities));
        self.folder.write(&files)
    }

    /// The names of the files, the key first.
    fn names(&self) -> impl Iterator<Item = &String> {
        let names = [&self.files.key, &self.files.certificate];
        names.into_iter().chain(&self.files.authorities)
    }

    /// Delete the files that waited.
    fn forget_next(&self) -> Result<(), F::Error> {
        self.names()
            .try_for_each(|name| self.folder.remove(&format!("{name}{NEXT}")))
    }

    /// End what a cut left in the middle: when the certificate and the key that are there are not a pair, the one that
    /// waited takes their place, and when they are already that one, its authorities do; otherwise it is forgotten.
    pub fn settle(&self) -> Result<(), F::Error> {
        let mut waits = false;
        for name in self.names() {
            waits |= self.key(&format!("{name}{NEXT}"))?.is_some();
        }
        if !waits {
            return Ok(());
        }
        let waiting = self.pair(NEXT)?.filter(is_whole);
        let there = self.pair("")?.filter(is_whole);
        if let Some(waiting) = waiting.filter(|waiting| there.as_ref().is_none_or(|there| there == waiting)) {
            let authorities = self.authorities(NEXT)?;
            // Without the authorities of its service the cut came before all of it waited: nothing took its place yet.
            if self.files.authorities.is_none() || authorities.is_some() {
                self.write(&waiting, authorities.as_deref(), "")?;
            }
        }
        self.forget_next()
    }

    /// The certificate that is there, when it is of the key beside it and for the service `name` of `address`: with
    /// that name alone, or with every name of the address.
    pub fn in_place(&self, address: &Address, name: &str) -> Result<Option<InPlace>, F::Error> {
        self.settle()?;
        let Some((chain, key)) = self.pair("")? else {
            return Ok(None);
        };
        let period = installed(&chain, &key, Expected::Only(name))
            .or_else(|| installed(&chain, &key, Expected::EveryService(address)));
        Ok(period.map(|(not_before, not_after)| InPlace {
            chain,
            not_before,
            not_after,
            key,
        }))
    }

    /// Check `chain` with `key` as `expected` says, and put it in the place of the one before; what does not serve
    /// changes nothing. The same again writes nothing.
    pub fn put(
        &self,
        (chain, key): (&str, &str),
        expected: Expected<'_>,
        roots: &dyn TrustedRoots,
        now: SystemTime,
    ) -> Result<Accepted, NotPlaced<F::Error>> {
        self.settle().map_err(NotPlaced::Folder)?;
        let accepted = check(chain, key, expected, roots, now).map_err(|error| NotPlaced::Folder(error.into()))??;
        let pair = (accepted.chain.clone(), Zeroizing::new(key.to_owned()));
        self.replace(&pair, &accepted.root).map_err(NotPlaced::Folder)?;
        Ok(accepted)
    }

    /// The same as [`Self::put`] of `chain` with `key` for the task `task`, and what was in the place is kept beside it:
    /// until its task has ended, that one may have to come back. The same task again keeps what it kept.
    pub fn load(
        &self,
        (task, chain, key): (&str, &str, &str),
        expected: Expected<'_>,
        roots: &dyn TrustedRoots,
        now: SystemTime,
    ) -> Result<Accepted, NotPlaced<F::Error>> {
        self.settle().map_err(NotPlaced::Folder)?;
        // What does not serve changes nothing, not even what is kept.
        check(chain, key, expected, roots, now).map_err(|error| NotPlaced::Folder(error.into()))??;
        self.remember(task).map_err(NotPlaced::Folder)?;
        self.put((chain, key), expected, roots, now)
    }

    fn task_file(&self) -> String {
        format!("{}{TASK}", self.files.certificate)
    }

    /// Keep what is there beside it for `task`, whose name is written last: with it, all of it is there.
    fn remember(&self, task: &str) -> Result<(), F::Error> {
        let file = self.task_file();
        if self.folder.read(&file)?.as_deref() == Some(task) {
            return Ok(());
        }
        // While it is replaced it is of no task.
        self.folder.remove(&file)?;
        match self.pair("")? {
            Some(there) => self.write(&there, self.authorities("")?.as_deref(), BEFORE)?,
            None => self
                .names()
                .try_for_each(|name| self.folder.remove(&format!("{name}{BEFORE}")))?,
        }
        self.folder.write(&[(&file, task)])
    }

    /// Bring back what was in the place before the task `task` loaded the certificate `loaded`, the SHA-256 of its leaf.
    /// When another one is there, or another task loaded it, that one never took the place, or it is already undone:
    /// nothing changes.
    pub fn unload(&self, task: &str, loaded: &str) -> Result<(), F::Error> {
        self.settle()?;
        let there = self.pair("")?;
        let is_it = there.is_some_and(|(chain, _)| crate::check::fingerprint(&chain).as_deref() == Some(loaded));
        if !is_it || self.folder.read(&self.task_file())?.as_deref() != Some(task) {
            return Ok(());
        }
        match self.pair(BEFORE)?.filter(is_whole) {
            Some(before) => {
                let authorities = self.authorities(BEFORE)?.or(self.authorities("")?);
                self.write(&before, authorities.as_deref(), NEXT)?;
                self.write(&before, authorities.as_deref(), "")?;
                self.forget_next()
            }
            // The certificate goes first: without it there is no pair.
            None => [&self.files.certificate, &self.files.key]
                .into_iter()
                .try_for_each(|name| self.folder.remove(name)),
        }
    }

    fn replace(&self, pair: &Pair, root: &str) -> Result<(), F::Error> {
        let authorities = self.authorities("")?;
        let has_root = self.files.authorities.is_none() || authorities.as_deref() == Some(root);
        if has_root && self.pair("")?.as_ref() == Some(pair) {
            return Ok(());
        }
        // Two files cannot take their places in one step: while they do, the whole pair waits beside them.
        self.write(pair, Some(root), NEXT)?;
        self.write(pair, Some(root), "")?;
        self.forget_next()
    }

    /// The request, in PEM, for a certificate for `name` alone. Its key is made here, and is the same until its
    /// certificate is in its place, so that an order that a cut stopped goes on with it.
    pub fn request(&self, name: &str) -> Result<String, F::Error> {
        let file = format!("{}{ASKED}", self.files.key);
        let asked = self.key(&file)?;
        let known = asked.and_then(|pem| KeyPair::from_pem(&pem).ok());
        let failed = |_| io::Error::from(io::ErrorKind::Other);
        let mut key = match known {
            Some(key) => key,
            None => {
                let mut key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(failed)?;
                let written = self.folder.write(&[(&file, &Zeroizing::new(key.serialize_pem()))]);
                if written.is_err() {
                    key.zeroize();
                }
                written?;
                key
            }
        };
        let request = CertificateParams::new(vec![name.to_owned()]).and_then(|mut params| {
            // The name is only among the alternative ones: that of the subject has room for 64 bytes.
            params.distinguished_name = DistinguishedName::new();
            params.serialize_request(&key)?.pem()
        });
        key.zeroize();
        Ok(request.map_err(failed)?)
    }

    /// Put `chain`, the answer of an authority to the request for `name`, in its place: only when it is of the key of
    /// that request, or, asked again after a cut, of the key that already took its place.
    pub fn issued(
        &self,
        chain: &str,
        name: &str,
        roots: &dyn TrustedRoots,
        now: SystemTime,
    ) -> Result<Accepted, NotPlaced<F::Error>> {
        self.settle().map_err(NotPlaced::Folder)?;
        let file = format!("{}{ASKED}", self.files.key);
        let asked = self.key(&file).map_err(NotPlaced::Folder)?;
        let key = match asked {
            Some(key) => Some(key),
            None => self.key(&self.files.key).map_err(NotPlaced::Folder)?,
        };
        let key = key.filter(|key| public_key(key).is_some()).ok_or(Invalid::OtherKey)?;
        let accepted = self.put((chain, &key), Expected::Only(name), roots, now)?;
        self.folder.remove(&file).map_err(NotPlaced::Folder)?;
        Ok(accepted)
    }
}
