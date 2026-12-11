use assistant_protocol::assistant::{self, State};
use bern::CommandError;

pub struct AssistantEngine(State);
impl Default for AssistantEngine {
    fn default() -> Self {
        Self(State {
            endpoint: String::new(),
            model: String::new(),
            has_key: false,
            reply: "Assistant disabled on this target".into(),
            busy: false,
        })
    }
}
fn unavailable() -> Result<(), CommandError> {
    Err(CommandError::new(
        "agent_unavailable",
        "Assistant disabled on this target",
    ))
}
impl assistant::Commands for AssistantEngine {
    fn save(&mut self, _: String, _: String, _: String) -> Result<(), CommandError> {
        unavailable()
    }
    fn test(&mut self, _: String, _: String, _: String) -> Result<(), CommandError> {
        unavailable()
    }
    fn clear_key(&mut self) -> Result<(), CommandError> {
        unavailable()
    }
    fn ask(&mut self, _: String) -> Result<(), CommandError> {
        unavailable()
    }
    fn cancel(&mut self) -> Result<(), CommandError> {
        unavailable()
    }
}
impl assistant::Engine for AssistantEngine {
    fn state(&self) -> &State {
        &self.0
    }
}
