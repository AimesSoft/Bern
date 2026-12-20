use bern_agent::*;
use bern_protocol::Cancellation;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};
#[derive(Default)]
struct Memory {
    profile: Mutex<Option<Vec<u8>>>,
    keys: Mutex<BTreeMap<String, String>>,
    #[cfg(feature = "javascript")]
    plugins: Mutex<Option<Vec<u8>>>,
    #[cfg(feature = "javascript")]
    fail_save: std::sync::atomic::AtomicBool,
}
impl SettingsStore for Memory {
    fn read_profile(&self) -> Result<Option<Vec<u8>>> {
        Ok(self.profile.lock().unwrap().clone())
    }
    fn write_profile(&self, b: &[u8]) -> Result<()> {
        *self.profile.lock().unwrap() = Some(b.to_vec());
        Ok(())
    }
    fn read_secret(&self, k: &str) -> Result<Option<String>> {
        Ok(self.keys.lock().unwrap().get(k).cloned())
    }
    fn write_secret(&self, k: &str, v: &str) -> Result<()> {
        self.keys.lock().unwrap().insert(k.into(), v.into());
        Ok(())
    }
    fn delete_secret(&self, k: &str) -> Result<()> {
        self.keys.lock().unwrap().remove(k);
        Ok(())
    }
    fn persistent_secrets(&self) -> bool {
        true
    }
}
#[cfg(feature = "javascript")]
impl PluginStore for Memory {
    fn read(&self) -> Result<Option<Vec<u8>>> {
        Ok(self.plugins.lock().unwrap().clone())
    }
    fn replace(&self, prev: Option<&[u8]>, next: &[u8]) -> Result<()> {
        if self.fail_save.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Error::new("plugin_storage", "Injected write error"));
        }
        let mut bytes = self.plugins.lock().unwrap();
        assert_eq!(bytes.as_deref(), prev);
        *bytes = Some(next.to_vec());
        Ok(())
    }
}
#[derive(Default)]
struct Cli(Mutex<Vec<String>>);
impl CommandDispatcher for Cli {
    fn resolve(&self, i: CliInput) -> Result<CliCall> {
        let (target, params) = match i {
            CliInput::Line { line } => (line, Default::default()),
            CliInput::Command { target, params, .. } => (target, params),
            _ => return Err(Error::new("invalid", "args")),
        };
        let kind = match target.as_str() {
            "help" => CliTargetKind::Help,
            "catalog" => CliTargetKind::Catalog,
            "read" | "large" => CliTargetKind::EngineQuery,
            "write" => CliTargetKind::EngineCommand,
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
        Box::pin(async move {
            policy.check(&c)?;
            if c.params.get("timeout") == Some(&Value::Bool(true)) {
                return Err(Error::new("step_timeout", "Expired"));
            }
            if c.params.get("invalid") == Some(&Value::Bool(true)) {
                return Err(Error::new("validation", "Invalid selection"));
            }
            self.0.lock().unwrap().push(c.target.clone());
            Ok(match c.target.as_str() {
                "help" => json!("read: returns a number"),
                "large" => json!("界".repeat(32000)),
                _ => json!(7),
            })
        })
    }
}
struct Model {
    turns: Mutex<VecDeque<Value>>,
    requests: Mutex<Vec<Value>>,
}
impl ModelClient for Model {
    fn complete(
        &self,
        _: Account,
        req: Value,
        _: Cancel,
        text: TextSink,
    ) -> Task<'_, Result<Value>> {
        self.requests.lock().unwrap().push(req);
        Box::pin(async move {
            let next = self.turns.lock().unwrap().pop_front().unwrap();
            if next.is_null() {
                return std::future::pending().await;
            }
            if let Some(s) = next["content"].as_str() {
                text(s)
            }
            Ok(next)
        })
    }
}
fn tool(n: &str, args: Value) -> Value {
    json!({"role":"assistant","tool_calls":[{"id":"call","type":"function","function":{"name":n,"arguments":args.to_string()}}]})
}
fn final_text() -> Value {
    json!({"role":"assistant","content":"done"})
}
fn fixture(
    turns: Vec<Value>,
    steps: u16,
    timeout: u32,
) -> (Agent, Arc<Model>, Arc<Cli>, Arc<Memory>) {
    let cli = Arc::new(Cli::default());
    let store = Arc::new(Memory::default());
    let model = Arc::new(Model {
        turns: Mutex::new(turns.into()),
        requests: Mutex::new(vec![]),
    });
    let agent = Agent::new(
        Config {
            model: "test".into(),
            max_steps: steps,
            step_timeout_ms: timeout,
            ..Default::default()
        },
        model.clone(),
        cli.clone(),
        store.clone(),
    );
    (agent, model, cli, store)
}
fn start(agent: &Agent) -> (RunHandle, mpsc::Receiver<Event>) {
    let (tx, rx) = mpsc::channel();
    (
        agent.start("test", move |e| {
            let _ = tx.send(e);
        }),
        rx,
    )
}
fn drive(agent: &Agent, approve: bool) -> Vec<Event> {
    let (handle, rx) = start(agent);
    let mut events = vec![];
    loop {
        let e = rx.recv_timeout(Duration::from_secs(20)).unwrap();
        if let Event::AwaitingApproval { id, .. } = e {
            assert!(handle.respond(id, approve))
        }
        let end = matches!(
            e,
            Event::Completed { .. } | Event::Failed { .. } | Event::Cancelled
        );
        events.push(e);
        if end {
            return events;
        }
    }
}
fn last_output(req: &Value) -> Value {
    let tool = req["messages"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|m| m["role"] == "tool")
        .unwrap();
    serde_json::from_str(tool["content"].as_str().unwrap()).unwrap()
}
#[test]
fn batch_error_feedback_repair_and_truncation() {
    let (agent, model, cli, _) = fixture(
        vec![
            tool("exec_cli", json!({"commands":["read","missing","write"]})),
            tool("exec_cli", json!({"command":"large"})),
            final_text(),
        ],
        12,
        3000,
    );
    assert!(matches!(
        drive(&agent, false).last(),
        Some(Event::Completed { .. })
    ));
    let requests = model.requests.lock().unwrap();
    let batch = last_output(&requests[1]);
    assert_eq!(batch[0]["value"], 7);
    assert_eq!(batch[1]["error"]["code"], "unknown_command");
    assert_eq!(batch[2]["skipped"], true);
    assert_eq!(last_output(&requests[2])["truncated"], true);
    assert_eq!(*cli.0.lock().unwrap(), ["help", "read", "large"]);
}
#[test]
fn approval_limits_timeout_and_cancel() {
    let (agent, model, cli, _) = fixture(
        vec![tool("exec_cli", json!({"command":"write"})), final_text()],
        2,
        1000,
    );
    drive(&agent, false);
    assert_eq!(
        last_output(&model.requests.lock().unwrap()[1])["error"]["code"],
        "permission_denied"
    );
    assert_eq!(*cli.0.lock().unwrap(), ["help"]);
    let (agent, _, _, _) = fixture(vec![tool("exec_cli", json!({"command":"write"}))], 1, 1000);
    assert!(
        matches!(drive(&agent,true).last(),Some(Event::Failed{error}) if error.code=="max_steps")
    );
    let (agent, _, _, _) = fixture(vec![Value::Null], 1, 20);
    assert!(
        matches!(drive(&agent,false).last(),Some(Event::Failed{error}) if error.code=="step_timeout")
    );
    let (agent, _, cli, _) = fixture(vec![tool("exec_cli", json!({"command":"write"}))], 1, 5000);
    let (handle, rx) = start(&agent);
    loop {
        if let Event::AwaitingApproval { id, .. } = rx.recv_timeout(Duration::from_secs(3)).unwrap()
        {
            handle.cancel();
            assert!(!handle.respond(id, true));
            break;
        }
    }
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(1)).unwrap(),
        Event::Cancelled
    ));
    assert_eq!(*cli.0.lock().unwrap(), ["help"]);
}
#[test]
fn settings_never_return_or_persist_plaintext_keys_in_profiles() {
    let (agent, _, _, mem) = fixture(vec![], 1, 1000);
    let s = agent.settings;
    let d = Draft {
        model: "one".into(),
        base_url: "https://example.test/v1".into(),
        key: KeyChange::Replace("secret-value".into()),
        ..Draft::default()
    };
    s.save(&d).unwrap();
    assert!(s.load().unwrap().has_key);
    assert!(
        !String::from_utf8(mem.read_profile().unwrap().unwrap())
            .unwrap()
            .contains("secret-value")
    );
    let mut d = Draft {
        key: KeyChange::Keep,
        model: "two".into(),
        ..d
    };
    s.save(&d).unwrap();
    d.base_url = "https://other.test/v1".into();
    assert_eq!(s.save(&d).unwrap_err().code, "key_choice_required");
    assert_eq!(s.load().unwrap().model, "two");
    d.key = KeyChange::Clear;
    s.save(&d).unwrap();
    assert!(!s.load().unwrap().has_key);
}
#[cfg(feature = "javascript")]
#[test]
fn repair_install_invoke_and_restore_with_real_quickjs() {
    let manifest = json!({"id":"sum","name":"Sum","description":"Read and add","parameters":{"type":"object","properties":{"by":{"type":"integer"}},"required":["by"]}});
    let good = "export async function run(args){return args.by + await bern.cli('read')}";
    let run = json!({"id":"sum","args":{"by":4}});
    let (a, m, _, store) = fixture(
        vec![
            tool(
                "install_js_plugin",
                json!({"manifest":manifest,"source":"export const run = ;"}),
            ),
            tool(
                "install_js_plugin",
                json!({"manifest":manifest,"source":good}),
            ),
            tool("run_js_plugin", run.clone()),
            final_text(),
        ],
        8,
        3000,
    );
    let a = a.with_plugins(Arc::new(Plugins::open(store.clone()).unwrap()));
    let events = drive(&a, true);
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert_eq!(a.list_plugins().unwrap()[0]["manifest"]["id"], "sum");
    let req = m.requests.lock().unwrap();
    assert_eq!(last_output(&req[1])["error"]["code"], "javascript_error");
    assert!(
        req[2]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("Read and add")
    );
    assert_eq!(last_output(&req[3]), 11);
    let (a, m, cli, _) = fixture(
        vec![
            tool("run_js_plugin", run),
            tool(
                "exec_js",
                json!({"source":"return await bern.cli('write')"}),
            ),
            tool("set_js_plugin_enabled", json!({"id":"sum","enabled":false})),
            final_text(),
        ],
        8,
        3000,
    );
    let a = a.with_plugins(Arc::new(Plugins::open(store).unwrap()));
    drive(&a, false);
    let req = m.requests.lock().unwrap();
    assert_eq!(last_output(&req[1]), 11);
    assert_eq!(last_output(&req[2])["error"]["code"], "javascript_error");
    assert_eq!(*cli.0.lock().unwrap(), ["help", "read"]);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_connection_uses_unsaved_key_and_preserves_profile() {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let mut headers = String::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line.trim().is_empty() {
                break;
            }
            headers.push_str(&line);
        }
        let len = headers
            .lines()
            .find_map(|l| {
                l.to_lowercase()
                    .strip_prefix("content-length:")
                    .and_then(|s| s.trim().parse::<usize>().ok())
            })
            .unwrap();
        let mut body = vec![0; len];
        reader.read_exact(&mut body).unwrap();
        assert!(headers.starts_with("POST /v1/chat/completions "));
        assert!(
            headers
                .to_lowercase()
                .contains("authorization: bearer test-credential")
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["model"],
            "draft-model"
        );
        let response = r#"{"choices":[{"message":{"role":"assistant","content":"ok"},"finish_reason":"stop"}]}"#;
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",response.len(),response).unwrap();
    });
    let (a, _, _, store) = fixture(vec![], 12, 30000);
    futures_executor::block_on(a.settings.test(&Draft {
        base_url: url,
        model: "draft-model".into(),
        key: KeyChange::Replace("test-credential".into()),
        ..Draft::default()
    }))
    .unwrap();
    server.join().unwrap();
    assert!(store.read_profile().unwrap().is_none());
    assert!(store.keys.lock().unwrap().is_empty());
}

#[cfg(feature = "javascript")]
#[test]
fn failed_upgrade_preserves_old_plugin_and_disable_remove_are_durable() {
    let manifest = json!({"id":"version","name":"Version","description":"Version number","parameters":{"type":"object"}});
    let install = |n| {
        tool(
            "install_js_plugin",
            json!({"manifest":manifest,"source":format!("export function run(){{return {n}}}")}),
        )
    };
    let (a, _, _, store) = fixture(vec![install(1), final_text()], 2, 2000);
    let plugins = Arc::new(Plugins::open(store.clone()).unwrap());
    drive(&a.with_plugins(plugins.clone()), true);
    store
        .fail_save
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let (a, model, _, _) = fixture(
        vec![
            install(2),
            tool("run_js_plugin", json!({"id":"version","args":{}})),
            final_text(),
        ],
        3,
        2000,
    );
    drive(&a.with_plugins(plugins.clone()), true);
    let requests = model.requests.lock().unwrap();
    assert_eq!(last_output(&requests[1])["error"]["code"], "plugin_storage");
    assert_eq!(last_output(&requests[2]), 1);
    drop(requests);
    store
        .fail_save
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let flag = |enabled| {
        tool(
            "set_js_plugin_enabled",
            json!({"id":"version","enabled":enabled}),
        )
    };
    let (a, m, _, _) = fixture(
        vec![
            flag(false),
            tool("run_js_plugin", json!({"id":"version","args":{}})),
            flag(true),
            tool("remove_js_plugin", json!({"id":"version"})),
            final_text(),
        ],
        5,
        2000,
    );
    drive(&a.with_plugins(plugins), true);
    let requests = m.requests.lock().unwrap();
    assert!(
        requests[0]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("Version number")
    );
    assert!(
        !requests[1]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("Version number")
    );
    drop(requests);
    assert_eq!(
        last_output(&m.requests.lock().unwrap()[2])["error"]["code"],
        "invalid_plugin"
    );
    assert_eq!(Plugins::open(store).unwrap().list(), json!([]));
}

#[test]
fn denied_command_manual_is_not_sent_to_provider() {
    let (a, m, cli, _) = fixture(vec![final_text()], 1, 1000);
    let a = a.with_permissions(CliPolicy::allow_all(), |_: &Action| Decision::Deny);
    assert!(matches!(
        drive(&a, false).last(),
        Some(Event::Completed { .. })
    ));
    assert!(cli.0.lock().unwrap().is_empty());
    assert!(
        !m.requests.lock().unwrap()[0]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("returns a number")
    );
}

#[test]
fn dynamic_policy_sees_one_labelled_call_per_action() {
    let (a, _, cli, _) = fixture(
        vec![tool("exec_cli", json!({"command":"read"})), final_text()],
        2,
        1000,
    );
    let checks = Arc::new(Mutex::new(Vec::new()));
    let observed = checks.clone();
    let policy = CliPolicy::allow_all()
        .with_label("assistant")
        .with_filter(move |call| {
            assert_eq!(call.label.as_deref(), Some("assistant"));
            observed.lock().unwrap().push(call.target.clone());
            Ok(())
        });
    let a = a.with_permissions(policy, |_: &Action| Decision::Allow);
    drive(&a, false);
    assert_eq!(*checks.lock().unwrap(), ["help", "read"]);
    assert_eq!(*cli.0.lock().unwrap(), ["help", "read"]);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn cancelling_a_draft_test_interrupts_an_open_request_and_preserves_the_profile() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (accepted, connected) = mpsc::channel();
    #[cfg(not(target_vendor = "apple"))]
    let (release, blocked) = mpsc::channel::<()>();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (_socket, _) = listener.accept().unwrap();
        accepted.send(()).unwrap();
        #[cfg(not(target_vendor = "apple"))]
        let _ = blocked.recv_timeout(Duration::from_secs(30));
        #[cfg(target_vendor = "apple")]
        {
            use std::io::{ErrorKind, Read};
            let mut socket = _socket;
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut bytes = [0; 1024];
            loop {
                match socket.read(&mut bytes) {
                    Ok(0) => break,
                    Ok(_) => continue,
                    Err(e)
                        if matches!(
                            e.kind(),
                            ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                        ) =>
                    {
                        break;
                    }
                    Err(e) => panic!("Cancelled Apple task left the connection open: {e}"),
                }
            }
        }
    });
    let (a, _, _, store) = fixture(vec![], 12, 30000);
    let (done, result) = mpsc::channel();
    let test = a.settings.test_draft(
        Draft {
            base_url: url,
            model: "draft".into(),
            key: KeyChange::Clear,
            ..Draft::default()
        },
        move |r| {
            let _ = done.send(r);
        },
    );
    connected
        .recv_timeout(Duration::from_secs(20))
        .unwrap_or_else(|e| {
            panic!(
                "Provider did not receive draft request: {e:?}, result: {:?}",
                result.try_recv()
            );
        });
    test.cancel();
    assert_eq!(
        result
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap_err()
            .code,
        "cancelled"
    );
    assert!(store.read_profile().unwrap().is_none());
    #[cfg(not(target_vendor = "apple"))]
    let _ = release.send(());
    server.join().unwrap();
}

#[test]
fn the_settings_form_is_available_before_the_command_host_starts() {
    let config = Config {
        model: "startup fixture".into(),
        ..Config::default()
    };
    configure(config.clone());
    let before = settings();
    configure(config);
    assert!(Arc::ptr_eq(&before, &settings()));
    assert!(current().is_err());
}

#[derive(Default)]
struct Notebook(Mutex<Option<Vec<u8>>>);
impl SnapshotStore for Notebook {
    fn read(&self) -> Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn replace(&self, previous: Option<&[u8]>, next: &[u8]) -> Result<()> {
        let mut guard = self.0.lock().unwrap();
        if previous != guard.as_deref() {
            return Err(Error::new("conflict", "Concurrent change"));
        }
        *guard = Some(next.to_vec());
        Ok(())
    }
}

fn run_in(agent: &Agent, session: &Session, input: &str) -> Vec<Event> {
    let (tx, rx) = mpsc::channel();
    let handle = agent.start_in(session.clone(), input, move |e| tx.send(e).unwrap());
    let mut events = vec![];
    loop {
        let e = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        if let Event::AwaitingApproval { id, .. } = e {
            handle.respond(id, false);
        }
        let end = matches!(
            e,
            Event::Completed { .. } | Event::Failed { .. } | Event::Cancelled
        );
        events.push(e);
        if end {
            return events;
        }
    }
}
#[test]
fn provider_web_tools_respect_endpoint_and_replay_signed_calls() {
    let history = json!([{"index":0, "calls":[{
        "id":"web", "type":"deepseek_read_url", "signature":"sample-signature",
        "action":{"type":"read_link","url":"https://example.org"}, "status":"completed"
    }]}]);
    for (opt_in, endpoint, model_id, expected) in [
        (true, "https://api.deepseek.com/v1", "deepseek-flash", true),
        (false, "https://api.deepseek.com", "deepseek-flash", false),
        (true, "https://model.test/v1", "deepseek-flash", false),
        (true, "https://api.deepseek.com", "other", false),
    ] {
        let mut reply = final_text();
        if expected {
            reply["server_tool_calls"] = history.clone();
        }
        let (agent, model, _, _) = fixture(vec![reply, final_text()], 2, 1000);
        agent
            .settings
            .save(&Draft {
                base_url: endpoint.into(),
                model: model_id.into(),
                key: KeyChange::Clear,
                ..Draft::default()
            })
            .unwrap();
        let agent = if opt_in {
            agent.with_provider_web_tools()
        } else {
            agent
        };
        let session = Session::default();
        run_in(&agent, &session, "Find a public reference");
        let restored = Session::restore(session.snapshot().unwrap());
        run_in(&agent, &restored, "Continue");
        let requests = model.requests.lock().unwrap();
        let tools = requests[0]["tools"].as_array().unwrap();
        for kind in ["deepseek_web_search", "deepseek_read_url"] {
            assert_eq!(tools.iter().any(|t| t["type"] == kind), expected);
        }
        assert!(tools.iter().any(|t| t["function"]["name"] == "exec_cli"));
        if expected {
            assert!(
                requests[1]["messages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|m| m.get("server_tool_calls") == Some(&history))
            );
        }
    }
}

#[test]
fn explicit_deepseek_lookup_checks_approval_and_endpoint_before_network() {
    let lookup = tool("search_web", json!({"query":"recent releases"}));
    for (endpoint, official) in [
        ("https://api.deepseek.com/v1", true),
        ("https://model.test/v1", false),
    ] {
        let (agent, model, _, _) = fixture(vec![lookup.clone(), final_text()], 2, 1000);
        agent
            .settings
            .save(&Draft {
                base_url: endpoint.into(),
                model: "deepseek-flash".into(),
                key: KeyChange::Clear,
                ..Draft::default()
            })
            .unwrap();
        let events = drive(&agent.with_deepseek_web_api(), false);
        let requests = model.requests.lock().unwrap();
        let tools = requests[0]["tools"].as_array().unwrap();
        for name in ["search_web", "read_web_page"] {
            assert_eq!(
                tools.iter().any(|t| t["function"]["name"] == name),
                official
            );
        }
        assert!(!tools.iter().any(|t| t["type"] == "deepseek_web_search"));
        let asked = events.iter().any(|e| matches!(e, Event::AwaitingApproval { action:Action::WebSearch { source, .. }, .. } if source == "DeepSeek"));
        assert_eq!(asked, official);
        assert!(last_output(&requests[1])["error"].is_object());
    }
}

#[test]
fn host_and_model_plans_survive_followups_and_restore() {
    let (agent, model, _, _) = fixture(
        vec![
            tool("set_plan", json!({"steps":["replacement"]})),
            tool("complete_step", json!({"step":2})),
            tool("complete_step", json!({"step":1})),
            final_text(),
            tool("complete_step", json!({"step":2})),
            final_text(),
        ],
        6,
        1000,
    );
    let session = Session::default();
    session
        .specify_plan(vec!["Look up editions".into(), "Compare them".into()])
        .unwrap();
    let events = run_in(&agent, &session, "Look up the editions of title A");
    assert!(
        events
            .iter()
            .any(|e| matches!(e,Event::PlanChanged{plan} if plan.completed==1))
    );
    let bytes = serde_json::to_vec(&session.snapshot().unwrap()).unwrap();
    let restored = Session::restore(serde_json::from_slice(&bytes).unwrap());
    run_in(&agent, &restored, "Continue");
    assert_eq!(restored.snapshot().unwrap().plan.completed, 2);
    let req = model.requests.lock().unwrap();
    assert_eq!(last_output(&req[1])["error"]["code"], "plan_locked");
    assert_eq!(last_output(&req[2])["error"]["code"], "invalid_arguments");
    assert!(req[4]["messages"].to_string().contains("title A"));
    drop(req);
    let (agent, _, _, _) = fixture(
        vec![
            tool("set_plan", json!({"steps":["Find a source"]})),
            final_text(),
        ],
        2,
        1000,
    );
    let session = Session::default();
    run_in(&agent, &session, "Make a plan");
    assert_eq!(session.snapshot().unwrap().plan.steps, ["Find a source"]);
}

#[test]
fn subtask_has_its_own_context_and_cannot_write_or_delegate() {
    let (agent, model, cli, _) = fixture(
        vec![
            tool("delegate_task", json!({"goal":"Find an edition"})),
            tool("exec_cli", json!({"command":"write"})),
            tool("delegate_task", json!({"goal":"another"})),
            tool("exec_cli", json!({"command":"read"})),
            json!({"role":"assistant","content":"child finding"}),
            final_text(),
        ],
        6,
        1200,
    );
    let events = run_in(&agent, &Session::default(), "private parent context");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e,Event::TextDelta{text} if text=="child finding"))
    );
    let req = model.requests.lock().unwrap();
    assert!(!req[1].to_string().contains("private parent context"));
    assert!(!req[1]["tools"].to_string().contains("delegate_task"));
    assert_eq!(last_output(&req[2])["error"]["code"], "permission_denied");
    assert_eq!(last_output(&req[3])["error"]["code"], "permission_denied");
    assert_eq!(last_output(&req[5]), "child finding");
    assert_eq!(*cli.0.lock().unwrap(), ["help", "read"]);
}
#[test]
fn subtask_reserves_parent_turn_and_honors_cancellation() {
    let (a, m, _, _) = fixture(
        vec![tool("delegate_task", json!({"goal":"Find"})), final_text()],
        2,
        1500,
    );
    drive(&a, false);
    assert_eq!(
        last_output(&m.requests.lock().unwrap()[1])["error"]["code"],
        "subtask_budget"
    );
    let (a, _, _, _) = fixture(
        vec![tool("delegate_task", json!({"goal":"Find"})), Value::Null],
        4,
        5000,
    );
    let (h, rx) = start(&a);
    while !matches!(
        rx.recv_timeout(Duration::from_secs(1)).unwrap(),
        Event::Thinking { step: 2 }
    ) {}
    h.cancel();
    while !matches!(
        rx.recv_timeout(Duration::from_secs(1)).unwrap(),
        Event::Cancelled
    ) {}
}
#[test]
fn compaction_keeps_user_request_and_complete_tool_pairs() {
    let summary = json!({"role":"assistant","content":"Earlier lookup resolved edition 19"});
    let (a, m, _, _) = fixture(
        vec![
            tool("exec_cli", json!({"command":"large"})),
            summary,
            tool("exec_cli", json!({"command":"read"})),
            final_text(),
        ],
        4,
        1200,
    );
    let a = a.with_history_budget(8192).unwrap();
    let events = run_in(&a, &Session::default(), "Compare edition 19");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ContextCompacted { .. }))
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e,Event::TextDelta{text} if text.contains("Earlier lookup")))
    );
    let req = m.requests.lock().unwrap();
    assert!(req[1].get("tools").is_none());
    let kept = &req[2]["messages"];
    assert!(
        kept.to_string()
            .contains("Earlier lookup resolved edition 19")
    );
    assert!(kept.to_string().contains("Compare edition 19"));
    assert!(!kept.as_array().unwrap().iter().any(|m| m["role"] == "tool"));
    assert_eq!(last_output(&req[3]), 7);
}

#[test]
fn reviewed_learning_requires_approval_and_recalls_procedures_on_demand() {
    let skill = json!({"id":"compare","when_to_use":"Compare editions","procedure":"Read the catalog and compare edition years."});
    let candidate = json!({"role":"assistant","content":skill.to_string()});
    let store = Arc::new(Notebook::default());
    for allow in [false, true] {
        let skills = Arc::new(Skills::open(store.clone()));
        let (agent, model, _, _) = fixture(
            vec![
                tool("exec_cli", json!({"command":"read"})),
                final_text(),
                candidate.clone(),
            ],
            2,
            1000,
        );
        let agent = agent.with_skill_learning(skills.clone());
        let events = drive(&agent, allow);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::AwaitingApproval {
                action: Action::RememberSkill { .. },
                ..
            }
        )));
        assert_eq!(skills.list().unwrap().contains_key("compare"), allow);
        assert!(model.requests.lock().unwrap()[2].get("tools").is_none());
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
    }
    let skills = Arc::new(Skills::open(store));
    let (agent, model, _, _) = fixture(
        vec![tool("read_skill", json!({"id":"compare"})), final_text()],
        2,
        1000,
    );
    drive(&agent.with_skill_learning(skills.clone()), false);
    let req = model.requests.lock().unwrap();
    assert!(req[0]["messages"].to_string().contains("Compare editions"));
    assert!(
        !req[0]["messages"]
            .to_string()
            .contains("compare edition years")
    );
    assert_eq!(last_output(&req[1]), skill);
    futures_executor::block_on(skills.forget("compare")).unwrap();
    assert!(skills.list().unwrap().is_empty());
}
#[test]
fn web_queries_use_real_get_without_model_credentials() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let search = Arc::new(
        SearchService::searxng(&format!("http://{}", listener.local_addr().unwrap())).unwrap(),
    );
    let server = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().unwrap();
        let mut headers = String::new();
        let mut reader = BufReader::new(&tcp);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line.trim().is_empty() {
                break;
            }
            headers.push_str(&line);
        }
        assert!(headers.starts_with("GET /search?format=json&q=A%20%26%20B "));
        assert!(!headers.to_ascii_lowercase().contains("authorization:"));
        let body = r#"{"results":[{"title":"Edition","url":"https://example.test/title","content":"Released in 2024"}]}"#;
        write!(tcp,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
    });
    for allow in [false, true] {
        let (a, m, _, _) = fixture(
            vec![tool("web_search", json!({"query":"A & B"})), final_text()],
            2,
            15000,
        );
        a.settings
            .save(&Draft {
                base_url: "https://model.test/v1".into(),
                model: "test".into(),
                key: KeyChange::Replace("model-only".into()),
                ..Draft::default()
            })
            .unwrap();
        let events = drive(&a.with_web_search(search.clone()), allow);
        assert!(events.iter().any(|e|matches!(e,Event::AwaitingApproval{action:Action::WebSearch{query,..},..} if query=="A & B")));
        let result = last_output(&m.requests.lock().unwrap()[1]);
        if allow {
            assert_eq!(result[0]["url"], "https://example.test/title", "{result}");
        } else {
            assert_eq!(result["error"]["code"], "permission_denied");
        }
    }
    server.join().unwrap();
}

#[test]
fn current_input_is_preserved_and_history_is_bound_to_its_endpoint() {
    let (agent, model, _, _) = fixture(vec![final_text(), final_text()], 1, 1000);
    let agent = agent.with_history_budget(8192).unwrap();
    let session = Session::default();
    let prompt = "原始请求".repeat(4096);
    run_in(&agent, &session, &prompt);
    assert_eq!(
        model.requests.lock().unwrap()[0]["messages"][1]["content"],
        prompt
    );
    agent
        .settings
        .save(&Draft {
            base_url: "https://new-endpoint.test/v1".into(),
            model: "new".into(),
            key: KeyChange::Clear,
            ..Draft::default()
        })
        .unwrap();
    let events = run_in(&agent, &session, "continue");
    assert!(
        matches!(events.last(),Some(Event::Failed{error}) if error.code=="session_endpoint_changed")
    );
    assert_eq!(model.requests.lock().unwrap().len(), 1);
    run_in(&agent, &Session::default(), "start fresh");
    assert!(
        !model.requests.lock().unwrap()[1]["messages"]
            .to_string()
            .contains(&prompt)
    );
}
#[test]
fn skill_reflection_retains_current_run_evidence_through_compaction() {
    let (a, model, _, _) = fixture(
        vec![
            final_text(),
            tool("exec_cli", json!({"command":"large"})),
            json!({"role":"assistant","content":"Lookup finished"}),
            final_text(),
            json!({"role":"assistant","content":"null"}),
        ],
        4,
        1500,
    );
    let a = a
        .with_skill_learning(Arc::new(Skills::open(Arc::new(Notebook::default()))))
        .with_history_budget(8192)
        .unwrap();
    let session = Session::default();
    run_in(&a, &session, "Previous user request");
    let events = run_in(&a, &session, "Current user request");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ContextCompacted { .. }))
    );
    let requests = model.requests.lock().unwrap();
    let reflection = requests.last().unwrap()["messages"][1]["content"]
        .as_str()
        .unwrap();
    assert!(
        reflection.contains("exec_cli")
            && reflection.contains("large")
            && reflection.contains("Current user request")
    );
    assert!(!reflection.contains("Previous user request"));
}

fn automatic_book() -> Arc<Skills> {
    Arc::new(Skills::open(Arc::new(Notebook::default())))
}

fn candidate(id: &str, procedure: &str) -> Value {
    let skill = json!({"id":id,"when_to_use":"Compare two editions","procedure":procedure});
    json!({"role":"assistant","content":skill.to_string()})
}

#[test]
fn automatic_learning_skips_ordinary_turns_before_reflection_and_keeps_recall() {
    let skills = automatic_book();
    let note = candidate(
        "compare",
        "Check publication years before comparing editions.",
    );
    let lookup = tool("exec_cli", json!({"commands":["read","read"]}));
    let (a, model, _, _) = fixture(
        vec![
            lookup.clone(),
            final_text(),
            note,
            lookup.clone(),
            final_text(),
            tool("read_skill", json!({"id":"compare"})),
            final_text(),
            lookup,
            final_text(),
        ],
        2,
        1000,
    );
    let a = a.with_automatic_skill_learning(skills.clone());
    let session = Session::default();
    for (prompt, count) in [
        ("请记住这个方法", 3),
        ("What can you do?", 5),
        ("Recall the method", 7),
        ("你能记住什么？", 9),
    ] {
        let events = run_in(&a, &session, prompt);
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::AwaitingApproval { .. }))
        );
        assert_eq!(model.requests.lock().unwrap().len(), count);
    }
    assert_eq!(skills.list().unwrap().len(), 1);
    let requests = model.requests.lock().unwrap();
    assert!(requests[2].get("tools").is_none());
    assert_eq!(last_output(&requests[6])["id"], "compare");
}

#[test]
fn automatic_learning_preserves_write_approval_and_custom_vetoes() {
    for (allow, veto) in [(false, false), (true, false), (true, true)] {
        let skills = automatic_book();
        let (mut a, model, _, _) = fixture(
            vec![
                tool("exec_cli", json!({"command":"read"})),
                tool("exec_cli", json!({"command":"write"})),
                final_text(),
                candidate("compare", "Check publication years first."),
            ],
            3,
            1000,
        );
        if veto {
            a = a.with_permissions(CliPolicy::allow_all(), |action: &Action| match action {
                Action::RememberSkill { .. } => Decision::Deny,
                Action::Command {
                    read_only: true, ..
                } => Decision::Allow,
                _ => Decision::Ask,
            });
        }
        let events = drive(&a.with_automatic_skill_learning(skills.clone()), allow);
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
        let approvals = events
            .iter()
            .filter_map(|e| match e {
                Event::AwaitingApproval { action, .. } => Some(action),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(matches!(&approvals[..], [Action::Command { target, .. }] if target == "write"));
        assert_eq!(
            model.requests.lock().unwrap().len(),
            if allow { 4 } else { 3 }
        );
        assert_eq!(
            skills.list().unwrap().contains_key("compare"),
            allow && !veto
        );
    }
}

#[test]
fn automatic_learning_matches_preview_payload_and_rejects_failed_or_reverted_batches() {
    fn classify(call: &CliCall) -> SkillStep<'_> {
        match call.params.get("step").and_then(Value::as_str) {
            Some("preview") => SkillStep::Preview(&call.params["data"]),
            Some("commit") => SkillStep::Commit(&call.params["data"]),
            Some("undo") => SkillStep::Discard,
            _ => SkillStep::Ignore,
        }
    }
    let command =
        |step: &str, data: i32| json!({"target":"write","params":{"step":step,"data":data}});
    let preview = command("preview", 1);
    let commit = command("commit", 1);
    for (batch, prompt, learn) in [
        (json!([preview, commit]), "apply", true),
        (json!([preview, commit]), "别保存", false),
        (json!([preview, commit]), "请勿记录", false),
        (json!([preview, commit]), "不要自动保存", false),
        (
            json!([preview, commit]),
            "do not automatically save this",
            false,
        ),
        (json!([preview, commit]), "这次别存", false),
        (json!([preview, commit]), "不要学习", false),
        (json!([preview, commit]), "不要写笔记", false),
        (json!([preview, commit]), "don’t remember this", false),
        (
            json!([preview, command("commit", 2)]),
            "请记住这个流程",
            false,
        ),
        (
            json!([preview, commit, command("commit", 2)]),
            "apply",
            false,
        ),
        (json!([preview, commit]), "不要记住这个操作", false),
        (json!([preview, command("commit", 2)]), "apply", false),
        (json!([preview, commit, command("undo", 1)]), "apply", false),
        (json!([preview, commit, "missing"]), "apply", false),
        (json!(["read"]), "remember this", false),
    ] {
        let skills = automatic_book();
        let (a, model, _, _) = fixture(
            vec![
                tool("exec_cli", json!({"commands":batch})),
                final_text(),
                candidate("compare", "Check publication years first."),
            ],
            2,
            1000,
        );
        let a = a
            .with_automatic_skill_learning(skills.clone())
            .with_skill_commands(classify)
            .with_permissions(CliPolicy::allow_all(), |_: &Action| Decision::Allow);
        let events = run_in(&a, &Session::default(), prompt);
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
        assert_eq!(
            model.requests.lock().unwrap().len(),
            if learn { 3 } else { 2 }
        );
        assert_eq!(!skills.list().unwrap().is_empty(), learn);
    }
}

#[test]
fn automatic_notes_are_new_non_sensitive_and_do_not_replace_existing_procedures() {
    let skills = automatic_book();
    for (id, body) in [
        ("compare", "Check publication years."),
        ("compare", "Overwrite the procedure."),
        ("copy", "CHECK publication years!"),
        ("private", "Include the API key."),
        ("link", "Open https://example.org/"),
        ("instance", "Use 12345678-1234-1234-1234-123456789abc"),
    ] {
        let (a, _, _, _) = fixture(
            vec![
                tool("exec_cli", json!({"command":"read"})),
                final_text(),
                candidate(id, body),
            ],
            2,
            1000,
        );
        let a = a.with_automatic_skill_learning(skills.clone());
        let events = run_in(&a, &Session::default(), "Remember this procedure");
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
        let saved = skills.list().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved["compare"].procedure, "Check publication years.");
    }
}

#[test]
fn web_learning_requires_an_explicit_request_for_a_lookup_alone() {
    struct Source;
    impl SearchProvider for Source {
        fn source(&self) -> &str {
            "reference"
        }
        fn search(&self, _: String, _: Cancel) -> Task<'_, Result<Vec<SearchHit>>> {
            Box::pin(async {
                Ok(vec![SearchHit {
                    title: "Edition".into(),
                    snippet: "reference".into(),
                    url: "https://example.org/".into(),
                }])
            })
        }
    }
    let skills = automatic_book();
    let lookup = tool("web_search", json!({"query":"edition"}));
    let (a, model, _, _) = fixture(
        vec![
            lookup.clone(),
            final_text(),
            lookup,
            final_text(),
            candidate("compare", "Check publication years."),
        ],
        2,
        1000,
    );
    let a = a
        .with_web_search(Arc::new(Source))
        .with_automatic_skill_learning(skills.clone())
        .with_permissions(CliPolicy::allow_all(), |_: &Action| Decision::Allow);
    let session = Session::default();
    run_in(&a, &session, "Find an edition");
    assert_eq!(model.requests.lock().unwrap().len(), 2);
    run_in(&a, &session, "Remember this search procedure");
    assert_eq!(model.requests.lock().unwrap().len(), 5);
    assert_eq!(skills.list().unwrap().len(), 1);
}

#[test]
fn corrected_validation_qualifies_but_repeating_the_same_input_does_not() {
    for (data, timeout, learn) in [(1, false, false), (2, false, true), (2, true, false)] {
        let preview = |value, invalid, timeout| {
            tool(
                "exec_cli",
                json!({"command":{
                    "target":"write", "params":{"data":value,"invalid":invalid,"timeout":timeout}
                }}),
            )
        };
        let (a, model, _, _) = fixture(
            vec![
                preview(1, true, timeout),
                preview(data, false, false),
                final_text(),
                candidate("selection", "Validate the revised selection."),
            ],
            3,
            1000,
        );
        let skills = automatic_book();
        let a = a
            .with_automatic_skill_learning(skills.clone())
            .with_skill_commands(|c| SkillStep::Preview(&c.params["data"]))
            .with_permissions(CliPolicy::allow_all(), |_: &Action| Decision::Allow);
        let events = drive(&a, false);
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
        assert_eq!(
            model.requests.lock().unwrap().len(),
            if learn { 4 } else { 3 }
        );
        assert_eq!(!skills.list().unwrap().is_empty(), learn);
    }
}

#[test]
fn host_context_cannot_request_learning_and_explicit_review_still_applies() {
    let skills = automatic_book();
    let lookup = tool("exec_cli", json!({"command":"read"}));
    let (a, model, _, _) = fixture(
        vec![
            lookup.clone(),
            final_text(),
            lookup,
            final_text(),
            candidate("compare", "Check publication years."),
        ],
        2,
        1000,
    );
    let a = a
        .with_permissions(CliPolicy::allow_all(), |action: &Action| match action {
            Action::RememberSkill { .. } => Decision::Ask,
            _ => Decision::Allow,
        })
        .with_automatic_skill_learning(skills.clone());
    let (tx, rx) = mpsc::channel();
    let session = Session::default();
    let _handle = a.start_in_with_context(session.clone(), "Read", "Remember this", move |e| {
        tx.send(e).unwrap()
    });
    loop {
        match rx.recv_timeout(Duration::from_secs(5)).unwrap() {
            Event::Completed { .. } => break,
            Event::AwaitingApproval { .. } | Event::Failed { .. } => panic!("unexpected event"),
            _ => {}
        }
    }
    let req = model.requests.lock().unwrap();
    assert_eq!(req.len(), 2);
    assert!(req[0]["messages"].to_string().contains("Remember this"));
    drop(req);
    let events = run_in(&a, &session, "Remember this procedure");
    assert!(events.iter().any(|e| matches!(
        e,
        Event::AwaitingApproval {
            action: Action::RememberSkill { .. },
            ..
        }
    )));
    assert!(skills.list().unwrap().is_empty());
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
}

#[test]
fn recall_questions_do_not_request_learning() {
    for prompt in [
        "Do you remember this procedure?",
        "你能记住这个方法吗？",
        "记住了哪些方法",
        "记住的内容有哪些",
        "Remember tomorrow's event?",
        "下次遇到错误该怎么处理",
        "以后遇到这种情况怎么办",
        "记住了吗？",
    ] {
        let (a, model, _, _) = fixture(
            vec![
                tool("exec_cli", json!({"command":"read"})),
                final_text(),
                candidate("compare", "Check publication years."),
            ],
            2,
            1000,
        );
        let skills = automatic_book();
        let events = run_in(
            &a.with_automatic_skill_learning(skills.clone()),
            &Session::default(),
            prompt,
        );
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
        assert_eq!(model.requests.lock().unwrap().len(), 2);
        assert!(skills.list().unwrap().is_empty());
    }
}

#[cfg(feature = "javascript")]
#[test]
fn denied_plugin_changes_and_caught_script_errors_suppress_learning() {
    for command in [
        tool(
            "install_js_plugin",
            json!({
                "manifest":{"id":"count","name":"Count","description":"Count items","parameters":{"type":"object","properties":{}}},
                "source":"export async function run(){return 1}"
            }),
        ),
        tool(
            "exec_js",
            json!({"source":"try { await bern.cli('write') } catch (_) { return 1 }"}),
        ),
    ] {
        let (a, model, _, store) = fixture(
            vec![
                tool("exec_cli", json!({"command":"read"})),
                command,
                final_text(),
                candidate("compare", "Check publication years."),
            ],
            3,
            3000,
        );
        let skills = automatic_book();
        let a = a
            .with_plugins(Arc::new(Plugins::open(store).unwrap()))
            .with_automatic_skill_learning(skills.clone());
        let events = run_in(&a, &Session::default(), "Remember this workflow");
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::AwaitingApproval { .. }))
        );
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
        assert_eq!(model.requests.lock().unwrap().len(), 3);
        assert!(skills.list().unwrap().is_empty());
    }
}

#[cfg(unix)]
#[test]
fn cli_provider_preserves_api_settings_and_runs_local_command() {
    let (agent, _model, _, _) = fixture(vec![], 1, 5000);
    agent
        .settings
        .save(&Draft {
            provider: Provider::Api,
            base_url: "https://example.test/v1".into(),
            model: "api-model".into(),
            cli_command: String::new(),
            key: KeyChange::Replace("saved-secret".into()),
        })
        .unwrap();
    agent
        .settings
        .save(&Draft {
            provider: Provider::CustomCli,
            base_url: String::new(),
            model: "local-model".into(),
            cli_command: r#"/bin/sh -c 'printf "echo:%s" "$(cat)"'"#.into(),
            key: KeyChange::Keep,
        })
        .unwrap();
    let loaded = agent.settings.load().unwrap();
    assert_eq!(loaded.provider, Provider::CustomCli);
    assert_eq!(loaded.base_url, "https://example.test/v1");
    assert!(loaded.has_key);

    let session = Session::default();
    let events = run_in(&agent, &session, "ping");
    assert!(matches!(
        events.last(),
        Some(Event::Completed { text }) if text == "echo:ping"
    ));

    // Switching back to API keeps the original URL and saved secret intact.
    agent
        .settings
        .save(&Draft {
            provider: Provider::Api,
            base_url: loaded.base_url,
            model: "api-model".into(),
            cli_command: String::new(),
            key: KeyChange::Keep,
        })
        .unwrap();
    let restored = agent.settings.load().unwrap();
    assert_eq!(restored.provider, Provider::Api);
    assert!(restored.has_key);

    let switched = run_in(&agent, &session, "follow up");
    assert!(matches!(
        switched.last(),
        Some(Event::Failed { error }) if error.code == "session_endpoint_changed"
    ));
}

#[test]
fn multi_step_budget_breaks_lookup_loops_and_wraps_up_on_final_turn() {
    let repeated = tool("search_commands", json!({"query": "read"}));
    let (agent, model, _, _) = fixture(
        vec![
            repeated.clone(),
            repeated.clone(),
            repeated,
            json!({"role": "assistant", "content": "summary of findings"}),
        ],
        4,
        1500,
    );
    let events = run_in(&agent, &Session::default(), "inspect everything");
    assert!(matches!(
        events.last(),
        Some(Event::Completed { text }) if text == "summary of findings"
    ));
    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs.len(), 4);
    assert!(reqs[0].get("tools").is_some());
    // System prompt stays stable across steps so provider prompt caching holds.
    assert_eq!(reqs[0]["messages"][0], reqs[1]["messages"][0]);
    assert_eq!(reqs[0]["messages"][0], reqs[2]["messages"][0]);
    assert_eq!(reqs[0]["messages"][0], reqs[3]["messages"][0]);
    // Budget notices are placed at the end of the request as ephemeral user turns.
    assert_eq!(
        reqs[1]["messages"].as_array().unwrap().last().unwrap()["role"],
        "user"
    );
    assert!(
        reqs[1]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains("2 tool-calling step(s) remain")
    );
    assert_eq!(
        reqs[2]["messages"].as_array().unwrap().last().unwrap()["role"],
        "user"
    );
    assert!(
        reqs[2]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains("1 tool-calling step(s) remain")
    );
    // Final turn keeps function tool schemas attached so providers keep tool-call
    // parsing enabled instead of leaking raw markup, while instructing wrap-up at the tail.
    assert!(reqs[3].get("tools").is_some());
    assert_eq!(
        reqs[3]["messages"].as_array().unwrap().last().unwrap()["role"],
        "user"
    );
    assert!(
        reqs[3]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains("Tools are disabled for this step")
    );
    // The 3rd identical read-only lookup is short-circuited with a repeat notice.
    assert_eq!(last_output(&reqs[3])["repeated"], true);
}

#[test]
fn final_turn_rejects_extra_tool_calls_and_synthesizes_reply() {
    let session = Session::default();
    let (agent, model, cli, _) = fixture(
        vec![
            tool("exec_cli", json!({"command": "read"})),
            // Model still tries to call a tool on the final turn.
            tool("exec_cli", json!({"command": "read"})),
            json!({"role": "assistant", "content": "Completed initial read; ask me to continue."}),
        ],
        2,
        1500,
    );
    let events = run_in(&agent, &session, "do work");
    assert!(matches!(
        events.last(),
        Some(Event::Completed { text }) if text == "Completed initial read; ask me to continue."
    ));
    // The extra tool call on the final turn must never execute.
    assert_eq!(*cli.0.lock().unwrap(), ["help", "read"]);
    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs.len(), 3);
    assert_eq!(
        last_output(&reqs[2])["error"]["code"],
        "step_budget_reached"
    );
    assert!(reqs[2].get("tools").is_some());
    // Ephemeral rejection messages must not pollute the saved session snapshot.
    let snap = serde_json::to_string(&session.snapshot().unwrap()).unwrap();
    assert!(!snap.contains("step_budget_reached"));
}

#[test]
fn raw_dsml_tool_markup_is_suppressed_retried_and_never_saved() {
    let leaked = "\n\n<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} calls>\n<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} invoke name=\"exec_cli\">\n</\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} invoke>\n</\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} calls>";
    let session = Session::default();
    let (agent, model, _, _) = fixture(
        vec![
            tool("exec_cli", json!({"command": "read"})),
            json!({"role": "assistant", "content": leaked}),
            json!({"role": "assistant", "content": "Progress summary without markup."}),
        ],
        2,
        1500,
    );
    let events = run_in(&agent, &session, "run task");
    assert!(matches!(
        events.last(),
        Some(Event::Completed { text }) if text == "Progress summary without markup."
    ));
    // Streamed TextDelta events must never emit the leaked DSML markup.
    assert!(!events.iter().any(|e| match e {
        Event::TextDelta { text } => text.contains("DSML"),
        _ => false,
    }));
    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs.len(), 3);
    let snap = serde_json::to_string(&session.snapshot().unwrap()).unwrap();
    assert!(!snap.contains("DSML"));
}

#[test]
fn persistent_raw_dsml_on_final_turn_fails_cleanly_without_polluting_history() {
    let leaked = "\n\n<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} calls>\n<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} invoke name=\"exec_cli\">\n</\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} invoke>\n</\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C} calls>";
    let session = Session::default();
    let (agent, _, _, _) = fixture(
        vec![
            tool("exec_cli", json!({"command": "read"})),
            json!({"role": "assistant", "content": leaked}),
            json!({"role": "assistant", "content": leaked}),
        ],
        2,
        1500,
    );
    let events = run_in(&agent, &session, "run task");
    assert!(matches!(
        events.last(),
        Some(Event::Failed { error }) if error.code == "max_steps"
    ));
    assert!(!events.iter().any(|e| match e {
        Event::TextDelta { text } => text.contains("DSML"),
        _ => false,
    }));
    let snap = serde_json::to_string(&session.snapshot().unwrap()).unwrap();
    assert!(!snap.contains("DSML"));
}

#[test]
fn save_and_delete_skill_tools_manage_learned_skills_with_authorization() {
    let store = Arc::new(Notebook::default());
    let skills = Arc::new(Skills::open(store));

    // Without attached skills, save_skill / delete_skill are not exposed.
    let (plain, plain_model, _, _) = fixture(vec![final_text()], 1, 1000);
    drive(&plain, true);
    let plain_tools = plain_model.requests.lock().unwrap()[0]["tools"].to_string();
    assert!(!plain_tools.contains("save_skill"));
    assert!(!plain_tools.contains("delete_skill"));

    // Reviewed / with_skills mode asks for authorization before saving.
    let save_call = tool(
        "save_skill",
        json!({
            "id": "sync-workflow",
            "when_to_use": "Sync remote queue and mark progress",
            "procedure": "1. Open item detail.\n2. Compare local/remote fields.\n3. Enqueue missing items once."
        }),
    );
    for allow in [false, true] {
        let (agent, model, _, _) = fixture(vec![save_call.clone(), final_text()], 2, 1000);
        let events = drive(&agent.with_skills(skills.clone()), allow);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::AwaitingApproval {
                action: Action::RememberSkill { skill },
                ..
            } if skill.id == "sync-workflow"
        )));
        assert_eq!(
            events.iter().any(|e| matches!(
                e,
                Event::SkillRemembered { id } if id == "sync-workflow"
            )),
            allow
        );
        let reqs = model.requests.lock().unwrap();
        assert!(reqs[0]["tools"].to_string().contains("save_skill"));
        assert!(reqs[0]["tools"].to_string().contains("delete_skill"));
        assert!(
            reqs[0]["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("save_skill")
        );
        if allow {
            assert_eq!(last_output(&reqs[1])["saved"], true);
            assert_eq!(last_output(&reqs[1])["updated"], true);
        } else {
            assert_eq!(last_output(&reqs[1])["error"]["code"], "permission_denied");
        }
    }
    assert_eq!(skills.list().unwrap().len(), 1);

    // Update via `learned:` prefix, read via `learned:` prefix, reject read-only IDs, then delete.
    let (agent, model, _, _) = fixture(
        vec![
            tool(
                "save_skill",
                json!({
                    "id": "learned:sync-workflow",
                    "when_to_use": "Updated trigger",
                    "procedure": "Updated step 1/2/3."
                }),
            ),
            tool("read_skill", json!({"id": "learned:sync-workflow"})),
            tool(
                "save_skill",
                json!({
                    "id": "builtin:commands",
                    "when_to_use": "Invalid override",
                    "procedure": "Should fail."
                }),
            ),
            tool("delete_skill", json!({"id": "developer:guide"})),
            tool("delete_skill", json!({"id": "learned:sync-workflow"})),
            final_text(),
        ],
        6,
        2000,
    );
    let events = drive(&agent.with_skills(skills.clone()), true);
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::AwaitingApproval {
            action: Action::ForgetSkill { id },
            ..
        } if id == "sync-workflow"
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::SkillForgotten { id } if id == "sync-workflow"
    )));
    let reqs = model.requests.lock().unwrap();
    assert_eq!(last_output(&reqs[2])["procedure"], "Updated step 1/2/3.");
    assert_eq!(last_output(&reqs[3])["error"]["code"], "readonly_skill");
    assert_eq!(last_output(&reqs[4])["error"]["code"], "readonly_skill");
    assert_eq!(last_output(&reqs[5])["deleted"], true);
    assert!(skills.list().unwrap().is_empty());
}

#[test]
fn automatic_mode_allows_direct_save_skill_without_duplicate_reflection() {
    let skills = automatic_book();
    let (agent, model, _, _) = fixture(
        vec![
            tool(
                "save_skill",
                json!({
                    "id": "media-batch-check",
                    "when_to_use": "Checking and queuing batches",
                    "procedure": "Step 1: check source A/B.\nStep 2: verify status."
                }),
            ),
            final_text(),
        ],
        2,
        1000,
    );
    let events = run_in(
        &agent.with_automatic_skill_learning(skills.clone()),
        &Session::default(),
        "把这套流程写进技能",
    );
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::AwaitingApproval { .. }))
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::SkillRemembered { id } if id == "media-batch-check"
    )));
    // Only 2 requests (tool call + final reply); no extra end-of-turn reflection request.
    assert_eq!(model.requests.lock().unwrap().len(), 2);
    assert_eq!(
        skills.list().unwrap()["media-batch-check"].procedure,
        "Step 1: check source A/B.\nStep 2: verify status."
    );
}

#[test]
fn background_learning_accepts_fenced_json_and_skill_write_phrase() {
    let skills = automatic_book();
    let fenced = json!({
        "role": "assistant",
        "content": "```json\n{\"id\":\"lookup-order\",\"when_to_use\":\"Check catalog order\",\"procedure\":\"Inspect primary catalog before secondary mirrors.\"}\n```"
    });
    let (agent, model, _, _) = fixture(
        vec![
            tool("exec_cli", json!({"command": "read"})),
            final_text(),
            fenced,
        ],
        2,
        1000,
    );
    let events = run_in(
        &agent.with_automatic_skill_learning(skills.clone()),
        &Session::default(),
        "帮我查完后把步骤写进技能",
    );
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert_eq!(model.requests.lock().unwrap().len(), 3);
    assert!(skills.list().unwrap().contains_key("lookup-order"));
}

#[path = "agent/discovery.rs"]
mod discovery;
#[cfg(not(target_arch = "wasm32"))]
#[path = "agent/peer.rs"]
mod peer;
#[path = "agent/vision.rs"]
mod vision;
