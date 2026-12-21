use super::*;
use crate::wake::Waker;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn reset() -> std::sync::MutexGuard<'static, ()> {
    let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    disable_file_logging();
    set_mirror(None);
    configure(Config::default());
    clear();
    guard
}

#[test]
fn ring_buffer_filters_tail_cursor_and_eviction() {
    let _guard = reset();
    configure(Config {
        level: Level::Info,
        max_entries: 5,
        max_bytes: DEFAULT_MAX_BYTES,
    });
    let start_seq = latest_seq();

    // Below default Info level is ignored.
    write(Level::Debug, "app.init", "hidden debug");
    assert_eq!(latest_seq(), start_seq);

    for i in 1..=7 {
        record(
            if i % 2 == 0 { Level::Warn } else { Level::Info },
            Source::App,
            if i <= 3 { "net.http" } else { "media.decode" },
            format!("event #{i}"),
        );
    }

    let all = query(&LogQuery::default());
    assert_eq!(all.entries.len(), 5);
    assert_eq!(all.entries[0].message, "event #3");
    assert_eq!(all.entries[4].message, "event #7");
    assert!(all.dropped >= 2);
    assert_eq!(all.latest_seq, start_seq + 7);

    // Tail query returns newest N in chronological order.
    let tail = query(&LogQuery::tail(2));
    assert_eq!(tail.entries.len(), 2);
    assert_eq!(tail.entries[0].message, "event #6");
    assert_eq!(tail.entries[1].message, "event #7");

    // Incremental cursor query.
    let cursor = tail.entries[0].seq;
    let inc = query(&LogQuery::since(cursor));
    assert_eq!(inc.entries.len(), 1);
    assert_eq!(inc.entries[0].message, "event #7");

    // Level + target + keyword filtering.
    let filtered = query(
        &LogQuery::default()
            .min_level(Level::Warn)
            .target_prefix("media.")
            .keyword("EVENT #6"),
    );
    assert_eq!(filtered.entries.len(), 1);
    assert_eq!(filtered.entries[0].message, "event #6");

    // Runtime dynamic level change captures Debug without restart.
    set_level(Level::Debug);
    write(Level::Debug, "app.debug", "visible debug");
    let dbg = query(&LogQuery::tail(1));
    assert_eq!(dbg.entries[0].level, Level::Debug);
    assert_eq!(dbg.entries[0].message, "visible debug");

    // Clearing keeps seq strictly monotonic.
    let before_clear = latest_seq();
    clear();
    assert!(query(&LogQuery::default()).entries.is_empty());
    write(Level::Info, "app", "after clear");
    assert_eq!(latest_seq(), before_clear + 1);
}

#[test]
fn export_text_and_utc_formatting() {
    assert_eq!(format_utc_ms(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(format_utc_ms(1_700_000_000_123), "2023-11-14T22:13:20.123Z");

    let _guard = reset();
    record(
        Level::Error,
        Source::Frontend,
        "bern.winui3",
        "surface lost",
    );
    let text = export_text(&LogQuery::tail(1));
    assert!(
        text.contains("[ERROR] [frontend] bern.winui3: surface lost"),
        "{text}"
    );
}

#[test]
fn subscription_coalesces_bursts_and_delivers_trailing_wake() {
    let _guard = reset();
    let count = Arc::new(AtomicUsize::new(0));
    let count_clone = Arc::clone(&count);
    let waker = Waker::new(move || {
        count_clone.fetch_add(1, Ordering::SeqCst);
        true
    });
    let _sub = subscribe_waker_throttled(waker.clone(), Duration::from_millis(60));

    // Leading edge wakes immediately; burst is coalesced; trailing edge delivers one more.
    write(Level::Info, "burst", "msg 1");
    assert_eq!(count.load(Ordering::SeqCst), 1);
    waker.taken();

    for i in 2..=20 {
        write(Level::Info, "burst", format!("msg {i}"));
    }
    // Still throttled immediately after the burst.
    assert_eq!(count.load(Ordering::SeqCst), 1);

    // After the throttle window, trailing wake fires once.
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn reentrant_logging_from_mirror_never_deadlocks() {
    let _guard = reset();
    set_mirror(Some(Arc::new(|entry| {
        if entry.message == "outer" {
            write(Level::Info, "reentrant", "inner");
        }
    })));
    write(Level::Info, "test", "outer");
    set_mirror(None);
    let page = query(&LogQuery::default());
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].message, "outer");
}

#[test]
fn file_logging_persists_rotates_and_reads_previous_session() {
    let _guard = reset();
    let dir = std::env::temp_dir().join(format!(
        "bern-logs-test-{}-{}",
        std::process::id(),
        now_unix_ms()
    ));
    let _ = std::fs::remove_dir_all(&dir);

    write(Level::Info, "startup", "early boot line");
    let current = enable_file_logging(FileConfig {
        dir: Some(dir.clone()),
        max_file_bytes: 1024,
        max_files: 3,
        min_level: None,
        backfill: true,
    })
    .unwrap();
    assert_eq!(current, dir.join("current.log"));
    write(Level::Warn, "session1", "session one warning");
    flush();

    let contents = std::fs::read_to_string(&current).unwrap();
    assert!(contents.contains("early boot line"), "{contents}");
    assert!(contents.contains("session one warning"), "{contents}");

    // Re-enabling simulates a new session: rotates current.log -> previous.log.
    enable_file_logging(FileConfig {
        dir: Some(dir.clone()),
        max_file_bytes: 1024,
        max_files: 3,
        min_level: None,
        backfill: false,
    })
    .unwrap();
    write(Level::Info, "session2", "fresh run");
    flush();

    let prev = read_previous_session(0).unwrap().expect("previous.log");
    assert!(prev.contains("session one warning"), "{prev}");
    assert!(!prev.contains("fresh run"), "{prev}");

    // Trigger in-session size rotation.
    for i in 0..30 {
        write(
            Level::Info,
            "rot",
            format!("padding line {i:02} {}", "x".repeat(60)),
        );
    }
    flush();
    let files = list_log_files();
    assert!(files.len() >= 2 && files.len() <= 3, "{files:?}");

    disable_file_logging();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn log_crate_bridge_and_session_commands_work() {
    let _guard = reset();
    let _ = install_log_bridge();
    log::info!(target: "ext.crate", "bridged info");
    log::debug!(target: "ext.crate", "bridged debug filtered");

    // Set level via session command and read back via logs.read.
    let current = run_session_command(bern_protocol::SessionCommand::LogsLevel, &[]).unwrap();
    assert_eq!(current, Value::Text("info".into()));

    let updated = run_session_command(
        bern_protocol::SessionCommand::LogsLevel,
        &[Value::some(Value::Text("debug".into()))],
    )
    .unwrap();
    assert_eq!(updated, Value::Text("debug".into()));
    log::debug!(target: "ext.crate", "bridged debug visible");

    let page = run_session_command(
        bern_protocol::SessionCommand::LogsRead,
        &[
            Value::Optional(None),
            Value::some(Value::Text("debug".into())),
            Value::Optional(None),
            Value::some(Value::Text("ext.crate".into())),
            Value::Optional(None),
            Value::some(Value::Int(10)),
        ],
    )
    .unwrap();
    let Value::Record(fields) = page else {
        panic!("expected LogPage record");
    };
    let Value::List(entries) = &fields[0] else {
        panic!("expected entries list");
    };
    assert_eq!(entries.len(), 2);

    run_session_command(bern_protocol::SessionCommand::LogsClear, &[]).unwrap();
    assert!(query(&LogQuery::default()).entries.is_empty());
}
