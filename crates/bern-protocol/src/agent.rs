//! Optional assistant build settings shared with the target generator.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentConfig {
    pub base_url: String,
    pub model: String,
    pub api_key_secret: String,
    pub max_steps: u16,
    pub step_timeout_ms: u32,
}
impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.openai.com/v1".into(),
            model: String::new(),
            api_key_secret: "agent.api_key".into(),
            max_steps: 12,
            step_timeout_ms: 30000,
        }
    }
}
/// Normalize the service address before binding a credential to it.
pub fn endpoint(value: &str) -> Result<String, &'static str> {
    let invalid = || "Expected an HTTP(S) API base URL without credentials, query or fragment";
    let raw = value.trim();
    if raw.contains(['#', '\\']) || raw.chars().any(char::is_whitespace) {
        return Err(invalid());
    }
    let uri = raw.parse::<http::Uri>().map_err(|_| invalid())?;
    let scheme = uri.scheme_str().ok_or_else(invalid)?;
    let host = uri.authority().ok_or_else(invalid)?;
    if !matches!(scheme, "http" | "https")
        || host.host().is_empty()
        || host.as_str().contains(['@', '%'])
        || uri.query().is_some()
    {
        return Err(invalid());
    }
    Ok(format!(
        "{scheme}://{}{}",
        host.as_str().to_ascii_lowercase(),
        uri.path().trim_end_matches('/')
    ))
}
impl AgentConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        endpoint(&self.base_url)?;
        if self.max_steps == 0 || self.step_timeout_ms == 0 {
            return Err("Agent limits must be positive");
        }
        if self.api_key_secret.is_empty()
            || !self
                .api_key_secret
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        {
            return Err("Invalid application secret name");
        }
        Ok(())
    }
}
