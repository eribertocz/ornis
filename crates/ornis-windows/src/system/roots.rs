//! The store of the roots that this computer trusts (NET-2.5).

use crate::system::accounts::wide;
use std::io;
use windows_sys::Win32::Security::Cryptography::{
    CERT_CHAIN_CONTEXT, CERT_CHAIN_DISABLE_AIA, CERT_CHAIN_PARA, CERT_CONTEXT, CERT_QUERY_ENCODING_TYPE,
    CERT_STORE_ADD_ALWAYS, CERT_STORE_ADD_NEW, CERT_STORE_OPEN_EXISTING_FLAG, CERT_STORE_PROV_MEMORY,
    CERT_STORE_PROV_SYSTEM_W, CERT_STORE_READONLY_FLAG, CERT_SYSTEM_STORE_LOCAL_MACHINE,
    CertAddEncodedCertificateToStore, CertCloseStore, CertDeleteCertificateFromStore, CertDuplicateCertificateContext,
    CertEnumCertificatesInStore, CertFreeCertificateChain, CertFreeCertificateContext, CertGetCertificateChain,
    CertOpenStore, HCERTSTORE, X509_ASN_ENCODING,
};

/// The form of a certificate.
const ENCODING: CERT_QUERY_ENCODING_TYPE = X509_ASN_ENCODING;

/// The open store, closed when it is dropped.
struct Roots(HCERTSTORE);

impl Roots {
    /// Open the store of the roots of this computer, to be changed or only read.
    fn open(is_to_change: bool) -> io::Result<Self> {
        let name = wide("ROOT");
        let mut flags = CERT_SYSTEM_STORE_LOCAL_MACHINE | CERT_STORE_OPEN_EXISTING_FLAG;
        if !is_to_change {
            flags |= CERT_STORE_READONLY_FLAG;
        }
        // SAFETY: the provider takes a zero-terminated name, which lives until the call returns.
        let store = unsafe { CertOpenStore(CERT_STORE_PROV_SYSTEM_W, 0, 0, flags, name.as_ptr().cast()) };
        if store.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(store))
    }

    /// Give `each` every certificate of the store with its DER.
    fn for_each(&self, mut each: impl FnMut(*const CERT_CONTEXT, &[u8]) -> io::Result<()>) -> io::Result<()> {
        let mut current: *mut CERT_CONTEXT = std::ptr::null_mut();
        let mut done = Ok(());
        loop {
            // SAFETY: the store is open; the call frees the certificate given, and gives the next one.
            current = unsafe { CertEnumCertificatesInStore(self.0, current) };
            if current.is_null() {
                return done;
            }
            // SAFETY: the system gives a certificate whose DER has the length that it states and lives as
            // long as the certificate, which the next turn frees.
            let der = unsafe {
                let context = &*current;
                std::slice::from_raw_parts(context.pbCertEncoded, context.cbCertEncoded as usize)
            };
            // Every certificate is given, so that the last call frees the last one.
            if done.is_ok() {
                done = each(current, der);
            }
        }
    }
}

impl Drop for Roots {
    fn drop(&mut self) {
        // SAFETY: the store was opened by `open` and is used no more.
        unsafe { CertCloseStore(self.0, 0) };
    }
}

/// Every root that this computer trusts, in DER.
pub fn root_certificates() -> io::Result<Vec<Vec<u8>>> {
    let mut roots = Vec::new();
    Roots::open(false)?.for_each(|_, der| {
        roots.push(der.to_vec());
        Ok(())
    })?;
    Ok(roots)
}

/// Let Windows bring into its store the public root of the chain of `leaf` through `others`, all in DER: it does it the first
/// time that a chain needs one, from its own list of roots. It never asks an address that a certificate names for an issuer that
/// is missing: nobody trusts the chain yet, and a stranger would choose where Windows connects. What it thinks of the chain says
/// nothing here.
pub fn bring_root_of(leaf: &[u8], others: &[Vec<u8>]) -> io::Result<()> {
    // SAFETY: a store in memory takes no name.
    let store = unsafe { CertOpenStore(CERT_STORE_PROV_MEMORY, 0, 0, 0, std::ptr::null()) };
    if store.is_null() {
        return Err(io::Error::last_os_error());
    }
    let store = Roots(store);
    let add = |der: &[u8], added: *mut *mut CERT_CONTEXT| {
        let length = u32::try_from(der.len()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: the store is open, `der` has `length` bytes, and `added` is empty or a place for one certificate.
        let is_added = unsafe {
            CertAddEncodedCertificateToStore(store.0, ENCODING, der.as_ptr(), length, CERT_STORE_ADD_ALWAYS, added)
        };
        (is_added != 0).then_some(()).ok_or_else(io::Error::last_os_error)
    };
    for other in others {
        add(other, std::ptr::null_mut())?;
    }
    let mut end: *mut CERT_CONTEXT = std::ptr::null_mut();
    add(leaf, &raw mut end)?;
    let asked = CERT_CHAIN_PARA {
        cbSize: u32::try_from(size_of::<CERT_CHAIN_PARA>()).map_err(io::Error::other)?,
        ..Default::default()
    };
    let mut chain: *mut CERT_CHAIN_CONTEXT = std::ptr::null_mut();
    // SAFETY: `end` is the certificate that was added to the open store, `asked` says its size, no time means now, and the chain
    // and the certificate are freed once, here.
    unsafe {
        let nothing = std::ptr::null();
        let engine = std::ptr::null_mut();
        CertGetCertificateChain(
            engine,
            end,
            nothing,
            store.0,
            &raw const asked,
            CERT_CHAIN_DISABLE_AIA,
            nothing.cast(),
            &raw mut chain,
        );
        if !chain.is_null() {
            CertFreeCertificateChain(chain);
        }
        CertFreeCertificateContext(end);
    }
    Ok(())
}

/// Trust the root `der`. One that is there already is a failure.
pub fn trust_root(der: &[u8]) -> io::Result<()> {
    let length = u32::try_from(der.len()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let store = Roots::open(true)?;
    // SAFETY: the store is open, `der` has `length` bytes, and no certificate is asked back.
    let added = unsafe {
        CertAddEncodedCertificateToStore(
            store.0,
            ENCODING,
            der.as_ptr(),
            length,
            CERT_STORE_ADD_NEW,
            std::ptr::null_mut(),
        )
    };
    if added == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Remove every root whose DER `is_it`.
pub fn distrust_roots(is_it: &dyn Fn(&[u8]) -> bool) -> io::Result<()> {
    Roots::open(true)?.for_each(|certificate, der| {
        if !is_it(der) {
            return Ok(());
        }
        // SAFETY: the certificate is of the open store; the deletion frees the copy that is made here, and
        // the one of the walk stays valid for its next step.
        if unsafe { CertDeleteCertificateFromStore(CertDuplicateCertificateContext(certificate)) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })
}
