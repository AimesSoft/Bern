//! Cross-platform LAN peer agent interoperability.
//!
//! Peers communicate over HTTP/1.1 (`/bern/agent/v1/...`), supporting direct
//! token-free LAN access ([`PeerAuthMode::Open`]) as well as shared Bearer
//! token authentication, reusing `bern-agent`'s native/browser HTTP transports.
//! On non-WASM targets, this module also provides [`PeerServer`] and UDP LAN
//! discovery ([`PeerBeacon`] / [`discover_lan_peers`]).

use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fmt,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicU16, Ordering},
    },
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
            source: "manual".into(),
            requires_token: false,
        }
    }
}

/// Credential-free summary of a configured or discovered LAN peer.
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
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub requires_token: bool,
}

#[derive(Clone, Debug)]
struct DiscoveredEntry {
    config: PeerConfig,
    requires_token: bool,
    capabilities: Vec<String>,
    is_loopback: bool,
}

fn normalize_base_url(url: &str) -> String {
    url.trim().trim_end_matches('/').to_ascii_lowercase()
}

fn is_loopback_host(host: &str) -> bool {
    let trimmed = host.trim();
    trimmed == "127.0.0.1"
        || trimmed == "::1"
        || trimmed.eq_ignore_ascii_case("localhost")
        || trimmed.starts_with("127.")
}

/// Thread-safe registry of configured and auto-discovered LAN peers shared with an [`Agent`].
#[derive(Clone)]
pub struct PeerRegistry {
    peers: Arc<RwLock<Vec<PeerConfig>>>,
    discovered: Arc<RwLock<Vec<DiscoveredEntry>>>,
    auto_discover: Arc<AtomicBool>,
    local_peer_id: Arc<RwLock<String>>,
    discovery_port: Arc<AtomicU16>,
}

impl Default for PeerRegistry {
    fn default() -> Self {
        Self {
            peers: Arc::new(RwLock::new(Vec::new())),
            discovered: Arc::new(RwLock::new(Vec::new())),
            auto_discover: Arc::new(AtomicBool::new(false)),
            local_peer_id: Arc::new(RwLock::new(String::new())),
            discovery_port: Arc::new(AtomicU16::new(DEFAULT_DISCOVERY_PORT)),
        }
    }
}

impl fmt::Debug for PeerRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let peers = self.list();
        let discovered_count = self
            .discovered
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .len();
        f.debug_struct("PeerRegistry")
            .field("peers", &peers)
            .field("discovered_count", &discovered_count)
            .field("auto_discover", &self.auto_discover_enabled())
            .field("discovery_port", &self.discovery_port())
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

    /// Enable or disable automatic LAN peer discovery for this registry.
    pub fn set_auto_discover(&self, enabled: bool) {
        self.auto_discover.store(enabled, Ordering::Relaxed);
    }

    /// Returns `true` when automatic LAN peer discovery is enabled.
    pub fn auto_discover_enabled(&self) -> bool {
        self.auto_discover.load(Ordering::Relaxed)
    }

    /// Record the local node's `peer_id` so auto-discovery filters out self-announcements.
    pub fn set_local_peer_id(&self, peer_id: impl Into<String>) {
        *self
            .local_peer_id
            .write()
            .unwrap_or_else(|e| e.into_inner()) = peer_id.into().trim().to_owned();
    }

    /// Return the configured local `peer_id` filtered out during discovery.
    pub fn local_peer_id(&self) -> String {
        self.local_peer_id
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Override the UDP discovery port used by automatic LAN discovery.
    pub fn set_discovery_port(&self, port: u16) {
        self.discovery_port.store(port, Ordering::Relaxed);
    }

    /// Return the UDP discovery port used by automatic LAN discovery.
    pub fn discovery_port(&self) -> u16 {
        self.discovery_port.load(Ordering::Relaxed)
    }

    /// Replace the cached list of auto-discovered LAN peers, filtering out `local_peer_id`.
    pub fn sync_discovered(&self, items: Vec<DiscoveredPeer>) {
        let local_id = self.local_peer_id();
        let mut next: Vec<DiscoveredEntry> = Vec::new();
        for item in items {
            let id = item.peer_id.trim();
            if id.is_empty() || (!local_id.is_empty() && id == local_id) {
                continue;
            }
            let base_url = item.base_url.trim().trim_end_matches('/').to_owned();
            if base_url.is_empty() {
                continue;
            }
            let norm_url = normalize_base_url(&base_url);
            let name = {
                let trimmed = item.device_name.trim();
                if trimmed.is_empty() {
                    id.to_owned()
                } else {
                    trimmed.to_owned()
                }
            };
            let entry = DiscoveredEntry {
                config: PeerConfig {
                    id: id.to_owned(),
                    name,
                    base_url,
                    token: String::new(),
                    enabled: true,
                    allow_delegate: true,
                    allow_cli: true,
                },
                requires_token: item.requires_token,
                capabilities: item.capabilities,
                is_loopback: is_loopback_host(&item.host),
            };
            if let Some(existing) = next.iter_mut().find(|cur| cur.config.id == entry.config.id) {
                if !existing.is_loopback && entry.is_loopback {
                    *existing = entry;
                }
                continue;
            }
            if next
                .iter()
                .any(|cur| normalize_base_url(&cur.config.base_url) == norm_url)
            {
                continue;
            }
            next.push(entry);
        }
        *self.discovered.write().unwrap_or_else(|e| e.into_inner()) = next;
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

    /// Return a snapshot of all manually configured peers (including disabled ones).
    pub fn list(&self) -> Vec<PeerConfig> {
        self.peers.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Return credential-free summaries of all manually configured peers.
    pub fn public_list(&self) -> Vec<PeerInfo> {
        self.peers
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(PeerConfig::public_info)
            .collect()
    }

    /// Return all effective peers as `(config, is_discovered, requires_token)`.
    ///
    /// Manually configured peers always take precedence over auto-discovered entries
    /// matching by `id` or normalized `base_url`.
    pub fn all_effective(&self) -> Vec<(PeerConfig, bool, bool)> {
        let manual = self.peers.read().unwrap_or_else(|e| e.into_inner()).clone();
        let discovered = self
            .discovered
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let local_id = self.local_peer_id();

        let mut manual_ids = HashSet::with_capacity(manual.len());
        let mut manual_urls = HashSet::with_capacity(manual.len());
        let mut out = Vec::with_capacity(manual.len() + discovered.len());
        for peer in manual {
            manual_ids.insert(peer.id.clone());
            let norm = normalize_base_url(&peer.base_url);
            if !norm.is_empty() {
                manual_urls.insert(norm);
            }
            out.push((peer, false, false));
        }

        for entry in discovered {
            if !local_id.is_empty() && entry.config.id == local_id {
                continue;
            }
            if manual_ids.contains(&entry.config.id) {
                continue;
            }
            let norm = normalize_base_url(&entry.config.base_url);
            if !norm.is_empty() && manual_urls.contains(&norm) {
                continue;
            }
            out.push((entry.config, true, entry.requires_token));
        }

        out
    }

    pub(crate) fn discovered_capabilities(&self, peer_id: &str) -> Vec<String> {
        self.discovered
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|entry| entry.config.id == peer_id)
            .map(|entry| entry.capabilities.clone())
            .unwrap_or_default()
    }

    pub(crate) fn resolve_effective_with_meta(
        &self,
        id_or_name: &str,
    ) -> Option<(PeerConfig, bool, bool)> {
        let needle = id_or_name.trim();
        if needle.is_empty() {
            return None;
        }
        let lower = needle.to_lowercase();
        let manual = self.peers.read().unwrap_or_else(|e| e.into_inner()).clone();

        // Check manually configured peers first; disabled manual entries block fallback
        // to an auto-discovered entry for the same id or name.
        if let Some(found) = manual.iter().find(|p| p.id == needle) {
            return found.enabled.then(|| (found.clone(), false, false));
        }
        if let Some(found) = manual.iter().find(|p| p.name.to_lowercase() == lower) {
            return found.enabled.then(|| (found.clone(), false, false));
        }

        let manual_ids: HashSet<String> = manual.iter().map(|p| p.id.clone()).collect();
        let manual_urls: HashSet<String> = manual
            .iter()
            .map(|p| normalize_base_url(&p.base_url))
            .filter(|u| !u.is_empty())
            .collect();
        let local_id = self.local_peer_id();
        let discovered = self
            .discovered
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();

        let is_eligible = |entry: &DiscoveredEntry| -> bool {
            if !local_id.is_empty() && entry.config.id == local_id {
                return false;
            }
            if manual_ids.contains(&entry.config.id) {
                return false;
            }
            let norm = normalize_base_url(&entry.config.base_url);
            norm.is_empty() || !manual_urls.contains(&norm)
        };

        if let Some(found) = discovered
            .iter()
            .find(|entry| is_eligible(entry) && entry.config.id == needle)
        {
            return Some((found.config.clone(), true, found.requires_token));
        }
        discovered
            .iter()
            .find(|entry| is_eligible(entry) && entry.config.name.to_lowercase() == lower)
            .map(|found| (found.config.clone(), true, found.requires_token))
    }

    /// Resolve an **enabled** peer by exact `id` or case-insensitive `name`, checking
    /// manually configured peers before auto-discovered peers.
    pub fn resolve_effective(&self, id_or_name: &str) -> Option<PeerConfig> {
        self.resolve_effective_with_meta(id_or_name)
            .map(|(peer, _, _)| peer)
    }

    /// Look up an **enabled** manually configured peer by exact `id` or case-insensitive `name`.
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

    /// Returns `true` if at least one manually configured enabled peer is registered.
    pub fn has_enabled(&self) -> bool {
        self.peers
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|p| p.enabled)
    }

    /// Returns `true` if remote peer tools should be exposed (at least one manually
    /// enabled peer or automatic LAN discovery is enabled).
    pub fn has_peers_available(&self) -> bool {
        self.has_enabled() || self.auto_discover_enabled()
    }
}

/// Inbound authorization policy for a LAN peer server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeerAuthMode {
    /// No Bearer token is required for LAN requests (direct connection).
    #[serde(rename = "open")]
    Open,
    /// Any request carrying the matching Bearer token is permitted (within server flags and `cli_policy`).
    #[default]
    TokenOnly,
    /// Optional Bearer token (enforced when non-empty) plus host-side interactive approval for inbound `ask` and mutating `cli` requests.
    TokenAndApproval,
    /// Read-only access only (enforcing Bearer token when non-empty); write operations are rejected with HTTP 403.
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

impl PeerServerConfig {
    /// Returns `true` when callers must present a Bearer token to authenticate.
    pub fn requires_token(&self) -> bool {
        match self.auth_mode {
            PeerAuthMode::Open => false,
            PeerAuthMode::TokenOnly => true,
            PeerAuthMode::TokenAndApproval | PeerAuthMode::ReadOnly => {
                !self.auth_token.trim().is_empty()
            }
        }
    }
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
    #[serde(default)]
    pub requires_token: bool,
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
    #[serde(default)]
    pub auth_mode: PeerAuthMode,
    #[serde(default)]
    pub requires_token: bool,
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
    let value = crate::model::peer_json(url, peer.token.trim(), None, cancel).await?;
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
    let value = crate::model::peer_json(url, peer.token.trim(), Some(body), cancel).await?;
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
    let value = crate::model::peer_json(url, peer.token.trim(), Some(body), cancel).await?;
    serde_json::from_value(value)
        .map_err(|_| Error::new("invalid_response", "Peer returned invalid CLI response"))
}

/// Fetch a remote peer's capability and command summary via `GET /bern/agent/v1/catalog`.
pub async fn peer_catalog(peer: &PeerConfig, cancel: Cancel) -> Result<PeerCatalogReply> {
    let url = peer_url(&peer.base_url, "/catalog")?;
    let value = crate::model::peer_json(url, peer.token.trim(), None, cancel).await?;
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
        "List configured and auto-discovered LAN peer assistants on other devices without exposing credentials. Optionally set probe=true to check live online status and capabilities.",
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
                    "description": "Optional JSON object of command parameters. For target \"state\", pass {\"path\": \"<module_or_field>\"} or {\"fields\": [...]} to read a subset without output truncation."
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
        assert!(!reg.has_peers_available());
    }

    #[test]
    fn auth_mode_open_and_requires_token_semantics() {
        assert_eq!(
            serde_json::to_string(&PeerAuthMode::Open).unwrap(),
            "\"open\""
        );
        assert_eq!(
            serde_json::from_str::<PeerAuthMode>("\"open\"").unwrap(),
            PeerAuthMode::Open
        );

        let mut cfg = PeerServerConfig {
            auth_mode: PeerAuthMode::Open,
            auth_token: "stale-token".into(),
            ..PeerServerConfig::default()
        };
        assert!(!cfg.requires_token());

        cfg.auth_mode = PeerAuthMode::TokenOnly;
        cfg.auth_token.clear();
        assert!(cfg.requires_token());

        cfg.auth_mode = PeerAuthMode::TokenAndApproval;
        assert!(!cfg.requires_token());
        cfg.auth_token = "tok".into();
        assert!(cfg.requires_token());

        cfg.auth_mode = PeerAuthMode::ReadOnly;
        assert!(cfg.requires_token());
        cfg.auth_token = "   ".into();
        assert!(!cfg.requires_token());

        // Legacy JSON payloads without newly added optional fields still deserialize.
        let legacy_discovered: DiscoveredPeer = serde_json::from_value(json!({
            "peer_id": "old-node",
            "device_name": "Legacy",
            "host": "192.168.1.5",
            "port": 19840,
            "base_url": "http://192.168.1.5:19840"
        }))
        .unwrap();
        assert_eq!(legacy_discovered.auth_mode, PeerAuthMode::TokenOnly);
        assert!(!legacy_discovered.requires_token);
    }

    #[test]
    fn registry_auto_discover_priority_dedup_and_self_filter() {
        let reg = PeerRegistry::new();
        assert!(!reg.auto_discover_enabled());
        assert!(!reg.has_peers_available());

        reg.set_auto_discover(true);
        reg.set_local_peer_id("self-node");
        assert!(reg.has_peers_available());
        assert_eq!(reg.local_peer_id(), "self-node");

        reg.sync_discovered(vec![
            DiscoveredPeer {
                peer_id: "self-node".into(),
                device_name: "Local Machine".into(),
                host: "127.0.0.1".into(),
                port: 19840,
                base_url: "http://127.0.0.1:19840".into(),
                capabilities: vec!["delegate".into()],
                auth_mode: PeerAuthMode::Open,
                requires_token: false,
            },
            DiscoveredPeer {
                peer_id: "node-a".into(),
                device_name: "Studio A".into(),
                host: "192.168.1.10".into(),
                port: 19840,
                base_url: "http://192.168.1.10:19840/".into(),
                capabilities: vec!["delegate".into(), "cli".into()],
                auth_mode: PeerAuthMode::Open,
                requires_token: false,
            },
            DiscoveredPeer {
                peer_id: "node-b".into(),
                device_name: "Studio B".into(),
                host: "192.168.1.11".into(),
                port: 19840,
                base_url: "http://192.168.1.11:19840".into(),
                capabilities: vec!["delegate".into()],
                auth_mode: PeerAuthMode::TokenOnly,
                requires_token: true,
            },
        ]);

        assert!(reg.resolve_effective("self-node").is_none());
        let resolved_a = reg.resolve_effective("studio a").unwrap();
        assert_eq!(resolved_a.id, "node-a");
        assert_eq!(resolved_a.base_url, "http://192.168.1.10:19840");
        assert!(resolved_a.token.is_empty());

        // Manual peer matching by normalized base_url overrides discovered node-a.
        reg.upsert(PeerConfig {
            id: "manual-a".into(),
            name: "Custom A".into(),
            base_url: "http://192.168.1.10:19840".into(),
            token: "manual-secret".into(),
            enabled: true,
            allow_delegate: true,
            allow_cli: true,
        });
        let effective = reg.all_effective();
        assert_eq!(effective.len(), 2);
        assert_eq!(effective[0].0.id, "manual-a");
        assert!(!effective[0].1);
        assert_eq!(effective[1].0.id, "node-b");
        assert!(effective[1].1);
        assert!(effective[1].2);
        // node-a was overridden by manual-a on the same URL.
        assert!(reg.resolve_effective("node-a").is_none());
        assert_eq!(
            reg.resolve_effective("custom a").unwrap().token,
            "manual-secret"
        );
    }
}
