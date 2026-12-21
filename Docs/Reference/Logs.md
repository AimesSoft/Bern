**English** · [简体中文](../zh-CN/Reference/Logs.md)

# Runtime logs

Bern provides a process-wide runtime log subsystem (`bern::logs`) that stays available in **release builds** as well as debug builds. Applications can query buffered entries, subscribe to throttled updates, change the active log level without restarting, export formatted text, and optionally persist rotated log files — enabling in-app log viewer pages across all seven targets without a terminal or debugger.

## Sources

Every captured entry carries a monotonic `seq`, UTC epoch millisecond `timestamp_ms`, `level`, `source`, `target`, and `message`:

| Source | Origin |
| --- | --- |
| `app` | Application code via `bern::logs::info!` / `warn!` / `error!` / `debug!` / `trace!`, `bern::logs::write`, or the `log` crate bridge (`bern::logs::install_log_bridge`) |
| `runtime` | Bern engine host lifecycle events (`bern.host`) and failed command errors (`bern.command`; parameters are never logged automatically) |
| `frontend` | Native UI host diagnostics forwarded via `bern_log` (`bern.swiftui`, `bern.winui3`, `bern.qt`, `bern.gtk`, `bern.gpui`, `bern.compose`, `bern.web`) |
| `stdio` | Optional captured process `stderr` and `stdout` lines (`bern::logs::enable_stdio_capture`) |
| `panic` | Caught command/query/wake panics and the chained process panic hook |

## Writing logs

Application engines write structured entries directly or bridge the standard `log` crate so third-party Rust dependencies flow into the same buffer:

```rust
// Bridge the standard `log` crate once at engine startup.
let _ = bern::logs::install_log_bridge();

// Emit entries directly from application code.
bern::logs::info!("sync started");
bern::logs::warn!(target: "media.decoder", "retrying stream {}", id);
bern::logs::error!("failed to save workspace: {}", err);
```

Memory capture is active by default at `Level::Info` (retaining up to 4,000 entries or 4 MiB). Change the active level or ring-buffer limits at runtime:

```rust
bern::logs::set_level(bern::logs::Level::Debug);
bern::logs::configure(bern::logs::Config {
    level: bern::logs::Level::Info,
    max_entries: 5_000,
    max_bytes: 8 * 1024 * 1024,
});
```

## Building an in-app log viewer

To keep UI updates fast without snapshotting large lists on every command, keep a small `log_revision: i64` counter in `#[state]` and serve filtered pages through a read-only `#[queries]` provider:

```rust
// Subscribe once inside the engine's first `wake` (coalesced to 200 ms by default).
if self.log_sub.is_none() {
    if let Some(waker) = bern::wake::waker() {
        self.log_sub = Some(bern::logs::subscribe_waker(waker));
    }
}

// Query the latest 200 entries matching UI filters.
let filter = bern::logs::LogQuery::tail(200)
    .min_level(bern::logs::Level::Info)
    .keyword(search_text);
let page = bern::logs::query(&filter);

// Export formatted UTC lines for clipboard copy or file save.
let text = bern::logs::export_text(&filter);
```

## Optional file persistence and stdio capture

File persistence and stdio capture are opt-in so release builds do zero disk I/O unless requested:

```rust
// Enable asynchronous size-rotated file logging (current.log + previous.log).
let current_file = bern::logs::enable_file_logging(bern::logs::FileConfig::default())?;

// Read the previous session's log (for example, after a crash) — up to 256 KiB tail.
if let Some(previous) = bern::logs::read_previous_session(256 * 1024)? {
    // Expose previous-session diagnostics in the log viewer UI.
}

// Optionally capture C/C++ library stderr output while still mirroring to the terminal.
bern::logs::enable_stdio_capture(bern::logs::StdioCapture::stderr_only())?;
```

Default log directories returned by `bern::storage::logs_dir()` / `bern::logs::log_dir()`:

| Platform | Default log directory |
| --- | --- |
| macOS / iOS / watchOS | `~/Library/Logs/<bundle_id>` |
| tvOS | `~/Library/Caches/<bundle_id>/Logs` |
| Windows | `%LOCALAPPDATA%\<bundle_id>\Logs` |
| Linux | `$XDG_STATE_HOME/<bundle_id>/logs` (fallback `~/.local/state/<bundle_id>/logs`) |
| Android / Wear OS | `<filesDir>/<bundle_id>/logs` |
| Web | Memory-only (`None`; use `export_text` to copy or download) |

## CLI and session commands

When the control channel is enabled, the same runtime log buffer is exposed as framework session commands:

| Command | Purpose |
| --- | --- |
| `logs.read` | Read a filtered `LogPage` (`--after-seq`, `--min-level`, `--source`, `--target`, `--keyword`, `--limit`) |
| `logs.level` | Read or update the active minimum log level (`--level trace\|debug\|info\|warn\|error`) |
| `logs.clear` | Clear buffered in-memory entries (monotonic sequence numbers are preserved) |

## Frontend C ABI

Native frontends forward their own diagnostics into the same buffer:

| Function | Purpose |
| --- | --- |
| `bern_log_level() -> u8` | Current minimum level (`0` trace, `1` debug, `2` info, `3` warn, `4` error) |
| `bern_log(level, target, target_len, message, message_len)` | Record a `frontend`-sourced UTF-8 log entry |
