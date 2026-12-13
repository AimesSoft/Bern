use super::*;

fn sample_png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut encoder = png::Encoder::new(&mut buf, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data = rgba.repeat((width * height) as usize);
    writer.write_image_data(&data).unwrap();
    drop(writer);
    buf
}

fn encode_b64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

struct ScreenshotCli {
    png_b64: String,
    width: u64,
    height: u64,
}

impl CommandDispatcher for ScreenshotCli {
    fn resolve(&self, i: CliInput) -> Result<CliCall> {
        let (target, params) = match i {
            CliInput::Line { line } => (line, Default::default()),
            CliInput::Command { target, params, .. } => (target, params),
            _ => return Err(Error::new("invalid", "args")),
        };
        let kind = match target.as_str() {
            "window.screenshot" => CliTargetKind::SessionCommand,
            "help" => CliTargetKind::Help,
            _ => return Err(Error::new("unknown_command", target)),
        };
        Ok(CliCall {
            target,
            kind,
            params,
            session: None,
            label: None,
        })
    }

    fn execute(
        &self,
        c: CliCall,
        policy: Arc<CliPolicy>,
        _: Cancellation,
    ) -> Task<'_, Result<Value>> {
        let png_b64 = self.png_b64.clone();
        let width = self.width;
        let height = self.height;
        Box::pin(async move {
            policy.check(&c)?;
            match c.target.as_str() {
                "window.screenshot" => {
                    let window = c
                        .params
                        .get("window")
                        .and_then(Value::as_str)
                        .unwrap_or("main");
                    Ok(json!({
                        "window": window,
                        "width": width,
                        "height": height,
                        "scale": 2.0,
                        "mime": "image/png",
                        "path": null,
                        "data": png_b64,
                    }))
                }
                _ => Ok(json!("window.screenshot")),
            }
        })
    }
}

struct RejectVisionModel {
    requests: Mutex<Vec<Value>>,
    replies: Mutex<VecDeque<Result<Value>>>,
}

impl ModelClient for RejectVisionModel {
    fn complete(
        &self,
        _: Account,
        request: Value,
        _: Cancel,
        text: TextSink,
    ) -> Task<'_, Result<Value>> {
        let has_image = request["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|m| {
                m["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|p| p["type"] == "image_url")
            });
        self.requests.lock().unwrap().push(request);
        let reply = if has_image {
            Err(Error::new("provider_error", "Provider returned HTTP 400"))
        } else {
            self.replies
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| Ok(final_text()))
        };
        Box::pin(async move {
            let msg = reply?;
            if let Some(s) = msg["content"].as_str() {
                text(s);
            }
            Ok(msg)
        })
    }
}

struct CustomCapture(Vec<u8>);

impl ScreenCapture for CustomCapture {
    fn capture(&self, window: Option<String>, _: Cancel) -> Task<'_, Result<ScreenImage>> {
        let bytes = self.0.clone();
        Box::pin(async move {
            Ok(ScreenImage {
                mime: "image/png".into(),
                bytes,
                width: Some(64),
                height: Some(32),
                label: Some(format!(
                    "custom:{}",
                    window.unwrap_or_else(|| "main".into())
                )),
            })
        })
    }
}

fn screenshot_agent(replies: Vec<Value>, width: u32, height: u32) -> (Agent, Arc<Model>) {
    let png = sample_png(width, height, [20, 140, 220, 255]);
    let cli = Arc::new(ScreenshotCli {
        png_b64: encode_b64(&png),
        width: u64::from(width),
        height: u64::from(height),
    });
    let model = Arc::new(Model {
        turns: Mutex::new(replies.into()),
        requests: Default::default(),
    });
    let store = Arc::new(Memory::default());
    let agent = Agent::new(
        Config {
            base_url: "https://example.test/v1".into(),
            model: "vision-test".into(),
            api_key_secret: "k".into(),
            max_steps: 6,
            step_timeout_ms: 5000,
        },
        model.clone(),
        cli,
        store,
    );
    (agent, model)
}

#[test]
fn see_screen_attaches_ephemeral_image_and_keeps_session_snapshot_compact() {
    let (agent, model) = screenshot_agent(
        vec![
            tool("see_screen", json!({"detail": "low"})),
            final_text(),
            final_text(),
        ],
        1600,
        800,
    );
    let session = Session::default();
    let events = run_in(&agent, &session, "What is shown on screen?");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));

    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    // Tool schema includes see_screen.
    assert!(
        reqs[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["function"]["name"] == "see_screen")
    );

    // Second request includes a compact role:tool message AND an ephemeral multimodal user message.
    let messages = reqs[1]["messages"].as_array().unwrap();
    let tool_msg = messages
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("tool result message");
    let tool_json: Value = serde_json::from_str(tool_msg["content"].as_str().unwrap()).unwrap();
    assert_eq!(tool_json["attached"], json!(true));
    assert_eq!(tool_json["attached_width"], json!(768));
    assert_eq!(tool_json["attached_height"], json!(384));
    assert!(tool_json.get("data").is_none());

    let last = messages.last().unwrap();
    assert_eq!(last["role"], "user");
    let parts = last["content"]
        .as_array()
        .expect("multimodal content array");
    let image_part = parts
        .iter()
        .find(|p| p["type"] == "image_url")
        .expect("image_url part");
    assert!(
        image_part["image_url"]["url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    assert_eq!(image_part["image_url"]["detail"], "low");

    // Session snapshot must NOT contain raw base64 image payloads.
    let snap = serde_json::to_string(&session.snapshot().unwrap()).unwrap();
    assert!(!snap.contains("data:image/png;base64,"));
    drop(reqs);

    // Follow-up turn must NOT resend the stale image from the previous turn.
    let events2 = run_in(&agent, &session, "Follow up question");
    assert!(matches!(events2.last(), Some(Event::Completed { .. })));
    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs.len(), 3);
    assert!(!reqs[2].to_string().contains("data:image/png;base64,"));
}

#[test]
fn exec_cli_window_screenshot_auto_attaches_inline_image() {
    let (agent, model) = screenshot_agent(
        vec![
            tool("exec_cli", json!({"command": "window.screenshot"})),
            final_text(),
        ],
        120,
        80,
    );
    let session = Session::default();
    let events = run_in(&agent, &session, "Take a screenshot");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));

    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    let last = reqs[1]["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(last["role"], "user");
    assert!(
        last["content"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["type"] == "image_url")
    );
}

#[test]
fn custom_screen_capture_provider_works_without_cli_screenshot() {
    let png = sample_png(64, 32, [255, 80, 40, 255]);
    let (agent, model, _, _) = fixture(
        vec![
            tool("see_screen", json!({"window": "preview"})),
            final_text(),
        ],
        4,
        5000,
    );
    let agent = agent.with_screen_capture(Arc::new(CustomCapture(png)));
    let events = run_in(&agent, &Session::default(), "Inspect preview");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    let last = reqs[1]["messages"].as_array().unwrap().last().unwrap();
    assert!(last.to_string().contains("custom:preview"));
    assert!(last.to_string().contains("data:image/png;base64,"));
}

#[test]
fn text_only_model_rejection_falls_back_gracefully() {
    let png = sample_png(32, 32, [10, 20, 30, 255]);
    let cli = Arc::new(ScreenshotCli {
        png_b64: encode_b64(&png),
        width: 32,
        height: 32,
    });
    let model = Arc::new(RejectVisionModel {
        requests: Default::default(),
        replies: Mutex::new(vec![Ok(tool("see_screen", json!({}))), Ok(final_text())].into()),
    });
    let agent = Agent::new(
        Config {
            base_url: "https://example.test/v1".into(),
            model: "text-only".into(),
            api_key_secret: "k".into(),
            max_steps: 4,
            step_timeout_ms: 5000,
        },
        model.clone(),
        cli,
        Arc::new(Memory::default()),
    );
    let events = run_in(&agent, &Session::default(), "Look at the screen");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    let reqs = model.requests.lock().unwrap();
    // 1: initial -> see_screen, 2: with image_url (rejected HTTP 400), 3: retry with text notice.
    assert_eq!(reqs.len(), 3);
    assert!(reqs[1].to_string().contains("image_url"));
    assert!(!reqs[2].to_string().contains("image_url"));
    assert!(
        reqs[2]
            .to_string()
            .contains("Visual attachment unavailable")
    );
}

#[test]
fn denied_screenshot_policy_hides_see_screen() {
    let (agent, model) = screenshot_agent(vec![final_text()], 32, 32);
    let policy = CliPolicy::allow_all().deny("window.screenshot");
    let agent = agent.with_permissions(policy, |_: &Action| Decision::Allow);
    let events = run_in(&agent, &Session::default(), "Hello");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    let reqs = model.requests.lock().unwrap();
    assert!(
        !reqs[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["function"]["name"] == "see_screen")
    );
}

#[test]
fn denied_screenshot_policy_hides_custom_screen_capture() {
    let png = sample_png(32, 32, [10, 20, 30, 255]);
    let (agent, model, _, _) = fixture(vec![final_text()], 4, 5000);
    let policy = CliPolicy::allow_all().deny("window.screenshot");
    let agent = agent
        .with_permissions(policy, |_: &Action| Decision::Allow)
        .with_screen_capture(Arc::new(CustomCapture(png)));
    let events = run_in(&agent, &Session::default(), "Hello");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    let reqs = model.requests.lock().unwrap();
    assert!(
        !reqs[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["function"]["name"] == "see_screen")
    );
}

#[test]
fn see_screen_is_read_only_under_default_policy_and_in_subtasks() {
    // No custom authorizer: uses default_policy, where read_only commands allow without prompting.
    let (agent, model) = screenshot_agent(
        vec![
            tool("delegate_task", json!({"goal": "Check screen layout"})),
            tool("see_screen", json!({"detail": "low"})),
            final_text(),
            final_text(),
        ],
        64,
        64,
    );
    let events = run_in(&agent, &Session::default(), "Inspect via subtask");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::AwaitingApproval { .. })),
        "see_screen should be read-only and never prompt under default_policy"
    );
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    let reqs = model.requests.lock().unwrap();
    // 0: parent -> delegate_task, 1: child -> see_screen, 2: child with image_url -> text, 3: parent -> text
    assert_eq!(reqs.len(), 4);
    assert!(reqs[2].to_string().contains("image_url"));
}

#[test]
fn screenshot_with_output_file_stays_write_action() {
    let (agent, _model) = screenshot_agent(
        vec![
            tool(
                "exec_cli",
                json!({"command": {"target": "window.screenshot", "params": {"output": "/tmp/out.png"}}}),
            ),
            final_text(),
        ],
        32,
        32,
    );
    let seen_read_only = Arc::new(Mutex::new(None));
    let seen_clone = seen_read_only.clone();
    let agent = agent.with_permissions(CliPolicy::allow_all(), move |action: &Action| {
        if let Action::Command {
            target, read_only, ..
        } = action
            && target == "window.screenshot"
        {
            *seen_clone.lock().unwrap() = Some(*read_only);
            return Decision::Deny;
        }
        Decision::Allow
    });
    let events = run_in(&agent, &Session::default(), "Save screenshot to disk");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert_eq!(*seen_read_only.lock().unwrap(), Some(false));
}
