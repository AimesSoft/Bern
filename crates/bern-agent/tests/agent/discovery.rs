//! The model is scripted. The CLI, command host, protocol conversion, access
//! checks and (with the JavaScript feature) sandbox are the real ones.
use super::*;
use bern_adapter_cli::in_process::InProcessCli;
use bern_command::{EngineProtocol, Host, QueryAnswer};
use bern_protocol::{
    CommandError, CommandSpec, ExternalNames, FieldDef, Invocation, OperationKind, ParamSpec,
    ProtocolDescriptor, RecordDef, Scope, StateField, Type, TypeTable, Value as Data,
};
use std::sync::OnceLock;

struct Engine(i64);

fn spec(name: &str, query: bool) -> CommandSpec {
    CommandSpec {
        id: format!("items.{name}"),
        name: name.into(),
        doc: format!("Operation {name}"),
        kind: if query {
            OperationKind::Query
        } else {
            OperationKind::Command
        },
        scope: Scope::Engine,
        params: vec![],
        result: Type::Int,
        errors: vec![],
        policy: Default::default(),
        external: ExternalNames::derive("items", name),
        reads: vec![],
        on: None,
    }
}
fn catalog() -> &'static ProtocolDescriptor {
    static DESC: OnceLock<ProtocolDescriptor> = OnceLock::new();
    DESC.get_or_init(|| {
        let mut commands = (0..1000)
            .map(|n| spec(&format!("action_{n}"), false))
            .collect::<Vec<_>>();
        let mut add = spec("append", false);
        add.doc = "增加计数".into();
        add.params = vec![
            ParamSpec {
                name: "by".into(),
                ty: Type::Int,
                doc: "新增数量".into(),
            },
            ParamSpec {
                name: "settings".into(),
                ty: Type::optional(Type::Record {
                    name: "Options".into(),
                }),
                doc: "可选设置".into(),
            },
        ];
        add.errors = vec!["bad_count".into()];
        let mut hidden = spec("restricted", false);
        hidden.params.push(ParamSpec {
            name: "token".into(),
            ty: Type::Record {
                name: "Private".into(),
            },
            doc: String::new(),
        });
        commands.extend([hidden, add, spec("current_count", true)]);
        let record = |name: &str| RecordDef {
            name: name.into(),
            fields: vec![FieldDef {
                name: "label".into(),
                ty: Type::Text,
                doc: "标签".into(),
                content: true,
            }],
        };
        let field = |name: &str| StateField {
            name: name.into(),
            ty: Type::Int,
            doc: "计数".into(),
            content: false,
            stream: false,
            keyed: None,
            per_session: false,
        };
        ProtocolDescriptor {
            descriptor_version: bern_protocol::DESCRIPTOR_VERSION,
            version: 1,
            namespace: "items".into(),
            commands,
            types: TypeTable {
                records: vec![record("Options"), record("Private")],
                enums: vec![],
            },
            state: vec![field("count"), field("internal_count")],
            modules: vec![],
            events: vec![],
        }
    })
}
impl EngineProtocol for Engine {
    fn descriptor(&self) -> &'static ProtocolDescriptor {
        catalog()
    }
    fn invoke(&mut self, call: &Invocation) -> std::result::Result<Data, CommandError> {
        assert_eq!(catalog().commands[call.command].id, "items.append");
        let Data::Int(by) = call.params[0] else {
            panic!()
        };
        self.0 += by;
        Ok(Data::Int(self.0))
    }
    fn query(&self, call: &Invocation, answer: QueryAnswer) {
        assert_eq!(catalog().commands[call.command].id, "items.current_count");
        answer.send(Ok(Data::Int(self.0)))
    }
    fn snapshot(&self) -> Vec<Data> {
        vec![Data::Int(self.0), Data::Int(-1)]
    }
}
fn live(turns: Vec<Value>) -> (Agent, Arc<Model>) {
    let (_, model, _, store) = fixture(turns, 20, 5000);
    let cli = InProcessCli::new(
        Host::start(Engine(0)),
        bern_media::MediaHub::new(&["preview".into()]),
        bern_runtime::Sessions::new(),
        "items",
    );
    let agent = Agent::new(
        Config {
            model: "test".into(),
            max_steps: 20,
            step_timeout_ms: 5000,
            ..Default::default()
        },
        model.clone(),
        Arc::new(cli),
        store,
    )
    .with_application_skills(ApplicationSkills {
        name: "计数",
        version: "1",
        windows: &[("main", "主窗口")],
        primary: "main",
        players: &[("preview", "预览")],
        languages: &["en", "zh-Hans"],
        developer: &[(
            "commands",
            "---\ndescription: 批量处理\n---\n先核对数量再写入。",
        )],
    });
    (agent, model)
}

fn authorize(action: &Action) -> Decision {
    match action {
        Action::Command {
            read_only: true, ..
        } => Decision::Allow,
        _ => Decision::Ask,
    }
}
fn append() -> Value {
    tool(
        "exec_cli",
        json!({"command":{"target":"items.append","params":{"by":3}}}),
    )
}
fn read(id: &str) -> Value {
    tool("read_skill", json!({"id":id}))
}

#[test]
fn full_discovery_without_ipc_help_or_learning() {
    let (agent, model) = live(vec![
        tool("list_skills", json!({})),
        tool(
            "search_commands",
            json!({"namespace":"items","category":"commands","query":"数量"}),
        ),
        tool("describe_command", json!({"target":"items append"})),
        read("builtin:types"),
        read("builtin:state"),
        read("developer:commands"),
        append(),
        tool("exec_cli", json!({"command":"items current-count"})),
        tool("exec_cli", json!({"command":"help"})),
        final_text(),
    ]);
    let policy = CliPolicy::allow_only(["@engine", "state"])
        .deny("items.restricted")
        .deny_state("internal_count");
    let events = drive(&agent.with_permissions(policy, authorize), true);
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::AwaitingApproval { .. }))
            .count(),
        1
    );
    let req = model.requests.lock().unwrap();
    let initial = req[0]["messages"].to_string();
    assert!(initial.len() < 6000);
    assert!(initial.contains("builtin:commands") && initial.contains("批量处理"));
    assert!(!initial.contains("先核对数量") && !initial.contains("新增数量"));
    assert!(
        !req.iter()
            .any(|r| r.to_string().contains("items.restricted")
                || r.to_string().contains("internal_count")
                || r.to_string().contains("Private"))
    );
    assert!(
        last_output(&req[1])
            .to_string()
            .contains("developer:commands")
    );
    assert_eq!(
        last_output(&req[2])["commands"][0]["target"],
        "items.append"
    );
    let details = last_output(&req[3]);
    let doc = details["markdown"].as_str().unwrap();
    for text in [
        "items.append",
        "新增数量",
        "optional",
        "bad_count",
        "标签",
        "Result: `int`",
        "exec_cli(",
    ] {
        assert!(doc.contains(text), "{text}: {doc}");
    }
    assert!(last_output(&req[4]).to_string().contains("Options"));
    assert!(last_output(&req[5]).to_string().contains("count"));
    assert!(last_output(&req[6]).to_string().contains("先核对数量"));
    assert_eq!(last_output(&req[7]), 3);
    assert_eq!(last_output(&req[8]), 3);
    assert_eq!(last_output(&req[9])["error"]["code"], "permission_denied");
}

#[test]
fn pages_are_complete_and_bad_cursors_do_not_disclose_other_entries() {
    let (agent, m) = live(vec![
        tool(
            "search_commands",
            json!({"category":"commands","namespace":"items","cursor":1000}),
        ),
        read("builtin:commands"),
        tool(
            "read_skill",
            json!({"id":"builtin:queries","cursor":9000000}),
        ),
        tool("describe_command", json!({"target":"items.restricted"})),
        append(),
        final_text(),
    ]);
    drive(
        &agent.with_permissions(CliPolicy::allow_all().deny("items.restricted"), authorize),
        false,
    );
    let req = m.requests.lock().unwrap();
    assert_eq!(
        last_output(&req[1])["commands"][0]["target"],
        "items.append"
    );
    let first = last_output(&req[2]);
    assert!(first["next_cursor"].as_u64().unwrap() > 1000);
    assert!(!first["markdown"].as_str().unwrap().contains("items.append"));
    assert_eq!(last_output(&req[3])["error"]["code"], "invalid_arguments");
    assert_eq!(last_output(&req[4])["error"]["code"], "unknown_command");
    assert!(
        !last_output(&req[4])
            .to_string()
            .contains("items.restricted")
    );
    assert_eq!(last_output(&req[5])["error"]["code"], "permission_denied");
}

#[test]
fn describe_command_normalizes_separators_and_suggests_visible_matches() {
    let (agent, m) = live(vec![
        tool(
            "describe_command",
            json!({"target": "`items.current-count`"}),
        ),
        tool("describe_command", json!({"target": "items current_count"})),
        tool("describe_command", json!({"target": "current_count"})),
        tool(
            "describe_command",
            json!({"target": "items.current_missing"}),
        ),
        final_text(),
    ]);
    drive(
        &agent.with_permissions(CliPolicy::allow_all().deny("items.restricted"), authorize),
        false,
    );
    let req = m.requests.lock().unwrap();
    for step in 1..=3 {
        let out = last_output(&req[step]);
        assert_eq!(out["id"], "items.current_count", "step {step}: {out}");
        assert!(
            out["markdown"]
                .as_str()
                .unwrap()
                .contains("items.current_count")
        );
    }
    let missing = last_output(&req[4]);
    assert_eq!(missing["error"]["code"], "unknown_command");
    let msg = missing["error"]["message"].as_str().unwrap();
    assert!(msg.contains("items.current_count"), "{msg}");
    assert!(!msg.contains("items.restricted"), "{msg}");
}

#[test]
fn host_veto_and_explicit_metadata_deny_hide_documentation() {
    for (policy, decision) in [
        (CliPolicy::deny_all(), Decision::Allow),
        (CliPolicy::allow_all().deny("help"), Decision::Allow),
        (CliPolicy::allow_all(), Decision::Deny),
        (
            CliPolicy::allow_all().with_filter(|_| Err("hidden".into())),
            Decision::Allow,
        ),
    ] {
        let (agent, m) = live(vec![
            tool("search_commands", json!({})),
            read("builtin:commands"),
            read("developer:commands"),
            final_text(),
        ]);
        drive(
            &agent.with_permissions(policy, move |_: &Action| decision),
            false,
        );
        let req = m.requests.lock().unwrap();
        assert!(!req[0].to_string().contains("计数"));
        assert_eq!(last_output(&req[1])["commands"], json!([]));
        for request in &req[2..] {
            assert_eq!(last_output(request)["error"]["code"], "unknown_skill");
        }
    }
}
#[test]
fn child_sees_only_query_interfaces_and_can_use_them() {
    let (agent, m) = live(vec![
        tool("delegate_task", json!({"goal":"Read the count"})),
        tool("search_commands", json!({})),
        read("builtin:commands"),
        tool("exec_cli", json!({"command":"items current-count"})),
        final_text(),
        final_text(),
    ]);
    drive(&agent, true);
    let req = m.requests.lock().unwrap();
    assert!(req[1]["tools"].to_string().contains("describe_command"));
    assert!(!req[1].to_string().contains("developer:commands"));
    assert!(
        last_output(&req[2])
            .to_string()
            .contains("items.current_count")
    );
    assert!(!last_output(&req[2]).to_string().contains("append"));
    assert_eq!(last_output(&req[3])["error"]["code"], "unknown_skill");
    assert_eq!(last_output(&req[4]), 0);
}
#[test]
fn child_cannot_bypass_the_directory_via_full_parent_metadata() {
    let (agent, m) = live(vec![
        tool("delegate_task", json!({"goal":"Inspect available queries"})),
        tool("exec_cli", json!({"commands":["catalog","help"]})),
        tool("exec_cli", json!({"command":"--help"})),
        final_text(),
        final_text(),
    ]);
    drive(&agent, true);
    let req = m.requests.lock().unwrap();
    assert_eq!(
        last_output(&req[2])[0]["error"]["code"],
        "permission_denied"
    );
    assert_eq!(last_output(&req[3])["error"]["code"], "permission_denied");
    assert!(!req[3].to_string().contains("items.append"));
}

#[test]
fn child_cannot_request_parent_help_from_a_legacy_dispatcher() {
    let (agent, m, cli, _) = fixture(
        vec![
            tool("delegate_task", json!({"goal":"Inspect available queries"})),
            tool("exec_cli", json!({"command":"help"})),
            tool("exec_cli", json!({"command":{"target":"catalog"}})),
            tool("exec_cli", json!({"command":"read"})),
            final_text(),
            final_text(),
        ],
        8,
        5000,
    );
    drive(&agent, true);
    let req = m.requests.lock().unwrap();
    assert!(req[0].to_string().contains("read: returns a number"));
    assert!(!req[1].to_string().contains("read: returns a number"));
    for request in &req[2..4] {
        assert_eq!(last_output(request)["error"]["code"], "permission_denied");
    }
    assert_eq!(last_output(&req[4]), 7);
    assert_eq!(*cli.0.lock().unwrap(), ["help", "read"]);
}

#[test]
fn windows_players_and_languages_are_in_the_relevant_chapters() {
    let (agent, m) = live(vec![
        read("builtin:window"),
        read("builtin:media"),
        read("builtin:ui"),
        final_text(),
    ]);
    drive(&agent, true);
    let req = m.requests.lock().unwrap();
    for (request, expected) in req[1..].iter().zip(["主窗口", "预览", "zh-Hans"]) {
        assert!(
            last_output(request)["markdown"]
                .as_str()
                .unwrap()
                .contains(expected)
        );
    }
}
#[cfg(feature = "javascript")]
#[test]
fn sandbox_can_combine_the_documented_commands() {
    let (agent, m) = live(vec![
        read("builtin:javascript"),
        tool(
            "exec_js",
            json!({"source":"await bern.cli('items.append', {by: 7}); return await bern.cli('items current-count')"}),
        ),
        final_text(),
    ]);
    let agent = agent.with_plugins(Arc::new(
        Plugins::open(Arc::new(Memory::default())).unwrap(),
    ));
    drive(&agent, true);
    let req = m.requests.lock().unwrap();
    assert!(
        last_output(&req[1])
            .to_string()
            .contains("bern.cli(target, params)")
    );
    assert_eq!(last_output(&req[2]), 7);
}

#[test]
fn discovery_is_not_learning_evidence_and_all_skill_sources_are_distinct() {
    let remembered = json!({"id":"commands","when_to_use":"Learned workflow","procedure":"Recheck current count."});
    let store = Arc::new(Notebook(Mutex::new(Some(
        json!({"commands":remembered}).to_string().into_bytes(),
    ))));
    let skills = Arc::new(Skills::open(store));
    let (agent, m) = live(vec![
        tool("list_skills", json!({})),
        read("builtin:commands"),
        read("developer:commands"),
        read("commands"),
        tool("describe_command", json!({"target":"items.current_count"})),
        final_text(),
    ]);
    let policy = CliPolicy::allow_only(["items.append", "items.current_count"]);
    let agent = agent
        .with_permissions(policy, authorize)
        .with_automatic_skill_learning(skills.clone());
    let events = drive(&agent, true);
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert_eq!(skills.list().unwrap().len(), 1);
    let req = m.requests.lock().unwrap();
    assert_eq!(req.len(), 6);
    assert!(
        !req[0]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("Learned workflow")
    );
    for id in ["builtin:commands", "developer:commands", "commands"] {
        assert!(
            last_output(&req[1])["skills"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["id"] == id)
        );
    }
    assert!(last_output(&req[2]).to_string().contains("items.append"));
    assert!(last_output(&req[3]).to_string().contains("批量处理"));
    assert_eq!(last_output(&req[4]), remembered);
}

#[test]
fn small_history_preserves_saved_skill_fields_on_every_page() {
    let trigger = "记录".to_owned() + &"\u{1}".repeat(250);
    let procedure = "核对🎉\n".repeat(360);
    let saved = json!({"id":"check","when_to_use":trigger,"procedure":procedure});
    let skills = Arc::new(Skills::open(Arc::new(Notebook(Mutex::new(Some(
        json!({"check":saved}).to_string().into_bytes(),
    ))))));
    let mut cursor = 0;
    let mut result = String::new();
    loop {
        let (agent, m) = live(vec![
            tool("read_skill", json!({"id":"check","cursor":cursor})),
            final_text(),
        ]);
        let agent = agent
            .with_skill_learning(skills.clone())
            .with_history_budget(8192)
            .unwrap();
        drive(&agent, false);
        let req = m.requests.lock().unwrap();
        let page = last_output(&req[1]);
        assert_eq!(page["id"], "check");
        assert_eq!(page["when_to_use"], trigger);
        assert!(page.to_string().len() <= 8192 / 3);
        result.push_str(page["procedure"].as_str().unwrap());
        let Some(next) = page["next_cursor"].as_u64() else {
            break;
        };
        assert!(next > cursor);
        cursor = next;
    }
    assert!(cursor > 0);
    assert_eq!(result, procedure);
}

#[test]
fn small_history_can_page_through_unicode_and_escaped_markdown() {
    static GUIDE: OnceLock<[(&str, &str); 1]> = OnceLock::new();
    static TEXT: OnceLock<String> = OnceLock::new();
    let text = TEXT.get_or_init(|| "# 示例\n".to_owned() + &"中文🎉\n\t\u{1}\\\"".repeat(2600));
    let guide = GUIDE.get_or_init(|| [("test", text.as_str())]);
    let mut cursor = 0;
    let mut result = String::new();
    loop {
        let (agent, m) = live(vec![
            tool("read_skill", json!({"id":"developer:test","cursor":cursor})),
            final_text(),
        ]);
        let agent = agent
            .with_application_skills(ApplicationSkills {
                developer: guide,
                ..Default::default()
            })
            .with_history_budget(8192)
            .unwrap();
        let events = drive(&agent, false);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::ContextCompacted { .. }))
        );
        let req = m.requests.lock().unwrap();
        let page = last_output(&req[1]);
        result.push_str(page["markdown"].as_str().unwrap());
        assert!(page.to_string().len() < 8192);
        let Some(next) = page["next_cursor"].as_u64() else {
            break;
        };
        assert!(next > cursor);
        cursor = next;
    }
    assert_eq!(text, &result);
}

#[test]
fn learned_skills_stay_visible_when_developer_guides_fill_index_and_support_prefix() {
    static GUIDES: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    let guides = GUIDES.get_or_init(|| {
        (0..40)
            .map(|i| {
                let id: &'static str = Box::leak(format!("guide-{i:02}").into_boxed_str());
                let body: &'static str = Box::leak(
                    format!("---\ndescription: Detailed developer guide number {i:02} for catalog workflows and diagnostics.\n---\n# Guide {i:02}\nBody")
                        .into_boxed_str(),
                );
                (id, body)
            })
            .collect()
    });
    let remembered = json!({
        "id": "custom-flow",
        "when_to_use": "User-saved workflow that must remain visible",
        "procedure": "Read status before updating."
    });
    let skills = Arc::new(Skills::open(Arc::new(Notebook(Mutex::new(Some(
        json!({"custom-flow": remembered}).to_string().into_bytes(),
    ))))));
    let (agent, m) = live(vec![
        tool("read_skill", json!({"id": "learned:custom-flow"})),
        final_text(),
    ]);
    let agent = agent
        .with_application_skills(ApplicationSkills {
            developer: guides.as_slice(),
            ..Default::default()
        })
        .with_skills(skills);
    let events = drive(&agent, false);
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    let req = m.requests.lock().unwrap();
    // Learned skill must not leak into system prompt, yet must appear in Saved procedures.
    let system = req[0]["messages"][0]["content"].as_str().unwrap();
    assert!(!system.contains("User-saved workflow"));
    let saved_msg = req[0]["messages"][1]["content"].as_str().unwrap();
    assert!(saved_msg.contains("Saved procedures (read_skill)"));
    assert!(saved_msg.contains("custom-flow"));
    assert_eq!(last_output(&req[1]), remembered);
}
