//! An opt-in assistant for the live application command catalog.
mod cli;
mod model;
mod peer;
#[cfg(feature = "javascript")]
mod plugins;
mod registry;
mod session;
mod skills;
mod web;
pub use registry::SnapshotStore;
pub use session::{Plan, Session, SessionSnapshot};
pub use skills::{ApplicationSkills, Skill, Skills};
pub use web::{SearchHit, SearchProvider, SearchService};
mod run;
mod settings;
pub use bern_protocol::cli::{CliCall, CliInput, CliPolicy, CliTargetKind};
pub use cli::*;
pub use model::*;
pub use peer::*;
#[cfg(feature = "javascript")]
pub use plugins::*;
pub use run::*;
use serde::{Deserialize, Serialize};
pub use settings::*;
use std::{future::Future, pin::Pin, sync::Arc};

pub type Task<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Error {
    pub code: String,
    pub message: String,
}
impl Error {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}
impl From<bern_protocol::cli::CliError> for Error {
    fn from(e: bern_protocol::cli::CliError) -> Self {
        Self::new(&e.code, e.message)
    }
}
impl From<bern_protocol::CommandError> for Error {
    fn from(e: bern_protocol::CommandError) -> Self {
        Self::new(&e.code, e.message)
    }
}
pub(crate) fn spawn<F, Fut>(f: F)
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = ()> + 'static,
{
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || futures_executor::block_on(f()));
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(f());
}
pub(crate) async fn delay(ms: u32) {
    #[cfg(not(target_arch = "wasm32"))]
    futures_timer::Delay::new(std::time::Duration::from_millis(ms.into())).await;
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(ms).await;
}
pub type TextSink = Arc<dyn Fn(&str) + Send + Sync>;
