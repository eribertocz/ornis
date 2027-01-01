//! The two doors of the outside copy (ARC-2.2): the time-stamping services over the network and the folders of a person, each
//! beside the one in memory, with ends that are hostile (BKP-4.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-seals/tests/support/authority.rs"]
mod authority;
#[path = "../../ornis-outbound/tests/support/mod.rs"]
mod network;

use authority::{Authority, now};
use network::{TimerClock, block_on, server_tls, tls};
use ornis::seals::{OWN_FOLDER, SealFolders, SimulatedSealFolders, StampsElsewhere, StoredRoots, SystemSealFolders};
use ornis_configuration::Configuration;
use ornis_durable::{DiskError, FileName, SimulatedDisk};
use ornis_outbound::{List, Outbound, SimulatedNetwork, Stream};
use ornis_random::SystemRandomness;
use ornis_seals::{LONGEST_ANSWER, NoAnswer, Question, SimulatedTimeStamping, TimeStamping, TrustedRoots, answered};
use rustls::ClientConfig;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_rustls::TlsAcceptor;

/// What a service sends to a question: its parts, one after the other, and then nothing for ever.
type Behavior = Arc<dyn Fn(&[u8]) -> Vec<Vec<u8>> + Send + Sync>;

/// The way over a network in memory, whose other end does `behavior`, inside TLS or not.
fn elsewhere(behavior: Behavior, secure: Option<TlsAcceptor>, trusted: Arc<ClientConfig>) -> StampsElsewhere {
    let network = SimulatedNetwork::default();
    let ends = network.clone();
    let door = move |others| {
        let configuration = Configuration::parse(b"").expect("the defaults");
        let list = List::new(&configuration, others);
        let clock = Arc::new(TimerClock::new());
        Outbound::over(&configuration, list, tls(), Box::new(network.clone()), clock)
    };
    let serve = async move {
        loop {
            let Some((_, end)) = ends.opened().pop() else {
                tokio::time::sleep(Duration::from_millis(1)).await;
                continue;
            };
            let mut stream: Box<dyn Stream> = match &secure {
                Some(acceptor) => match acceptor.accept(end).await {
                    Ok(stream) => Box::new(stream),
                    Err(_) => continue,
                },
                None => Box::new(end),
            };
            let mut asked = Vec::new();
            // A question has 69 bytes after its head.
            while !asked.windows(4).any(|end| end == b"\r\n\r\n") || asked.len() < 69 + 4 {
                if stream.read_buf(&mut asked).await.unwrap_or(0) == 0 {
                    break;
                }
            }
            let body = asked
                .windows(4)
                .position(|end| end == b"\r\n\r\n")
                .map_or(0, |end| end + 4);
            let head = String::from_utf8_lossy(&asked[..body]).to_lowercase();
            assert!(
                head.starts_with("post /tsa http/1.1\r\n")
                    && head.contains("content-type: application/timestamp-query")
            );
            let parts = behavior(&asked[body..]);
            tokio::spawn(async move {
                for part in parts {
                    if stream.write_all(&part).await.is_err() {
                        return;
                    }
                }
                std::future::pending::<()>().await;
            });
        }
    };
    // It ends with the program of the test.
    let _serving = std::thread::spawn(move || block_on(serve));
    StampsElsewhere::new(Box::new(door), trusted).within(Duration::from_secs(2))
}

/// The answer of HTTP with this status and `body`.
fn http(status: &str, body: &[u8]) -> Vec<Vec<u8>> {
    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n", body.len());
    vec![head.into_bytes(), body.to_vec()]
}

const PLAIN: &str = "http://stamp.example.com/tsa";
const SECURE: &str = "https://stamp.example.com/tsa";

/// The suite of the door: a right question has a right answer, each time it is asked.
fn conforms(services: &dyn TimeStamping, address: &str, authority: &Authority) {
    for digest in [[1; 32], [2; 32], [2; 32]] {
        let question = Question::draw(digest, &SystemRandomness).expect("a question");
        let answer = services.ask(address, &question.written()).expect("an answer");
        let stamp = answered(&answer, &question, &vec![authority.root()]).expect("right");
        assert_eq!(stamp.instant, now());
    }
}

#[test]
fn arc_2_2_case_4_every_way_to_a_time_stamping_service_passes_the_same_suite() {
    let authority = Arc::new(Authority::new());
    let signs = authority.clone();
    let simulated = SimulatedTimeStamping::new(move |_, question| signs.right(question, now()));
    conforms(&simulated, PLAIN, &authority);
    let signs = authority.clone();
    let behavior: Behavior = Arc::new(move |question| http("200 OK", &signs.right(question, now()).expect("signed")));
    conforms(&elsewhere(behavior.clone(), None, tls()), PLAIN, &authority);
    let (acceptor, trusted) = server_tls("stamp.example.com");
    conforms(
        &elsewhere(behavior.clone(), Some(acceptor.clone()), trusted),
        SECURE,
        &authority,
    );
    // One that does not prove its name is not asked.
    let question = Question::draw([1; 32], &SystemRandomness)
        .expect("a question")
        .written();
    let stranger = elsewhere(behavior, Some(acceptor), tls());
    assert_eq!(stranger.ask(SECURE, &question), Err(NoAnswer::Silent));
}

#[test]
fn bkp_4_7_case_17b_a_hostile_service_gives_no_answer_and_ends_in_time() {
    let question = Question::draw([1; 32], &SystemRandomness)
        .expect("a question")
        .written();
    let asked = |parts: Vec<Vec<u8>>| {
        let times = Arc::new(AtomicUsize::new(0));
        let count = times.clone();
        let behavior: Behavior = Arc::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
            parts.clone()
        });
        let answer = elsewhere(behavior, None, tls()).ask(PLAIN, &question);
        assert_eq!(times.load(Ordering::SeqCst), 1, "asked once: nobody follows a redirect");
        answer
    };
    assert_eq!(
        asked(http("200 OK", &vec![0; LONGEST_ANSWER])),
        Ok(vec![0; LONGEST_ANSWER])
    );
    assert_eq!(
        asked(http("200 OK", &vec![0; LONGEST_ANSWER + 1024])),
        Err(NoAnswer::TooLong)
    );
    let redirect = b"HTTP/1.1 302 Found\r\nLocation: http://stamp.example.com/tsa\r\nContent-Length: 0\r\n\r\n";
    assert_eq!(asked(vec![redirect.to_vec()]), Err(NoAnswer::Status(302)));
    assert_eq!(asked(http("503 Busy", b"")), Err(NoAnswer::Status(503)));
    // Cut, without an end, and silent.
    for parts in [
        vec![b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nhalf".to_vec()],
        vec![b"HTTP/1.1 200 OK\r\n".to_vec()],
        vec![],
    ] {
        assert_eq!(asked(parts), Err(NoAnswer::Silent));
    }
    let nobody = elsewhere(Arc::new(|_| vec![]), None, tls());
    assert_eq!(
        nobody.ask("ftp://stamp.example.com", &question),
        Err(NoAnswer::Silent),
        "no address"
    );
}

/// The suite of the folder of a person, for one that `connect` puts in `chosen`.
fn keeps(folders: &dyn SealFolders, chosen: &Path, connect: impl Fn()) {
    let name = |name: &str| FileName::new(name).expect("a name");
    assert_eq!(
        folders.keep(chosen, &name("a"), b"one"),
        Err(DiskError::Missing),
        "never made here"
    );
    assert_eq!(folders.names(chosen), Err(DiskError::Missing));
    connect();
    assert_eq!(folders.names(chosen), Ok(vec![]));
    for _ in 0..2 {
        assert_eq!(folders.keep(chosen, &name("a"), b"one"), Ok(()));
    }
    assert_eq!(
        folders.keep(chosen, &name("a"), b"other"),
        Err(DiskError::Failed(std::io::ErrorKind::AlreadyExists)),
        "never replaced"
    );
    assert_eq!(folders.keep(chosen, &name("b"), b"two"), Ok(()));
    assert_eq!(folders.names(chosen), Ok(vec![name("a"), name("b")]));
}

#[test]
fn arc_2_2_case_4_every_folder_of_the_seals_passes_the_same_suite() {
    let simulated = SimulatedSealFolders::default();
    let chosen = Path::new("/media/copies");
    keeps(&simulated, chosen, || simulated.connect(chosen, SimulatedDisk::new()));
    simulated.take_out(chosen);
    assert_eq!(simulated.names(chosen), Err(DiskError::Missing));
    let folder = std::env::temp_dir().join(format!("ornis-seal-folders-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("a folder");
    let own = folder.join(OWN_FOLDER);
    keeps(&SystemSealFolders, &folder, || std::fs::create_dir(&own).expect("made"));
    assert_eq!(std::fs::read(own.join("ornis").join("a")).expect("there"), b"one");
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let mode = std::fs::metadata(own.join("ornis"))
            .expect("there")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        // A link in the place of a file, of the folder of `ornis` or of that of the seals leads nowhere.
        let target = folder.join("target");
        std::fs::write(&target, "whole").expect("written");
        symlink(&target, own.join("ornis").join("c")).expect("a link");
        let name = FileName::new("c").expect("a name");
        assert!(SystemSealFolders.keep(&folder, &name, b"three").is_err());
        assert_eq!(std::fs::read(&target).expect("there"), b"whole");
        let elsewhere = folder.join("elsewhere");
        std::fs::rename(own.join("ornis"), &elsewhere).expect("moved");
        symlink(&elsewhere, own.join("ornis")).expect("a link");
        assert_eq!(
            SystemSealFolders.keep(&folder, &name, b"three"),
            Err(DiskError::Refused)
        );
        std::fs::remove_file(own.join("ornis")).expect("removed");
        std::fs::remove_dir(&own).expect("empty");
        symlink(&elsewhere, &own).expect("a link");
        assert_eq!(SystemSealFolders.names(&folder), Err(DiskError::Missing));
    }
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// The roots of this computer, that a test does not change. A container without a store has none.
#[test]
fn bkp_4_7_the_roots_of_the_system_are_read_whole() {
    let Ok(roots) = StoredRoots.roots(&[]) else { return };
    assert!(roots.len() > 10 && roots.iter().all(|root| root.starts_with(&[0x30, 0x82])));
}

/// The issuer of the chain is missing, and its certificate names an address where it would be: Windows does not ask there, because
/// a stranger may have written it (ENG-1.14).
#[cfg(windows)]
#[test]
fn eng_1_14_and_bkp_4_7_windows_never_connects_to_an_address_that_a_certificate_names() {
    use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, CustomExtension, DnType, IsCa, KeyPair};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    listener.set_nonblocking(true).expect("it does not wait");
    let address = format!("http://{}/issuer.cer", listener.local_addr().expect("an address"));
    // AuthorityInfoAccess, with the address of the issuer.
    let place = authority::tagged(0x86, address.as_bytes());
    let kind = authority::tagged(0x06, &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x02]);
    let access = authority::tagged(0x30, &authority::tagged(0x30, &[kind, place].concat()));
    let mut root = CertificateParams::default();
    root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    root.distinguished_name
        .push(DnType::CommonName, "an issuer that nobody brings");
    let root = CertifiedIssuer::self_signed(root, KeyPair::generate().expect("a key")).expect("a root");
    let mut leaf = CertificateParams::default();
    leaf.extended_key_usages = vec![authority::time_stamps()];
    leaf.custom_extensions = vec![CustomExtension::from_oid_content(&[1, 3, 6, 1, 5, 5, 7, 1, 1], access)];
    let leaf = leaf
        .signed_by(&KeyPair::generate().expect("a key"), &root)
        .expect("a certificate");
    let roots = StoredRoots
        .roots(&[leaf.der().to_vec()])
        .expect("the roots of the system");
    assert!(!roots.is_empty());
    let asked = listener.accept().expect_err("nobody connects");
    assert_eq!(asked.kind(), std::io::ErrorKind::WouldBlock);
}
