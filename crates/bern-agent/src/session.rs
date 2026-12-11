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
    pub(crate) messages: Vec<Value>,
    pub(crate) summary: String,
    pub plan: Plan,
}
impl SessionSnapshot {
    /// Close an interrupted tool exchange before handing it back to a future model turn.
    pub(crate) fn close_interrupted_calls(&mut self) {
        let Some(last) = self.messages.iter().rposition(|m| m["role"] != "tool") else {
            return;
        };
        let Some(calls) = self.messages[last]["tool_calls"].as_array() else {
            return;
        };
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
