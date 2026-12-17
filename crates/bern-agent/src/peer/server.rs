//! Native LAN peer HTTP/1.1 server and UDP discovery beacon.

use super::*;
use bern_protocol::Cancellation;
use futures_channel::mpsc;
use futures_util::{
    StreamExt,
    future::{Either, select},
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io::{ErrorKind, Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        Mutex, RwLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_REQUEST_BYTES: usize = 512 * 1024;
const MAX_CONCURRENT_CONNECTIONS: usize = 32;
const DISCOVER_TYPE: &str = "bern_agent_discover";
const PEER_ANNOUNCE_TYPE: &str = "bern_agent_peer";

/// Inbound peer request presented to an [`InboundAuthorizer`] when
/// [`PeerAuthMode::TokenAndApproval`] is active.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InboundRequest {
    Ask {
        remote_addr: String,
        prompt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session_id: Option<String>,
    },
    Cli {
        remote_addr: String,
        target: String,
        params: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        read_only: bool,
    },
}

/// Host callback deciding whether an authenticated inbound peer request is allowed
/// when [`PeerAuthMode::TokenAndApproval`] is configured.
pub trait InboundAuthorizer: Send + Sync {
    fn authorize(&self, request: &InboundRequest) -> bool;
}

impl<F: Fn(&InboundRequest) -> bool + Send + Sync> InboundAuthorizer for F {
    fn authorize(&self, request: &InboundRequest) -> bool {
        self(request)
    }
}

/// Server-side target handling authenticated LAN peer requests.
pub trait PeerTarget: Send + Sync {
    /// Device metadata exposed on `/bern/agent/v1/info` and UDP discovery beacons.
    fn device_info(&self, config: &PeerServerConfig) -> PeerDeviceInfo {
        PeerDeviceInfo {
            peer_id: format!("peer-{}", &generate_peer_token()[..16]),
            device_name: config.device_name.clone(),
            protocol_version: 1,
            auth_mode: config.auth_mode,
            requires_token: config.requires_token(),
            allow_delegate: config.allow_delegate,
            allow_cli: config.allow_cli,
            capabilities: capabilities_for(config),
        }
    }

    /// Construct an [`Agent`] instance used to serve remote delegation or CLI calls.
    fn make_agent(&self) -> Result<Agent>;

    /// Produce a capability and command summary for `GET /bern/agent/v1/catalog`.
    fn catalog(&self, config: &PeerServerConfig) -> Result<PeerCatalogReply> {
        let agent = self.make_agent()?;
        let summary = if let Ok(Some(catalog)) = agent.cli_dispatcher().catalog() {
            let mut commands = Vec::new();
            for spec in &catalog.protocol.commands {
                let kind = if spec.is_query() {
                    CliTargetKind::EngineQuery
                } else {
                    CliTargetKind::EngineCommand
                };
                if config.auth_mode == PeerAuthMode::ReadOnly && !spec.is_query() {
                    continue;
                }
                if config.cli_policy.allows_target(&spec.id, kind)
                    && agent.cli_policy().allows_target(&spec.id, kind)
                {
                    commands.push(json!({
                        "target": spec.id,
                        "path": spec.external.cli.join(" "),
                        "description": spec.doc,
                        "read_only": spec.is_query(),
                    }));
                }
            }
            Some(json!({ "commands": commands }))
        } else {
            None
        };
        Ok(PeerCatalogReply {
            ok: true,
            device_name: config.device_name.clone(),
            capabilities: capabilities_for(config),
            catalog: summary,
            error: None,
        })
    }

    /// Execute one remote CLI command for `POST /bern/agent/v1/cli`.
    fn exec_cli(
        &self,
        req: PeerCliRequest,
        config: &PeerServerConfig,
        authorizer: Option<&Arc<dyn InboundAuthorizer>>,
        remote_addr: &str,
        cancel: Cancel,
    ) -> Task<'_, std::result::Result<PeerCliReply, (u16, Error)>> {
        let config = config.clone();
        let authorizer = authorizer.cloned();
        let remote_addr = remote_addr.to_owned();
        Box::pin(async move {
            let agent = self.make_agent().map_err(|e| (500, e))?;
            let mut call = agent
                .cli_dispatcher()
                .resolve(CliInput::Command {
                    target: req.target.clone(),
                    params: req.params.clone(),
                    session: req.session.clone(),
                })
                .map_err(|e| (400, e))?;
            call.label = config
                .cli_policy
                .label()
                .or_else(|| agent.cli_policy().label())
                .map(str::to_owned);
            config
                .cli_policy
                .check(&call)
                .map_err(|e| (403, Error::from(e)))?;
            agent
                .cli_policy()
                .check(&call)
                .map_err(|e| (403, Error::from(e)))?;
            let read_only = crate::run::is_read_only_call(&call);
            if config.auth_mode == PeerAuthMode::ReadOnly && !read_only {
                return Err((
                    403,
                    Error::new(
                        "permission_denied",
                        "Peer server is in read-only mode; write commands are rejected",
                    ),
                ));
            }
            if config.auth_mode == PeerAuthMode::TokenAndApproval && !read_only {
                let inbound = InboundRequest::Cli {
                    remote_addr,
                    target: call.target.clone(),
                    params: Value::Object(call.params.clone()),
                    session: call.session.clone(),
                    read_only,
                };
                let allowed = authorizer
                    .as_ref()
                    .is_some_and(|auth| auth.authorize(&inbound));
                if !allowed {
                    return Err((
                        403,
                        Error::new("permission_denied", "Host denied inbound CLI command"),
                    ));
                }
            }
            cancel.check().map_err(|e| (408, e))?;
            let result = agent
                .cli_dispatcher()
                .execute(
                    call,
                    Arc::new(config.cli_policy.static_rules()),
                    cancel.cancellation(),
                )
                .await;
            cancel.check().map_err(|e| (408, e))?;
            match result {
                Ok(value) => Ok(PeerCliReply {
                    ok: true,
                    value: Some(value),
                    error: None,
                }),
                Err(error) => Ok(PeerCliReply {
                    ok: false,
                    value: None,
                    error: Some(error),
                }),
            }
        })
    }

    /// Delegate a conversational task to the local [`Agent`] for `POST /bern/agent/v1/ask`.
    fn ask(
        &self,
        req: PeerAskRequest,
        session: Session,
        session_id: String,
        config: &PeerServerConfig,
        cancel: Cancel,
    ) -> Task<'_, Result<PeerAskReply>> {
        let config = config.clone();
        Box::pin(async move {
            let base_agent = self.make_agent()?;
            let agent = scope_agent_for_peer(base_agent, &config);
            let context = match (config.auth_mode, req.context.as_deref()) {
                (PeerAuthMode::ReadOnly, Some(ctx)) if !ctx.trim().is_empty() => format!(
                    "[Remote peer policy: read-only mode. Only read-only queries are permitted.]\n{ctx}"
                ),
                (PeerAuthMode::ReadOnly, _) => {
                    "[Remote peer policy: read-only mode. Only read-only queries are permitted.]"
                        .into()
                }
                (_, Some(ctx)) => ctx.to_owned(),
                (_, None) => String::new(),
            };
            let (tx, mut rx) = mpsc::unbounded();
            let handle = agent.start_in_with_context(session, req.prompt, &context, move |event| {
                let _ = tx.unbounded_send(event);
            });
            struct CancelOnDrop(Option<RunHandle>);
            impl Drop for CancelOnDrop {
                fn drop(&mut self) {
                    if let Some(handle) = self.0.take() {
                        handle.cancel();
                    }
                }
            }
            let mut guard = CancelOnDrop(Some(handle.clone()));
            let mut steps = 0u16;
            let cancel_signal = cancel.signal();
            loop {
                match select(rx.next(), cancel_signal.clone()).await {
                    Either::Left((Some(event), _)) => match event {
                        Event::Thinking { step } => steps = steps.max(step),
                        Event::AwaitingApproval { id, .. } => {
                            let allow = config.auth_mode != PeerAuthMode::ReadOnly;
                            let _ = handle.respond(id, allow);
                        }
                        Event::Completed { text } => {
                            let _ = guard.0.take();
                            return Ok(PeerAskReply {
                                ok: true,
                                reply: text,
                                session_id,
                                steps,
                                error: None,
                            });
                        }
                        Event::Failed { error } => {
                            let _ = guard.0.take();
                            return Ok(PeerAskReply {
                                ok: false,
                                reply: String::new(),
                                session_id,
                                steps,
                                error: Some(error),
                            });
                        }
                        Event::Cancelled => {
                            let _ = guard.0.take();
                            return Ok(PeerAskReply {
                                ok: false,
                                reply: String::new(),
                                session_id,
                                steps,
                                error: Some(Error::new("cancelled", "Remote run cancelled")),
                            });
                        }
                        _ => {}
                    },
                    Either::Left((None, _)) => {
                        return Ok(PeerAskReply {
                            ok: false,
                            reply: String::new(),
                            session_id,
                            steps,
                            error: Some(Error::new(
                                "peer_error",
                                "Remote assistant stopped before completing",
                            )),
                        });
                    }
                    Either::Right((_, _)) => {
                        handle.cancel();
                        return Err(Error::new("cancelled", "Remote peer request cancelled"));
                    }
                }
            }
        })
    }
}

/// Default [`PeerTarget`] implementation backed by an [`Agent`] factory closure.
pub struct AgentPeerTarget {
    peer_id: String,
    factory: Arc<dyn Fn() -> Result<Agent> + Send + Sync>,
}

impl AgentPeerTarget {
    pub fn new(factory: impl Fn() -> Result<Agent> + Send + Sync + 'static) -> Self {
        Self {
            peer_id: format!("peer-{}", &generate_peer_token()[..16]),
            factory: Arc::new(factory),
        }
    }

    /// Convenience constructor wrapping a cloneable [`Agent`].
    pub fn from_agent(agent: Agent) -> Self {
        Self::new(move || Ok(agent.clone()))
    }

    /// Assign a stable peer identifier advertised on `/info` and UDP beacons.
    pub fn with_peer_id(mut self, peer_id: impl Into<String>) -> Self {
        let id = peer_id.into();
        if !id.trim().is_empty() {
            self.peer_id = id;
        }
        self
    }
}

impl PeerTarget for AgentPeerTarget {
    fn device_info(&self, config: &PeerServerConfig) -> PeerDeviceInfo {
        PeerDeviceInfo {
            peer_id: self.peer_id.clone(),
            device_name: config.device_name.clone(),
            protocol_version: 1,
            auth_mode: config.auth_mode,
            requires_token: config.requires_token(),
            allow_delegate: config.allow_delegate,
            allow_cli: config.allow_cli,
            capabilities: capabilities_for(config),
        }
    }

    fn make_agent(&self) -> Result<Agent> {
        (self.factory)()
    }
}

struct PolicyGuardedDispatcher {
    inner: Arc<dyn CommandDispatcher>,
    server_policy: Arc<CliPolicy>,
}

impl CommandDispatcher for PolicyGuardedDispatcher {
    fn catalog(&self) -> Result<Option<AgentCatalog>> {
        self.inner.catalog()
    }

    fn resolve(&self, input: CliInput) -> Result<CliCall> {
        self.inner.resolve(input)
    }

    fn execute(
        &self,
        call: CliCall,
        policy: Arc<CliPolicy>,
        cancel: Cancellation,
    ) -> Task<'_, Result<Value>> {
        let server_policy = self.server_policy.clone();
        Box::pin(async move {
            server_policy.check(&call)?;
            self.inner.execute(call, policy, cancel).await
        })
    }
}

struct ReadOnlyAuthorizer {
    inner: Option<Arc<dyn Authorizer>>,
}

impl Authorizer for ReadOnlyAuthorizer {
    fn decide(&self, action: &Action) -> Decision {
        let read_only = match action {
            Action::Command { read_only, .. } => *read_only,
            Action::RemotePeer { read_only, .. } => *read_only,
            _ => false,
        };
        if !read_only {
            return Decision::Deny;
        }
        match &self.inner {
            Some(auth) => auth.decide(action),
            None => Decision::Allow,
        }
    }
}

fn scope_agent_for_peer(agent: Agent, config: &PeerServerConfig) -> Agent {
    let wrapped_cli = Arc::new(PolicyGuardedDispatcher {
        inner: agent.cli_dispatcher().clone(),
        server_policy: Arc::new(config.cli_policy.clone()),
    });
    let mut scoped = agent.with_scoped_cli(wrapped_cli);
    if config.auth_mode == PeerAuthMode::ReadOnly {
        let prev = scoped.authorizer().cloned();
        scoped = scoped.with_authorizer(ReadOnlyAuthorizer { inner: prev });
    }
    scoped
}

struct SessionCache {
    entries: VecDeque<(String, Session)>,
}

impl SessionCache {
    fn new() -> Self {
        Self {
            entries: VecDeque::new(),
        }
    }

    fn get_or_create(&mut self, requested: Option<&str>, max_sessions: usize) -> (String, Session) {
        let cap = max_sessions.max(1);
        if let Some(id) = requested.map(str::trim).filter(|s| !s.is_empty())
            && let Some(pos) = self.entries.iter().position(|(key, _)| key == id)
            && let Some(entry) = self.entries.remove(pos)
        {
            let cloned = entry.clone();
            self.entries.push_back(entry);
            return cloned;
        }
        let id = format!("peer-sess-{}", &generate_peer_token()[..24]);
        let session = Session::default();
        while self.entries.len() >= cap {
            self.entries.pop_front();
        }
        self.entries.push_back((id.clone(), session.clone()));
        (id, session)
    }

    fn trim(&mut self, max_sessions: usize) {
        let cap = max_sessions.max(1);
        while self.entries.len() > cap {
            self.entries.pop_front();
        }
    }
}

struct ServerState {
    config: RwLock<PeerServerConfig>,
    authorizer: RwLock<Option<Arc<dyn InboundAuthorizer>>>,
    target: Arc<dyn PeerTarget>,
    sessions: Mutex<SessionCache>,
    stop: AtomicBool,
    cancel: Cancel,
    in_flight: AtomicUsize,
}

impl ServerState {
    fn device_info(&self) -> PeerDeviceInfo {
        let cfg = self
            .config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        self.target.device_info(&cfg)
    }
}

/// Native HTTP/1.1 server exposing `/bern/agent/v1/...` over TCP.
pub struct PeerServer {
    addr: SocketAddr,
    state: Arc<ServerState>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl PeerServer {
    /// Start a LAN peer server without an interactive inbound approval callback.
    pub fn start(config: PeerServerConfig, target: Arc<dyn PeerTarget>) -> Result<Self> {
        Self::start_with_authorizer(config, target, None)
    }

    /// Start a LAN peer server with an optional [`InboundAuthorizer`] callback.
    pub fn start_with_authorizer(
        config: PeerServerConfig,
        target: Arc<dyn PeerTarget>,
        authorizer: Option<Arc<dyn InboundAuthorizer>>,
    ) -> Result<Self> {
        let bind_target = format!("{}:{}", config.bind_addr, config.port);
        let listener = TcpListener::bind(&bind_target).map_err(|e| {
            Error::new(
                "peer_bind_failed",
                format!("Failed to bind peer server on {bind_target}: {e}"),
            )
        })?;
        let addr = listener.local_addr().map_err(|e| {
            Error::new(
                "peer_bind_failed",
                format!("Could not read peer server address: {e}"),
            )
        })?;
        listener.set_nonblocking(true).map_err(|e| {
            Error::new(
                "peer_bind_failed",
                format!("Could not configure peer server listener: {e}"),
            )
        })?;

        let state = Arc::new(ServerState {
            config: RwLock::new(config),
            authorizer: RwLock::new(authorizer),
            target,
            sessions: Mutex::new(SessionCache::new()),
            stop: AtomicBool::new(false),
            cancel: Cancel::new(),
            in_flight: AtomicUsize::new(0),
        });
        let loop_state = state.clone();
        let worker = thread::Builder::new()
            .name("bern-peer-server".into())
            .spawn(move || accept_loop(listener, loop_state))
            .map_err(|e| {
                Error::new(
                    "peer_server_failed",
                    format!("Could not spawn peer server thread: {e}"),
                )
            })?;

        Ok(Self {
            addr,
            state,
            worker: Mutex::new(Some(worker)),
        })
    }

    /// The actual bound socket address (useful when `port == 0` in tests).
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Current live server configuration snapshot.
    pub fn config(&self) -> PeerServerConfig {
        self.state
            .config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Hot-update token, authorization mode, device name, flags, CLI policy, and session cap
    /// without restarting the listening socket.
    pub fn update_config(&self, config: PeerServerConfig) {
        let max_sessions = config.max_sessions;
        *self.state.config.write().unwrap_or_else(|e| e.into_inner()) = config;
        self.state
            .sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .trim(max_sessions);
    }

    /// Hot-update or clear the inbound authorization callback.
    pub fn set_authorizer(&self, authorizer: Option<Arc<dyn InboundAuthorizer>>) {
        *self
            .state
            .authorizer
            .write()
            .unwrap_or_else(|e| e.into_inner()) = authorizer;
    }

    /// Current public device info derived from the live configuration and target.
    pub fn device_info(&self) -> PeerDeviceInfo {
        self.state.device_info()
    }

    /// Stop accepting new connections, cancel in-flight requests, and join the accept loop cleanly.
    pub fn stop(&self) {
        self.state.stop.store(true, Ordering::SeqCst);
        self.state.cancel.cancel();
        if let Some(handle) = self.worker.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = handle.join();
        }
    }
}

impl Drop for PeerServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn accept_loop(listener: TcpListener, state: Arc<ServerState>) {
    while !state.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, remote)) => {
                if state.in_flight.fetch_add(1, Ordering::AcqRel) >= MAX_CONCURRENT_CONNECTIONS {
                    state.in_flight.fetch_sub(1, Ordering::AcqRel);
                    let mut stream = stream;
                    let _ = write_json_response(
                        &mut stream,
                        503,
                        "Service Unavailable",
                        &json!({"ok": false, "error": {"code": "server_busy", "message": "Too many concurrent peer requests"}}),
                    );
                    continue;
                }
                let conn_state = state.clone();
                let spawned =
                    thread::Builder::new()
                        .name("bern-peer-conn".into())
                        .spawn(move || {
                            struct Slot(Arc<ServerState>);
                            impl Drop for Slot {
                                fn drop(&mut self) {
                                    self.0.in_flight.fetch_sub(1, Ordering::AcqRel);
                                }
                            }
                            let _slot = Slot(conn_state.clone());
                            handle_connection(stream, remote, conn_state);
                        });
                if spawned.is_err() {
                    state.in_flight.fetch_sub(1, Ordering::AcqRel);
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                if state.stop.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
    }
}

struct ParsedRequest {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

enum ParseError {
    BadRequest(&'static str),
    PayloadTooLarge,
    Io,
}

fn read_http_request(stream: &mut TcpStream) -> std::result::Result<ParsedRequest, ParseError> {
    let mut raw = Vec::with_capacity(1024);
    let mut buf = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = find_header_end(&raw) {
            break pos;
        }
        if raw.len() > MAX_HEADER_BYTES {
            return Err(ParseError::PayloadTooLarge);
        }
        match stream.read(&mut buf) {
            Ok(0) => return Err(ParseError::Io),
            Ok(n) => {
                if raw.len() + n > MAX_REQUEST_BYTES {
                    return Err(ParseError::PayloadTooLarge);
                }
                raw.extend_from_slice(&buf[..n]);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return Err(ParseError::Io),
        }
    };

    let header_bytes = &raw[..header_end];
    if header_bytes.len() > MAX_HEADER_BYTES {
        return Err(ParseError::PayloadTooLarge);
    }
    let header_text = std::str::from_utf8(header_bytes)
        .map_err(|_| ParseError::BadRequest("Invalid UTF-8 headers"))?;
    let mut lines = header_text.split("\r\n");
    let request_line = lines
        .next()
        .ok_or(ParseError::BadRequest("Missing request line"))?;
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or(ParseError::BadRequest("Missing HTTP method"))?
        .to_ascii_uppercase();
    let raw_target = parts
        .next()
        .ok_or(ParseError::BadRequest("Missing request target"))?;
    let path = raw_target
        .split_once('?')
        .map_or(raw_target, |(p, _)| p)
        .to_owned();

    let mut headers = BTreeMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err(ParseError::BadRequest("Malformed header line"));
        };
        headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
    }

    let body_start = header_end + 4;
    let remaining_cap = MAX_REQUEST_BYTES.saturating_sub(body_start);
    let mut body = raw[body_start..].to_vec();

    if headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
    {
        let decoded = read_chunked_body(stream, body, remaining_cap)?;
        return Ok(ParsedRequest {
            method,
            path,
            headers,
            body: decoded,
        });
    }

    let content_length = match headers.get("content-length") {
        Some(raw_len) => raw_len
            .parse::<usize>()
            .map_err(|_| ParseError::BadRequest("Invalid Content-Length"))?,
        None => 0,
    };
    if content_length > remaining_cap {
        return Err(ParseError::PayloadTooLarge);
    }
    while body.len() < content_length {
        let want = (content_length - body.len()).min(buf.len());
        match stream.read(&mut buf[..want]) {
            Ok(0) => return Err(ParseError::BadRequest("Truncated request body")),
            Ok(n) => body.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return Err(ParseError::Io),
        }
    }
    body.truncate(content_length);

    Ok(ParsedRequest {
        method,
        path,
        headers,
        body,
    })
}

fn read_chunked_body(
    stream: &mut TcpStream,
    mut raw: Vec<u8>,
    max_body: usize,
) -> std::result::Result<Vec<u8>, ParseError> {
    let mut decoded = Vec::new();
    let mut cursor = 0usize;
    let mut buf = [0u8; 4096];

    loop {
        let line_end = loop {
            if let Some(rel) = find_crlf(&raw[cursor..]) {
                break cursor + rel;
            }
            if raw.len() > max_body + 1024 {
                return Err(ParseError::PayloadTooLarge);
            }
            match stream.read(&mut buf) {
                Ok(0) => return Err(ParseError::BadRequest("Truncated chunked body")),
                Ok(n) => raw.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return Err(ParseError::Io),
            }
        };
        let size_str = std::str::from_utf8(&raw[cursor..line_end])
            .map_err(|_| ParseError::BadRequest("Invalid chunk size"))?
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let chunk_len = usize::from_str_radix(size_str, 16)
            .map_err(|_| ParseError::BadRequest("Invalid hex chunk size"))?;
        cursor = line_end + 2;
        if chunk_len == 0 {
            break;
        }
        if decoded.len().saturating_add(chunk_len) > max_body {
            return Err(ParseError::PayloadTooLarge);
        }
        while raw.len() < cursor + chunk_len + 2 {
            match stream.read(&mut buf) {
                Ok(0) => return Err(ParseError::BadRequest("Truncated chunk payload")),
                Ok(n) => raw.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return Err(ParseError::Io),
            }
        }
        decoded.extend_from_slice(&raw[cursor..cursor + chunk_len]);
        if &raw[cursor + chunk_len..cursor + chunk_len + 2] != b"\r\n" {
            return Err(ParseError::BadRequest("Missing chunk CRLF terminator"));
        }
        cursor += chunk_len + 2;
    }

    Ok(decoded)
}

fn find_header_end(data: &[u8]) -> Option<usize> {
    data.windows(4).position(|w| w == b"\r\n\r\n")
}

fn find_crlf(data: &[u8]) -> Option<usize> {
    data.windows(2).position(|w| w == b"\r\n")
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let mut diff = a.len() ^ b.len();
    for i in 0..max_len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    std::hint::black_box(diff) == 0
}

fn verify_bearer(auth_header: Option<&str>, expected_token: &str) -> bool {
    let expected = expected_token.trim();
    if expected.is_empty() {
        return false;
    }
    let Some(raw) = auth_header else {
        return false;
    };
    let Some((scheme, token)) = raw.trim().split_once(' ') else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("bearer") {
        return false;
    }
    constant_time_eq(token.trim().as_bytes(), expected.as_bytes())
}

fn authorize_bearer(auth_header: Option<&str>, config: &PeerServerConfig) -> bool {
    match config.auth_mode {
        PeerAuthMode::Open => true,
        PeerAuthMode::TokenOnly => verify_bearer(auth_header, &config.auth_token),
        PeerAuthMode::TokenAndApproval | PeerAuthMode::ReadOnly => {
            if config.auth_token.trim().is_empty() {
                true
            } else {
                verify_bearer(auth_header, &config.auth_token)
            }
        }
    }
}

fn write_json_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    body: &Value,
) -> std::io::Result<()> {
    let payload = body.to_string();
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(payload.as_bytes())?;
    stream.flush()
}

fn status_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        413 => "Payload Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

fn error_body(code: &str, message: impl Into<String>) -> Value {
    json!({
        "ok": false,
        "error": Error::new(code, message),
    })
}

fn handle_connection(mut stream: TcpStream, remote: SocketAddr, state: Arc<ServerState>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let request = match read_http_request(&mut stream) {
        Ok(req) => req,
        Err(ParseError::BadRequest(msg)) => {
            let _ = write_json_response(
                &mut stream,
                400,
                status_reason(400),
                &error_body("invalid_arguments", msg),
            );
            return;
        }
        Err(ParseError::PayloadTooLarge) => {
            let _ = write_json_response(
                &mut stream,
                413,
                status_reason(413),
                &error_body("payload_too_large", "Request exceeds 512 KiB limit"),
            );
            return;
        }
        Err(ParseError::Io) => return,
    };

    let config = state
        .config
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let auth_header = request.headers.get("authorization").map(String::as_str);
    if !authorize_bearer(auth_header, &config) {
        let _ = write_json_response(
            &mut stream,
            401,
            status_reason(401),
            &error_body("unauthorized", "Missing or invalid Bearer token"),
        );
        return;
    }

    let remote_addr = remote.to_string();
    let authorizer = state
        .authorizer
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    let (status, body) = match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/bern/agent/v1/info") => (200, json!(state.target.device_info(&config))),
        ("GET", "/bern/agent/v1/catalog") => match state.target.catalog(&config) {
            Ok(reply) => (200, json!(reply)),
            Err(err) => (500, json!({"ok": false, "error": err})),
        },
        ("POST", "/bern/agent/v1/ask") => handle_ask(
            &request.body,
            &remote_addr,
            &config,
            authorizer.as_ref(),
            &state,
        ),
        ("POST", "/bern/agent/v1/cli") => handle_cli(
            &request.body,
            &remote_addr,
            &config,
            authorizer.as_ref(),
            &state,
        ),
        (
            _,
            "/bern/agent/v1/info"
            | "/bern/agent/v1/catalog"
            | "/bern/agent/v1/ask"
            | "/bern/agent/v1/cli",
        ) => (
            405,
            error_body(
                "method_not_allowed",
                "HTTP method not allowed for this route",
            ),
        ),
        _ => (404, error_body("not_found", "Unknown peer API route")),
    };

    let _ = write_json_response(&mut stream, status, status_reason(status), &body);
}

fn handle_ask(
    body: &[u8],
    remote_addr: &str,
    config: &PeerServerConfig,
    authorizer: Option<&Arc<dyn InboundAuthorizer>>,
    state: &ServerState,
) -> (u16, Value) {
    if !config.allow_delegate {
        return (
            403,
            error_body("permission_denied", "Delegation is disabled on this peer"),
        );
    }
    let req: PeerAskRequest = match serde_json::from_slice(body) {
        Ok(req) => req,
        Err(_) => {
            return (
                400,
                error_body(
                    "invalid_arguments",
                    "Expected JSON {prompt, context?, session_id?}",
                ),
            );
        }
    };
    if req.prompt.trim().is_empty() || req.prompt.len() > 32 * 1024 {
        return (
            400,
            error_body(
                "invalid_arguments",
                "Prompt must be non-empty and within size limits",
            ),
        );
    }
    if config.auth_mode == PeerAuthMode::TokenAndApproval {
        let inbound = InboundRequest::Ask {
            remote_addr: remote_addr.to_owned(),
            prompt: req.prompt.clone(),
            session_id: req.session_id.clone(),
        };
        let allowed = authorizer.is_some_and(|auth| auth.authorize(&inbound));
        if !allowed {
            return (
                403,
                error_body(
                    "permission_denied",
                    "Host denied inbound delegation request",
                ),
            );
        }
    }
    let (session_id, session) = state
        .sessions
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_create(req.session_id.as_deref(), config.max_sessions);
    let cancel = state.cancel.clone();
    match futures_executor::block_on(state.target.ask(req, session, session_id, config, cancel)) {
        Ok(reply) => (200, json!(reply)),
        Err(err) => (500, json!({"ok": false, "error": err})),
    }
}

fn handle_cli(
    body: &[u8],
    remote_addr: &str,
    config: &PeerServerConfig,
    authorizer: Option<&Arc<dyn InboundAuthorizer>>,
    state: &ServerState,
) -> (u16, Value) {
    if !config.allow_cli {
        return (
            403,
            error_body("permission_denied", "Remote CLI is disabled on this peer"),
        );
    }
    let req: PeerCliRequest = match serde_json::from_slice(body) {
        Ok(req) => req,
        Err(_) => {
            return (
                400,
                error_body(
                    "invalid_arguments",
                    "Expected JSON {target, params?, session?}",
                ),
            );
        }
    };
    if req.target.trim().is_empty() || req.target.len() > 256 {
        return (
            400,
            error_body(
                "invalid_arguments",
                "Target must be non-empty and at most 256 bytes",
            ),
        );
    }
    let cancel = state.cancel.clone();
    match futures_executor::block_on(state.target.exec_cli(
        req,
        config,
        authorizer,
        remote_addr,
        cancel,
    )) {
        Ok(reply) => (200, json!(reply)),
        Err((status, err)) => (status, json!({"ok": false, "error": err})),
    }
}

/// UDP responder advertising this device on the LAN without exposing any auth token.
pub struct PeerBeacon {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl PeerBeacon {
    /// Start a UDP discovery responder on `discovery_port` advertising `service_port`.
    pub fn start(
        discovery_port: u16,
        service_port: u16,
        info: Arc<dyn Fn() -> PeerDeviceInfo + Send + Sync>,
    ) -> Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", discovery_port)).map_err(|e| {
            Error::new(
                "peer_beacon_failed",
                format!("Failed to bind UDP discovery beacon on port {discovery_port}: {e}"),
            )
        })?;
        let _ = socket.set_broadcast(true);
        socket
            .set_read_timeout(Some(Duration::from_millis(50)))
            .map_err(|e| {
                Error::new(
                    "peer_beacon_failed",
                    format!("Failed to configure UDP beacon timeout: {e}"),
                )
            })?;
        let addr = socket.local_addr().map_err(|e| {
            Error::new(
                "peer_beacon_failed",
                format!("Could not read UDP beacon address: {e}"),
            )
        })?;

        let stop = Arc::new(AtomicBool::new(false));
        let loop_stop = stop.clone();
        let worker = thread::Builder::new()
            .name("bern-peer-beacon".into())
            .spawn(move || {
                let mut buf = [0u8; 1024];
                while !loop_stop.load(Ordering::SeqCst) {
                    match socket.recv_from(&mut buf) {
                        Ok((len, sender)) => {
                            let Ok(packet) = serde_json::from_slice::<Value>(&buf[..len]) else {
                                continue;
                            };
                            if packet["type"].as_str() == Some(DISCOVER_TYPE)
                                && packet["v"].as_u64() == Some(1)
                            {
                                let device = info();
                                let reply = json!({
                                    "type": PEER_ANNOUNCE_TYPE,
                                    "v": 1,
                                    "peer_id": device.peer_id,
                                    "device_name": device.device_name,
                                    "port": service_port,
                                    "capabilities": device.capabilities,
                                    "auth_mode": device.auth_mode,
                                    "requires_token": device.requires_token,
                                });
                                let _ = socket.send_to(reply.to_string().as_bytes(), sender);
                            }
                        }
                        Err(e)
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                        Err(_) => {
                            if loop_stop.load(Ordering::SeqCst) {
                                break;
                            }
                            thread::sleep(Duration::from_millis(25));
                        }
                    }
                }
            })
            .map_err(|e| {
                Error::new(
                    "peer_beacon_failed",
                    format!("Could not spawn UDP beacon thread: {e}"),
                )
            })?;

        Ok(Self {
            addr,
            stop,
            worker: Mutex::new(Some(worker)),
        })
    }

    /// Start a UDP discovery beacon synchronized with a running [`PeerServer`].
    pub fn start_for_server(discovery_port: u16, server: &PeerServer) -> Result<Self> {
        let state = server.state.clone();
        let service_port = server.local_addr().port();
        Self::start(
            discovery_port,
            service_port,
            Arc::new(move || state.device_info()),
        )
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.worker.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = handle.join();
        }
    }
}

impl Drop for PeerBeacon {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Broadcast a LAN UDP discovery probe on [`DEFAULT_DISCOVERY_PORT`] and collect
/// unique responding peers within `timeout_ms`.
pub fn discover_lan_peers(timeout_ms: u64) -> Vec<DiscoveredPeer> {
    discover_lan_peers_on_port(DEFAULT_DISCOVERY_PORT, timeout_ms)
}

/// Broadcast a LAN UDP discovery probe on `discovery_port` and collect unique
/// responding peers within `timeout_ms`.
pub fn discover_lan_peers_on_port(discovery_port: u16, timeout_ms: u64) -> Vec<DiscoveredPeer> {
    let Ok(socket) = UdpSocket::bind(("0.0.0.0", 0)) else {
        return Vec::new();
    };
    let _ = socket.set_broadcast(true);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(40)));

    let probe = json!({
        "type": DISCOVER_TYPE,
        "v": 1,
    })
    .to_string();
    let payload = probe.as_bytes();
    let _ = socket.send_to(payload, ("255.255.255.255", discovery_port));
    let _ = socket.send_to(payload, ("127.0.0.1", discovery_port));

    let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(50, 15_000));
    let mut seen = BTreeSet::new();
    let mut peers = Vec::new();
    let mut buf = [0u8; 2048];

    while Instant::now() < deadline {
        match socket.recv_from(&mut buf) {
            Ok((len, sender)) => {
                let Ok(packet) = serde_json::from_slice::<Value>(&buf[..len]) else {
                    continue;
                };
                if packet["type"].as_str() != Some(PEER_ANNOUNCE_TYPE)
                    || packet["v"].as_u64() != Some(1)
                {
                    continue;
                }
                let Some(peer_id) = packet["peer_id"].as_str().filter(|s| !s.trim().is_empty())
                else {
                    continue;
                };
                let Some(device_name) = packet["device_name"].as_str() else {
                    continue;
                };
                let Some(port) = packet["port"].as_u64().and_then(|p| u16::try_from(p).ok()) else {
                    continue;
                };
                if port == 0 {
                    continue;
                }
                let host = sender.ip().to_string();
                let key = (peer_id.to_owned(), host.clone(), port);
                if !seen.insert(key) {
                    continue;
                }
                let base_url = match sender.ip() {
                    IpAddr::V4(ip) => format!("http://{ip}:{port}"),
                    IpAddr::V6(ip) => format!("http://[{ip}]:{port}"),
                };
                let capabilities = packet["capabilities"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect();
                let auth_mode = packet
                    .get("auth_mode")
                    .and_then(|v| serde_json::from_value::<PeerAuthMode>(v.clone()).ok())
                    .unwrap_or_default();
                let requires_token = packet
                    .get("requires_token")
                    .and_then(Value::as_bool)
                    .unwrap_or(auth_mode != PeerAuthMode::Open);
                peers.push(DiscoveredPeer {
                    peer_id: peer_id.to_owned(),
                    device_name: device_name.to_owned(),
                    host,
                    port,
                    base_url,
                    capabilities,
                    auth_mode,
                    requires_token,
                });
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
    }

    peers
}
