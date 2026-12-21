//! Bridge from the standard Rust `log` crate facade into `bern::logs`.

use super::{Level, Source, enabled, level, record};
use bern_protocol::CommandError;
use std::sync::atomic::{AtomicBool, Ordering};

struct BernLogBridge;

static BRIDGE: BernLogBridge = BernLogBridge;
static INSTALLED: AtomicBool = AtomicBool::new(false);

fn to_bern_level(level: log::Level) -> Level {
    match level {
        log::Level::Error => Level::Error,
        log::Level::Warn => Level::Warn,
        log::Level::Info => Level::Info,
        log::Level::Debug => Level::Debug,
        log::Level::Trace => Level::Trace,
    }
}

fn to_log_filter(level: Level) -> log::LevelFilter {
    match level {
        Level::Trace => log::LevelFilter::Trace,
        Level::Debug => log::LevelFilter::Debug,
        Level::Info => log::LevelFilter::Info,
        Level::Warn => log::LevelFilter::Warn,
        Level::Error => log::LevelFilter::Error,
    }
}

impl log::Log for BernLogBridge {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        enabled(to_bern_level(metadata.level()))
    }

    fn log(&self, rec: &log::Record<'_>) {
        let bern_level = to_bern_level(rec.level());
        if !enabled(bern_level) {
            return;
        }
        record(
            bern_level,
            Source::App,
            rec.target().to_string(),
            rec.args().to_string(),
        );
    }

    fn flush(&self) {
        super::flush();
    }
}

/// Install Bern's logger as the global `log` crate backend so logs emitted by
/// application code and third-party crates automatically appear in `bern::logs`.
///
/// Calling this more than once after installation succeeds idempotently.
/// Returns `logger_already_set` if another `log` backend was installed first.
pub fn install_log_bridge() -> Result<(), CommandError> {
    if INSTALLED.load(Ordering::Acquire) {
        log::set_max_level(to_log_filter(level()));
        return Ok(());
    }
    match log::set_logger(&BRIDGE) {
        Ok(()) => {
            INSTALLED.store(true, Ordering::Release);
            log::set_max_level(to_log_filter(level()));
            Ok(())
        }
        Err(_) => Err(CommandError::new(
            "logger_already_set",
            "a global `log` crate logger is already installed",
        )),
    }
}

pub(crate) fn sync_log_max_level(new_level: Level) {
    if INSTALLED.load(Ordering::Acquire) {
        log::set_max_level(to_log_filter(new_level));
    }
}
