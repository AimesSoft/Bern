use super::*;
use serde_json::{Value, json};
use std::sync::Mutex;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Plan {
    pub steps: Vec<String>,
    /// Count of completed steps, advanced one at a time.
    pub completed: usize,
    pub specified: bool,
}
impl Plan {
    pub(crate) fn new(steps: Vec<String>, specified: bool) -> Result<Self> {
        if steps.is_empty()
            || steps.len() > 24
            || steps.iter().any(|s| s.trim().is_empty() || s.len() > 512)
        {
            return Err(Error::new(
                "invalid_plan",
                "Supply 1–24 short, nonempty steps",
            ));
        }
        Ok(Self {
            steps,
            completed: 0,
            specified,
        })
    }
}
/// Save this value in the host's private store to resume a conversation and plan.
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct SessionSnapshot {
    #[serde(default)]
    pub(crate) endpoint: Option<String>,
    #[serde(default)]
    pub(crate) cli_session_id: Option<String>,
    pub(crate) messages: Vec<Value>,
    pub(crate) summary: String,
    pub plan: Plan,
}
impl SessionSnapshot {
    /// Close an interrupted tool exchange before handing it back to a future model turn.
    pub(crate) fn close_interrupted_calls(&mut self) {
        if let Some(last) = self.messages.iter().rposition(|m| m["role"] != "tool")
            && let Some(calls) = self.messages[last]["tool_calls"].as_array()
        {
            let missing: Vec<_> = calls
                .iter()
                .filter_map(|c| c["id"].as_str())
                .filter(|id| {
                    !self.messages[last + 1..]
                        .iter()
                        .any(|r| r["tool_call_id"].as_str() == Some(*id))
                })
                .map(str::to_owned)
                .collect();
            for id in missing {
                self.messages.push(json!({"role":"tool","tool_call_id":id,"content":"Interrupted. Outcome unknown; inspect current state before retrying."}));
            }
        }
        // Keep message role alternation valid for follow-up user messages even
        // when a previous turn aborted right after tool execution.
        if self
            .messages
            .last()
            .is_some_and(|m| m["role"].as_str() == Some("tool"))
        {
            self.messages.push(json!({
                "role": "assistant",
                "content": "[Previous turn was interrupted before a final reply.]"
            }));
        }
    }

    /// Remove `reasoning_content` from already-completed turns before starting a
    /// new user message. Providers only require replaying reasoning within the
    /// active tool-calling turn, never across prior completed user turns.
    pub(crate) fn strip_prior_reasoning(&mut self) {
        for message in &mut self.messages {
            if let Some(fields) = message.as_object_mut() {
                fields.remove("reasoning_content");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_interrupted_tool_turn_restores_valid_role_tail() {
        let mut snap = SessionSnapshot {
            messages: vec![
                json!({"role": "user", "content": "check state"}),
                json!({
                    "role": "assistant",
                    "content": "",
                    "reasoning_content": "thinking",
                    "tool_calls": [
                        {"id": "call_1", "type": "function", "function": {"name": "exec_cli", "arguments": "{}"}},
                        {"id": "call_2", "type": "function", "function": {"name": "exec_cli", "arguments": "{}"}}
                    ]
                }),
                json!({"role": "tool", "tool_call_id": "call_1", "content": "{}"}),
            ],
            ..Default::default()
        };
        snap.close_interrupted_calls();
        assert_eq!(snap.messages.len(), 5);
        assert_eq!(snap.messages[3]["role"], "tool");
        assert_eq!(snap.messages[3]["tool_call_id"], "call_2");
        assert_eq!(snap.messages[4]["role"], "assistant");

        snap.strip_prior_reasoning();
        assert!(snap.messages[1].get("reasoning_content").is_none());
    }
}

#[derive(Clone)]
pub struct Session(Arc<Mutex<Option<SessionSnapshot>>>);
impl Default for Session {
    fn default() -> Self {
        Self::restore(SessionSnapshot::default())
    }
}
fn busy() -> Error {
    Error::new("session_busy", "Another run owns this session")
}
impl Session {
    /// Snapshots are trusted host storage, never model tool input.
    pub fn restore(snapshot: SessionSnapshot) -> Self {
        Self(Arc::new(Mutex::new(Some(snapshot))))
    }
    pub fn snapshot(&self) -> Result<SessionSnapshot> {
        self.0.lock().unwrap().clone().ok_or_else(busy)
    }
    pub fn specify_plan(&self, steps: Vec<String>) -> Result<()> {
        self.0.lock().unwrap().as_mut().ok_or_else(busy)?.plan = Plan::new(steps, true)?;
        Ok(())
    }
    pub(crate) fn enter(&self) -> Result<SessionLease> {
        let state = self.0.lock().unwrap().take().ok_or_else(busy)?;
        Ok(SessionLease {
            session: self.clone(),
            state,
        })
    }
}
pub(crate) struct SessionLease {
    session: Session,
    pub state: SessionSnapshot,
}
impl Drop for SessionLease {
    fn drop(&mut self) {
        self.state.close_interrupted_calls();
        *self.session.0.lock().unwrap() = Some(std::mem::take(&mut self.state));
    }
}
