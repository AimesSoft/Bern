//! Optional asynchronous file persistence and rotation for runtime logs.

use super::{Entry, Level};
use bern_protocol::CommandError;
use std::path::PathBuf;

/// Default maximum size of a single log file before rotating (4 MiB).
pub const DEFAULT_MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// Default number of log files retained (1 current + 2 previous).
pub const DEFAULT_MAX_FILES: usize = 3;

/// Configuration for optional asynchronous disk log persistence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileConfig {
    /// Directory where log files are written. When `None`, uses [`crate::storage::logs_dir`].
    pub dir: Option<PathBuf>,
    /// Maximum size in bytes of `current.log` before rotating (default: 4 MiB).
    pub max_file_bytes: u64,
    /// Total number of log files to keep including `current.log` (minimum 1, default: 3).
    pub max_files: usize,
    /// Optional minimum level written to disk (`None` writes everything accepted by the ring buffer).
    pub min_level: Option<Level>,
    /// Backfill entries already in the memory ring buffer when file logging is enabled (default: true).
    pub backfill: bool,
}

impl Default for FileConfig {
    fn default() -> Self {
        Self {
            dir: None,
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_files: DEFAULT_MAX_FILES,
            min_level: None,
            backfill: true,
        }
    }
}

impl FileConfig {
    pub fn directory(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: Some(dir.into()),
            ..Self::default()
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;

    pub fn enable_file_logging(_config: FileConfig) -> Result<PathBuf, CommandError> {
        Err(CommandError::new(
            "platform_unavailable",
            "file logging is not available in the browser",
        ))
    }

    pub fn disable_file_logging() {}

    pub fn enqueue(_entry: &Entry) {}

    pub fn flush() {}

    pub fn log_dir() -> Option<PathBuf> {
        None
    }

    pub fn current_log_file() -> Option<PathBuf> {
        None
    }

    pub fn list_log_files() -> Vec<PathBuf> {
        Vec::new()
    }

    pub fn read_previous_session(_max_bytes: usize) -> Result<Option<String>, CommandError> {
        Ok(None)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;
    use std::fs::{self, File, OpenOptions};
    use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::mpsc::{self, SyncSender};
    use std::thread;
    use std::time::Duration;

    const CURRENT_NAME: &str = "current.log";
    const PREVIOUS_NAME: &str = "previous.log";
    const CHANNEL_CAPACITY: usize = 4_096;

    enum WriterMsg {
        Line(String),
        Flush(mpsc::Sender<()>),
        Shutdown(mpsc::Sender<()>),
    }

    struct ActiveWriter {
        dir: PathBuf,
        current_path: PathBuf,
        min_level: Option<Level>,
        sender: SyncSender<WriterMsg>,
    }

    static WRITER: Mutex<Option<ActiveWriter>> = Mutex::new(None);

    fn archived_name(index: usize) -> String {
        if index <= 1 {
            PREVIOUS_NAME.to_string()
        } else {
            format!("previous.{index}.log")
        }
    }

    fn rotate_files(dir: &Path, max_files: usize) {
        let current = dir.join(CURRENT_NAME);
        if max_files <= 1 {
            let _ = fs::remove_file(&current);
            return;
        }
        let archives = max_files - 1;
        // Remove the oldest slot if present, then shift older archives up by one.
        let _ = fs::remove_file(dir.join(archived_name(archives)));
        for index in (1..archives).rev() {
            let src = dir.join(archived_name(index));
            let dst = dir.join(archived_name(index + 1));
            if src.exists() {
                let _ = fs::rename(&src, &dst);
            }
        }
        if current.exists() {
            let _ = fs::rename(&current, dir.join(PREVIOUS_NAME));
        }
    }

    fn open_current(path: &Path) -> std::io::Result<(BufWriter<File>, u64)> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok((BufWriter::new(file), size))
    }

    pub fn enable_file_logging(config: FileConfig) -> Result<PathBuf, CommandError> {
        let dir = match config.dir {
            Some(dir) => dir,
            None => crate::storage::logs_dir().ok_or_else(|| {
                CommandError::new(
                    "platform_unavailable",
                    "no application log directory is installed; specify FileConfig.dir",
                )
            })?,
        };
        fs::create_dir_all(&dir).map_err(|error| {
            CommandError::new(
                "log_file_failed",
                format!("cannot create log directory `{}`: {error}", dir.display()),
            )
        })?;

        disable_file_logging();

        let max_files = config.max_files.max(1);
        let max_file_bytes = config.max_file_bytes.max(1024);
        let current_path = dir.join(CURRENT_NAME);
        if current_path.metadata().is_ok_and(|meta| meta.len() > 0) {
            rotate_files(&dir, max_files);
        }

        // Verify writability synchronously before spawning the background thread.
        let (mut writer, mut written) = open_current(&current_path).map_err(|error| {
            CommandError::new(
                "log_file_failed",
                format!("cannot open `{}`: {error}", current_path.display()),
            )
        })?;

        let (tx, rx) = mpsc::sync_channel::<WriterMsg>(CHANNEL_CAPACITY);
        let thread_dir = dir.clone();
        let thread_path = current_path.clone();
        thread::Builder::new()
            .name("bern-logs-writer".into())
            .spawn(move || {
                let mut next = rx.recv().ok();
                while let Some(msg) = next {
                    match msg {
                        WriterMsg::Line(line) => {
                            let bytes = line.len() as u64 + 1;
                            if written > 0 && written.saturating_add(bytes) > max_file_bytes {
                                let _ = writer.flush();
                                drop(writer);
                                rotate_files(&thread_dir, max_files);
                                match open_current(&thread_path) {
                                    Ok((new_writer, new_size)) => {
                                        writer = new_writer;
                                        written = new_size;
                                    }
                                    Err(_) => break,
                                }
                            }
                            if writer.write_all(line.as_bytes()).is_ok()
                                && writer.write_all(b"\n").is_ok()
                            {
                                written = written.saturating_add(bytes);
                            }
                            match rx.try_recv() {
                                Ok(more) => {
                                    next = Some(more);
                                    continue;
                                }
                                Err(mpsc::TryRecvError::Empty) => {
                                    let _ = writer.flush();
                                }
                                Err(mpsc::TryRecvError::Disconnected) => {
                                    let _ = writer.flush();
                                    break;
                                }
                            }
                        }
                        WriterMsg::Flush(done) => {
                            let _ = writer.flush();
                            let _ = done.send(());
                        }
                        WriterMsg::Shutdown(done) => {
                            let _ = writer.flush();
                            let _ = done.send(());
                            break;
                        }
                    }
                    next = rx.recv().ok();
                }
            })
            .map_err(|error| {
                CommandError::new(
                    "log_file_failed",
                    format!("cannot start log writer thread: {error}"),
                )
            })?;

        // Capture the backfill snapshot and install the active writer atomically
        // with respect to `STATE` so concurrent logs cannot be missed or reordered.
        let backfill_entries = super::super::with_ring_locked(|entries| {
            let snapshot = if config.backfill {
                entries.iter().cloned().collect()
            } else {
                Vec::new()
            };
            let mut guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(ActiveWriter {
                dir,
                current_path: current_path.clone(),
                min_level: config.min_level,
                sender: tx.clone(),
            });
            snapshot
        });

        for entry in backfill_entries {
            if config.min_level.is_none_or(|min| entry.level >= min) {
                let _ = tx.try_send(WriterMsg::Line(entry.format_line()));
            }
        }

        Ok(current_path)
    }

    pub fn disable_file_logging() {
        let active = WRITER.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(active) = active {
            let (tx, rx) = mpsc::channel();
            if active.sender.send(WriterMsg::Shutdown(tx)).is_ok() {
                let _ = rx.recv_timeout(Duration::from_millis(500));
            }
        }
    }

    pub fn enqueue(entry: &Entry) {
        let sender = {
            let guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
            let Some(active) = guard.as_ref() else {
                return;
            };
            if active.min_level.is_some_and(|min| entry.level < min) {
                return;
            }
            active.sender.clone()
        };
        let _ = sender.try_send(WriterMsg::Line(entry.format_line()));
    }

    pub fn flush() {
        let sender = {
            let guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
            guard.as_ref().map(|active| active.sender.clone())
        };
        if let Some(sender) = sender {
            let (tx, rx) = mpsc::channel();
            if sender.send(WriterMsg::Flush(tx)).is_ok() {
                let _ = rx.recv_timeout(Duration::from_millis(500));
            }
        }
    }

    pub fn log_dir() -> Option<PathBuf> {
        WRITER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|active| active.dir.clone())
            .or_else(crate::storage::logs_dir)
    }

    pub fn current_log_file() -> Option<PathBuf> {
        WRITER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|active| active.current_path.clone())
    }

    pub fn list_log_files() -> Vec<PathBuf> {
        let Some(dir) = log_dir() else {
            return Vec::new();
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "log"))
            .collect();
        files.sort_by(|a, b| {
            let rank = |path: &Path| -> (u8, String) {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string();
                if name == CURRENT_NAME {
                    (0, name)
                } else if name == PREVIOUS_NAME {
                    (1, name)
                } else {
                    (2, name)
                }
            };
            rank(a).cmp(&rank(b))
        });
        files
    }

    pub fn read_previous_session(max_bytes: usize) -> Result<Option<String>, CommandError> {
        let Some(dir) = log_dir() else {
            return Ok(None);
        };
        let path = dir.join(PREVIOUS_NAME);
        if !path.is_file() {
            return Ok(None);
        }
        let mut file = File::open(&path).map_err(|error| {
            CommandError::new(
                "log_read_failed",
                format!("cannot open `{}`: {error}", path.display()),
            )
        })?;
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        if max_bytes > 0 && len > max_bytes as u64 {
            let offset = len - max_bytes as u64;
            file.seek(SeekFrom::Start(offset)).map_err(|error| {
                CommandError::new("log_read_failed", format!("cannot seek log file: {error}"))
            })?;
        }
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).map_err(|error| {
            CommandError::new("log_read_failed", format!("cannot read log file: {error}"))
        })?;
        let text = String::from_utf8_lossy(&buf).into_owned();
        // If we started mid-file, drop the potentially truncated leading partial line.
        if max_bytes > 0
            && len > max_bytes as u64
            && let Some(pos) = text.find('\n')
        {
            return Ok(Some(text[pos + 1..].to_string()));
        }
        Ok(Some(text))
    }
}

/// Enable asynchronous file logging with rotation. Returns the path to `current.log`.
pub fn enable_file_logging(config: FileConfig) -> Result<PathBuf, CommandError> {
    imp::enable_file_logging(config)
}

/// Flush and stop asynchronous file logging.
pub fn disable_file_logging() {
    imp::disable_file_logging();
}

pub(crate) fn enqueue(entry: &Entry) {
    imp::enqueue(entry);
}

/// Flush any queued disk log lines (best-effort, bounded wait).
pub fn flush() {
    imp::flush();
}

/// Directory containing runtime log files, if file logging is enabled or an
/// application log directory is installed.
pub fn log_dir() -> Option<PathBuf> {
    imp::log_dir()
}

/// Path to the active `current.log` file when file logging is enabled.
pub fn current_log_file() -> Option<PathBuf> {
    imp::current_log_file()
}

/// Existing `.log` files in [`log_dir`], newest first (`current.log`, `previous.log`, ...).
pub fn list_log_files() -> Vec<PathBuf> {
    imp::list_log_files()
}

/// Read up to the last `max_bytes` of the previous session's rotated log file
/// (`previous.log`), or `Ok(None)` if none exists. Pass `0` to read the whole file.
pub fn read_previous_session(max_bytes: usize) -> Result<Option<String>, CommandError> {
    imp::read_previous_session(max_bytes)
}
