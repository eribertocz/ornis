//! The log lines (ARC-4.1) and the room of the kept logs (PRC-8.1).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_durable::{Disk, FileName, KeptLogs, Level, Log, LogLine, MemoryLog, SERVICE_LOG_LIMIT};
use ornis_durable::{SimulatedDisk, StreamLog, Sync};

fn kept_bytes(disk: &SimulatedDisk) -> u64 {
    disk.files().expect("files").iter().map(|(_, size)| size).sum()
}

#[test]
fn prc_8_1_case_19_a_service_that_writes_1_gb_keeps_200_mb() {
    let disk = SimulatedDisk::new();
    let mut log = KeptLogs::open(&disk, "ceyx", SERVICE_LOG_LIMIT).expect("a log");
    let mut chunk = vec![b'x'; 1_000_000];
    chunk[999_999] = b'\n';
    for _ in 0..1_000 {
        log.keep(&chunk).expect("kept");
        assert!(log.size() <= SERVICE_LOG_LIMIT);
    }
    assert_eq!(kept_bytes(&disk), log.size());
    assert!(log.size() > SERVICE_LOG_LIMIT * 9 / 10, "{}", log.size());
}

#[test]
fn prc_8_1_the_oldest_lines_go_first_and_another_service_is_not_touched() {
    let disk = SimulatedDisk::new();
    let other = FileName::new("ceyx-other-000000000001.jsonl").expect("a name");
    disk.append(&other, &[b'o'; 500], Sync::Later).expect("written");
    let mut log = KeptLogs::open(&disk, "ceyx", 100).expect("a log");
    for number in 0..30 {
        log.keep(format!("line {number:03}\n").as_bytes()).expect("kept");
    }
    drop(log);
    let mut kept = String::new();
    for (name, _) in disk.files().expect("files").iter().filter(|(name, _)| *name != other) {
        kept.push_str(&String::from_utf8(disk.read(name).expect("read").expect("a file")).expect("text"));
    }
    let expected: String = (19..30).map(|number| format!("line {number:03}\n")).collect();
    assert_eq!(kept, expected);
    assert_eq!(disk.read(&other).expect("read").expect("a file").len(), 500);

    // A later run counts what was kept, and a lower limit applies at once.
    let log = KeptLogs::open(&disk, "ceyx", 45).expect("a log");
    assert_eq!(log.size(), 45);
}

#[test]
fn arc_4_1_a_line_has_the_fields_of_dlv_7_4_and_its_task() {
    let mut line = LogLine {
        timestamp: "2026-12-23T07:30:00.000Z".into(),
        level: Level::Warn,
        message: "a \"quoted\"\nmessage".into(),
        task: Some("000102030405060708090a0b0c0d0e0f".into()),
    };
    assert_eq!(
        line.written(),
        "{\"timestamp\":\"2026-12-23T07:30:00.000Z\",\"level\":\"warn\",\"message\":\"a \\\"quoted\\\"\\nmessage\",\
         \"task\":\"000102030405060708090a0b0c0d0e0f\"}\n"
    );
    line.task = None;
    assert!(!line.written().contains("task"));
}

#[test]
fn arc_4_1_every_log_keeps_the_lines_in_their_order() {
    let line = |message: &str| LogLine {
        timestamp: "2026-12-23T07:30:00.000Z".into(),
        level: Level::Info,
        message: message.into(),
        task: None,
    };
    let memory = MemoryLog::default();
    let mut bytes = Vec::new();
    {
        let stream = StreamLog::new(&mut bytes);
        for log in [&memory as &dyn Log, &stream] {
            log.write(&line("one"));
            log.write(&line("two"));
        }
    }
    assert_eq!(memory.lines(), [line("one"), line("two")]);
    let expected = line("one").written() + &line("two").written();
    assert_eq!(String::from_utf8(bytes).expect("text"), expected);
}
