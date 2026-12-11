//! The target generator turns on the application integration when requested.
#[cfg(feature = "bern-agent")]
mod enabled;
#[cfg(feature = "bern-agent")]
pub use enabled::AssistantEngine;
#[cfg(not(feature = "bern-agent"))]
mod disabled;
#[cfg(not(feature = "bern-agent"))]
pub use disabled::AssistantEngine;
