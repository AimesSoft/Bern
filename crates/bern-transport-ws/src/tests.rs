//! The server over real TCP connections: static files, host and origin
//! checks, and the WebSocket handshake.

use super::*;
use std::io::{Read, Write};

fn host() -> Host {
    struct Empty;
    impl bern_command::EngineProtocol for Empty {
        fn descriptor(&self) -> &'static bern_protocol::ProtocolDescriptor {
            static DESCRIPTOR: std::sync::OnceLock<bern_protocol::ProtocolDescriptor> =
                std::sync::OnceLock::new();
            DESCRIPTOR.get_or_init(|| bern_protocol::ProtocolDescriptor {
                modules: Vec::new(),
                events: Vec::new(),
                descriptor_version: bern_protocol::DESCRIPTOR_VERSION,
                namespace: "empty".into(),
                version: 1,
                types: Default::default(),
                state: vec![],
                commands: vec![],
            })
        }
        fn invoke(
            &mut self,
            _: &bern_protocol::Invocation,
        ) -> Result<bern_protocol::Value, bern_protocol::CommandError> {
            unreachable!()
        }
        fn snapshot(&self) -> Vec<bern_protocol::Value> {
            vec![]
        }
    }
    Host::start(Empty)
}

fn start() -> (Server, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "bern-ws-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("index.html"), "<!doctype html><p>page</p>").unwrap();
    std::fs::write(root.join("clip.mp4"), (0u8..=255).collect::<Vec<_>>()).unwrap();
    let server =
        Server::start(host(), Sessions::new(), MediaHub::new(&[]), root.clone(), 0).unwrap();
    (server, root)
}

fn request(server: &Server, head: &str) -> (String, Vec<u8>) {
    let mut stream = TcpStream::connect(server.address()).unwrap();
    stream.write_all(head.as_bytes()).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let split = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    (
        String::from_utf8_lossy(&response[..split]).into_owned(),
        response[split + 4..].to_vec(),
    )
}

#[test]
fn files_are_served_only_to_requests_naming_this_host() {
    let (server, root) = start();
    let port = server.address().port();
    let (head, body) = request(
        &server,
        &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
    );
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("text/html"));
    assert_eq!(body, b"<!doctype html><p>page</p>");
    // DNS rebinding: another name for this address is refused.
    let (head, _) = request(
        &server,
        &format!("GET / HTTP/1.1\r\nHost: evil.example:{port}\r\n\r\n"),
    );
    assert!(head.starts_with("HTTP/1.1 403"), "{head}");
    let (head, _) = request(
        &server,
        &format!("GET /../secret HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
    );
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");
    // Byte ranges, which video seeking uses.
    let (head, body) = request(
        &server,
        &format!("GET /clip.mp4 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nRange: bytes=10-19\r\n\r\n"),
    );
    assert!(head.starts_with("HTTP/1.1 206"), "{head}");
    assert!(head.contains("Content-Range: bytes 10-19/256"), "{head}");
    assert_eq!(body, (10u8..20).collect::<Vec<_>>());
    assert!(
        server
            .url()
            .starts_with(&format!("http://127.0.0.1:{port}/#token="))
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn only_the_served_page_may_open_the_channel() {
    let (server, root) = start();
    let port = server.address().port();
    let upgrade = |origin: &str| {
        format!(
            "GET /bern HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\nOrigin: {origin}\r\n\r\n"
        )
    };
    let (head, _) = request(&server, &upgrade("http://evil.example"));
    assert!(head.starts_with("HTTP/1.1 403"), "{head}");

    let mut stream = TcpStream::connect(server.address()).unwrap();
    stream
        .write_all(upgrade(&format!("http://127.0.0.1:{port}")).as_bytes())
        .unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        stream.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    assert!(
        head.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
        "{head}"
    );

    // A hello without the token closes the channel with an explanation.
    let hello = serde_json::json!({
        "type": "hello", "protocol_version": bern_protocol::PROTOCOL_VERSION, "entry": "webui"
    })
    .to_string();
    let mask = [1u8, 2, 3, 4];
    let mut frame = vec![0x81, 0x80 | 126];
    frame.extend_from_slice(&(hello.len() as u16).to_be_bytes());
    frame.extend_from_slice(&mask);
    frame.extend(hello.bytes().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    stream.write_all(&frame).unwrap();
    let mut header = [0u8; 2];
    stream.read_exact(&mut header).unwrap();
    assert_eq!(header[0], 0x81);
    let length = match header[1] {
        126 => {
            let mut bytes = [0u8; 2];
            stream.read_exact(&mut bytes).unwrap();
            u16::from_be_bytes(bytes) as usize
        }
        short => short as usize,
    };
    let mut payload = vec![0u8; length];
    stream.read_exact(&mut payload).unwrap();
    let reply: serde_json::Value = serde_json::from_slice(&payload).unwrap();
    assert_eq!(reply["error"]["code"], "unauthorized");
    let _ = std::fs::remove_dir_all(root);
}

struct Hello;

impl bern_command::web_ui::Routes for Hello {
    fn handle(
        &self,
        request: &bern_command::web_ui::Request,
        _host: &bern_command::Host,
    ) -> Option<bern_command::web_ui::Response> {
        (request.path == "/api/hello").then(|| bern_command::web_ui::Response {
            status: 200,
            headers: vec![("Content-Type".into(), "text/plain".into())],
            body: bern_command::web_ui::Body::Bytes(
                format!(
                    "{} {}",
                    request.param("name").unwrap_or_default(),
                    request.body.len()
                )
                .into_bytes(),
            ),
        })
    }
}

#[test]
fn an_open_server_takes_any_host_and_routes_answer_before_the_page() {
    let (first, root) = start();
    drop(first);
    let options = bern_command::web_ui::Options {
        port: 0,
        routes: Some(std::sync::Arc::new(Hello)),
    };
    let server = Server::start_open(
        host(),
        Sessions::new(),
        MediaHub::new(&[]),
        root.clone(),
        &options,
    )
    .unwrap();
    assert_eq!(
        server.url(),
        format!("http://127.0.0.1:{}/", server.address().port())
    );

    let (head, body) = request(
        &server,
        "POST /api/hello?name=a%20b HTTP/1.1\r\nHost: 192.168.1.5:1180\r\nContent-Length: 3\r\n\r\nabc",
    );
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(body, b"a b 3");

    let (head, _) = request(
        &server,
        "HEAD /api/hello?name=a HTTP/1.1\r\nHost: nas.local\r\n\r\n",
    );
    assert!(head.contains("Content-Length: 3"), "{head}");

    // What the routes leave is the page's, by whatever name it was reached.
    let (head, _) = request(&server, "GET / HTTP/1.1\r\nHost: nas.local:1180\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_page_reads_the_apps_own_files_and_no_others() {
    let env = Env::new(host(), Sessions::new(), MediaHub::new(&[]), None);
    assert_eq!(app_file("url=file%3A%2F%2F%2Fetc%2Fhosts", &env), None);
    assert_eq!(app_file("other=1", &env), None);
}

fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(byte as char),
            other => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "%{other:02X}");
            }
        }
    }
    out
}

fn path_to_raw_file_url(path: &std::path::Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if text.starts_with('/') {
        format!("file://{text}")
    } else {
        format!("file:///{text}")
    }
}

fn path_to_encoded_file_url(path: &std::path::Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::from("file://");
    if !text.starts_with('/') {
        encoded.push('/');
    }
    for (index, segment) in text.split('/').enumerate() {
        if index > 0 {
            encoded.push('/');
        }
        encoded.push_str(&encode_uri_component(segment));
    }
    encoded
}

fn asset_descriptor() -> &'static bern_protocol::ProtocolDescriptor {
    use bern_protocol::{
        CommandPolicy, CommandSpec, DESCRIPTOR_VERSION, ExternalNames, OperationKind, ParamSpec,
        ProtocolDescriptor, Scope, StateField, Type, TypeTable,
    };
    static DESCRIPTOR: std::sync::OnceLock<ProtocolDescriptor> = std::sync::OnceLock::new();
    DESCRIPTOR.get_or_init(|| {
        let spec = |name: &str| CommandSpec {
            id: format!("assets.{name}"),
            name: name.into(),
            doc: String::new(),
            kind: OperationKind::Command,
            scope: Scope::Engine,
            params: vec![ParamSpec {
                name: "url".into(),
                ty: Type::Text,
                doc: String::new(),
            }],
            result: Type::Text,
            errors: vec![],
            policy: CommandPolicy::default(),
            external: ExternalNames::derive("assets", name),
            reads: vec![],
            on: None,
        };
        ProtocolDescriptor {
            modules: Vec::new(),
            events: Vec::new(),
            descriptor_version: DESCRIPTOR_VERSION,
            namespace: "assets".into(),
            version: 1,
            types: TypeTable::default(),
            state: vec![StateField {
                name: "cover".into(),
                ty: Type::Optional {
                    inner: Box::new(Type::Text),
                },
                doc: String::new(),
                content: false,
                stream: false,
                keyed: None,
                per_session: false,
            }],
            commands: vec![spec("set_cover"), spec("return_url")],
        }
    })
}

struct AssetEngine {
    cover: Option<String>,
}

impl bern_command::EngineProtocol for AssetEngine {
    fn descriptor(&self) -> &'static bern_protocol::ProtocolDescriptor {
        asset_descriptor()
    }

    fn invoke(
        &mut self,
        invocation: &bern_protocol::Invocation,
    ) -> Result<bern_protocol::Value, bern_protocol::CommandError> {
        let bern_protocol::Value::Text(url) = &invocation.params[0] else {
            unreachable!()
        };
        match invocation.command {
            0 => {
                self.cover = Some(url.clone());
                // Return a neutral value so authorization comes from state updates/snapshots.
                Ok(bern_protocol::Value::Text("ok".into()))
            }
            1 => Ok(bern_protocol::Value::Text(url.clone())),
            _ => unreachable!(),
        }
    }

    fn snapshot(&self) -> Vec<bern_protocol::Value> {
        vec![bern_protocol::Value::Optional(
            self.cover
                .clone()
                .map(|url| Box::new(bern_protocol::Value::Text(url))),
        )]
    }
}

fn ws_connect(server: &Server) -> TcpStream {
    let port = server.address().port();
    let mut stream = TcpStream::connect(server.address()).unwrap();
    let upgrade = format!(
        "GET /bern HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\nOrigin: http://127.0.0.1:{port}\r\n\r\n"
    );
    stream.write_all(upgrade.as_bytes()).unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        stream.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    assert!(
        String::from_utf8_lossy(&head).starts_with("HTTP/1.1 101"),
        "expected websocket upgrade"
    );
    stream
}

fn ws_send_json(stream: &mut TcpStream, value: &serde_json::Value) {
    let text = value.to_string();
    let bytes = text.as_bytes();
    let mask = [0x11, 0x22, 0x33, 0x44];
    let mut frame = vec![0x81];
    match bytes.len() {
        0..=125 => frame.push(0x80 | bytes.len() as u8),
        126..=65535 => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
        }
        len => {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(bytes.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    stream.write_all(&frame).unwrap();
}

fn ws_read_json(stream: &mut TcpStream) -> serde_json::Value {
    let mut header = [0u8; 2];
    stream.read_exact(&mut header).unwrap();
    assert_eq!(header[0], 0x81);
    let length = match header[1] & 0x7f {
        126 => {
            let mut bytes = [0u8; 2];
            stream.read_exact(&mut bytes).unwrap();
            u16::from_be_bytes(bytes) as usize
        }
        127 => {
            let mut bytes = [0u8; 8];
            stream.read_exact(&mut bytes).unwrap();
            u64::from_be_bytes(bytes) as usize
        }
        short => short as usize,
    };
    let mut payload = vec![0u8; length];
    stream.read_exact(&mut payload).unwrap();
    serde_json::from_slice(&payload).unwrap()
}

fn ws_wait_for(
    stream: &mut TcpStream,
    matches: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    for _ in 0..16 {
        let message = ws_read_json(stream);
        if matches(&message) {
            return message;
        }
    }
    panic!("did not receive expected websocket message");
}

fn file_request(
    server: &Server,
    method: &str,
    file_url: &str,
    extra_headers: &str,
) -> (String, Vec<u8>) {
    let port = server.address().port();
    let encoded = encode_uri_component(file_url);
    request(
        server,
        &format!(
            "{method} /__bern/file?url={encoded} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{extra_headers}\r\n"
        ),
    )
}

#[test]
fn exposed_files_outside_app_storage_are_authorized_dynamically_by_engine_messages() {
    let temp = std::env::temp_dir().join(format!(
        "bern-ws-exposed-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&temp);
    let root = temp.join("web-root");
    let media_dir = temp.join("external-assets");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&media_dir).unwrap();
    std::fs::write(root.join("index.html"), "<!doctype html>").unwrap();

    let cover_jpg = media_dir.join("cover.jpg");
    let banner_webp = media_dir.join("banner.WEBP");
    let snapshot_gif = media_dir.join("snapshot.gif");
    let delayed_webp = media_dir.join("delayed.webp");
    let secret_file = media_dir.join("secret.txt");

    let jpg_bytes = b"\xff\xd8\xff\xe0fake-jpeg-data".to_vec();
    let webp_bytes = b"RIFF\x00\x00\x00\x00WEBPfake-webp".to_vec();
    let gif_bytes = b"GIF89afake-gif".to_vec();
    let delayed_bytes = b"RIFF\x00\x00\x00\x00WEBPdelayed".to_vec();

    std::fs::write(&cover_jpg, &jpg_bytes).unwrap();
    std::fs::write(&banner_webp, &webp_bytes).unwrap();
    std::fs::write(&snapshot_gif, &gif_bytes).unwrap();
    std::fs::write(&secret_file, b"top-secret").unwrap();

    let host = Host::start(AssetEngine { cover: None });
    let server = Server::start(host.clone(), Sessions::new(), MediaHub::new(&[]), root, 0).unwrap();
    let token = server.url().split_once("#token=").unwrap().1.to_string();

    let cover_url = path_to_raw_file_url(&cover_jpg);
    let banner_url = path_to_raw_file_url(&banner_webp);
    let snapshot_url = path_to_raw_file_url(&snapshot_gif);
    let delayed_url = path_to_raw_file_url(&delayed_webp);
    let secret_url = path_to_raw_file_url(&secret_file);
    let dir_url = path_to_raw_file_url(&media_dir);

    // Before the engine publishes any of these paths, every file outside app storage is 404.
    for url in [
        &cover_url,
        &banner_url,
        &snapshot_url,
        &secret_url,
        &dir_url,
    ] {
        let (head, _) = file_request(&server, "GET", url, "");
        assert!(
            head.starts_with("HTTP/1.1 404"),
            "expected 404 for {url}, got: {head}"
        );
    }

    // Open a WebSocket connection, handshake, and subscribe to engine state updates.
    let mut ws = ws_connect(&server);
    ws_send_json(
        &mut ws,
        &serde_json::json!({
            "type": "hello",
            "protocol_version": bern_protocol::PROTOCOL_VERSION,
            "entry": "webui",
            "token": token,
        }),
    );
    let welcome = ws_read_json(&mut ws);
    assert_eq!(welcome["type"], "welcome");
    let engine_id = welcome["engine_id"].as_str().unwrap().to_string();

    ws_send_json(
        &mut ws,
        &serde_json::json!({ "type": "subscribe", "request_id": "sub" }),
    );
    let _ = ws_wait_for(&mut ws, |m| {
        m["type"] == "state" && m["request_id"] == "sub"
    });

    // 1. Publish cover.jpg via state update event (`Update`).
    ws_send_json(
        &mut ws,
        &serde_json::json!({
            "type": "command",
            "request_id": "c1",
            "engine_id": engine_id,
            "command": "assets.set_cover",
            "params": { "url": cover_url },
        }),
    );
    let _ = ws_wait_for(&mut ws, |m| m["type"] == "update");

    let (head, body) = file_request(&server, "GET", &cover_url, "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Type: image/jpeg"), "{head}");
    assert_eq!(body, jpg_bytes);

    let (head, body) = file_request(&server, "GET", &cover_url, "Range: bytes=1-4\r\n");
    assert!(head.starts_with("HTTP/1.1 206"), "{head}");
    assert!(head.contains("Content-Type: image/jpeg"), "{head}");
    assert_eq!(body, jpg_bytes[1..=4]);

    let (head, body) = file_request(&server, "HEAD", &cover_url, "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Type: image/jpeg"), "{head}");
    assert!(body.is_empty());

    // Sibling file in the same directory that was never exposed stays 404.
    let (head, _) = file_request(&server, "GET", &secret_url, "");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");

    // 2. Publish banner.WEBP via command response (`Result`), checking case-insensitive MIME.
    ws_send_json(
        &mut ws,
        &serde_json::json!({
            "type": "command",
            "request_id": "c2",
            "engine_id": engine_id,
            "command": "assets.return_url",
            "params": { "url": banner_url },
        }),
    );
    let result = ws_wait_for(&mut ws, |m| {
        m["type"] == "result" && m["request_id"] == "c2"
    });
    assert_eq!(result["ok"], true);

    let (head, body) = file_request(&server, "GET", &banner_url, "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Type: image/webp"), "{head}");
    assert_eq!(body, webp_bytes);

    // 3. Publish snapshot.gif via `State` snapshot message on a fresh connection.
    host.dispatch(
        bern_protocol::Invocation {
            command: 0,
            params: vec![bern_protocol::Value::Text(snapshot_url.clone())],
        },
        bern_command::CallContext {
            entry: bern_command::Entry::Web,
            request_id: "bg".into(),
            session_id: None,
        },
        |_| {},
    );
    let mut ws2 = ws_connect(&server);
    ws_send_json(
        &mut ws2,
        &serde_json::json!({
            "type": "hello",
            "protocol_version": bern_protocol::PROTOCOL_VERSION,
            "entry": "webui",
            "token": token,
        }),
    );
    let _ = ws_read_json(&mut ws2);
    ws_send_json(
        &mut ws2,
        &serde_json::json!({ "type": "state", "request_id": "st" }),
    );
    let _ = ws_wait_for(&mut ws2, |m| {
        m["type"] == "state" && m["request_id"] == "st"
    });

    let (head, body) = file_request(&server, "GET", &snapshot_url, "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Type: image/gif"), "{head}");
    assert_eq!(body, gif_bytes);

    // 4. Delayed disk write: engine publishes a file:// URL before the file lands on disk.
    ws_send_json(
        &mut ws,
        &serde_json::json!({
            "type": "command",
            "request_id": "c3",
            "engine_id": engine_id,
            "command": "assets.set_cover",
            "params": { "url": delayed_url },
        }),
    );
    let _ = ws_wait_for(&mut ws, |m| m["type"] == "update");
    std::fs::write(&delayed_webp, &delayed_bytes).unwrap();

    let (head, body) = file_request(&server, "GET", &delayed_url, "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Type: image/webp"), "{head}");
    assert_eq!(body, delayed_bytes);

    // Directories are never served even if published, and sibling secrets stay 404.
    ws_send_json(
        &mut ws,
        &serde_json::json!({
            "type": "command",
            "request_id": "c4",
            "engine_id": engine_id,
            "command": "assets.return_url",
            "params": { "url": dir_url },
        }),
    );
    let _ = ws_wait_for(&mut ws, |m| {
        m["type"] == "result" && m["request_id"] == "c4"
    });
    let (head, _) = file_request(&server, "GET", &dir_url, "");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");
    let (head, _) = file_request(&server, "GET", &secret_url, "");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");

    drop(ws);
    drop(ws2);
    drop(server);
    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn exposed_file_paths_handle_spaces_unicode_percent_encoding_and_query_params() {
    let temp = std::env::temp_dir().join(format!(
        "bern-ws-unicode-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&temp);
    let root = temp.join("web-root");
    let nested = temp.join("Application Support").join("中文 封面+缓存");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(root.join("index.html"), "<!doctype html>").unwrap();

    let encoded_img = nested.join("专辑 封面+1.webp");
    let raw_img = nested.join("高清 封面+2.jpg");
    let secret_img = nested.join("未授权 秘密.txt");

    let webp_bytes = b"RIFF\x00\x00\x00\x00WEBPunicode".to_vec();
    let jpg_bytes = b"\xff\xd8\xff\xe0unicode-jpg".to_vec();
    std::fs::write(&encoded_img, &webp_bytes).unwrap();
    std::fs::write(&raw_img, &jpg_bytes).unwrap();
    std::fs::write(&secret_img, b"hidden").unwrap();

    let host = Host::start(AssetEngine { cover: None });
    let server = Server::start(host, Sessions::new(), MediaHub::new(&[]), root, 0).unwrap();
    let token = server.url().split_once("#token=").unwrap().1.to_string();

    let encoded_url = path_to_encoded_file_url(&encoded_img);
    assert!(
        encoded_url.contains("Application%20Support"),
        "{encoded_url}"
    );
    let raw_url_with_query = format!("{}?v=42", path_to_raw_file_url(&raw_img));
    let secret_url = path_to_encoded_file_url(&secret_img);

    let mut ws = ws_connect(&server);
    ws_send_json(
        &mut ws,
        &serde_json::json!({
            "type": "hello",
            "protocol_version": bern_protocol::PROTOCOL_VERSION,
            "entry": "webui",
            "token": token,
        }),
    );
    let welcome = ws_read_json(&mut ws);
    let engine_id = welcome["engine_id"].as_str().unwrap().to_string();

    ws_send_json(
        &mut ws,
        &serde_json::json!({
            "type": "command",
            "request_id": "u1",
            "engine_id": engine_id,
            "command": "assets.return_url",
            "params": { "url": encoded_url },
        }),
    );
    let _ = ws_wait_for(&mut ws, |m| {
        m["type"] == "result" && m["request_id"] == "u1"
    });

    ws_send_json(
        &mut ws,
        &serde_json::json!({
            "type": "command",
            "request_id": "u2",
            "engine_id": engine_id,
            "command": "assets.return_url",
            "params": { "url": raw_url_with_query },
        }),
    );
    let _ = ws_wait_for(&mut ws, |m| {
        m["type"] == "result" && m["request_id"] == "u2"
    });

    let (head, body) = file_request(&server, "GET", &encoded_url, "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Type: image/webp"), "{head}");
    assert_eq!(body, webp_bytes);

    let (head, body) = file_request(&server, "GET", &raw_url_with_query, "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Type: image/jpeg"), "{head}");
    assert_eq!(body, jpg_bytes);

    let (head, _) = file_request(&server, "GET", &secret_url, "");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");

    drop(ws);
    drop(server);
    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn initial_snapshot_media_messages_and_url_cache_avoid_races_and_repeated_work() {
    let temp = std::env::temp_dir().join(format!(
        "bern-ws-initial-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).unwrap();

    let initial_cover = temp.join("initial.avif");
    let audio_track = temp.join("track.FLAC");
    let untouched = temp.join("untouched.png");
    std::fs::write(&initial_cover, b"fake-avif").unwrap();
    std::fs::write(&audio_track, b"fLaC0123456789").unwrap();
    std::fs::write(&untouched, b"secret-png").unwrap();

    let initial_url = path_to_raw_file_url(&initial_cover);
    let audio_url = path_to_raw_file_url(&audio_track);
    let dir_url = path_to_raw_file_url(&temp);

    let host = Host::start(AssetEngine {
        cover: Some(initial_url.clone()),
    });
    let env = Env::new(host, Sessions::new(), MediaHub::new(&[]), None);

    // Authorized immediately from the initial snapshot before any WebSocket connects.
    let initial_query = format!("url={}", encode_uri_component(&initial_url));
    assert_eq!(
        app_file(&initial_query, &env),
        Some(std::fs::canonicalize(&initial_cover).unwrap())
    );
    let untouched_query = format!(
        "url={}",
        encode_uri_component(&path_to_raw_file_url(&untouched))
    );
    assert_eq!(app_file(&untouched_query, &env), None);

    // Repeated updates with the same URL hit the seen_urls cache without growing it.
    let initial_cache_len = env.exposed_url_cache_len();
    for _ in 0..50 {
        let mut changes = serde_json::Map::new();
        changes.insert(
            "cover".into(),
            serde_json::Value::String(initial_url.clone()),
        );
        env.record_server_message(&ServerMessage::Update {
            revision: "1".into(),
            changes,
        });
    }
    assert_eq!(env.exposed_url_cache_len(), initial_cache_len);

    // MediaRequest load URLs are also authorized, while directories stay rejected.
    env.record_server_message(&ServerMessage::MediaRequest(
        bern_adapter_json::MediaRequestMessage::from_request(&bern_media::ExecRequest {
            request: 1,
            player: "main".into(),
            source_version: 1,
            op: bern_media::ExecOp::Load {
                url: audio_url.clone(),
            },
        }),
    ));
    let audio_query = format!("url={}", encode_uri_component(&audio_url));
    assert_eq!(
        app_file(&audio_query, &env),
        Some(std::fs::canonicalize(&audio_track).unwrap())
    );

    env.record_server_message(&ServerMessage::Result {
        request_id: "d".into(),
        status: "completed".into(),
        revision: "2".into(),
        ok: true,
        result: Some(serde_json::Value::String(dir_url.clone())),
        error: None,
    });
    let dir_query = format!("url={}", encode_uri_component(&dir_url));
    assert_eq!(app_file(&dir_query, &env), None);

    let _ = std::fs::remove_dir_all(&temp);
}
