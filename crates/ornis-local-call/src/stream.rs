//! A large content beside a call (ARC-1.3): pieces in both directions, each a message with its own length, before the
//! answer. The receiver leads: it gives a piece, asks for the next one or answers, so neither end ever waits for the
//! other while both write, and a refusal comes at once and not after the whole content. Whoever gives a content ends it with
//! an empty piece: without it, it was cut. While the receiver works and has nothing to say, it says that.

use crate::door::{CallError, CallerKind};
use crate::framing::{check_size, read_message, write_message};
use crate::{ANSWER_TIME, MESSAGE_TIME};
use std::io::{ErrorKind, Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use zeroize::Zeroizing;

/// The answer comes, and the call ends.
const ANSWER: u8 = 0;
/// A piece for the caller comes.
const GIVEN: u8 = 1;
/// The caller gives its next piece, and an empty one at its end.
const ASKED: u8 = 2;
/// Nothing yet: the receiver still works.
const WORKING: u8 = 3;

/// How often a receiver that works says so: more often than every minute (ARC-1.3).
const SAYS: Duration = Duration::from_secs(30);
/// How long the caller waits without any word: then the other end is gone.
const SILENCE: Duration = Duration::from_secs(180);

/// What the caller does with the pieces.
pub trait Pieces {
    /// Take the next piece of the receiver.
    fn take(&mut self, piece: &[u8]) -> std::io::Result<()>;

    /// The next piece for the receiver, of at most [`MESSAGE_LIMIT`](crate::MESSAGE_LIMIT) bytes; an empty one at the end.
    fn give(&mut self) -> std::io::Result<Vec<u8>>;
}

/// What the receiver does with them.
pub trait Stream {
    /// Give the caller a piece of at most [`MESSAGE_LIMIT`](crate::MESSAGE_LIMIT) bytes.
    fn send(&mut self, piece: &[u8]) -> std::io::Result<()>;

    /// Ask the caller for its next piece; an empty one at its end.
    fn receive(&mut self) -> std::io::Result<Vec<u8>>;
}

/// What a receiver does with a message and its stream: its answer.
pub type ServeStream<'program> = &'program mut dyn FnMut(CallerKind, &[u8], &mut dyn Stream) -> Vec<u8>;

/// A connection whose time begins again with each piece.
pub(crate) trait Timed: Read + Write + Send {
    /// From now on it has `time`.
    fn begin_again(&mut self, time: Duration);
}

/// The error of the system that `error` is, for who reads and writes.
fn as_failure(error: CallError) -> std::io::Error {
    let kind = match error {
        CallError::Closed => ErrorKind::BrokenPipe,
        CallError::Late => ErrorKind::TimedOut,
        CallError::TooLarge => ErrorKind::InvalidInput,
        CallError::Failed(kind) => kind,
        CallError::Taken | CallError::Stranger | CallError::Absent | CallError::Unsafe => ErrorKind::Other,
    };
    kind.into()
}

/// A connection that two threads use in turns: the one that serves, and the one that says that it works.
type Shared<'connection> = Mutex<&'connection mut dyn Timed>;

/// The stream of a connection.
struct Connected<'shared, 'connection>(&'shared Shared<'connection>);

/// Write what `lead` says and `message`.
fn write(connection: &mut dyn Timed, lead: u8, message: &[u8]) -> Result<(), CallError> {
    check_size(message)?;
    connection.begin_again(ANSWER_TIME);
    connection.write_all(&[lead])?;
    write_message(&mut *connection, message)
}

fn locked<'locked, 'connection>(
    shared: &'locked Shared<'connection>,
) -> MutexGuard<'locked, &'connection mut dyn Timed> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Stream for Connected<'_, '_> {
    fn send(&mut self, piece: &[u8]) -> std::io::Result<()> {
        write(&mut **locked(self.0), GIVEN, piece).map_err(as_failure)
    }

    fn receive(&mut self) -> std::io::Result<Vec<u8>> {
        // Nobody says anything meanwhile: it is the turn of the caller.
        let mut connection = locked(self.0);
        connection.begin_again(ANSWER_TIME);
        connection.write_all(&[ASKED])?;
        connection.flush()?;
        read_message(&mut **connection).map_err(as_failure)
    }
}

/// Say `every` so often that the receiver works, until `done` is closed. A caller that left is found by who serves.
fn say_that_it_works(shared: &Shared<'_>, every: Duration, done: &Receiver<()>) {
    while done.recv_timeout(every) == Err(RecvTimeoutError::Timeout) {
        let mut connection = locked(shared);
        connection.begin_again(MESSAGE_TIME);
        let said = connection.write_all(&[WORKING]).and_then(|()| connection.flush());
        match said.map_err(|error| error.kind()) {
            // A caller that is slow is still there, and one byte is written or is not.
            Ok(()) | Err(ErrorKind::TimedOut | ErrorKind::WouldBlock) => {}
            Err(_) => return,
        }
    }
}

/// Answer the call whose message was read, with its stream. The memory of the message and of the answer is overwritten: a
/// key may have been in it.
pub(crate) fn answer(
    connection: &mut dyn Timed,
    call: (CallerKind, Vec<u8>),
    serve: ServeStream<'_>,
) -> Result<(), CallError> {
    answer_saying(connection, call, serve, SAYS)
}

fn answer_saying(
    connection: &mut dyn Timed,
    (caller, message): (CallerKind, Vec<u8>),
    serve: ServeStream<'_>,
    every: Duration,
) -> Result<(), CallError> {
    let message = Zeroizing::new(message);
    let shared = Mutex::new(connection);
    let answer = std::thread::scope(|scope| {
        let (working, done) = channel();
        let connection = &shared;
        let saying = move || say_that_it_works(connection, every, &done);
        // Without a thread nobody says it, and a caller leaves a work that takes long.
        let _saying = std::thread::Builder::new().spawn_scoped(scope, saying);
        let answer = Zeroizing::new(serve(caller, &message, &mut Connected(&shared)));
        drop(working);
        answer
    });
    write(&mut **locked(&shared), ANSWER, &answer)
}

/// Send `message` and follow the receiver until its answer.
pub(crate) fn ask(connection: &mut dyn Timed, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
    connection.begin_again(MESSAGE_TIME);
    write_message(connection, message)?;
    loop {
        connection.begin_again(SILENCE);
        let mut lead = [0];
        connection.read_exact(&mut lead)?;
        match lead[0] {
            ANSWER => return read_message(connection),
            GIVEN => pieces.take(&read_message(connection)?)?,
            WORKING => {}
            ASKED => write_message(connection, &pieces.give()?)?,
            _ => return Err(CallError::Failed(ErrorKind::InvalidData)),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]
mod tests {
    use super::*;
    use crate::simulated::End;

    struct Nothing;

    impl Pieces for Nothing {
        fn take(&mut self, piece: &[u8]) -> std::io::Result<()> {
            assert_eq!(piece, b"piece");
            Ok(())
        }

        fn give(&mut self) -> std::io::Result<Vec<u8>> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn arc_1_3_a_receiver_that_works_for_long_says_so_and_what_it_says_mixes_with_nothing() {
        let (mut caller, mut receiver) = End::pair();
        let every = Duration::from_millis(2);
        let serving = std::thread::spawn(move || {
            let message = read_message(&mut receiver).expect("a message");
            let mut serve = |_: CallerKind, message: &[u8], stream: &mut dyn Stream| {
                for _ in 0..20 {
                    std::thread::sleep(every * 2);
                    stream.send(b"piece").expect("taken");
                    assert_eq!(stream.receive().expect("given"), b"");
                }
                message.to_vec()
            };
            answer_saying(&mut receiver, (CallerKind::Account, message), &mut serve, every)
        });
        assert_eq!(ask(&mut caller, b"message", &mut Nothing), Ok(b"message".to_vec()));
        assert_eq!(serving.join().expect("ended"), Ok(()));
    }

    /// A connection whose caller takes nothing for a while: the first writes of one byte end by their time.
    struct Slow {
        end: End,
        fails: u32,
    }

    impl Read for Slow {
        fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
            self.end.read(bytes)
        }
    }

    impl Write for Slow {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes == [WORKING] && self.fails > 0 {
                self.fails -= 1;
                let kinds = [ErrorKind::TimedOut, ErrorKind::WouldBlock];
                return Err(kinds[self.fails as usize % 2].into());
            }
            self.end.write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.end.flush()
        }
    }

    impl Timed for Slow {
        fn begin_again(&mut self, _: Duration) {}
    }

    #[test]
    fn arc_1_3_one_slow_moment_of_the_caller_does_not_end_the_word_that_the_receiver_works() {
        let (mut caller, end) = End::pair();
        let every = Duration::from_millis(2);
        let serving = std::thread::spawn(move || {
            let mut slow = Slow { end, fails: 4 };
            let mut serve = |_: CallerKind, _: &[u8], _: &mut dyn Stream| {
                std::thread::sleep(every * 50);
                Vec::new()
            };
            answer_saying(&mut slow, (CallerKind::Account, Vec::new()), &mut serve, every)
        });
        let mut lead = [0];
        caller.read_exact(&mut lead).expect("a word");
        assert_eq!(lead, [WORKING]);
        assert_eq!(serving.join().expect("ended"), Ok(()));
    }
}
