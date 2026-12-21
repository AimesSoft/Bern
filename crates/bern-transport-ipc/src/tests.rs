use super::*;
use bern_command::EngineProtocol;
use bern_protocol::{
    CommandPolicy, CommandSpec, DESCRIPTOR_VERSION, ExternalNames, OperationKind, ParamSpec,
    ProtocolDescriptor, Scope, StateField, Type, TypeTable, Value,
};
use bern_runtime::SessionHandler;
use serde_json::json;
use std::sync::OnceLock;

fn descriptor() -> &'static ProtocolDescriptor {
    static DESCRIPTOR: OnceLock<ProtocolDescriptor> = OnceLock::new();
    DESCRIPTOR.get_or_init(|| ProtocolDescriptor {
        modules: Vec::new(),
        events: Vec::new(),
        descriptor_version: DESCRIPTOR_VERSION,
        namespace: "counter".into(),
        version: 1,
        types: TypeTable::default(),
        state: vec![StateField {
            name: "value".into(),
            ty: Type::Int,
            doc: String::new(),
            content: false,
            stream: false,
            keyed: None,
            per_session: false,
        }],
        commands: vec![
            CommandSpec {
                id: "counter.add".into(),
                name: "add".into(),
                doc: String::new(),
                kind: OperationKind::Command,
                scope: Scope::Engine,
                params: vec![ParamSpec {
                    name: "amount".into(),
                    ty: Type::Int,
                    doc: String::new(),
                }],
                result: Type::Int,
                errors: vec![],
                policy: CommandPolicy::default(),
                external: ExternalNames::derive("counter", "add"),
                reads: vec![],
                on: None,
            },
            CommandSpec {
                id: "counter.double".into(),
                name: "double".into(),
                doc: "Twice the value, answered from another thread".into(),
                kind: OperationKind::Query,
                scope: Scope::Engine,
                params: vec![],
                result: Type::Int,
                errors: vec![],
                policy: CommandPolicy::default(),
                external: ExternalNames::derive("counter", "double"),
                reads: vec!["value".into()],
                on: None,
            },
        ],
    })
}

struct Counter(i64);

impl EngineProtocol for Counter {
    fn descriptor(&self) -> &'static ProtocolDescriptor {
        descriptor()
    }
    fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
        let Value::Int(amount) = invocation.params[0] else {
            unreachable!()
        };
        self.0 += amount;
        Ok(Value::Int(self.0))
    }
    fn query(&self, _: &Invocation, answer: bern_command::QueryAnswer) {
        let value = self.0;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            answer.send(Ok(Value::Int(value * 2)));
        });
    }
    fn snapshot(&self) -> Vec<Value> {
        vec![Value::Int(self.0)]
    }
}

struct FakeUi;

impl SessionHandler for FakeUi {
    fn session_id(&self) -> String {
        "ui-1".into()
    }
    fn windows(&self) -> Vec<String> {
        vec!["main#1".into()]
    }
    fn handle(&self, command: SessionCommand, params: Vec<Value>) -> Result<Value, CommandError> {
        match command {
            SessionCommand::WindowOpen => match &params[0] {
                Value::Text(kind) => Ok(Value::Text(format!("{kind}#1"))),
                _ => unreachable!(),
            },
            _ => Err(CommandError::new("target_not_found", "no such control")),
        }
    }
}

/// Performs every media request at once and reports the result, like a
/// media backend that loads instantly.
struct InstantMedia {
    hub: MediaHub,
}

impl bern_media::MediaExecutor for InstantMedia {
    fn execute(&self, request: bern_media::ExecRequest) {
        self.hub.complete(request.request, Ok(()));
        if let bern_media::ExecOp::Load { .. } = request.op {
            self.hub.observe(
                &request.player,
                request.source_version,
                bern_media::Observation {
                    phase: bern_media::Phase::Ready,
                    duration_ms: Some(8_000),
                    seekable: true,
                    ..bern_media::Observation::idle()
                },
            );
        }
    }
}

fn start_with_media(name: &str, media: MediaHub) -> (Server, String) {
    let bundle = format!("dev.bern.test.{name}.{}", std::process::id());
    let host = Host::start(Counter(0));
    let sessions = Sessions::new();
    sessions.register(Arc::new(FakeUi));
    (
        Server::start(host, sessions, media, &bundle).unwrap(),
        bundle,
    )
}

fn start(name: &str) -> (Server, String) {
    start_with_media(name, MediaHub::default())
}

#[test]
fn commands_state_and_updates_reach_the_shared_engine() {
    let (server, bundle) = start("commands");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(server.path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
    // The server lives until the end of the test.
    #[cfg(not(unix))]
    let _ = &server;
    let mut client =
        Client::connect(&bundle, None, "cli", Some(descriptor().fingerprint())).unwrap();
    assert_eq!(client.namespace, "counter");
    let engine = client.engine_id.clone();

    let mut watcher = Client::connect(&bundle, Some(&engine), "json", None).unwrap();
    let initial = watcher
        .request(|request_id| ClientMessage::Subscribe { request_id })
        .unwrap();
    assert!(matches!(initial, ServerMessage::State { .. }));

    let reply = client
        .request(|request_id| ClientMessage::Command {
            request_id,
            engine_id: engine.clone(),
            command: "counter.add".into(),
            params: json!({ "amount": 5 }).as_object().unwrap().clone(),
        })
        .unwrap();
    match reply {
        ServerMessage::Result {
            ok,
            result,
            revision,
            ..
        } => {
            assert!(ok);
            assert_eq!(result, Some(json!(5)));
            assert_eq!(revision, "1");
        }
        other => panic!("{other:?}"),
    }
    match watcher.read().unwrap() {
        ServerMessage::Update { revision, changes } => {
            assert_eq!(revision, "1");
            assert_eq!(changes["value"], json!(5));
        }
        other => panic!("{other:?}"),
    }
    let bad = client
        .request(|request_id| ClientMessage::Command {
            request_id,
            engine_id: engine.clone(),
            command: "counter.add".into(),
            params: json!({ "amount": "five" }).as_object().unwrap().clone(),
        })
        .unwrap();
    assert!(matches!(bad, ServerMessage::Result { ok: false, .. }));
    // A query from the same catalog, answered asynchronously by the engine.
    let reply = client
        .request(|request_id| ClientMessage::Command {
            request_id,
            engine_id: engine.clone(),
            command: "counter.double".into(),
            params: Default::default(),
        })
        .unwrap();
    match reply {
        ServerMessage::Result {
            ok, result, error, ..
        } => {
            assert!(ok, "{error:?}");
            assert_eq!(result, Some(json!(10)));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn session_commands_route_to_the_live_ui() {
    let (_server, bundle) = start("sessions");
    let mut client = Client::connect(&bundle, None, "cli", None).unwrap();
    let reply = client
        .request(|request_id| ClientMessage::SessionCommand {
            request_id,
            session_id: None,
            command: "window.open".into(),
            params: json!({ "kind": "settings" }).as_object().unwrap().clone(),
        })
        .unwrap();
    assert!(
        matches!(reply, ServerMessage::Result { ok: true, result: Some(ref r), .. } if *r == json!("settings#1"))
    );
    let reply = client
        .request(|request_id| ClientMessage::SessionCommand {
            request_id,
            session_id: Some("other".into()),
            command: "ui.activate".into(),
            params: json!({ "target": "x" }).as_object().unwrap().clone(),
        })
        .unwrap();
    match reply {
        ServerMessage::Result { ok, error, .. } => {
            assert!(!ok);
            assert_eq!(error.unwrap().code, "session_not_found");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn handshake_rejects_stale_catalogs_and_wrong_engines() {
    let (_server, bundle) = start("handshake");
    match Client::connect(&bundle, None, "cli", Some(1)) {
        Err(ConnectError::Rejected(error)) => assert_eq!(error.code, "catalog_mismatch"),
        Err(other) => panic!("{other}"),
        Ok(_) => panic!("stale catalog accepted"),
    }
    let mut client = Client::connect(&bundle, None, "cli", None).unwrap();
    let reply = client
        .request(|request_id| ClientMessage::Command {
            request_id,
            engine_id: "someone-else".into(),
            command: "counter.add".into(),
            params: Default::default(),
        })
        .unwrap();
    assert!(
        matches!(reply, ServerMessage::Error { ref error, .. } if error.code == "engine_mismatch")
    );
    assert!(matches!(
        Client::connect(&bundle, Some("missing"), "cli", None),
        Err(ConnectError::NotFound { .. })
    ));
}

#[test]
fn engines_are_picked_by_id_or_by_system() {
    let (server, bundle) = start("system");
    let name = server.path().file_name().unwrap().to_str().unwrap();
    assert!(name.ends_with(&format!(".{SYSTEM}.sock")), "{name}");
    let client = Client::connect(&bundle, Some(SYSTEM), "cli", None).unwrap();
    assert_eq!(
        discover(&bundle),
        vec![Engine {
            id: client.engine_id.clone(),
            system: Some(SYSTEM.into()),
            path: server.path().to_path_buf(),
        }]
    );

    let engine = |file: &str| Engine::from_path(PathBuf::from(file)).unwrap();
    let mac = engine("08e7915605c300.macos.sock");
    let phone = engine("1e9c3585fdcd00.ios.sock");
    let tablet = engine("9d2f5574963a00.ios.sock");
    let older = engine("5aa8ceb0000000.sock");
    let android = engine(ANDROID_FORWARD);
    assert_eq!(
        (android.id.as_str(), android.system.as_deref()),
        ("android", Some("android"))
    );
    assert_eq!(older.system, None);
    assert!(Engine::from_path(PathBuf::from("notes.txt")).is_none());

    let all = vec![
        mac.clone(),
        phone.clone(),
        tablet,
        older.clone(),
        android.clone(),
    ];
    let pick = |name| choose(all.clone(), name).map_err(|error| error.to_string());
    assert_eq!(pick(Some("macos")), Ok(mac));
    assert_eq!(pick(Some("1e9c3585fdcd00")), Ok(phone));
    assert_eq!(pick(Some("5aa8ceb0000000")), Ok(older));
    assert_eq!(pick(Some("android")), Ok(android));
    assert_eq!(
        pick(Some("ios")),
        Err("several engines are running (1e9c3585fdcd00 (ios), 9d2f5574963a00 (ios)); choose one with --engine and its id or system".into())
    );
    // What runs is listed, as an older build whose socket names no system.
    assert_eq!(
        pick(Some("linux")),
        Err("engine `linux` is not running; running: 08e7915605c300 (macos), 1e9c3585fdcd00 (ios), 9d2f5574963a00 (ios), 5aa8ceb0000000, android".into())
    );
    assert_eq!(
        choose(Vec::new(), Some("linux")).map_err(|error| error.to_string()),
        Err("engine `linux` is not running".into())
    );
    assert!(
        pick(None)
            .unwrap_err()
            .contains("08e7915605c300 (macos), 1e9c3585fdcd00 (ios)")
    );
}

#[test]
fn dropping_the_server_removes_the_socket() {
    let (server, bundle) = start("drop");
    let path = server.path().to_path_buf();
    assert!(path.exists());
    drop(server);
    assert!(!path.exists());
    assert!(matches!(
        Client::connect(&bundle, None, "cli", None),
        Err(ConnectError::NoEngine)
    ));
}

/// An engine that takes the connection but cannot answer, as an iOS app
/// suspended in the background, is reported instead of waited for.
#[test]
fn an_engine_that_does_not_answer_is_reported() {
    let dir = socket_dir(&format!("dev.bern.test.silent.{}", std::process::id()));
    platform::prepare_dir(&dir).unwrap();
    let path = dir.join("silent.sock");
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).unwrap();
    let started = std::time::Instant::now();
    let result = Client::connect_within(&path, "cli", None, Duration::from_millis(200));
    assert!(
        matches!(result, Err(ConnectError::NoAnswer)),
        "{:?}",
        result.err().map(|e| e.to_string())
    );
    assert!(started.elapsed() < Duration::from_secs(5));
    drop(listener);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn media_commands_reach_the_same_players() {
    let media = MediaHub::new(&["preview".to_string()]);
    media.attach_executor(
        Arc::new(InstantMedia { hub: media.clone() }),
        bern_media::MediaCapabilities {
            backend: "test".into(),
            backend_version: "1".into(),
            background_playback: true,
            multi_view: true,
        },
    );
    let (_server, bundle) = start_with_media("media", media.clone());
    let mut client = Client::connect(&bundle, None, "cli", None).unwrap();
    let engine = client.engine_id.clone();
    let mut watcher = Client::connect(&bundle, None, "json", None).unwrap();
    watcher
        .request(|request_id| ClientMessage::Subscribe { request_id })
        .unwrap();
    let command = |client: &mut Client, command: &str, params: serde_json::Value| {
        client
            .request(|request_id| ClientMessage::Command {
                request_id,
                engine_id: engine.clone(),
                command: command.into(),
                params: params.as_object().unwrap().clone(),
            })
            .unwrap()
    };
    let reply = command(
        &mut client,
        "media.open",
        json!({ "player_id": "preview", "source": { "url": "file:///clip.mp4" } }),
    );
    assert!(
        matches!(reply, ServerMessage::Result { ok: true, result: Some(ref r), .. } if *r == json!(1)),
        "{reply:?}"
    );
    // Subscribers see the merged state of the same player.
    let ready = loop {
        match watcher.read().unwrap() {
            ServerMessage::Media { players, .. } if players[0]["phase"] == json!("Ready") => {
                break players[0].clone();
            }
            _ => continue,
        }
    };
    assert_eq!(ready["source"]["url"], json!("file:///clip.mp4"));
    assert_eq!(ready["duration_ms"], json!(8000));
    let reply = command(
        &mut client,
        "media.state",
        json!({ "player_id": "preview" }),
    );
    assert!(
        matches!(reply, ServerMessage::Result { ok: true, result: Some(ref r), .. } if r["request"]["status"] == json!("Executed")),
        "{reply:?}"
    );
    let reply = command(
        &mut client,
        "media.seek",
        json!({ "player_id": "preview", "position_ms": 9000 }),
    );
    assert!(
        matches!(reply, ServerMessage::Result { ok: false, error: Some(ref e), .. } if e.code == "out_of_range"),
        "{reply:?}"
    );
    let reply = command(&mut client, "media.play", json!({ "player_id": "missing" }));
    assert!(
        matches!(reply, ServerMessage::Result { ok: false, error: Some(ref e), .. } if e.code == "player_not_found"),
        "{reply:?}"
    );
    let catalog = client
        .request(|request_id| ClientMessage::Catalog { request_id })
        .unwrap();
    assert!(matches!(
        catalog,
        ServerMessage::Catalog { ref media_commands, .. } if media_commands.iter().any(|spec| spec.id == "media.play")
    ));
}
