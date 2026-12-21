//! Runtime log bridge at the C ABI boundary and framework `logs.*` session commands.
//!
//! Native frontends forward their own diagnostics into the process log ring
//! buffer with [`bern_log`] (checking [`bern_log_level`] first if formatting is
//! expensive), while `logs.read`, `logs.level`, and `logs.clear` are answered
//! directly by the runtime.

use super::slice;
use bern_command::logs;
use bern_protocol::{CommandError, SessionCommand, Value};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub use bern_command::logs::*;

/// Run a framework `logs.*` session command.
pub(crate) fn run(command: SessionCommand, params: &[Value]) -> Result<Value, CommandError> {
    logs::run_session_command(command, params)
}

/// Record a frontend-originated log entry from Rust frontends (GTK / GPUI).
pub fn frontend_log(level: logs::Level, target: &str, message: &str) {
    logs::record(level, logs::Source::Frontend, target, message);
}

/// Active minimum log level (`0` trace, `1` debug, `2` info, `3` warn, `4` error).
#[unsafe(no_mangle)]
pub extern "C" fn bern_log_level() -> u8 {
    logs::level_u8()
}

/// Record one runtime log entry from a native frontend host.
///
/// `level`: `0` trace, `1` debug, `2` info, `3` warn, `4` error (out-of-range
/// values default to `info`).
///
/// # Safety
/// `target` must point to `target_len` readable bytes (or be null with length 0).
/// `message` must point to `message_len` readable bytes (or be null with length 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bern_log(
    level: u8,
    target: *const u8,
    target_len: usize,
    message: *const u8,
    message_len: usize,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let level = logs::Level::from_u8(level).unwrap_or(logs::Level::Info);
        if !logs::enabled(level) {
            return;
        }
        // SAFETY: guaranteed by the caller's contract.
        let target_bytes = unsafe { slice(target, target_len) };
        let message_bytes = unsafe { slice(message, message_len) };
        let target_text = String::from_utf8_lossy(target_bytes);
        let message_text = String::from_utf8_lossy(message_bytes);
        let message_trimmed = message_text.trim_end_matches(['\r', '\n']);
        if message_trimmed.is_empty() {
            return;
        }
        logs::record(
            level,
            logs::Source::Frontend,
            target_text.into_owned(),
            message_trimmed.to_string(),
        );
    }));
}
