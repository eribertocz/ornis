//! `ornis allow-new-recovery-key` (BKP-2.11): what the person reads and types, and what the backup helper is asked.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;

use ornis::new_recovery_key::{Ended, Person, allow, is_yes, question};
use ornis_catalog::{Catalogs, Key, Language, Message};
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_random::CountingRandomness;
use serde_json::{Value, json};
use std::io::ErrorKind;
use std::sync::Mutex;

const REQUEST: &str = include_str!("../../ornis-backup-helper/contract/request-1.schema.json");

/// The backup helper, which answers with this outcome, or the error of the call.
struct Helper {
    outcome: Result<&'static str, CallError>,
    asked: Mutex<Vec<Value>>,
}

impl Caller for Helper {
    fn call(&self, _: &[u8]) -> Result<Vec<u8>, CallError> {
        Err(CallError::Absent)
    }

    fn call_with(&self, message: &[u8], _: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        let message = serde_json::from_slice(message).expect("JSON");
        self.asked.lock().expect("no panic").push(message);
        let answer = |outcome| json!({ "version": 1, "outcome": outcome, "reason": null, "code": null, "item": null });
        self.outcome.map(|outcome| answer(outcome).to_string().into_bytes())
    }
}

/// How the command ends when the person types `typed`, what the person read, and what the helper was asked.
fn typed(typed: &str, outcome: Result<&'static str, CallError>) -> (Ended, String, Vec<Value>) {
    let catalogs = Catalogs::read().expect("the catalogs");
    let helper = Helper {
        outcome,
        asked: Mutex::default(),
    };
    let (mut input, mut output) = (typed.as_bytes(), Vec::new());
    let mut person = Person {
        catalog: catalogs.of(Language::ENGLISH).expect("English"),
        input: &mut input,
        output: &mut output,
    };
    let ended = allow(
        &mut person,
        Key::RECOVERY_KEY_ASK,
        &helper,
        &CountingRandomness::starting_at(1),
    );
    let output = String::from_utf8(output).expect("text");
    (ended, output, helper.asked.into_inner().expect("no panic"))
}

fn text(key: Key) -> String {
    let catalogs = Catalogs::read().expect("the catalogs");
    let catalog = catalogs.of(Language::ENGLISH).expect("English");
    format!("{}\n", catalog.render(&Message::new(key)))
}

/// What the person reads when the command ends with the text of `last`.
fn said(last: Key) -> String {
    text(Key::RECOVERY_KEY_ASK) + &text(Key::RECOVERY_KEY_ANSWER) + &text(last)
}

#[test]
fn bkp_2_11_case_15c_the_command_says_what_follows_asks_once_and_asks_the_helper_only_after_a_yes() {
    let (ended, read, asked) = typed("yes\n", Ok("done"));
    assert_eq!((ended, read), (Ended::Allowed, said(Key::RECOVERY_KEY_ALLOWED)));
    let schema: Value = serde_json::from_str(REQUEST).expect("JSON");
    assert!(asked.len() == 1 && schema::is_valid(&schema, &asked[0]), "{asked:?}");
    assert_eq!(asked[0]["operation"], json!({ "kind": "allow-new-recovery-key" }));
    // The helper, that does not see an administrator, or nobody that answers.
    let (failed, refused) = (Key::RECOVERY_KEY_FAILED, Key::RECOVERY_KEY_REFUSED);
    for (outcome, expected, text) in [
        (Ok("refused"), Ended::Failed, failed),
        (Ok("failed"), Ended::Failed, failed),
        (Err(CallError::Absent), Ended::Failed, failed),
        (Err(CallError::Taken), Ended::Failed, failed),
        (Err(CallError::Closed), Ended::Refused, refused),
        (
            Err(CallError::Failed(ErrorKind::PermissionDenied)),
            Ended::Refused,
            refused,
        ),
    ] {
        let (ended, read, _) = typed("yes\n", outcome);
        assert_eq!((ended, read), (expected, said(text)));
    }
    let long = "y".repeat(100_000);
    for other in ["no\n", "\n", "", "yes no\n", "yesterday\n", &long, "no\nyes\n"] {
        let (ended, read, asked) = typed(other, Ok("done"));
        assert_eq!((ended, asked), (Ended::Declined, vec![]));
        assert_eq!(read, said(Key::RECOVERY_KEY_DECLINED));
    }
}

#[test]
fn bkp_2_11_yes_is_yes_in_both_languages() {
    for yes in ["yes", "Y", " sí \r\n", "SÍ", "si", "S"] {
        assert!(is_yes(yes), "{yes}");
    }
    assert!(!is_yes("n") && !is_yes(""));
}

#[test]
fn bkp_2_11_the_question_says_what_follows_in_this_installation() {
    let folder = std::env::temp_dir().join(format!("ornis-new-recovery-key-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("ornis.toml");
    // Without a configuration it says all that may follow.
    assert_eq!(question(&file), Key::RECOVERY_KEY_ASK);
    for (content, expected) in [
        ("installation.name = \"tejidos\"\n", Key::RECOVERY_KEY_ASK),
        ("installation.name = 7\n", Key::RECOVERY_KEY_ASK),
        (
            "installation.name = \"tejidos\"\naddress.kind = \"company_certificate\"\naddress.domain = \"ornis.example.com\"\n",
            Key::RECOVERY_KEY_ASK_PUBLIC,
        ),
    ] {
        std::fs::write(&file, content).expect("written");
        assert_eq!(question(&file), expected, "{content}");
    }
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// The real program, at the real place of the call.
#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use ornis_local_call::{Receiver, SocketReceiver};
    use ornis_module::Layout;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// Whether the command, run by `account` with a yes, allowed it, and what it wrote.
    fn run_as(program: &Path, account: u32) -> (bool, String) {
        let mut command = Command::new(program);
        command
            .arg("allow-new-recovery-key")
            .env("LC_ALL", "C")
            .current_dir("/");
        command
            .uid(account)
            .gid(account)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut process = command.spawn().expect("started");
        let mut input = process.stdin.take().expect("its input");
        input.write_all(b"yes\n").expect("written");
        drop(input);
        let output = process.wait_with_output().expect("it ends");
        (output.status.success(), String::from_utf8(output.stdout).expect("text"))
    }

    #[test]
    #[ignore = "it needs an administrator, to be two accounts: `just system` runs it"]
    fn bkp_2_11_case_15c_only_root_reaches_the_call_of_an_administrator() {
        const ANOTHER: u32 = 65_534;
        let socket = Layout::linux(Path::new("/")).backup_administrator_call().to_owned();
        let folder = socket.parent().expect("a folder");
        // A computer with an installation is none for this test.
        std::fs::create_dir(folder).expect("no installation here");
        std::fs::set_permissions(folder, PermissionsExt::from_mode(0o755)).expect("open");
        let programs = open_folder();
        let program = programs.join("ornis");
        std::fs::copy(env!("CARGO_BIN_EXE_ornis"), &program).expect("copied");
        let mut receiver = SocketReceiver::listen(&socket, 0, 0).expect("listening");
        // The other account gets no answer, and nobody serves it: the next call is that of root.
        let refused = run_as(&program, ANOTHER);
        let asked = Mutex::new(Vec::new());
        let allowed = std::thread::scope(|scope| {
            let serving = scope.spawn(|| {
                receiver.serve_next_with(&mut |_, message, _| {
                    asked.lock().expect("no panic").push(message.to_vec());
                    br#"{"version":1,"outcome":"done","reason":null,"code":null,"item":null}"#.to_vec()
                })
            });
            let allowed = run_as(&program, 0);
            let _served = serving.join().expect("it ends");
            allowed
        });
        std::fs::remove_dir_all(folder).expect("removed");
        std::fs::remove_dir_all(&programs).expect("removed");
        assert_eq!(refused, (false, said(Key::RECOVERY_KEY_REFUSED)));
        assert_eq!(allowed, (true, said(Key::RECOVERY_KEY_ALLOWED)));
        assert_eq!(asked.into_inner().expect("no panic").len(), 1);
    }

    /// A folder that every account may enter.
    fn open_folder() -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("ornis-as-another-{}", std::process::id()));
        std::fs::create_dir(&folder).expect("a folder");
        std::fs::set_permissions(&folder, PermissionsExt::from_mode(0o755)).expect("open");
        folder
    }
}
