//! The suite of the local call, which every implementation passes, the one of the tests included
//! (ARC-2.2), and what only the real ones can meet.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_local_call::{CallError, Caller, MESSAGE_LIMIT, Receiver, simulated_line};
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
    use ornis_windows::own_sid;
    use std::io::Write;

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
    }

    impl AnyCaller for Real {
        fn raw(&self, bytes: &[u8]) -> Result<Vec<u8>, CallError> {
            // It leaves after what it wrote: a pipe has no half that closes.
            let mut pipe = std::fs::OpenOptions::new().read(true).write(true).open(&self.1)?;
            pipe.write_all(bytes)?;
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
    fn arc_1_4_the_pipe_is_the_first_instance_or_none() {
        let name = name("first");
        let own = own_sid().expect("an account");
        let first = PipeReceiver::listen(&name, &own).expect("listening");
        assert!(PipeReceiver::listen(&name, &own).is_err());
        drop(first);
        PipeReceiver::listen(&name, &own).expect("the name is free again");
        assert_eq!(PipeCaller::new(name, own).call(b"abc"), Err(CallError::Absent));
    }
}
