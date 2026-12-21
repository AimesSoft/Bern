//! Process-wide runtime logs available in release builds as well as debug builds.
//!
//! Applications read structured log entries from an in-memory ring buffer so
//! they can build their own runtime log viewer UI (filtering, searching, live
//! updates, copying and exporting) without relying on a terminal or debugger.
//!
//! Log entries come from four sources:
//! - Application code via [`info!`], [`warn!`], [`error!`], [`debug!`],
//!   [`trace!`], [`write`], or the standard `log` crate bridge
//!   ([`install_log_bridge`]).
//! - Bern runtime lifecycle events, command failures, and caught panics.
//! - Native frontend hosts via the `bern_log` FFI entry point.
//! - Optional process `stderr`/`stdout` capture ([`enable_stdio_capture`]).
//!
//! Memory capture is active by default at [`Level::Info`], and the minimum
//! level can be adjusted at runtime with [`set_level`] without restarting.
//! Optional asynchronous file persistence with size-based rotation can be
//! enabled with [`enable_file_logging`] on non-Web targets.

mod bridge;
mod persist;
mod stdio;

pub use bridge::install_log_bridge;
pub use persist::{
    FileConfig, current_log_file, disable_file_logging, enable_file_logging, flush, list_log_files,
    log_dir, read_previous_session,
};
pub use stdio::{StdioCapture, enable_stdio_capture};

use bern_protocol::{CommandError, Value};
use std::cell::Cell;
use std::collections::VecDeque;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

/// Default maximum number of log entries kept in the in-memory ring buffer.
pub const DEFAULT_MAX_ENTRIES: usize = 4_000;
/// Default maximum total payload bytes kept in the in-memory ring buffer (4 MiB).
pub const DEFAULT_MAX_BYTES: usize = 4 * 1024 * 1024;
/// Default coalescing interval for [`subscribe_waker`].
pub const DEFAULT_NOTIFY_INTERVAL: Duration = Duration::from_millis(200);

/// Severity level of a runtime log entry.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[repr(u8)]
pub enum Level {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

impl Level {
    /// Convert a numeric FFI level code (`0` trace .. `4` error).
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Trace),
            1 => Some(Self::Debug),
            2 => Some(Self::Info),
            3 => Some(Self::Warn),
            4 => Some(Self::Error),
            _ => None,
        }
    }

    /// Parse a case-insensitive level name (`trace`, `debug`, `info`, `warn`/`warning`, `error`).
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "trace" => Some(Self::Trace),
            "debug" => Some(Self::Debug),
            "info" => Some(Self::Info),
            "warn" | "warning" => Some(Self::Warn),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    /// Canonical lowercase name of this level.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    /// Fixed-width uppercase tag for formatted text exports and disk logs.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO ",
            Self::Warn => "WARN ",
            Self::Error => "ERROR",
        }
    }
}

/// Origin category of a runtime log entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Source {
    /// Application Rust code or `log` crate bridge.
    App,
    /// Bern engine host, command runtime, or core services.
    Runtime,
    /// Native UI frontend host (SwiftUI, WinUI 3, Qt, GTK, GPUI, Compose, Web).
    Frontend,
    /// Captured process `stdout` or `stderr`.
    Stdio,
    /// Caught panic payload or global panic hook report.
    Panic,
}

impl Source {
    /// Parse a case-insensitive source name.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "app" => Some(Self::App),
            "runtime" => Some(Self::Runtime),
            "frontend" => Some(Self::Frontend),
            "stdio" => Some(Self::Stdio),
            "panic" => Some(Self::Panic),
            _ => None,
        }
    }

    /// Canonical lowercase name of this source.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Runtime => "runtime",
            Self::Frontend => "frontend",
            Self::Stdio => "stdio",
            Self::Panic => "panic",
        }
    }
}

/// One captured runtime log entry.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    /// Strictly monotonic sequence number within this process (starts at 1).
    pub seq: u64,
    /// Wall-clock timestamp in milliseconds since the Unix epoch.
    pub timestamp_ms: i64,
    /// Severity level.
    pub level: Level,
    /// Origin category.
    pub source: Source,
    /// Subsystem or module path (e.g. `"bern.host"`, `"bern.winui3"`, `"my_core::sync"`).
    pub target: String,
    /// Log message text.
    pub message: String,
}

impl Entry {
    /// Approximate memory footprint used for ring-buffer byte budgeting.
    fn approx_bytes(&self) -> usize {
        self.target.len() + self.message.len() + 64
    }

    /// Format as a single UTC timestamped line for exports and log files.
    pub fn format_line(&self) -> String {
        format!(
            "{} [{}] [{}] {}: {}",
            format_utc_ms(self.timestamp_ms),
            self.level.tag(),
            self.source.as_str(),
            self.target,
            self.message
        )
    }

    /// Encode as a protocol `LogEntry` record.
    pub fn to_value(&self) -> Value {
        Value::Record(vec![
            Value::Int(self.seq.min(i64::MAX as u64) as i64),
            Value::Int(self.timestamp_ms),
            Value::Text(self.level.as_str().to_string()),
            Value::Text(self.source.as_str().to_string()),
            Value::Text(self.target.clone()),
            Value::Text(self.message.clone()),
        ])
    }
}

/// Filter and pagination options for [`query`] and [`export_text`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogQuery {
    /// Return only entries with `seq > after_seq` (for incremental updates).
    pub after_seq: Option<u64>,
    /// Minimum severity level to include.
    pub min_level: Option<Level>,
    /// Optional origin filter.
    pub source: Option<Source>,
    /// Optional case-insensitive prefix match on [`Entry::target`].
    pub target_prefix: Option<String>,
    /// Optional case-insensitive substring match across target and message.
    pub keyword: Option<String>,
    /// Maximum number of entries to return (`None` returns all matching buffered entries).
    pub limit: Option<usize>,
    /// When `limit` is set and `tail` is true (default when using [`LogQuery::tail`]),
    /// keep the newest `limit` matching entries in chronological order; otherwise keep
    /// the oldest `limit` entries starting after `after_seq`.
    pub tail: bool,
}

impl LogQuery {
    /// Query the newest `limit` entries in chronological order.
    pub fn tail(limit: usize) -> Self {
        Self {
            limit: Some(limit),
            tail: true,
            ..Self::default()
        }
    }

    /// Query entries added after `seq` in chronological order.
    pub fn since(seq: u64) -> Self {
        Self {
            after_seq: Some(seq),
            ..Self::default()
        }
    }

    pub fn min_level(mut self, level: Level) -> Self {
        self.min_level = Some(level);
        self
    }

    pub fn source(mut self, source: Source) -> Self {
        self.source = Some(source);
        self
    }

    pub fn target_prefix(mut self, prefix: impl Into<String>) -> Self {
        let prefix = prefix.into();
        self.target_prefix = (!prefix.trim().is_empty()).then_some(prefix);
        self
    }

    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        let keyword = keyword.into();
        self.keyword = (!keyword.trim().is_empty()).then_some(keyword);
        self
    }

    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    fn matches(
        &self,
        entry: &Entry,
        target_prefix_lower: Option<&str>,
        keyword_lower: Option<&str>,
    ) -> bool {
        if let Some(after) = self.after_seq
            && entry.seq <= after
        {
            return false;
        }
        if let Some(min) = self.min_level
            && entry.level < min
        {
            return false;
        }
        if let Some(source) = self.source
            && entry.source != source
        {
            return false;
        }
        if let Some(prefix) = target_prefix_lower
            && !entry.target.to_ascii_lowercase().starts_with(prefix)
        {
            return false;
        }
        if let Some(needle) = keyword_lower {
            let in_msg = entry.message.to_ascii_lowercase().contains(needle);
            let in_target = entry.target.to_ascii_lowercase().contains(needle);
            if !in_msg && !in_target {
                return false;
            }
        }
        true
    }
}

/// Result of [`query`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogPage {
    /// Matching entries in ascending [`Entry::seq`] order.
    pub entries: Vec<Entry>,
    /// Highest sequence number recorded so far (even if filtered out or cleared).
    pub latest_seq: u64,
    /// Number of entries evicted from the ring buffer due to capacity limits.
    pub dropped: u64,
    /// Current active minimum capture level.
    pub level: Level,
}

impl LogPage {
    /// Encode as a protocol `LogPage` record.
    pub fn to_value(&self) -> Value {
        Value::Record(vec![
            Value::List(self.entries.iter().map(Entry::to_value).collect()),
            Value::Int(self.latest_seq.min(i64::MAX as u64) as i64),
            Value::Int(self.dropped.min(i64::MAX as u64) as i64),
            Value::Text(self.level.as_str().to_string()),
        ])
    }
}

/// Configuration for the in-memory log ring buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Minimum level accepted into the buffer (default: [`Level::Info`]).
    pub level: Level,
    /// Maximum number of entries retained in memory (default: [`DEFAULT_MAX_ENTRIES`]).
    pub max_entries: usize,
    /// Maximum total approximate bytes retained in memory (default: [`DEFAULT_MAX_BYTES`]).
    pub max_bytes: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            level: Level::Info,
            max_entries: DEFAULT_MAX_ENTRIES,
            max_bytes: DEFAULT_MAX_BYTES,
        }
    }
}

/// Optional mirror callback invoked for each accepted entry (e.g. Android `logcat`).
pub type Mirror = Arc<dyn Fn(&Entry) + Send + Sync>;

struct Subscriber {
    id: u64,
    callback: Arc<dyn Fn() + Send + Sync>,
    #[cfg(not(target_arch = "wasm32"))]
    interval: Duration,
    #[cfg(not(target_arch = "wasm32"))]
    last_notified: Option<Instant>,
    #[cfg(not(target_arch = "wasm32"))]
    pending: bool,
}

struct RingState {
    entries: VecDeque<Entry>,
    buffered_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
    next_seq: u64,
    dropped: u64,
    mirror: Option<Mirror>,
}

impl RingState {
    const fn new() -> Self {
        Self {
            entries: VecDeque::new(),
            buffered_bytes: 0,
            max_entries: DEFAULT_MAX_ENTRIES,
            max_bytes: DEFAULT_MAX_BYTES,
            next_seq: 1,
            dropped: 0,
            mirror: None,
        }
    }

    fn trim(&mut self) {
        while (self.entries.len() > self.max_entries || self.buffered_bytes > self.max_bytes)
            && self.entries.len() > 1
        {
            if let Some(evicted) = self.entries.pop_front() {
                self.buffered_bytes = self.buffered_bytes.saturating_sub(evicted.approx_bytes());
                self.dropped += 1;
            }
        }
        if self.max_entries == 0 {
            let count = self.entries.len() as u64;
            self.entries.clear();
            self.buffered_bytes = 0;
            self.dropped += count;
        }
    }
}

static ACTIVE_LEVEL: AtomicU8 = AtomicU8::new(Level::Info as u8);
static STATE: Mutex<RingState> = Mutex::new(RingState::new());
static SUBSCRIBERS: Mutex<Vec<Subscriber>> = Mutex::new(Vec::new());
static NEXT_SUBSCRIBER: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static IN_LOG: Cell<bool> = const { Cell::new(false) };
}

struct ReentrancyGuard;

impl ReentrancyGuard {
    fn enter() -> Option<Self> {
        IN_LOG.with(|flag| {
            if flag.get() {
                None
            } else {
                flag.set(true);
                Some(Self)
            }
        })
    }
}

impl Drop for ReentrancyGuard {
    fn drop(&mut self) {
        IN_LOG.with(|flag| flag.set(false));
    }
}

/// Active minimum level for capturing logs (`Info` by default).
#[inline(always)]
pub fn level() -> Level {
    Level::from_u8(ACTIVE_LEVEL.load(Ordering::Relaxed)).unwrap_or(Level::Info)
}

/// Active minimum level as its numeric code (`0` trace .. `4` error).
#[inline(always)]
pub fn level_u8() -> u8 {
    ACTIVE_LEVEL.load(Ordering::Relaxed)
}

/// Whether entries at `level` will currently be captured.
#[inline(always)]
pub fn enabled(entry_level: Level) -> bool {
    (entry_level as u8) >= ACTIVE_LEVEL.load(Ordering::Relaxed)
}

/// Change the active minimum capture level at runtime without restarting.
pub fn set_level(new_level: Level) {
    ACTIVE_LEVEL.store(new_level as u8, Ordering::Release);
    bridge::sync_log_max_level(new_level);
}

/// Update ring-buffer capacity and minimum level.
pub fn configure(config: Config) {
    set_level(config.level);
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    state.max_entries = config.max_entries;
    state.max_bytes = config.max_bytes;
    state.trim();
}

/// Install a platform mirror callback invoked whenever an entry is recorded
/// (for example, forwarding runtime logs to `logcat` on Android).
pub fn set_mirror(mirror: Option<Mirror>) {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).mirror = mirror;
}

/// Current wall-clock timestamp in milliseconds since Unix epoch.
pub(crate) fn now_unix_ms() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        #[link(wasm_import_module = "bern")]
        unsafe extern "C" {
            fn unix_ms() -> f64;
        }
        // SAFETY: the browser host provides `bern.unix_ms`.
        unsafe { unix_ms() as i64 }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

/// Record an application log entry (convenience wrapper around [`record`]).
pub fn write(entry_level: Level, target: impl Into<String>, message: impl Into<String>) {
    record(entry_level, Source::App, target, message);
}

/// Record a log entry with an explicit [`Source`].
///
/// Entries below the current [`level`] are ignored immediately except for
/// [`Source::Panic`], which is always recorded at `Error` or higher.
pub fn record(
    entry_level: Level,
    source: Source,
    target: impl Into<String>,
    message: impl Into<String>,
) {
    if source != Source::Panic && !enabled(entry_level) {
        return;
    }
    let Some(_guard) = ReentrancyGuard::enter() else {
        return;
    };
    let target = target.into();
    let target = if target.trim().is_empty() {
        source.as_str().to_string()
    } else {
        target
    };
    let message = message.into();
    let timestamp_ms = now_unix_ms();

    let (entry, mirror) = {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let seq = state.next_seq;
        state.next_seq = state.next_seq.saturating_add(1);
        let entry = Entry {
            seq,
            timestamp_ms,
            level: entry_level,
            source,
            target,
            message,
        };
        state.buffered_bytes = state.buffered_bytes.saturating_add(entry.approx_bytes());
        state.entries.push_back(entry.clone());
        state.trim();
        (entry, state.mirror.clone())
    };

    persist::enqueue(&entry);
    if let Some(mirror) = mirror {
        mirror(&entry);
    }
    notify_subscribers();
}

/// Snapshot entries currently in the ring buffer matching `filter`.
pub fn query(filter: &LogQuery) -> LogPage {
    let target_prefix_lower = filter
        .target_prefix
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let keyword_lower = filter
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let latest_seq = state.next_seq.saturating_sub(1);
    let dropped = state.dropped;

    let mut matched: Vec<Entry> = if filter.tail
        && let Some(limit) = filter.limit
    {
        let mut rev: Vec<Entry> = state
            .entries
            .iter()
            .rev()
            .filter(|entry| {
                filter.matches(
                    entry,
                    target_prefix_lower.as_deref(),
                    keyword_lower.as_deref(),
                )
            })
            .take(limit)
            .cloned()
            .collect();
        rev.reverse();
        rev
    } else {
        let iter = state.entries.iter().filter(|entry| {
            filter.matches(
                entry,
                target_prefix_lower.as_deref(),
                keyword_lower.as_deref(),
            )
        });
        match filter.limit {
            Some(limit) => iter.take(limit).cloned().collect(),
            None => iter.cloned().collect(),
        }
    };
    matched.shrink_to_fit();

    LogPage {
        entries: matched,
        latest_seq,
        dropped,
        level: level(),
    }
}

/// Highest sequence number recorded so far (`0` when no log has been recorded yet).
pub fn latest_seq() -> u64 {
    STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .next_seq
        .saturating_sub(1)
}

/// Format all buffered entries matching `filter` as newline-separated UTC lines,
/// ready for copying to the clipboard or exporting to a file.
pub fn export_text(filter: &LogQuery) -> String {
    let page = query(filter);
    let mut out = String::new();
    for entry in &page.entries {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&entry.format_line());
    }
    out
}

/// Clear all currently buffered entries in memory.
///
/// Sequence numbers keep increasing monotonically so incremental readers using
/// `after_seq` continue to work without ambiguity.
pub fn clear() {
    {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        state.entries.clear();
        state.buffered_bytes = 0;
    }
    notify_subscribers();
}

/// Run `f` while holding the ring buffer lock (used when atomically snapshotting
/// early-startup entries and registering the file writer).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn with_ring_locked<R>(f: impl FnOnce(&VecDeque<Entry>) -> R) -> R {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(&state.entries)
}

/// Keeps a log change subscription registered until dropped.
pub struct LogSubscription {
    id: u64,
}

impl Drop for LogSubscription {
    fn drop(&mut self) {
        if let Ok(mut subs) = SUBSCRIBERS.lock() {
            subs.retain(|sub| sub.id != self.id);
        }
    }
}

/// Wake an engine [`crate::wake::Waker`] whenever new logs arrive or the buffer
/// is cleared, coalescing bursts to [`DEFAULT_NOTIFY_INTERVAL`] (200 ms).
pub fn subscribe_waker(waker: crate::wake::Waker) -> LogSubscription {
    subscribe_throttled(DEFAULT_NOTIFY_INTERVAL, move || {
        waker.wake();
    })
}

/// Wake an engine [`crate::wake::Waker`] with a custom coalescing `interval`.
pub fn subscribe_waker_throttled(waker: crate::wake::Waker, interval: Duration) -> LogSubscription {
    subscribe_throttled(interval, move || {
        waker.wake();
    })
}

/// Register a callback invoked when logs change, coalescing bursts to `interval`.
pub fn subscribe_throttled(
    interval: Duration,
    callback: impl Fn() + Send + Sync + 'static,
) -> LogSubscription {
    #[cfg(target_arch = "wasm32")]
    let _ = interval;
    let id = NEXT_SUBSCRIBER.fetch_add(1, Ordering::Relaxed);
    SUBSCRIBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Subscriber {
            id,
            callback: Arc::new(callback),
            #[cfg(not(target_arch = "wasm32"))]
            interval,
            #[cfg(not(target_arch = "wasm32"))]
            last_notified: None,
            #[cfg(not(target_arch = "wasm32"))]
            pending: false,
        });
    LogSubscription { id }
}

#[cfg(target_arch = "wasm32")]
fn notify_subscribers() {
    let callbacks: Vec<Arc<dyn Fn() + Send + Sync>> = SUBSCRIBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|sub| Arc::clone(&sub.callback))
        .collect();
    for cb in callbacks {
        cb();
    }
}

#[cfg(not(target_arch = "wasm32"))]
static NOTIFIER: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
#[cfg(not(target_arch = "wasm32"))]
static NOTIFIER_HAS_PENDING: AtomicBool = AtomicBool::new(false);

#[cfg(not(target_arch = "wasm32"))]
fn ensure_notifier() {
    let thread = NOTIFIER.get_or_init(|| {
        std::thread::Builder::new()
            .name("bern-logs-notify".into())
            .spawn(|| {
                loop {
                    let (due, wait) = {
                        let now = Instant::now();
                        let mut subs = SUBSCRIBERS.lock().unwrap_or_else(|e| e.into_inner());
                        let mut due = Vec::new();
                        let mut next_wait: Option<Duration> = None;
                        for sub in subs.iter_mut() {
                            if !sub.pending {
                                continue;
                            }
                            let ready = match sub.last_notified {
                                None => true,
                                Some(last) => {
                                    let elapsed = now.saturating_duration_since(last);
                                    if elapsed >= sub.interval {
                                        true
                                    } else {
                                        let remain = sub.interval - elapsed;
                                        next_wait = Some(match next_wait {
                                            Some(cur) => cur.min(remain),
                                            None => remain,
                                        });
                                        false
                                    }
                                }
                            };
                            if ready {
                                sub.pending = false;
                                sub.last_notified = Some(now);
                                due.push(Arc::clone(&sub.callback));
                            }
                        }
                        if next_wait.is_none() {
                            NOTIFIER_HAS_PENDING.store(false, Ordering::Release);
                        }
                        (due, next_wait)
                    };
                    for cb in due {
                        cb();
                    }
                    match wait {
                        Some(delay) => std::thread::park_timeout(delay),
                        None => {
                            if !NOTIFIER_HAS_PENDING.load(Ordering::Acquire) {
                                std::thread::park();
                            }
                        }
                    }
                }
            })
            .expect("start bern-logs-notify thread")
            .thread()
            .clone()
    });
    thread.unpark();
}

#[cfg(not(target_arch = "wasm32"))]
fn notify_subscribers() {
    let (due, need_timer) = {
        let mut subs = SUBSCRIBERS.lock().unwrap_or_else(|e| e.into_inner());
        if subs.is_empty() {
            return;
        }
        let now = Instant::now();
        let mut due = Vec::new();
        let mut need_timer = false;
        for sub in subs.iter_mut() {
            let ready = sub.interval.is_zero()
                || sub
                    .last_notified
                    .is_none_or(|last| now.saturating_duration_since(last) >= sub.interval);
            if ready {
                sub.pending = false;
                sub.last_notified = Some(now);
                due.push(Arc::clone(&sub.callback));
            } else {
                sub.pending = true;
                need_timer = true;
            }
        }
        (due, need_timer)
    };
    if need_timer {
        NOTIFIER_HAS_PENDING.store(true, Ordering::Release);
        ensure_notifier();
    }
    for cb in due {
        cb();
    }
}

static PANIC_HOOK_INSTALLED: Once = Once::new();

/// Install a chained panic hook (once per process) that records panics into the
/// runtime log buffer and flushes disk logs before delegating to the previous hook.
pub fn install_panic_hook() {
    PANIC_HOOK_INSTALLED.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let location = info
                .location()
                .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
                .unwrap_or_else(|| "unknown".to_string());
            let payload = info
                .payload()
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                .unwrap_or("non-string panic payload");
            record(
                Level::Error,
                Source::Panic,
                "panic",
                format!("panicked at {location}: {payload}"),
            );
            flush();
            previous(info);
        }));
    });
}

/// Format Unix epoch milliseconds as `YYYY-MM-DDTHH:MM:SS.mmmZ` without external crates.
pub(crate) fn format_utc_ms(timestamp_ms: i64) -> String {
    let total_secs = timestamp_ms.div_euclid(1_000);
    let millis = timestamp_ms.rem_euclid(1_000);
    let days = total_secs.div_euclid(86_400);
    let sec_of_day = total_secs.rem_euclid(86_400);
    let hour = sec_of_day / 3_600;
    let minute = (sec_of_day % 3_600) / 60;
    let second = sec_of_day % 60;

    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Execute a framework `logs.*` session command (`logs.read`, `logs.level`, `logs.clear`).
pub fn run_session_command(
    command: bern_protocol::SessionCommand,
    params: &[Value],
) -> Result<Value, CommandError> {
    use bern_protocol::SessionCommand;
    let opt_text = |index: usize| -> Option<String> {
        match params.get(index) {
            Some(Value::Optional(Some(inner))) => match inner.as_ref() {
                Value::Text(text) if !text.trim().is_empty() => Some(text.clone()),
                _ => None,
            },
            Some(Value::Text(text)) if !text.trim().is_empty() => Some(text.clone()),
            _ => None,
        }
    };
    let opt_int = |index: usize| -> Option<i64> {
        match params.get(index) {
            Some(Value::Optional(Some(inner))) => match inner.as_ref() {
                Value::Int(n) => Some(*n),
                _ => None,
            },
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        }
    };
    match command {
        SessionCommand::LogsRead => {
            let after_seq = opt_int(0).map(|n| n.max(0) as u64);
            let min_level = match opt_text(1) {
                Some(text) => Some(Level::parse(&text).ok_or_else(|| {
                    CommandError::invalid_params(format!(
                        "invalid log level `{text}`; expected trace, debug, info, warn, or error"
                    ))
                })?),
                None => None,
            };
            let source = match opt_text(2) {
                Some(text) => Some(Source::parse(&text).ok_or_else(|| {
                    CommandError::invalid_params(format!(
                        "invalid log source `{text}`; expected app, runtime, frontend, stdio, or panic"
                    ))
                })?),
                None => None,
            };
            let target_prefix = opt_text(3);
            let keyword = opt_text(4);
            let limit = opt_int(5).map(|n| n.clamp(0, 10_000) as usize);
            let filter = LogQuery {
                after_seq,
                min_level,
                source,
                target_prefix,
                keyword,
                limit: limit.or(Some(200)),
                tail: after_seq.is_none(),
            };
            Ok(query(&filter).to_value())
        }
        SessionCommand::LogsLevel => {
            if let Some(text) = opt_text(0) {
                let parsed = Level::parse(&text).ok_or_else(|| {
                    CommandError::invalid_params(format!(
                        "invalid log level `{text}`; expected trace, debug, info, warn, or error"
                    ))
                })?;
                set_level(parsed);
            }
            Ok(Value::Text(level().as_str().to_string()))
        }
        SessionCommand::LogsClear => {
            clear();
            Ok(Value::Unit)
        }
        _ => Err(CommandError::unknown_command(command.id())),
    }
}

/// Record a `Trace` log entry from application code.
#[macro_export]
macro_rules! log_trace {
    (target: $target:expr, $($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Trace) {
            $crate::logs::write($crate::logs::Level::Trace, $target, ::std::format!($($arg)+));
        }
    }};
    ($($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Trace) {
            $crate::logs::write($crate::logs::Level::Trace, module_path!(), ::std::format!($($arg)+));
        }
    }};
}

/// Record a `Debug` log entry from application code.
#[macro_export]
macro_rules! log_debug {
    (target: $target:expr, $($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Debug) {
            $crate::logs::write($crate::logs::Level::Debug, $target, ::std::format!($($arg)+));
        }
    }};
    ($($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Debug) {
            $crate::logs::write($crate::logs::Level::Debug, module_path!(), ::std::format!($($arg)+));
        }
    }};
}

/// Record an `Info` log entry from application code.
#[macro_export]
macro_rules! log_info {
    (target: $target:expr, $($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Info) {
            $crate::logs::write($crate::logs::Level::Info, $target, ::std::format!($($arg)+));
        }
    }};
    ($($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Info) {
            $crate::logs::write($crate::logs::Level::Info, module_path!(), ::std::format!($($arg)+));
        }
    }};
}

/// Record a `Warn` log entry from application code.
#[macro_export]
macro_rules! log_warn {
    (target: $target:expr, $($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Warn) {
            $crate::logs::write($crate::logs::Level::Warn, $target, ::std::format!($($arg)+));
        }
    }};
    ($($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Warn) {
            $crate::logs::write($crate::logs::Level::Warn, module_path!(), ::std::format!($($arg)+));
        }
    }};
}

/// Record an `Error` log entry from application code.
#[macro_export]
macro_rules! log_error {
    (target: $target:expr, $($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Error) {
            $crate::logs::write($crate::logs::Level::Error, $target, ::std::format!($($arg)+));
        }
    }};
    ($($arg:tt)+) => {{
        if $crate::logs::enabled($crate::logs::Level::Error) {
            $crate::logs::write($crate::logs::Level::Error, module_path!(), ::std::format!($($arg)+));
        }
    }};
}

#[cfg(test)]
mod tests;
