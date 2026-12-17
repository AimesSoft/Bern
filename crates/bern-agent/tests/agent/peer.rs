use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

fn peer_config(id: &str, name: &str, addr: std::net::SocketAddr, token: &str) -> PeerConfig {
    PeerConfig {
        id: id.into(),
        name: name.into(),
        base_url: format!("http://{addr}"),
        token: token.into(),
        enabled: true,
        allow_delegate: true,
        allow_cli: true,
    }
}

fn server_config(token: &str, auth_mode: PeerAuthMode) -> PeerServerConfig {
    PeerServerConfig {
        bind_addr: "127.0.0.1".into(),
        port: 0,
        device_name: "Studio Node".into(),
        auth_token: token.into(),
        auth_mode,
        allow_delegate: true,
        allow_cli: true,
        cli_policy: CliPolicy::allow_all(),
        max_sessions: 4,
    }
}

#[test]
fn missing_or_wrong_bearer_token_returns_http_401() {
    let secret = "peer-secret-token-401-test";
    let (agent_b, _, _, _) = fixture(vec![final_text()], 4, 5000);
    let server = PeerServer::start(
        server_config(secret, PeerAuthMode::TokenOnly),
        Arc::new(AgentPeerTarget::from_agent(agent_b)),
    )
    .unwrap();
    let addr = server.local_addr();

    // Missing token
    let missing = peer_config("b", "Node B", addr, "");
    let err = futures_executor::block_on(probe_peer(&missing, Cancel::new())).unwrap_err();
    assert_eq!(err.code, "unauthorized");
    assert!(err.message.contains("401"));

    // Wrong token
    let wrong = peer_config("b", "Node B", addr, "wrong-token");
    let err = futures_executor::block_on(probe_peer(&wrong, Cancel::new())).unwrap_err();
    assert_eq!(err.code, "unauthorized");
    assert!(err.message.contains("401"));

    let err = futures_executor::block_on(ask_peer(&wrong, "hello", None, None, Cancel::new()))
        .unwrap_err();
    assert_eq!(err.code, "unauthorized");

    // Correct token succeeds
    let valid = peer_config("b", "Node B", addr, secret);
    let info = futures_executor::block_on(probe_peer(&valid, Cancel::new())).unwrap();
    assert_eq!(info.device_name, "Studio Node");
    assert_eq!(info.protocol_version, 1);
    assert!(info.capabilities.iter().any(|c| c == "delegate"));
    assert!(info.capabilities.iter().any(|c| c == "cli"));
    assert!(!serde_json::to_string(&info).unwrap().contains(secret));

    let cat = futures_executor::block_on(peer_catalog(&valid, Cancel::new())).unwrap();
    assert!(cat.ok);
    assert_eq!(cat.device_name, "Studio Node");
}

#[test]
fn agent_a_lists_and_probes_peer_b_without_leaking_token() {
    let secret = "super-sensitive-lan-token-never-expose";
    let (agent_b, _, _, _) = fixture(vec![final_text()], 4, 5000);
    let server = PeerServer::start(
        server_config(secret, PeerAuthMode::TokenOnly),
        Arc::new(AgentPeerTarget::from_agent(agent_b).with_peer_id("node-b")),
    )
    .unwrap();

    let registry = Arc::new(PeerRegistry::new());
    registry.upsert(peer_config("node-b", "Desk B", server.local_addr(), secret));

    let (agent_a, model_a, _, _) = fixture(
        vec![
            tool("list_remote_peers", json!({"probe": true})),
            final_text(),
        ],
        4,
        5000,
    );
    let agent_a = agent_a.with_peers(registry);

    // list_remote_peers is read-only and allowed by default_policy without prompting.
    let events = drive(&agent_a, false);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::AwaitingApproval { .. })),
        "list_remote_peers should be read-only under default_policy"
    );
    assert!(matches!(events.last(), Some(Event::Completed { .. })));

    let requests = model_a.requests.lock().unwrap();
    // Verify tools exposed to Agent A include all three peer tools.
    let tool_names: Vec<&str> = requests[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["function"]["name"].as_str())
        .collect();
    assert!(tool_names.contains(&"list_remote_peers"));
    assert!(tool_names.contains(&"ask_remote_agent"));
    assert!(tool_names.contains(&"exec_remote_cli"));

    // Verify the tool output contains probed peer info and NEVER contains the token.
    let listed = last_output(&requests[1]);
    let serialized_all = requests.iter().map(Value::to_string).collect::<String>();
    assert!(!serialized_all.contains(secret));
    assert_eq!(listed["peers"][0]["id"], "node-b");
    assert_eq!(listed["peers"][0]["online"], true);
    assert_eq!(listed["peers"][0]["device_name"], "Studio Node");
    assert!(listed["peers"][0].get("token").is_none());
}

#[test]
fn agent_a_delegates_multi_turn_task_to_agent_b_executing_local_cli() {
    let secret = "delegate-session-secret";
    // Agent B executes local `read` on turn 1, then replies on follow-up turn 2.
    let (agent_b, model_b, cli_b, _) = fixture(
        vec![
            tool("exec_cli", json!({"command": "read"})),
            json!({"role": "assistant", "content": "remote value is 7"}),
            json!({"role": "assistant", "content": "remembered previous value 7"}),
        ],
        6,
        5000,
    );
    let server = PeerServer::start(
        server_config(secret, PeerAuthMode::TokenOnly),
        Arc::new(AgentPeerTarget::from_agent(agent_b)),
    )
    .unwrap();

    let registry = Arc::new(PeerRegistry::new());
    registry.upsert(peer_config("node-b", "Desk B", server.local_addr(), secret));

    // First run: Agent A delegates a task to Agent B by case-insensitive name.
    let (agent_a1, model_a1, _, _) = fixture(
        vec![
            tool(
                "ask_remote_agent",
                json!({
                    "peer": "desk b",
                    "prompt": "Check your local read value"
                }),
            ),
            final_text(),
        ],
        4,
        5000,
    );
    let agent_a1 = agent_a1.with_peers(registry.clone());
    let events1 = drive(&agent_a1, true);
    assert!(events1.iter().any(|e| matches!(
        e,
        Event::AwaitingApproval {
            action: Action::RemotePeer {
                peer,
                operation,
                read_only: false,
                ..
            },
            ..
        } if peer == "node-b" && operation == "ask"
    )));
    assert!(matches!(events1.last(), Some(Event::Completed { .. })));

    let first_reply = last_output(&model_a1.requests.lock().unwrap()[1]);
    assert_eq!(first_reply["ok"], true);
    assert_eq!(first_reply["reply"], "remote value is 7");
    assert!(first_reply["steps"].as_u64().unwrap() >= 2);
    let remote_session_id = first_reply["session_id"].as_str().unwrap().to_owned();
    assert!(!remote_session_id.is_empty());
    assert!(cli_b.0.lock().unwrap().iter().any(|cmd| cmd == "read"));

    // Second run: Agent A passes `session_id` to continue the remote conversation on Agent B.
    let (agent_a2, model_a2, _, _) = fixture(
        vec![
            tool(
                "ask_remote_agent",
                json!({
                    "peer": "node-b",
                    "prompt": "What did you just report?",
                    "session_id": remote_session_id
                }),
            ),
            final_text(),
        ],
        4,
        5000,
    );
    let agent_a2 = agent_a2.with_peers(registry);
    let events2 = drive(&agent_a2, true);
    assert!(matches!(events2.last(), Some(Event::Completed { .. })));

    let second_reply = last_output(&model_a2.requests.lock().unwrap()[1]);
    assert_eq!(second_reply["ok"], true);
    assert_eq!(second_reply["reply"], "remembered previous value 7");
    assert_eq!(second_reply["session_id"], remote_session_id);

    // Confirm Agent B's third model request actually retained the earlier session history.
    let b_requests = model_b.requests.lock().unwrap();
    assert_eq!(b_requests.len(), 3);
    let follow_up_history = b_requests[2]["messages"].to_string();
    assert!(follow_up_history.contains("Check your local read value"));
    assert!(follow_up_history.contains("remote value is 7"));
}

#[test]
fn exec_remote_cli_enforces_cli_policy_and_read_only_mode() {
    let secret = "cli-policy-secret";
    let (agent_b, _, cli_b, _) = fixture(vec![final_text()], 4, 5000);
    let mut cfg = server_config(secret, PeerAuthMode::ReadOnly);
    cfg.cli_policy = CliPolicy::allow_all().deny("large");

    let server =
        PeerServer::start(cfg.clone(), Arc::new(AgentPeerTarget::from_agent(agent_b))).unwrap();
    let peer = peer_config("node-b", "Desk B", server.local_addr(), secret);

    // Read-only command allowed by policy succeeds.
    let res = futures_executor::block_on(exec_peer_cli(
        &peer,
        "read",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap();
    assert!(res.ok);
    assert_eq!(res.value, Some(json!(7)));

    // Command denied by CliPolicy returns HTTP 403.
    let err = futures_executor::block_on(exec_peer_cli(
        &peer,
        "large",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert!(err.message.contains("403"));

    // Write command in ReadOnly mode returns HTTP 403.
    let err = futures_executor::block_on(exec_peer_cli(
        &peer,
        "write",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert!(err.message.contains("403"));
    assert!(!cli_b.0.lock().unwrap().iter().any(|c| c == "write"));

    // Hot-update to TokenOnly allows the write command without restarting the server.
    cfg.auth_mode = PeerAuthMode::TokenOnly;
    server.update_config(cfg);

    let registry = Arc::new(PeerRegistry::new());
    registry.upsert(peer);
    let (agent_a, model_a, _, _) = fixture(
        vec![
            tool(
                "exec_remote_cli",
                json!({"peer": "node-b", "target": "write"}),
            ),
            final_text(),
        ],
        4,
        5000,
    );
    let agent_a = agent_a.with_peers(registry);
    let events = drive(&agent_a, true);
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    let out = last_output(&model_a.requests.lock().unwrap()[1]);
    assert_eq!(out["ok"], true);
    assert_eq!(out["value"], 7);
    assert!(cli_b.0.lock().unwrap().iter().any(|c| c == "write"));
}

#[test]
fn token_and_approval_mode_invokes_inbound_authorizer_and_returns_403_on_deny() {
    let secret = "approval-mode-secret";
    let allow_flag = Arc::new(AtomicBool::new(false));
    let seen_calls = Arc::new(AtomicUsize::new(0));
    let allow_for_cb = allow_flag.clone();
    let seen_for_cb = seen_calls.clone();

    let (agent_b, _, cli_b, _) = fixture(vec![final_text()], 4, 5000);
    let server = PeerServer::start_with_authorizer(
        server_config(secret, PeerAuthMode::TokenAndApproval),
        Arc::new(AgentPeerTarget::from_agent(agent_b)),
        Some(Arc::new(move |req: &InboundRequest| {
            seen_for_cb.fetch_add(1, Ordering::SeqCst);
            matches!(req, InboundRequest::Ask { .. } | InboundRequest::Cli { .. })
                && allow_for_cb.load(Ordering::SeqCst)
        })),
    )
    .unwrap();
    let peer = peer_config("node-b", "Desk B", server.local_addr(), secret);

    // Denied inbound ask -> HTTP 403.
    let err = futures_executor::block_on(ask_peer(&peer, "Run a task", None, None, Cancel::new()))
        .unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert!(err.message.contains("403"));
    assert_eq!(seen_calls.load(Ordering::SeqCst), 1);

    // Denied inbound write CLI -> HTTP 403.
    let err = futures_executor::block_on(exec_peer_cli(
        &peer,
        "write",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert!(err.message.contains("403"));
    assert_eq!(seen_calls.load(Ordering::SeqCst), 2);
    assert!(cli_b.0.lock().unwrap().is_empty());

    // Read-only CLI does not require interactive approval under TokenAndApproval.
    let read_res = futures_executor::block_on(exec_peer_cli(
        &peer,
        "read",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap();
    assert!(read_res.ok);
    assert_eq!(seen_calls.load(Ordering::SeqCst), 2);

    // Once host authorizer allows, inbound ask succeeds.
    allow_flag.store(true, Ordering::SeqCst);
    let reply =
        futures_executor::block_on(ask_peer(&peer, "Now allowed", None, None, Cancel::new()))
            .unwrap();
    assert!(reply.ok);
    assert_eq!(reply.reply, "done");
    assert_eq!(seen_calls.load(Ordering::SeqCst), 3);
}

#[test]
fn udp_beacon_discovers_peer_without_exposing_token() {
    let secret = "beacon-secret-never-sent";
    let (agent_b, _, _, _) = fixture(vec![final_text()], 4, 5000);
    let server = PeerServer::start(
        server_config(secret, PeerAuthMode::TokenOnly),
        Arc::new(AgentPeerTarget::from_agent(agent_b).with_peer_id("beacon-node")),
    )
    .unwrap();
    let beacon = PeerBeacon::start_for_server(0, &server).unwrap();
    let discovery_port = beacon.local_addr().port();

    let found = discover_lan_peers_on_port(discovery_port, 350);
    let matched = found
        .iter()
        .find(|p| p.peer_id == "beacon-node")
        .expect("UDP discovery should find local beacon");
    assert_eq!(matched.device_name, "Studio Node");
    assert_eq!(matched.port, server.local_addr().port());
    assert!(!serde_json::to_string(matched).unwrap().contains(secret));
}

#[test]
fn read_only_ask_blocks_remote_writes_and_subtasks_only_list_peers() {
    let secret = "ro-ask-and-subtask-secret";
    // Agent B tries to call `write`, which must be denied under ReadOnly mode.
    let (agent_b, model_b, cli_b, _) = fixture(
        vec![tool("exec_cli", json!({"command": "write"})), final_text()],
        4,
        5000,
    );
    let server = PeerServer::start(
        server_config(secret, PeerAuthMode::ReadOnly),
        Arc::new(AgentPeerTarget::from_agent(agent_b)),
    )
    .unwrap();
    let peer = peer_config("node-b", "Desk B", server.local_addr(), secret);

    let reply =
        futures_executor::block_on(ask_peer(&peer, "Try writing", None, None, Cancel::new()))
            .unwrap();
    assert!(reply.ok);
    assert!(
        !cli_b.0.lock().unwrap().iter().any(|c| c == "write"),
        "ReadOnly peer must block write commands even during ask"
    );
    assert_eq!(
        last_output(&model_b.requests.lock().unwrap()[1])["error"]["code"],
        "permission_denied"
    );

    // Subtask on Agent A can call list_remote_peers, cannot call ask_remote_agent or exec_remote_cli.
    let registry = Arc::new(PeerRegistry::new());
    registry.upsert(peer);
    let (agent_a, model_a, _, _) = fixture(
        vec![
            tool("delegate_task", json!({"goal": "Inspect LAN peers"})),
            tool("list_remote_peers", json!({})),
            tool(
                "ask_remote_agent",
                json!({"peer": "node-b", "prompt": "blocked"}),
            ),
            tool(
                "exec_remote_cli",
                json!({"peer": "node-b", "target": "read"}),
            ),
            json!({"role": "assistant", "content": "found node-b"}),
            final_text(),
        ],
        8,
        5000,
    );
    let agent_a = agent_a.with_peers(registry);
    let events = run_in(&agent_a, &Session::default(), "Check peers in subtask");
    assert!(matches!(events.last(), Some(Event::Completed { .. })));

    let reqs = model_a.requests.lock().unwrap();
    let child_tools: Vec<&str> = reqs[1]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["function"]["name"].as_str())
        .collect();
    assert!(child_tools.contains(&"list_remote_peers"));
    assert!(!child_tools.contains(&"ask_remote_agent"));
    assert!(!child_tools.contains(&"exec_remote_cli"));
    assert_eq!(last_output(&reqs[2])["peers"][0]["id"], "node-b");
    assert_eq!(last_output(&reqs[3])["error"]["code"], "permission_denied");
    assert_eq!(last_output(&reqs[4])["error"]["code"], "permission_denied");
}

#[test]
fn open_mode_allows_tokenless_probe_ask_and_cli_even_with_stale_server_token() {
    let (agent_b, _, cli_b, _) = fixture(
        vec![json!({"role": "assistant", "content": "open-mode-ok"})],
        4,
        5000,
    );
    // Keep a non-empty auth_token on the server to verify Open mode ignores stale tokens.
    let server = PeerServer::start(
        server_config("stale-unused-token", PeerAuthMode::Open),
        Arc::new(AgentPeerTarget::from_agent(agent_b).with_peer_id("open-node")),
    )
    .unwrap();
    let peer = peer_config("open-node", "Open Node", server.local_addr(), "");

    let info = futures_executor::block_on(probe_peer(&peer, Cancel::new())).unwrap();
    assert_eq!(info.peer_id, "open-node");
    assert_eq!(info.auth_mode, PeerAuthMode::Open);
    assert!(!info.requires_token);

    let reply =
        futures_executor::block_on(ask_peer(&peer, "Say hi", None, None, Cancel::new())).unwrap();
    assert!(reply.ok);
    assert_eq!(reply.reply, "open-mode-ok");

    let cli_reply = futures_executor::block_on(exec_peer_cli(
        &peer,
        "write",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap();
    assert!(cli_reply.ok);
    assert_eq!(cli_reply.value, Some(json!(7)));
    assert!(cli_b.0.lock().unwrap().iter().any(|c| c == "write"));
}

#[test]
fn token_and_approval_with_empty_token_skips_bearer_but_enforces_authorizer() {
    let allow_flag = Arc::new(AtomicBool::new(false));
    let seen_calls = Arc::new(AtomicUsize::new(0));
    let allow_for_cb = allow_flag.clone();
    let seen_for_cb = seen_calls.clone();

    let (agent_b, _, _, _) = fixture(vec![final_text()], 4, 5000);
    let server = PeerServer::start_with_authorizer(
        server_config("", PeerAuthMode::TokenAndApproval),
        Arc::new(AgentPeerTarget::from_agent(agent_b).with_peer_id("approval-open")),
        Some(Arc::new(move |req: &InboundRequest| {
            seen_for_cb.fetch_add(1, Ordering::SeqCst);
            matches!(req, InboundRequest::Ask { .. } | InboundRequest::Cli { .. })
                && allow_for_cb.load(Ordering::SeqCst)
        })),
    )
    .unwrap();
    let peer = peer_config("approval-open", "Approval Node", server.local_addr(), "");

    let info = futures_executor::block_on(probe_peer(&peer, Cancel::new())).unwrap();
    assert_eq!(info.auth_mode, PeerAuthMode::TokenAndApproval);
    assert!(!info.requires_token);

    // Denied by host authorizer -> HTTP 403 (not 401).
    let err =
        futures_executor::block_on(ask_peer(&peer, "Need approval", None, None, Cancel::new()))
            .unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert!(err.message.contains("403"));
    assert_eq!(seen_calls.load(Ordering::SeqCst), 1);

    // Read-only CLI succeeds without token or approval prompt.
    let read_res = futures_executor::block_on(exec_peer_cli(
        &peer,
        "read",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap();
    assert!(read_res.ok);
    assert_eq!(seen_calls.load(Ordering::SeqCst), 1);

    // Once approved, ask succeeds without a Bearer token.
    allow_flag.store(true, Ordering::SeqCst);
    let reply =
        futures_executor::block_on(ask_peer(&peer, "Approved now", None, None, Cancel::new()))
            .unwrap();
    assert!(reply.ok);
    assert_eq!(reply.reply, "done");
    assert_eq!(seen_calls.load(Ordering::SeqCst), 2);
}

#[test]
fn read_only_with_empty_token_allows_reads_and_blocks_writes() {
    let (agent_b, _, cli_b, _) = fixture(vec![final_text()], 4, 5000);
    let server = PeerServer::start(
        server_config("", PeerAuthMode::ReadOnly),
        Arc::new(AgentPeerTarget::from_agent(agent_b).with_peer_id("ro-open")),
    )
    .unwrap();
    let peer = peer_config("ro-open", "ReadOnly Node", server.local_addr(), "");

    let info = futures_executor::block_on(probe_peer(&peer, Cancel::new())).unwrap();
    assert_eq!(info.auth_mode, PeerAuthMode::ReadOnly);
    assert!(!info.requires_token);

    let read_res = futures_executor::block_on(exec_peer_cli(
        &peer,
        "read",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap();
    assert!(read_res.ok);
    assert_eq!(read_res.value, Some(json!(7)));

    let err = futures_executor::block_on(exec_peer_cli(
        &peer,
        "write",
        Default::default(),
        None,
        Cancel::new(),
    ))
    .unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert!(err.message.contains("403"));
    assert!(!cli_b.0.lock().unwrap().iter().any(|c| c == "write"));
}

#[test]
fn auto_discover_mounts_tools_discovers_open_peer_and_delegates_without_manual_upsert() {
    let (agent_b, _, _, _) = fixture(
        vec![json!({"role": "assistant", "content": "hello from auto-discovered peer"})],
        4,
        5000,
    );
    let server = PeerServer::start(
        server_config("", PeerAuthMode::Open),
        Arc::new(AgentPeerTarget::from_agent(agent_b).with_peer_id("auto-node-b")),
    )
    .unwrap();
    let beacon = PeerBeacon::start_for_server(0, &server).unwrap();
    let discovery_port = beacon.local_addr().port();

    // Zero manual peers configured: only auto_discover is enabled.
    let registry = Arc::new(PeerRegistry::new());
    registry.set_auto_discover(true);
    registry.set_local_peer_id("local-node-a");
    registry.set_discovery_port(discovery_port);

    let (agent_a, model_a, _, _) = fixture(
        vec![
            tool("list_remote_peers", json!({"probe": true})),
            tool(
                "ask_remote_agent",
                json!({
                    "peer": "Studio Node",
                    "prompt": "Ping over LAN"
                }),
            ),
            final_text(),
        ],
        6,
        10_000,
    );
    let agent_a = agent_a.with_peers(registry.clone());
    let events = drive(&agent_a, true);
    assert!(matches!(events.last(), Some(Event::Completed { .. })));

    let reqs = model_a.requests.lock().unwrap();
    let tool_names: Vec<&str> = reqs[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["function"]["name"].as_str())
        .collect();
    assert!(tool_names.contains(&"list_remote_peers"));
    assert!(tool_names.contains(&"ask_remote_agent"));
    assert!(tool_names.contains(&"exec_remote_cli"));

    let listed = last_output(&reqs[1]);
    let peers = listed["peers"].as_array().unwrap();
    let entry = peers
        .iter()
        .find(|p| p["id"] == "auto-node-b")
        .expect("auto-discovered peer should appear in list_remote_peers");
    assert_eq!(entry["source"], "discovered");
    assert_eq!(entry["requires_token"], false);
    assert_eq!(entry["online"], true);

    let ask_out = last_output(&reqs[2]);
    assert_eq!(ask_out["ok"], true);
    assert_eq!(ask_out["reply"], "hello from auto-discovered peer");

    // Verify resolve_effective finds the discovered peer directly.
    let resolved = registry.resolve_effective("auto-node-b").unwrap();
    assert_eq!(resolved.name, "Studio Node");
}

#[test]
fn auto_discover_token_required_peer_returns_friendly_error_and_manual_entry_overrides() {
    let secret = "manual-override-secret";
    let (agent_b, _, _, _) = fixture(
        vec![json!({"role": "assistant", "content": "authorized via manual override"})],
        4,
        5000,
    );
    let server = PeerServer::start(
        server_config(secret, PeerAuthMode::TokenOnly),
        Arc::new(AgentPeerTarget::from_agent(agent_b).with_peer_id("locked-node")),
    )
    .unwrap();
    let beacon = PeerBeacon::start_for_server(0, &server).unwrap();
    let discovery_port = beacon.local_addr().port();

    let registry = Arc::new(PeerRegistry::new());
    registry.set_auto_discover(true);
    registry.set_discovery_port(discovery_port);

    // Without a manual config, asking the token-protected discovered peer returns peer_auth_required.
    let (agent_a1, model_a1, _, _) = fixture(
        vec![
            tool(
                "ask_remote_agent",
                json!({
                    "peer": "locked-node",
                    "prompt": "Try without token"
                }),
            ),
            final_text(),
        ],
        4,
        10_000,
    );
    let agent_a1 = agent_a1.with_peers(registry.clone());
    let events1 = drive(&agent_a1, true);
    assert!(matches!(events1.last(), Some(Event::Completed { .. })));
    let err_out = last_output(&model_a1.requests.lock().unwrap()[1]);
    assert_eq!(err_out["error"]["code"], "peer_auth_required");

    // Adding a manual peer for the same address overrides the discovered peer and supplies the token.
    registry.upsert(peer_config(
        "manual-locked",
        "Trusted Studio",
        server.local_addr(),
        secret,
    ));
    let effective = registry.all_effective();
    assert_eq!(effective.len(), 1);
    assert_eq!(effective[0].0.id, "manual-locked");
    assert!(!effective[0].1);

    let (agent_a2, model_a2, _, _) = fixture(
        vec![
            tool(
                "ask_remote_agent",
                json!({
                    "peer": "Trusted Studio",
                    "prompt": "Try with manual token"
                }),
            ),
            final_text(),
        ],
        4,
        10_000,
    );
    let agent_a2 = agent_a2.with_peers(registry);
    let events2 = drive(&agent_a2, true);
    assert!(matches!(events2.last(), Some(Event::Completed { .. })));
    let ok_out = last_output(&model_a2.requests.lock().unwrap()[1]);
    assert_eq!(ok_out["ok"], true);
    assert_eq!(ok_out["reply"], "authorized via manual override");
}
