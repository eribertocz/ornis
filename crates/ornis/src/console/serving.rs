//! The console while the program runs: it listens from the moment that it has its certificate, takes each new one without
//! closing a connection, and goes on between two starts of what is behind it.

use super::behind::{Behind, Reached, Shown, Surroundings};
use super::desk::Desk;
use super::pieces::{Following, Probe};
use super::tasks::BegunTasks;
use ornis_clock::Monotonic;
use ornis_console::{Console, Files, Limits, Program, Site, serve};
use rustls::ServerConfig;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;
use tokio::sync::{oneshot, watch};

/// The names of the files of the console, which has no release sheet that gives them.
const CERTIFICATE: &str = "console.tls.certificate";
const KEY: &str = "console.tls.key";
/// The most threads that wait for a disk or a provider at a time: 24 for the persons, 32 for the sign-ins and the confirmations
/// with those that wait for a place, and some for what needs none.
const WORKERS: usize = 64;

/// Listens at an address of this computer.
pub type Listen = Arc<dyn Fn(SocketAddr) -> std::io::Result<TcpListener> + Send + Sync>;

/// Where a console is, and with what it proves its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Its address, as a browser writes it.
    pub site: Site,
    /// Where it listens.
    pub at: SocketAddr,
    /// The folder of its certificate.
    pub secrets: PathBuf,
}

/// The server in its thread. When this is dropped it ends.
struct Serving {
    place: Place,
    /// The files that the certificate in use was read from, whole.
    files: Vec<Vec<u8>>,
    tls: watch::Sender<Arc<ServerConfig>>,
    _stop: oneshot::Sender<()>,
}

#[derive(Default)]
struct Kept {
    place: Option<Place>,
    console: Option<(Site, Arc<Console<Reached>>)>,
    serving: Option<Serving>,
    probes: Option<Following>,
    /// What follows the installation, while it does.
    behind: Option<Arc<Behind>>,
    begun: BegunTasks,
    shown: Arc<Shown>,
}

/// What the program has of its console, from its start to its end.
pub struct ConsolePart {
    /// The pages.
    pub files: Files,
    /// How it listens.
    pub listen: Listen,
    /// How a service is asked whether it answers.
    pub probe: Arc<dyn Probe>,
    /// Where the console and the program meet.
    pub desk: Desk,
    kept: Mutex<Kept>,
}

/// The two files of the certificate; `None` while one is missing.
fn read(secrets: &Path) -> Option<Vec<Vec<u8>>> {
    let files = [CERTIFICATE, KEY].map(|name| std::fs::read(secrets.join(name)).ok());
    files.into_iter().collect()
}

/// TLS with the certificate and the key of `files`. Nothing of a browser is remembered between two connections.
fn tls_of(files: &[Vec<u8>]) -> Option<ServerConfig> {
    let [certificate, key] = files else { return None };
    let chain = CertificateDer::pem_slice_iter(certificate)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let key = PrivateKeyDer::from_pem_slice(key).ok()?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .ok()?;
    let mut tls = tls.with_no_client_auth().with_single_cert(chain, key).ok()?;
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    tls.session_storage = Arc::new(rustls::server::NoServerSessionStorage {});
    tls.send_tls13_tickets = 0;
    Some(tls)
}

/// Serve `console` in a thread of its own until `stop` is dropped.
fn begin<P: Program>(
    console: Arc<Console<P>>,
    listener: TcpListener,
    tls: watch::Receiver<Arc<ServerConfig>>,
    mut stop: oneshot::Receiver<()>,
) -> std::io::Result<()> {
    listener.set_nonblocking(true)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(WORKERS)
        .build()?;
    let go_on = move || {
        runtime.block_on(async move {
            let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
                return;
            };
            let mut serving = std::pin::pin!(serve(console, listener, tls, Limits::CONSOLE));
            std::future::poll_fn(|context| {
                if Pin::new(&mut stop).poll(context).is_ready() {
                    return Poll::Ready(());
                }
                serving.as_mut().poll(context)
            })
            .await;
        });
        // What still waits for a provider is not waited for.
        runtime.shutdown_background();
    };
    std::thread::Builder::new()
        .name("console".to_owned())
        .spawn(go_on)
        .map(drop)
}

impl ConsolePart {
    /// One with the pages `files`, that `listen` opens to the network.
    pub fn new(files: Files, listen: Listen, probe: Arc<dyn Probe>) -> Self {
        Self {
            files,
            listen,
            probe,
            desk: Desk::default(),
            kept: Mutex::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Put `program` behind the console, which is at `place` from now on, with its `probes`.
    pub fn put(
        &self,
        place: Place,
        (doors, monotonic): (&Surroundings, &Arc<dyn Monotonic + Send + Sync>),
        behind: Arc<Behind>,
        probes: Option<Following>,
    ) {
        let mut kept = self.kept();
        // The sessions go on when only what is behind them started again.
        let same = kept.console.take().filter(|(site, _)| *site == place.site);
        let console = same.map(|(_, console)| console).or_else(|| {
            let clocks = (doors.clock.clone(), monotonic.clone());
            Console::new(place.site.clone(), self.files.clone(), clocks, doors.randomness.clone()).map(Arc::new)
        });
        let Some(console) = console else { return };
        kept.shown.take_orders(true);
        console.put(Some(Arc::new(Reached::Whole(behind.clone()))));
        kept.behind = Some(behind);
        kept.console = Some((place.site.clone(), console));
        if kept.serving.as_ref().is_some_and(|serving| serving.place != place) {
            kept.serving = None;
        }
        kept.place = Some(place);
        kept.probes = probes;
        drop(kept);
        self.look();
    }

    /// Take a new certificate, or begin to listen once there is one and the port is free. It is tried again at each look.
    pub(crate) fn look(&self) {
        let mut kept = self.kept();
        if let Some((behind, (_, console))) = kept.behind.clone().zip(kept.console.clone()) {
            drop(kept);
            // A typed key and a new one leave the memory by themselves.
            behind.forget_late(|session| console.lasts(session));
            kept = self.kept();
        }
        let Some((place, (_, console))) = kept.place.clone().zip(kept.console.clone()) else {
            return;
        };
        let Some(files) = read(&place.secrets) else { return };
        if kept.serving.as_ref().is_some_and(|serving| serving.files == files) {
            return;
        }
        // One that cannot be used leaves the one before in its place.
        let Some(tls) = tls_of(&files).map(Arc::new) else {
            return;
        };
        if let Some(serving) = &mut kept.serving {
            serving.files = files;
            serving.tls.send_replace(tls);
            return;
        }
        let Ok(listener) = (self.listen)(place.at) else { return };
        let ((tls, taken), (stop, is_stopped)) = (watch::channel(tls), oneshot::channel());
        if begin(console, listener, taken, is_stopped).is_ok() {
            kept.serving = Some(Serving {
                place,
                files,
                tls,
                _stop: stop,
            });
        }
    }

    /// What outlives one run of what is behind the console: the tasks that it began, and what it showed.
    pub fn remembered(&self) -> (BegunTasks, Arc<Shown>) {
        let kept = self.kept();
        (kept.begun.clone(), kept.shown.clone())
    }

    /// Nothing follows the installation any more. When the program `goes_on` with a task that nothing may follow, the console shows
    /// its progress; otherwise it answers that it cannot. An order that is being done ends ([`has_orders`](Self::has_orders)).
    pub fn leave(&self, goes_on: bool) {
        let mut kept = self.kept();
        kept.probes = None;
        kept.shown.take_orders(false);
        let behind = kept.behind.take().filter(|_| goes_on);
        let meanwhile = behind.map(|behind| Reached::Whole(behind).meanwhile());
        if let Some((_, console)) = &kept.console {
            console.put(meanwhile.map(Arc::new));
        }
    }

    /// Whether an order of before is still being done.
    pub(crate) fn has_orders(&self) -> bool {
        self.kept().shown.has_orders()
    }

    /// The console, once a program was behind it.
    pub fn console(&self) -> Option<Arc<Console<Reached>>> {
        self.kept().console.as_ref().map(|(_, console)| console.clone())
    }
}
