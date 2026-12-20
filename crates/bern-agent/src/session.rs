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

    /// Replace leaked raw tool-call markup (such as unparsed DSML blocks) from
    /// older snapshots so subsequent turns do not imitate the broken format.
    pub(crate) fn sanitize_raw_tool_markup(&mut self) {
        for message in &mut self.messages {
            let is_plain_assistant = message["role"].as_str() == Some("assistant")
                && message["tool_calls"]
                    .as_array()
                    .is_none_or(|calls| calls.is_empty());
            if is_plain_assistant
                && let Some(content) = message["content"].as_str()
                && is_raw_tool_call_markup(content)
                && let Some(fields) = message.as_object_mut()
            {
                fields.insert(
                    "content".into(),
                    json!("[Previous turn ended before a final reply.]"),
                );
                fields.remove("reasoning_content");
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RawMarkupPrefix {
    /// Still a valid prefix of a raw tool-call markup opening tag; need more bytes.
    Partial,
    /// Confirmed raw tool-call markup opening tag (e.g. `<｜DSML｜` or `< | | DSML | |`).
    Matched,
    /// Definitely normal text, not raw tool-call markup.
    Mismatch,
}

fn is_dsml_bar(c: char) -> bool {
    c == '|' || c == '\u{FF5C}'
}

fn match_dsml_tag_header(s: &str, allow_closing: bool) -> (RawMarkupPrefix, &str) {
    let mut chars = s.chars();
    match chars.next() {
        None => return (RawMarkupPrefix::Partial, ""),
        Some('<') => {}
        Some(_) => return (RawMarkupPrefix::Mismatch, ""),
    }
    if allow_closing {
        let before_slash = chars.as_str();
        if chars.next() != Some('/') {
            chars = before_slash.chars();
        }
    }
    let mut leading_bars = 0usize;
    loop {
        let rest = chars.as_str();
        match chars.next() {
            None => return (RawMarkupPrefix::Partial, ""),
            Some(c) if c.is_whitespace() => continue,
            Some(c) if is_dsml_bar(c) => {
                leading_bars += 1;
                if leading_bars > 2 {
                    return (RawMarkupPrefix::Mismatch, "");
                }
            }
            Some(_) => {
                if leading_bars == 0 {
                    return (RawMarkupPrefix::Mismatch, "");
                }
                chars = rest.chars();
                break;
            }
        }
    }
    for expected in ['D', 'S', 'M', 'L'] {
        match chars.next() {
            None => return (RawMarkupPrefix::Partial, ""),
            Some(c) if c == expected => {}
            Some(_) => return (RawMarkupPrefix::Mismatch, ""),
        }
    }
    let mut trailing_bars = 0usize;
    loop {
        let rest = chars.as_str();
        match chars.next() {
            None => {
                return if trailing_bars > 0 {
                    (RawMarkupPrefix::Matched, "")
                } else {
                    (RawMarkupPrefix::Partial, "")
                };
            }
            Some(c) if c.is_whitespace() => continue,
            Some(c) if is_dsml_bar(c) => {
                trailing_bars += 1;
                if trailing_bars > 2 {
                    return (RawMarkupPrefix::Mismatch, "");
                }
            }
            Some(_) => {
                return if trailing_bars > 0 {
                    (RawMarkupPrefix::Matched, rest)
                } else {
                    (RawMarkupPrefix::Mismatch, "")
                };
            }
        }
    }
}

/// Inspect the beginning of streamed text to decide whether it starts with
/// unparsed DSML tool-call markup.
pub(crate) fn dsml_prefix_match(text: &str) -> RawMarkupPrefix {
    let trimmed = text.trim_start();
    if trimmed.is_empty() {
        return RawMarkupPrefix::Partial;
    }
    match_dsml_tag_header(trimmed, false).0
}

/// Detect unparsed raw tool-call markup (such as `<｜DSML｜function_calls>` or
/// `<｜｜DSML｜｜ calls>`) leaked into plain assistant text, while avoiding false
/// positives when a normal answer merely mentions DSML in prose.
pub(crate) fn is_raw_tool_call_markup(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    if let (RawMarkupPrefix::Matched, rest) = match_dsml_tag_header(trimmed, false) {
        let head = rest.trim_start();
        if head.starts_with("calls")
            || head.starts_with("function_calls")
            || head.starts_with("invoke")
        {
            return true;
        }
    }
    let mut has_invoke_open = false;
    let mut has_dsml_close = false;
    for (idx, _) in trimmed.match_indices('<') {
        let slice = &trimmed[idx..];
        if slice.starts_with("</") {
            if match_dsml_tag_header(slice, true).0 == RawMarkupPrefix::Matched {
                has_dsml_close = true;
            }
        } else if let (RawMarkupPrefix::Matched, rest) = match_dsml_tag_header(slice, false)
            && rest.trim_start().starts_with("invoke ")
        {
            has_invoke_open = true;
        }
        if has_invoke_open && has_dsml_close {
            return true;
        }
    }
    false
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

    #[test]
    fn raw_dsml_detection_matches_leaks_and_ignores_normal_prose() {
        let leaked_double_bar = "\n\n<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} calls>\n<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} invoke name=\"exec_remote_cli\">\n</\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} invoke>\n</\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} calls>";
        assert!(is_raw_tool_call_markup(leaked_double_bar));
        assert_eq!(
            dsml_prefix_match(leaked_double_bar),
            RawMarkupPrefix::Matched
        );

        let leaked_spaced_ascii = "< | | DSML | | calls> < | | DSML | | invoke name=\"exec_cli\"> </ | | DSML | | invoke> </ | | DSML | | calls>";
        assert!(is_raw_tool_call_markup(leaked_spaced_ascii));
        assert_eq!(
            dsml_prefix_match(leaked_spaced_ascii),
            RawMarkupPrefix::Matched
        );

        let leaked_after_sentence = "Checking state now.\n<\u{FF5C}DSML\u{FF5C}invoke name=\"exec_cli\"></\u{FF5C}DSML\u{FF5C}invoke>";
        assert!(is_raw_tool_call_markup(leaked_after_sentence));

        assert!(!is_raw_tool_call_markup(
            "DSML is an internal markup format like <\u{FF5C}DSML\u{FF5C}function_calls>."
        ));
        assert!(!is_raw_tool_call_markup("<div>hello</div>"));
        assert_eq!(
            dsml_prefix_match("<div>hello</div>"),
            RawMarkupPrefix::Mismatch
        );
        assert_eq!(dsml_prefix_match("  <\u{FF5C}DS"), RawMarkupPrefix::Partial);
    }

    #[test]
    fn sanitize_replaces_leaked_dsml_in_restored_history() {
        let mut snap = SessionSnapshot {
            messages: vec![
                json!({"role": "user", "content": "continue"}),
                json!({
                    "role": "assistant",
                    "content": "\n\n<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} calls>\n<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} invoke name=\"exec_cli\"></\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} calls>",
                    "reasoning_content": ""
                }),
                json!({"role": "assistant", "content": "All done."}),
            ],
            ..Default::default()
        };
        snap.sanitize_raw_tool_markup();
        assert_eq!(
            snap.messages[1]["content"],
            "[Previous turn ended before a final reply.]"
        );
        assert!(snap.messages[1].get("reasoning_content").is_none());
        assert_eq!(snap.messages[2]["content"], "All done.");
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
