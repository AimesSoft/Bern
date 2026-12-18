use super::*;

fn unavailable() -> Result<(), CommandError> {
    Err(CommandError::new(
        "agent_unavailable",
        "Assistant disabled on this target",
    ))
}
impl AssistantEngine {
    pub(super) fn refresh_profile(&mut self) {
        self.state.notice = "Assistant disabled on this target".into();
    }
    pub(super) fn save_settings(
        &mut self,
        _: ProviderKind,
        _: String,
        _: String,
        _: String,
        _: String,
    ) -> Result<(), CommandError> {
        unavailable()
    }
    pub(super) fn test_settings(
        &mut self,
        _: ProviderKind,
        _: String,
        _: String,
        _: String,
        _: String,
    ) -> Result<(), CommandError> {
        unavailable()
    }
    pub(super) fn delete_key(&mut self) -> Result<(), CommandError> {
        unavailable()
    }
    pub(super) fn start_chat(&mut self, _: String) -> Result<(), CommandError> {
        unavailable()
    }
    pub(super) fn stop_chat(&mut self) {}
    pub(super) fn respond(&mut self, _: bool) -> Result<(), CommandError> {
        unavailable()
    }
}
