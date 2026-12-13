//! Cross-platform LAN peer agent interoperability.
//!
//! Peers communicate over HTTP/1.1 (`/bern/agent/v1/...`) authenticated with a
//! shared Bearer token, reusing `bern-agent`'s native/browser HTTP transports.
//! On non-WASM targets, this module also provides [`PeerServer`] and UDP LAN
//! discovery ([`PeerBeacon`] / [`discover_lan_peers`]).

use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fmt,
    sync::{Arc, RwLock},
};

/// Default TCP port for the LAN peer HTTP server.
pub const DEFAULT_PEER_PORT: u16 = 19840;

/// Default UDP port for LAN peer discovery beacons.
pub const DEFAULT_DISCOVERY_PORT: u16 = 32129;

/// Common URL path prefix for the LAN peer protocol.
pub const PEER_API_PREFIX: &str = "/bern/agent/v1";

fn default_true() -> bool {
    true
}

fn default_protocol_version() -> u32 {
    1
}

/// Configuration for one remote LAN peer assistant.
///
/// The `token` field is intentionally redacted in `Debug` output and omitted
/// from [`PeerInfo`] so credentials are never leaked to models or logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerConfig {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub token: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub allow_delegate: bool,
    #[serde(default = "default_true")]
    pub allow_cli: bool,
}

impl fmt::Debug for PeerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PeerConfig")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("base_url", &self.base_url)
            .field(
                "token",
                if self.token.is_empty() {
                    &""
                } else {
                    &"<redacted>"
                },
            )
            .field("enabled", &self.enabled)
            .field("allow_delegate", &self.allow_delegate)
            .field("allow_cli", &self.allow_cli)
            .finish()
    }
}

impl PeerConfig {
    /// Produce a safe, credential-free summary suitable for models and UI display.
    pub fn public_info(&self) -> PeerInfo {
        PeerInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            base_url: self.base_url.clone(),
            enabled: self.enabled,
            allow_delegate: self.allow_delegate,
            allow_cli: self.allow_cli,
            online: None,
            capabilities: Vec::new(),
            device_name: None,
        }
    }
}

/// Credential-free summary of a configured LAN peer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerInfo {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub enabled: bool,
    pub allow_delegate: bool,
    pub allow_cli: bool,
    #[serde(default)]
    pub online: Option<bool>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub device_name: Option<String>,
}

/// Thread-safe registry of configured LAN peers shared with an [`Agent`].
#[derive(Clone, Default)]
pub struct PeerRegistry {
    peers: Arc<RwLock<Vec<PeerConfig>>>,
}

impl fmt::Debug for PeerRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let peers = self.list();
        f.debug_struct("PeerRegistry")
            .field("peers", &peers)
            .finish()
    }
}

impl PeerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_peers(peers: Vec<PeerConfig>) -> Self {
        let registry = Self::new();
        for peer in peers {
            registry.upsert(peer);
        }
        registry
    }

    /// Insert a new peer or replace an existing peer with the same `id`.
    pub fn upsert(&self, peer: PeerConfig) {
        let mut guard = self.peers.write().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.iter_mut().find(|item| item.id == peer.id) {
            *existing = peer;
        } else {
            guard.push(peer);
        }
    }

    /// Remove a peer by `id`. Returns `true` if a peer was removed.
    pub fn remove(&self, id: &str) -> bool {
        let mut guard = self.peers.write().unwrap_or_else(|e| e.into_inner());
        let before = guard.len();
        guard.retain(|item| item.id != id);
        guard.len() != before
    }

    /// Return a snapshot of all configured peers (including disabled ones).
    pub fn list(&self) -> Vec<PeerConfig> {
        self.peers.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Return credential-free summaries of all configured peers.
    pub fn public_list(&self) -> Vec<PeerInfo> {
        self.peers
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(PeerConfig::public_info)
            .collect()
    }

    /// Look up an **enabled** peer by exact `id` or case-insensitive `name`.
    pub fn get(&self, id_or_name: &str) -> Option<PeerConfig> {
        let needle = id_or_name.trim();
        if needle.is_empty() {
            return None;
        }
        let guard = self.peers.read().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = guard.iter().find(|p| p.enabled && p.id == needle) {
            return Some(found.clone());
        }
        let lower = needle.to_lowercase();
        guard
            .iter()
            .find(|p| p.enabled && p.name.to_lowercase() == lower)
            .cloned()
    }

    /// Returns `true` if at least one enabled peer is registered.
    pub fn has_enabled(&self) -> bool {
        self.peers
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|p| p.enabled)
    }
}

/// Inbound authorization policy for a LAN peer server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeerAuthMode {
    /// Any request carrying the matching Bearer token is permitted (within server flags and `cli_policy`).
    #[default]
    TokenOnly,
    /// Valid Bearer token plus host-side interactive approval for inbound `ask` and mutating `cli` requests.
    TokenAndApproval,
    /// Valid Bearer token with read-only access only; write operations are rejected with HTTP 403.
    ReadOnly,
}

/// Configuration for hosting a LAN peer HTTP endpoint.
#[derive(Clone)]
pub struct PeerServerConfig {
    pub bind_addr: String,
    pub port: u16,
    pub device_name: String,
    pub auth_token: String,
    pub auth_mode: PeerAuthMode,
    pub allow_delegate: bool,
    pub allow_cli: bool,
    pub cli_policy: CliPolicy,
    pub max_sessions: usize,
}

impl Default for PeerServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "0.0.0.0".into(),
            port: DEFAULT_PEER_PORT,
            device_name: "Bern Device".into(),
            auth_token: generate_peer_token(),
            auth_mode: PeerAuthMode::TokenOnly,
            allow_delegate: true,
            allow_cli: true,
            cli_policy: CliPolicy::allow_all(),
            max_sessions: 16,
        }
    }
}

impl fmt::Debug for PeerServerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PeerServerConfig")
            .field("bind_addr", &self.bind_addr)
            .field("port", &self.port)
            .field("device_name", &self.device_name)
            .field(
                "auth_token",
                if self.auth_token.is_empty() {
                    &""
                } else {
                    &"<redacted>"
                },
            )
            .field("auth_mode", &self.auth_mode)
            .field("allow_delegate", &self.allow_delegate)
            .field("allow_cli", &self.allow_cli)
            .field("cli_policy", &self.cli_policy)
            .field("max_sessions", &self.max_sessions)
            .finish()
    }
}

/// Public device metadata returned by `GET /bern/agent/v1/info`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerDeviceInfo {
    pub peer_id: String,
    pub device_name: String,
    #[serde(default = "default_protocol_version")]
    pub protocol_version: u32,
    #[serde(default)]
    pub auth_mode: PeerAuthMode,
    #[serde(default = "default_true")]
    pub allow_delegate: bool,
    #[serde(default = "default_true")]
    pub allow_cli: bool,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

/// Request body for `POST /bern/agent/v1/ask`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerAskRequest {
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

/// Response body for `POST /bern/agent/v1/ask`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerAskReply {
    pub ok: bool,
    #[serde(default)]
    pub reply: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub steps: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Error>,
}

/// Request body for `POST /bern/agent/v1/cli`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerCliRequest {
    pub target: String,
    #[serde(default)]
    pub params: serde_json::Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

/// Response body for `POST /bern/agent/v1/cli`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerCliReply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Error>,
}

/// Response body for `GET /bern/agent/v1/catalog`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerCatalogReply {
    pub ok: bool,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Error>,
}

/// One device discovered on the local network via UDP broadcast.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    pub peer_id: String,
    pub device_name: String,
    pub host: String,
    pub port: u16,
    pub base_url: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

/// Generate a 32-byte (64-hex-character) random bearer token for LAN peer auth.
pub fn generate_peer_token() -> String {
    let mut bytes = [0u8; 32];
    fill_random_bytes(&mut bytes);
    let mut out = String::with_capacity(64);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn fill_random_bytes(out: &mut [u8; 32]) {
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut file) = std::fs::File::open("/dev/urandom")
            && file.read_exact(out).is_ok()
        {
            return;
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(window) = web_sys::window()
            && let Ok(crypto) = window.crypto()
            && crypto.get_random_values_with_u8_array(out).is_ok()
        {
            return;
        }
    }
    // Cross-platform fallback seeded by OS CSPRNG via std::collections::hash_map::RandomState
    // mixed with monotonic counter and process metadata.
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);

    for i in 0..4 {
        let state = RandomState::new();
        let mut hasher = state.build_hasher();
        hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(dur) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
                hasher.write_u128(dur.as_nanos());
            }
            hasher.write_u32(std::process::id());
        }
        out[i * 8..(i + 1) * 8].copy_from_slice(&hasher.finish().to_le_bytes());
    }
}

fn peer_url(base_url: &str, suffix: &str) -> Result<String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if !crate::web::public_url(trimmed) {
        return Err(Error::new(
            "invalid_endpoint",
            "Peer base_url must be a valid HTTP or HTTPS URL without embedded credentials",
        ));
    }
    Ok(format!("{trimmed}{PEER_API_PREFIX}{suffix}"))
}

/// Probe a remote peer via `GET /bern/agent/v1/info`.
pub async fn probe_peer(peer: &PeerConfig, cancel: Cancel) -> Result<PeerDeviceInfo> {
    let url = peer_url(&peer.base_url, "/info")?;
    let value = crate::model::peer_json(url, &peer.token, None, cancel).await?;
    serde_json::from_value(value)
        .map_err(|_| Error::new("invalid_response", "Peer returned invalid device info"))
}

/// Delegate a prompt to a remote peer assistant via `POST /bern/agent/v1/ask`.
pub async fn ask_peer(
    peer: &PeerConfig,
    prompt: impl Into<String>,
    context: Option<String>,
    session_id: Option<String>,
    cancel: Cancel,
) -> Result<PeerAskReply> {
    if !peer.allow_delegate {
        return Err(Error::new(
            "permission_denied",
            "Delegation is disabled for this peer",
        ));
    }
    let prompt = prompt.into();
    if prompt.trim().is_empty() {
        return Err(Error::new("invalid_arguments", "Prompt must not be empty"));
    }
    let url = peer_url(&peer.base_url, "/ask")?;
    let body = serde_json::to_string(&PeerAskRequest {
        prompt,
        context,
        session_id,
    })
    .map_err(|_| Error::new("invalid_arguments", "Could not serialize peer ask request"))?;
    let value = crate::model::peer_json(url, &peer.token, Some(body), cancel).await?;
    serde_json::from_value(value)
        .map_err(|_| Error::new("invalid_response", "Peer returned invalid ask response"))
}

/// Execute a CLI command on a remote peer via `POST /bern/agent/v1/cli`.
pub async fn exec_peer_cli(
    peer: &PeerConfig,
    target: impl Into<String>,
    params: serde_json::Map<String, Value>,
    session: Option<String>,
    cancel: Cancel,
) -> Result<PeerCliReply> {
    if !peer.allow_cli {
        return Err(Error::new(
            "permission_denied",
            "Remote CLI execution is disabled for this peer",
        ));
    }
    let target = target.into();
    if target.trim().is_empty() {
        return Err(Error::new("invalid_arguments", "Target must not be empty"));
    }
    let url = peer_url(&peer.base_url, "/cli")?;
    let body = serde_json::to_string(&PeerCliRequest {
        target,
        params,
        session,
    })
    .map_err(|_| Error::new("invalid_arguments", "Could not serialize peer CLI request"))?;
    let value = crate::model::peer_json(url, &peer.token, Some(body), cancel).await?;
    serde_json::from_value(value)
        .map_err(|_| Error::new("invalid_response", "Peer returned invalid CLI response"))
}

/// Fetch a remote peer's capability and command summary via `GET /bern/agent/v1/catalog`.
pub async fn peer_catalog(peer: &PeerConfig, cancel: Cancel) -> Result<PeerCatalogReply> {
    let url = peer_url(&peer.base_url, "/catalog")?;
    let value = crate::model::peer_json(url, &peer.token, None, cancel).await?;
    serde_json::from_value(value)
        .map_err(|_| Error::new("invalid_response", "Peer returned invalid catalog response"))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn capabilities_for(config: &PeerServerConfig) -> Vec<String> {
    let mut caps = Vec::new();
    if config.allow_delegate {
        caps.push("delegate".into());
    }
    if config.allow_cli {
        caps.push("cli".into());
    }
    if config.auth_mode == PeerAuthMode::ReadOnly {
        caps.push("read_only".into());
    }
    caps
}

pub(crate) fn schemas(child: bool) -> Vec<Value> {
    let mut tools = vec![crate::run::schema(
        "list_remote_peers",
        "List configured LAN peer assistants on other devices without exposing credentials. Optionally set probe=true to check live online status and capabilities.",
        json!({
            "probe": {
                "type": "boolean",
                "description": "When true, probe enabled peers over the network to check online status and live capabilities."
            }
        }),
        &[],
    )];
    if !child {
        tools.push(crate::run::schema(
            "ask_remote_agent",
            "Delegate a task or question to an assistant on another LAN device and receive its reply and session_id for follow-up turns.",
            json!({
                "peer": {
                    "type": "string",
                    "description": "Target peer ID or name from list_remote_peers."
                },
                "prompt": {
                    "type": "string",
                    "description": "Task or question to send to the remote assistant."
                },
                "context": {
                    "type": "string",
                    "description": "Optional additional context for the remote assistant."
                },
                "session_id": {
                    "type": "string",
                    "description": "Optional remote session_id returned by a previous ask_remote_agent call to continue that conversation."
                }
            }),
            &["peer", "prompt"],
        ));
        tools.push(crate::run::schema(
            "exec_remote_cli",
            "Execute one permitted CLI command directly on a configured LAN peer device.",
            json!({
                "peer": {
                    "type": "string",
                    "description": "Target peer ID or name from list_remote_peers."
                },
                "target": {
                    "type": "string",
                    "description": "Canonical command target on the remote device."
                },
                "params": {
                    "type": "object",
                    "description": "Optional JSON object of command parameters."
                },
                "session": {
                    "type": "string",
                    "description": "Optional remote UI session ID."
                }
            }),
            &["peer", "target"],
        ));
    }
    tools
}

#[cfg(not(target_arch = "wasm32"))]
mod server;
#[cfg(not(target_arch = "wasm32"))]
pub use server::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_generation_and_redacted_debug() {
        let a = generate_peer_token();
        let b = generate_peer_token();
        assert_eq!(a.len(), 64);
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);

        let cfg = PeerConfig {
            id: "desk".into(),
            name: "Desk Machine".into(),
            base_url: "http://192.168.1.10:19840".into(),
            token: "super-secret-peer-token".into(),
            enabled: true,
            allow_delegate: true,
            allow_cli: true,
        };
        assert!(!format!("{cfg:?}").contains("super-secret-peer-token"));
        let info_json = serde_json::to_string(&cfg.public_info()).unwrap();
        assert!(!info_json.contains("super-secret-peer-token"));
    }

    #[test]
    fn registry_lookup_respects_enabled_and_case_insensitive_name() {
        let reg = PeerRegistry::new();
        reg.upsert(PeerConfig {
            id: "peer-1".into(),
            name: "Living Room".into(),
            base_url: "http://192.168.1.20:19840".into(),
            token: "tok-1".into(),
            enabled: true,
            allow_delegate: true,
            allow_cli: true,
        });
        reg.upsert(PeerConfig {
            id: "peer-2".into(),
            name: "Bedroom".into(),
            base_url: "http://192.168.1.21:19840".into(),
            token: "tok-2".into(),
            enabled: false,
            allow_delegate: true,
            allow_cli: true,
        });
        assert!(reg.has_enabled());
        assert_eq!(reg.get("peer-1").unwrap().id, "peer-1");
        assert_eq!(reg.get("living room").unwrap().id, "peer-1");
        assert!(reg.get("peer-2").is_none());
        assert!(reg.get("bedroom").is_none());
        assert_eq!(reg.public_list().len(), 2);
        assert!(reg.remove("peer-1"));
        assert!(!reg.has_enabled());
    }
}
