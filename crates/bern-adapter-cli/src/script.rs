//! Compatibility API for JavaScript command routing.
pub use crate::in_process::InProcessCli as ScriptCliHost;
use bern_command::Host;
use bern_media::MediaHub;
use bern_runtime::Sessions;
use bern_script::CliRegistration;
use std::sync::Arc;
/// Keeps the in-process script CLI host installed until dropped.
pub struct CliHostGuard {
    _registration: CliRegistration,
}

/// Install an in-process CLI host for `bern.cli(...)` backed by `host`, `media` and `sessions`.
pub fn install_host(
    host: Host,
    media: MediaHub,
    sessions: Sessions,
    program: impl Into<String>,
) -> CliHostGuard {
    let dispatcher = Arc::new(ScriptCliHost::new(host, media, sessions, program));
    #[cfg(feature = "agent-host")]
    crate::in_process::host::attach(&dispatcher);
    CliHostGuard {
        _registration: bern_script::host::install_cli(dispatcher),
    }
}
