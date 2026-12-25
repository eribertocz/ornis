//! The only outbound connection of the program (PRT-2.5): the download of the candidate's file
//! from its own release (PRT-3.1), over HTTPS with the public roots of the system.

use crate::http::{Request, exchange};
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;
use std::io;
use std::sync::Arc;
use tokio::runtime::Handle;

/// The hosts a download may reach: the release of the candidate and the hosts its addresses
/// redirect to.
pub const ALLOWED_HOSTS: [&str; 3] = [
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// The most redirects a download follows.
pub const MOST_REDIRECTS: usize = 5;

/// A source of the files of the candidates.
pub trait Fetch {
    /// The file at the address `url`.
    fn fetch(&self, url: &str) -> io::Result<Vec<u8>>;
}

/// The host and the path of an HTTPS address of one of [`ALLOWED_HOSTS`], with no port and no
/// user information.
pub fn allowed_target(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find('/').unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    let path = if path.is_empty() { "/" } else { path };
    ALLOWED_HOSTS.contains(&host).then_some((host, path))
}

/// The download over HTTPS of the files of the candidates' releases.
pub struct Download {
    runtime: Handle,
    config: Arc<ClientConfig>,
}

impl Download {
    /// A download that trusts the public roots of the system, run on `runtime`.
    pub fn new(runtime: Handle) -> io::Result<Self> {
        let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .and_then(BuilderVerifierExt::with_platform_verifier)
            .map_err(io::Error::other)?
            .with_no_client_auth();
        Ok(Self {
            runtime,
            config: Arc::new(config),
        })
    }

    /// The body of `url`, following redirects only to [`ALLOWED_HOSTS`].
    async fn get(&self, url: &str) -> io::Result<Vec<u8>> {
        let mut current = url.to_owned();
        for _ in 0..=MOST_REDIRECTS {
            let (host, path) =
                allowed_target(&current).ok_or_else(|| io::Error::from(io::ErrorKind::PermissionDenied))?;
            let address = tokio::net::lookup_host((host, 443))
                .await?
                .next()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            let answer = exchange(Arc::clone(&self.config), address, host, &Request::get(path)).await?;
            match (answer.status, answer.header("location")) {
                (200, _) => return Ok(answer.body),
                (301 | 302 | 303 | 307 | 308, Some(location)) => current = location.to_owned(),
                _ => return Err(io::Error::other("unexpected answer")),
            }
        }
        Err(io::Error::other("too many redirects"))
    }
}

impl Fetch for Download {
    fn fetch(&self, url: &str) -> io::Result<Vec<u8>> {
        self.runtime.block_on(self.get(url))
    }
}
