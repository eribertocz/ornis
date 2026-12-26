//! The suite of the local call, which every implementation passes, the one of the tests included
//! (ARC-2.2), and what only the real ones can meet.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_local_call::{CallError, Caller, CallerKind, MESSAGE_LIMIT, Pieces, Receiver, Stream, simulated_line};
use std::io::ErrorKind;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Whether each end is of the account that the other expects.
#[derive(Clone, Copy)]
struct Accounts {
    caller_is_allowed: bool,
    receiver_is_expected: bool,
}

const RIGHT: Accounts = Accounts {
    caller_is_allowed: true,
    receiver_is_expected: true,
};

/// A caller that also sends bytes that are no message.
trait AnyCaller: Caller {
    fn raw(&self, bytes: &[u8]) -> Result<Vec<u8>, CallError>;
}

impl AnyCaller for ornis_local_call::SimulatedCaller {
    fn raw(&self, bytes: &[u8]) -> Result<Vec<u8>, CallError> {
        self.call_raw(bytes)
    }
}

type Line = (Arc<dyn AnyCaller>, Box<dyn Receiver>);
type Make<'suite> = &'suite dyn Fn(Accounts) -> Line;

/// Do `ask` while the receiver serves `connections` of them, and what the receiver said of each.
/// It answers a message with its bytes, the last one first.
fn during<T>(
    line: Line,
    connections: usize,
    ask: impl FnOnce(&dyn AnyCaller) -> T,
) -> (T, Vec<Result<(), CallError>>, usize) {
    let (caller, mut receiver) = line;
    let served = Arc::new(AtomicUsize::new(0));
    let count = served.clone();
    let serving = std::thread::spawn(move || {
        let mut serve = |message: &[u8]| {
            count.fetch_add(1, Ordering::SeqCst);
            message.iter().rev().copied().collect()
        };
        (0..connections)
            .map(|_| receiver.serve_next(&mut serve))
            .collect::<Vec<_>>()
    });
    let asked = ask(caller.as_ref());
    drop(caller);
    let said = serving.join().expect("the receiver ends");
    (asked, said, served.load(Ordering::SeqCst))
}

/// The suite.
fn conforms(make: Make<'_>) {
    // A message, an empty one and the largest are answered.
    let large = vec![b'x'; MESSAGE_LIMIT];
    let (answers, said, served) = during(make(RIGHT), 3, |caller| {
        [&b"abc"[..], b"", &large].map(|message| caller.call(message))
    });
    assert_eq!(answers, [Ok(b"cba".to_vec()), Ok(vec![]), Ok(large)]);
    assert_eq!((said, served), (vec![Ok(()); 3], 3));

    // A caller of another account: nothing done.
    let stranger = Accounts {
        caller_is_allowed: false,
        ..RIGHT
    };
    let (answer, said, served) = during(make(stranger), 1, |caller| caller.call(b"abc"));
    assert!(answer.is_err(), "{answer:?}");
    assert_eq!((said, served), (vec![Err(CallError::Stranger)], 0));

    // Messages that are too large, or that end before their length, and then a good one.
    let declared = |length: usize, bytes: &[u8]| {
        let mut message = u32::try_from(length).expect("a length").to_be_bytes().to_vec();
        message.extend_from_slice(bytes);
        message
    };
    let two_mebibytes = 2 * MESSAGE_LIMIT;
    let (answers, said, served) = during(make(RIGHT), 4, |caller| {
        assert_eq!(caller.call(&vec![b'x'; two_mebibytes]), Err(CallError::TooLarge));
        let refused = [declared(two_mebibytes, b"abc"), declared(4, b"abc"), vec![0, 0]];
        for bytes in refused {
            assert!(caller.raw(&bytes).is_err());
        }
        caller.call(b"abc")
    });
    assert_eq!(answers, Ok(b"cba".to_vec()));
    let refused = [CallError::TooLarge, CallError::Closed, CallError::Closed].map(Err);
    assert_eq!((&said[..3], &said[3], served), (&refused[..], &Ok(()), 1));
    conforms_with_a_stream(make);
}

/// What the caller gives, and what it takes: at most so many pieces.
struct Kept {
    gives: Vec<Vec<u8>>,
    taken: Vec<Vec<u8>>,
    most: usize,
}

impl Pieces for Kept {
    fn take(&mut self, piece: &[u8]) -> std::io::Result<()> {
        if self.taken.len() == self.most {
            return Err(ErrorKind::StorageFull.into());
        }
        self.taken.push(piece.to_vec());
        Ok(())
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        Ok(if self.gives.is_empty() {
            Vec::new()
        } else {
            self.gives.remove(0)
        })
    }
}

/// Answer `refuse` at once, and otherwise give back every piece that comes, then their number.
fn echo(message: &[u8], stream: &mut dyn Stream) -> std::io::Result<Vec<u8>> {
    let mut count = 0;
    if message == b"refuse" {
        return Ok(vec![count]);
    }
    loop {
        let piece = stream.receive()?;
        if piece.is_empty() {
            break;
        }
        stream.send(&piece)?;
        count += 1;
    }
    Ok(vec![count])
}

/// The part of the suite with a content beside the call (ARC-1.3).
fn conforms_with_a_stream(make: Make<'_>) {
    let (caller, mut receiver) = make(RIGHT);
    let serving = std::thread::spawn(move || {
        let mut served = Vec::new();
        for _ in 0..4 {
            let said = receiver.serve_next_with(&mut |caller, message, stream| {
                assert_eq!(caller, CallerKind::Account);
                let echoed = echo(message, stream);
                served.push(echoed.as_ref().map(Vec::clone).map_err(std::io::Error::kind));
                echoed.unwrap_or_default()
            });
            served.push(said.map(|()| Vec::new()).map_err(|_| ErrorKind::Other));
        }
        served
    });
    let pieces = [vec![1; MESSAGE_LIMIT], b"abc".to_vec(), vec![2; MESSAGE_LIMIT]];
    let ask = |message: &[u8], gives: &[Vec<u8>], most| {
        let gives = gives.to_vec();
        let mut kept = Kept {
            gives,
            taken: Vec::new(),
            most,
        };
        (caller.call_with(message, &mut kept), kept.taken)
    };
    assert_eq!(ask(b"echo", &pieces, 9), (Ok(vec![3]), pieces.to_vec()));
    // A refusal comes before the content.
    assert_eq!(ask(b"refuse", &pieces, 9), (Ok(vec![0]), vec![]));
    // The disk of the caller fills up in the middle: the call ends, and the receiver learns it.
    let full = ask(b"echo", &pieces, 1);
    assert_eq!(
        (full.0, full.1.len()),
        (Err(CallError::Failed(ErrorKind::StorageFull)), 1)
    );
    let large = vec![vec![1; MESSAGE_LIMIT + 1]];
    assert_eq!(ask(b"echo", &large, 9).0, Err(CallError::TooLarge));
    assert_eq!(
        caller.call_with(&vec![0; MESSAGE_LIMIT + 1], &mut nothing()),
        Err(CallError::TooLarge)
    );
    let served = serving.join().expect("the receiver ends");
    let nothing = Ok(Vec::new());
    assert_eq!(served[..4], [Ok(vec![3]), nothing.clone(), Ok(vec![0]), nothing]);
    assert!(served[4..].iter().all(Result::is_err), "{:?}", &served[4..]);
}

fn nothing() -> Kept {
    Kept {
        gives: Vec::new(),
        taken: Vec::new(),
        most: 0,
    }
}

#[test]
fn arc_1_3_case_1_and_case_2_the_test_implementation_conforms() {
    conforms(&|accounts| {
        let account = if accounts.caller_is_allowed { "ornis" } else { "another" };
        let receiver = if accounts.receiver_is_expected {
            "root"
        } else {
            "another"
        };
        let (caller, receiver) = simulated_line((account, "root"), (receiver, "ornis"));
        (Arc::new(caller), Box::new(receiver))
    });
}

#[test]
fn arc_1_4_case_9b_the_test_implementation_sends_nothing_to_another_account() {
    let (caller, receiver) = simulated_line(("ornis", "root"), ("another", "ornis"));
    assert_eq!(caller.call(b"abc"), Err(CallError::Taken));
    drop(receiver);
}

/// Do `ask` while `receiver` serves one connection: what it answered with the kind of its caller, or why it did not.
fn who_called<T: Send>(
    receiver: &mut dyn Receiver,
    ask: impl FnOnce() -> T + Send,
) -> (T, Result<Option<CallerKind>, CallError>) {
    let mut kind = None;
    let (asked, served) = std::thread::scope(|scope| {
        let asking = scope.spawn(ask);
        let served = receiver.serve_next_caller(&mut |caller, message| {
            kind = Some(caller);
            message.to_vec()
        });
        (asking.join().expect("ended"), served)
    });
    (asked, served.map(|()| kind))
}

#[test]
fn prc_5_2_the_test_implementation_says_who_called_and_only_where_an_administrator_may() {
    for (account, expected) in [
        ("ornis", Ok(Some(CallerKind::Account))),
        ("administrator", Ok(Some(CallerKind::Administrator))),
        ("another", Err(CallError::Stranger)),
    ] {
        let (caller, receiver) = simulated_line((account, "root"), ("root", "ornis"));
        let mut receiver = receiver.and_administrator("administrator");
        let (asked, served) = who_called(&mut receiver, || caller.call(b"abc"));
        assert_eq!((asked.is_ok(), served), (expected.is_ok(), expected), "{account}");
    }
    // Where the receiver does not ask who called, an administrator is nobody that it knows.
    let (caller, receiver) = simulated_line(("administrator", "root"), ("root", "ornis"));
    let mut receiver = receiver.and_administrator("administrator");
    let asking = std::thread::spawn(move || caller.call(b"abc"));
    let mut never = |_: &[u8]| unreachable!("an administrator is not that account");
    assert_eq!(receiver.serve_next(&mut never), Err(CallError::Stranger));
    drop(receiver);
    let _empty = asking.join().expect("ended");
}

#[cfg(target_os = "linux")]
mod socket {
    use super::*;
    use ornis_local_call::{SocketCaller, SocketReceiver, read_message};
    use std::io::{Read, Write};
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};

    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let name = format!("ornis-call-{}-{test}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&folder).expect("a folder");
            mode(&folder, 0o755);
            Self(folder)
        }

        fn socket(&self) -> PathBuf {
            self.0.join("call")
        }

        /// The user and the group of this process.
        fn accounts(&self) -> (u32, u32) {
            let metadata = self.0.metadata().expect("readable");
            (metadata.uid(), metadata.gid())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _removed = std::fs::remove_dir_all(&self.0);
        }
    }

    fn mode(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("a mode");
    }

    /// The real caller, which also sends what is no message.
    struct Real(SocketCaller, PathBuf);

    impl Caller for Real {
        fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
            self.0.call(message)
        }

        fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
            self.0.call_with(message, pieces)
        }
    }

    impl AnyCaller for Real {
        fn raw(&self, bytes: &[u8]) -> Result<Vec<u8>, CallError> {
            let mut stream = UnixStream::connect(&self.1)?;
            stream.write_all(bytes)?;
            stream.shutdown(std::net::Shutdown::Write)?;
            read_message(&mut stream)
        }
    }

    #[test]
    fn arc_1_3_case_1_and_case_2_the_socket_conforms() {
        let folder = Folder::new("suite");
        let (user, group) = folder.accounts();
        conforms(&|accounts| {
            // Another account is one that is not this one: the system tells the real one.
            let allowed = user + u32::from(!accounts.caller_is_allowed);
            let expected = user + u32::from(!accounts.receiver_is_expected);
            let receiver = SocketReceiver::listen(&folder.socket(), allowed, group).expect("listening");
            let caller = SocketCaller::new(folder.socket(), expected);
            (Arc::new(Real(caller, folder.socket())), Box::new(receiver))
        });
    }

    #[test]
    fn arc_1_4_case_9b_nothing_is_sent_to_a_socket_of_another_account() {
        let folder = Folder::new("taken");
        let (user, _) = folder.accounts();
        let taken = UnixListener::bind(folder.socket()).expect("bound");
        let caller = SocketCaller::new(folder.socket(), user + 1);
        let answer = std::thread::spawn(move || caller.call(b"a secret"));
        let (mut connection, _) = taken.accept().expect("a connection");
        let mut received = Vec::new();
        connection.read_to_end(&mut received).expect("readable");
        assert_eq!(received, b"");
        assert_eq!(answer.join().expect("ended"), Err(CallError::Taken));
    }

    #[test]
    fn arc_1_4_the_socket_is_only_in_a_folder_where_nobody_else_writes() {
        let folder = Folder::new("folder");
        let (user, group) = folder.accounts();
        let listen = |path: &Path| SocketReceiver::listen(path, user, group).map(drop);
        for open in [0o775, 0o757, 0o1777] {
            mode(&folder.0, open);
            assert_eq!(listen(&folder.socket()), Err(CallError::Unsafe), "{open:o}");
        }
        mode(&folder.0, 0o755);
        let link = folder.0.join("link");
        symlink(&folder.0, &link).expect("a link");
        assert_eq!(listen(&link.join("call")), Err(CallError::Unsafe));
        // Only a socket left by an earlier run is replaced: nothing else, and no link is followed.
        std::fs::write(folder.socket(), b"a file").expect("written");
        assert_eq!(listen(&folder.socket()), Err(CallError::Unsafe));
        std::fs::remove_file(folder.socket()).expect("removed");
        symlink("/dev/null", folder.socket()).expect("a link");
        assert_eq!(listen(&folder.socket()), Err(CallError::Unsafe));
        std::fs::remove_file(folder.socket()).expect("removed");
        assert_eq!(listen(&folder.socket()), Ok(()));
        assert_eq!(listen(&folder.socket()), Ok(()));
        let socket = folder.socket().metadata().expect("readable");
        assert_eq!(socket.permissions().mode() & 0o777, 0o660);
    }

    /// Call the socket of the variable as the account of this process: what
    /// `arc_1_3_case_1_another_account_is_refused_by_the_system` starts as another one.
    #[test]
    #[ignore = "the other half of a test that needs an administrator: `just system` runs both"]
    fn call_as_this_account() {
        // Without the variable nobody started it: it is only the other half.
        let Some(path) = std::env::var_os("ORNIS_TEST_SOCKET") else {
            return;
        };
        let caller = Real(SocketCaller::new(&path, 0), path.into());
        let raw = caller.raw(&[0, 0, 0, 1, b'x']);
        assert!(caller.call(b"abc").is_err() && raw.is_err(), "{raw:?}");
    }

    #[test]
    #[ignore = "it needs an administrator, to be two accounts: `just system` runs it"]
    fn arc_1_3_case_1_another_account_is_refused_by_the_system() {
        use std::os::unix::process::CommandExt;
        const ANOTHER: u32 = 65_534;
        let folder = Folder::new("another");
        assert_eq!(folder.accounts().0, 0, "it runs as the administrator");
        let program = folder.0.join("test");
        std::fs::copy(std::env::current_exe().expect("a program"), &program).expect("copied");
        mode(&program, 0o755);
        let call = |path: &Path| {
            let mut command = std::process::Command::new(&program);
            command.args(["--ignored", "--exact", "socket::call_as_this_account"]);
            command.env("ORNIS_TEST_SOCKET", path).current_dir("/");
            command.uid(ANOTHER).gid(ANOTHER).output().expect("started")
        };
        // The socket is closed to it by its mode; opened by hand, the system still names it.
        for (open, connections) in [(false, 0), (true, 2)] {
            let mut receiver = SocketReceiver::listen(&folder.socket(), 1, 1).expect("listening");
            if open {
                mode(&folder.socket(), 0o666);
            }
            let path = folder.socket();
            let refused = std::thread::scope(|scope| {
                let serving = scope.spawn(move || {
                    let mut never = |_: &[u8]| unreachable!("a stranger is never served");
                    let said: Vec<_> = (0..connections).map(|_| receiver.serve_next(&mut never)).collect();
                    said
                });
                let output = call(&path);
                assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
                serving.join().expect("ended")
            });
            assert_eq!(refused, vec![Err(CallError::Stranger); connections]);
        }
    }

    #[test]
    #[ignore = "it needs an administrator, to be two accounts: `just system` runs it"]
    fn prc_5_2_root_is_an_administrator_only_where_the_receiver_accepts_one() {
        const ANOTHER: u32 = 65_534;
        let folder = Folder::new("administrator");
        assert_eq!(folder.accounts().0, 0, "it runs as the administrator");
        let call = || SocketCaller::new(folder.socket(), 0).call(b"abc");
        let both = SocketReceiver::listen_also_to_administrators;
        let mut receiver = both(&folder.socket(), ANOTHER, ANOTHER).expect("listening");
        let administrator = Ok(Some(CallerKind::Administrator));
        assert_eq!(who_called(&mut receiver, call), (Ok(b"abc".to_vec()), administrator));
        let socket = folder.socket().metadata().expect("readable");
        assert_eq!((socket.permissions().mode() & 0o777, socket.gid()), (0o660, ANOTHER));
        // The account that the receiver allows is that account, also when it is root.
        let mut receiver = both(&folder.socket(), 0, 0).expect("listening");
        assert_eq!(who_called(&mut receiver, call).1, Ok(Some(CallerKind::Account)));
        let mut receiver = SocketReceiver::listen(&folder.socket(), ANOTHER, ANOTHER).expect("listening");
        assert_eq!(who_called(&mut receiver, call).1, Err(CallError::Stranger));
    }

    #[test]
    fn arc_1_3_nobody_there_is_an_error_of_its_own() {
        let folder = Folder::new("absent");
        let caller = SocketCaller::new(folder.socket(), folder.accounts().0);
        assert_eq!(caller.call(b"abc"), Err(CallError::Absent));
        drop(UnixListener::bind(folder.socket()).expect("bound"));
        assert_eq!(caller.call(b"abc"), Err(CallError::Absent));
    }
}

#[cfg(windows)]
mod pipe {
    use super::*;
    use ornis_local_call::{PipeCaller, PipeReceiver, read_message};
    use ornis_windows::{PipeEnd, is_elevated_administrator, own_sid};
    use std::time::Duration;

    /// The account of the system: another than that of the tests.
    const ANOTHER: &str = "S-1-5-19";

    fn name(test: &str) -> String {
        format!(r"\\.\pipe\ornis-test-{}-{test}", std::process::id())
    }

    struct Real(PipeCaller, String);

    impl Caller for Real {
        fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
            self.0.call(message)
        }

        fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
            self.0.call_with(message, pieces)
        }
    }

    impl AnyCaller for Real {
        fn raw(&self, bytes: &[u8]) -> Result<Vec<u8>, CallError> {
            // It leaves after what it wrote: a pipe has no half that closes.
            let pipe = PipeEnd::open(&self.1, Duration::from_secs(10))?;
            assert_eq!(pipe.write(bytes, Duration::from_secs(10))?, bytes.len());
            drop(pipe);
            read_message(&mut std::io::empty())
        }
    }

    #[test]
    fn arc_1_3_case_1_and_case_2_the_pipe_conforms() {
        let count = AtomicUsize::new(0);
        conforms(&|accounts| {
            let name = name(&format!("suite-{}", count.fetch_add(1, Ordering::SeqCst)));
            let own = own_sid().expect("an account");
            // This process owns the pipe, so that it opens it also when it is not the one allowed.
            let allowed = if accounts.caller_is_allowed {
                own.as_str()
            } else {
                ANOTHER
            };
            let receiver = PipeReceiver::listen(&name, allowed).expect("listening");
            let caller = PipeCaller::new(name.as_str(), own.as_str());
            (Arc::new(Real(caller, name)), Box::new(receiver))
        });
    }

    #[test]
    fn arc_1_4_case_9b_nothing_is_sent_to_a_pipe_of_another_account() {
        let name = name("taken");
        let own = own_sid().expect("an account");
        let mut receiver = PipeReceiver::listen(&name, &own).expect("listening");
        let caller = PipeCaller::new(name, ANOTHER);
        let answer = std::thread::spawn(move || caller.call(b"a secret"));
        let mut served = false;
        let received = receiver.serve_next(&mut |_| {
            served = true;
            Vec::new()
        });
        assert!(received.is_err() && !served, "{received:?}");
        assert_eq!(answer.join().expect("ended"), Err(CallError::Taken));
    }

    #[test]
    fn arc_1_3_a_caller_that_leaves_before_it_is_received_does_not_stop_the_next() {
        let name = name("left");
        let own = own_sid().expect("an account");
        let mut receiver = PipeReceiver::listen(&name, &own).expect("listening");
        drop(PipeEnd::open(&name, Duration::from_secs(10)).expect("open"));
        assert!(receiver.serve_next(&mut |_| Vec::new()).is_err());
        let caller = PipeCaller::new(name, own);
        let answer = std::thread::spawn(move || caller.call(b"abc"));
        assert_eq!(receiver.serve_next(&mut |message| message.to_vec()), Ok(()));
        assert_eq!(answer.join().expect("ended"), Ok(b"abc".to_vec()));
    }

    #[test]
    fn prc_5_2_an_elevated_administrator_is_one_only_where_the_receiver_accepts_it() {
        let own = own_sid().expect("an account");
        let administrator = if is_elevated_administrator() {
            Ok(Some(CallerKind::Administrator))
        } else {
            Err(CallError::Stranger)
        };
        let both = PipeReceiver::listen_also_to_administrators;
        for (test, listen, allowed, expected) in [
            ("both", both as fn(&str, &str) -> _, ANOTHER, administrator),
            ("account", both, own.as_str(), Ok(Some(CallerKind::Account))),
            ("one", PipeReceiver::listen, ANOTHER, Err(CallError::Stranger)),
        ] {
            let name = name(test);
            let mut receiver = listen(&name, allowed).expect("listening");
            let caller = PipeCaller::new(name, own.as_str());
            let (asked, served) = who_called(&mut receiver, || caller.call(b"abc"));
            assert_eq!((asked.is_ok(), served), (expected.is_ok(), expected), "{test}");
        }
    }

    #[test]
    fn arc_1_4_the_pipe_is_the_first_instance_or_none() {
        let name = name("first");
        let own = own_sid().expect("an account");
        let first = PipeReceiver::listen(&name, &own).expect("listening");
        assert!(PipeReceiver::listen(&name, &own).is_err());
        drop(first);
        drop(PipeReceiver::listen(&name, &own).expect("the name is free again"));
        assert_eq!(PipeCaller::new(name, own).call(b"abc"), Err(CallError::Absent));
    }
}
