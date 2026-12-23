//! System dynamic color seeds on Linux.
//!
//! Priority:
//! 1. DankMaterialShell's wallpaper-derived palette cache (`dms-colors.json`,
//!    `colors.{light,dark}.source_color`).
//! 2. The XDG desktop portal accent color
//!    (`org.freedesktop.appearance accent-color`).
//!
//! On Linux/FreeBSD a background thread reuses a single D-Bus session
//! connection, subscribes to `org.freedesktop.portal.Settings::SettingChanged`
//! signals, and lightly checks `dms-colors.json` metadata before touching disk.
//! Whenever the effective seed changes (including falling back to `None` when
//! dynamic sources disappear), every window is asked to repaint.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::SystemTime;

pub type Rgb = (u8, u8, u8);

/// The dynamic seeds in the light and dark appearances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seeds {
    pub light: Option<Rgb>,
    pub dark: Option<Rgb>,
}

impl Seeds {
    #[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
    fn uniform(rgb: Rgb) -> Self {
        Self {
            light: Some(rgb),
            dark: Some(rgb),
        }
    }
}

static SEEDS: OnceLock<RwLock<Seeds>> = OnceLock::new();

fn state() -> &'static RwLock<Seeds> {
    SEEDS.get_or_init(|| RwLock::new(Seeds::default()))
}

/// The most recent system dynamic color seeds, if the host provides them.
pub fn seeds() -> Seeds {
    state().read().map(|seeds| *seeds).unwrap_or_default()
}

/// Apply `next` as the active dynamic seeds, returning `true` when the value
/// changed (including `Some -> None` fallbacks back to `Seeds::default()`).
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn apply_seeds_in(slot: &RwLock<Seeds>, next: Seeds) -> bool {
    let Ok(mut current) = slot.write() else {
        return false;
    };
    if *current == next {
        return false;
    }
    *current = next;
    true
}

#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn apply_seeds(next: Seeds) -> bool {
    apply_seeds_in(state(), next)
}

/// Resolve the effective seeds with DMS taking precedence over the portal,
/// falling back to `Seeds::default()` when neither source provides a color.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn resolve_seeds(dms: Option<Seeds>, portal: Option<Seeds>) -> Seeds {
    dms.or(portal).unwrap_or_default()
}

/// Start watching for dynamic colors. Safe to call once per process; a no-op
/// outside Linux and FreeBSD.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    // Synchronously read the local DMS cache before spawning the background
    // watcher so the first rendered frame already matches the wallpaper seed
    // without blocking on D-Bus.
    let mut dms = DmsCacheWatcher::from_env();
    if let Some(initial) = dms.refresh() {
        let _ = apply_seeds(initial);
    }
    let _ = std::thread::Builder::new()
        .name("bern-dynamic-color".into())
        .spawn(move || watch(dms));
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
pub fn start() {}

type FileSig = Option<(Option<SystemTime>, u64)>;

/// Tracks `dms-colors.json` by `(modified, len)` metadata so unchanged or
/// missing files never incur disk reads or JSON deserialization.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
struct DmsCacheWatcher {
    path: Option<PathBuf>,
    initialized: bool,
    last_sig: FileSig,
    cached: Option<Seeds>,
}

#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
impl DmsCacheWatcher {
    fn from_env() -> Self {
        Self::with_path(dms_path())
    }

    fn with_path(path: Option<PathBuf>) -> Self {
        Self {
            path,
            initialized: false,
            last_sig: None,
            cached: None,
        }
    }

    #[cfg(test)]
    fn cached(&self) -> Option<Seeds> {
        self.cached
    }

    /// Re-check the file's `(modified, len)` metadata signature and re-read
    /// only when it changed. Returns the latest cached `Seeds`.
    fn refresh(&mut self) -> Option<Seeds> {
        let sig = self.path.as_deref().and_then(|path| {
            std::fs::metadata(path)
                .ok()
                .map(|meta| (meta.modified().ok(), meta.len()))
        });
        if self.initialized && sig == self.last_sig {
            return self.cached;
        }
        self.initialized = true;
        self.last_sig = sig;
        self.cached = match (sig, self.path.as_deref()) {
            (Some(_), Some(path)) => read_dms_file(path),
            _ => None,
        };
        self.cached
    }
}

#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn dms_path_from_env(xdg_cache_home: Option<&OsStr>, home: Option<&OsStr>) -> Option<PathBuf> {
    let cache = xdg_cache_home
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            home.filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".cache"))
        })?;
    Some(cache.join("dms").join("dms-colors.json"))
}

#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn dms_path() -> Option<PathBuf> {
    let xdg_cache_home = std::env::var_os("XDG_CACHE_HOME");
    let home = std::env::var_os("HOME");
    dms_path_from_env(xdg_cache_home.as_deref(), home.as_deref())
}

#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn parse_hex_rgb(raw: &str) -> Option<Rgb> {
    let hex = raw.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

/// Parse DankMaterialShell's `dms-colors.json` content into light/dark seeds.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn parse_dms_json(text: &str) -> Option<Seeds> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let colors = value.get("colors")?;
    let parse = |appearance: &str| -> Option<Rgb> {
        colors
            .get(appearance)?
            .get("source_color")?
            .as_str()
            .and_then(parse_hex_rgb)
    };
    let light = parse("light");
    let dark = parse("dark");
    if light.is_none() && dark.is_none() {
        return None;
    }
    Some(Seeds { light, dark })
}

#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn read_dms_file(path: &Path) -> Option<Seeds> {
    let text = std::fs::read_to_string(path).ok()?;
    parse_dms_json(&text)
}

/// Validate and convert normalized `(r, g, b)` channels in `[0.0, 1.0]` from
/// the XDG desktop portal into `Rgb`. Out-of-range (e.g. `(-1.0, -1.0, -1.0)`
/// meaning "no preference") and non-finite (`NaN`/`inf`) values return `None`
/// instead of being clamped to black.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn unpack_rgb(channels: [f64; 3]) -> Option<Rgb> {
    if !channels
        .iter()
        .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
    {
        return None;
    }
    Some((
        (channels[0] * 255.0).round() as u8,
        (channels[1] * 255.0).round() as u8,
        (channels[2] * 255.0).round() as u8,
    ))
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux {
    use super::{DmsCacheWatcher, Rgb, Seeds, apply_seeds, resolve_seeds, unpack_rgb};
    use futures::StreamExt;
    use futures::future::{Either, select};
    use std::time::{Duration, Instant};
    use zbus::zvariant::{OwnedValue, Value};

    const PORTAL_BUS: &str = "org.freedesktop.portal.Desktop";
    const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
    const PORTAL_SETTINGS_IFACE: &str = "org.freedesktop.portal.Settings";
    const PORTAL_NAMESPACE: &str = "org.freedesktop.appearance";
    const PORTAL_ACCENT_KEY: &str = "accent-color";

    const DMS_POLL_INTERVAL: Duration = Duration::from_secs(1);
    const PORTAL_BACKOFF_INITIAL: Duration = Duration::from_secs(2);
    const PORTAL_BACKOFF_MAX: Duration = Duration::from_secs(60);

    fn unpack_f64(value: &Value<'_>) -> Option<f64> {
        match value {
            Value::F64(v) => Some(*v),
            Value::Value(inner) => unpack_f64(inner),
            _ => None,
        }
    }

    fn unpack_portal_rgb(value: &Value<'_>) -> Option<Rgb> {
        match value {
            Value::Value(inner) => unpack_portal_rgb(inner),
            Value::Structure(structure) => {
                let fields = structure.fields();
                if fields.len() == 1 {
                    return unpack_portal_rgb(&fields[0]);
                }
                if fields.len() != 3 {
                    return None;
                }
                let channels = [
                    unpack_f64(&fields[0])?,
                    unpack_f64(&fields[1])?,
                    unpack_f64(&fields[2])?,
                ];
                unpack_rgb(channels)
            }
            _ => None,
        }
    }

    async fn read_portal_once(conn: &zbus::Connection) -> Option<Seeds> {
        let reply = conn
            .call_method(
                Some(PORTAL_BUS),
                PORTAL_PATH,
                Some(PORTAL_SETTINGS_IFACE),
                "Read",
                &(PORTAL_NAMESPACE, PORTAL_ACCENT_KEY),
            )
            .await
            .ok()?;
        let value: OwnedValue = reply.body().deserialize().ok()?;
        let rgb = unpack_portal_rgb(&Value::from(value))?;
        Some(Seeds::uniform(rgb))
    }

    async fn subscribe_portal_signals(
        conn: &zbus::Connection,
    ) -> zbus::Result<zbus::MessageStream> {
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .path(PORTAL_PATH)?
            .interface(PORTAL_SETTINGS_IFACE)?
            .member("SettingChanged")?
            .arg(0, PORTAL_NAMESPACE)?
            .arg(1, PORTAL_ACCENT_KEY)?
            .build();
        zbus::MessageStream::for_match_rule(rule, conn, None).await
    }

    fn publish_if_changed(dms: Option<Seeds>, portal: Option<Seeds>) {
        let next = resolve_seeds(dms, portal);
        if apply_seeds(next) {
            crate::host::redraw();
        }
    }

    pub(super) fn watch(dms: DmsCacheWatcher) {
        futures::executor::block_on(watch_async(dms));
    }

    struct PortalSession {
        _conn: zbus::Connection,
        stream: zbus::MessageStream,
    }

    async fn watch_async(mut dms: DmsCacheWatcher) {
        let mut portal_seeds: Option<Seeds> = None;
        let mut session: Option<PortalSession> = None;
        let mut portal_backoff = PORTAL_BACKOFF_INITIAL;
        let mut next_portal_retry: Option<Instant> = Some(Instant::now());

        loop {
            if session.is_none() && next_portal_retry.is_some_and(|at| Instant::now() >= at) {
                let connected = match zbus::Connection::session().await {
                    Ok(conn) => match subscribe_portal_signals(&conn).await {
                        Ok(stream) => {
                            portal_seeds = read_portal_once(&conn).await;
                            session = Some(PortalSession {
                                _conn: conn,
                                stream,
                            });
                            true
                        }
                        Err(_) => false,
                    },
                    Err(_) => false,
                };
                if connected {
                    portal_backoff = PORTAL_BACKOFF_INITIAL;
                    next_portal_retry = None;
                    let dms_seeds = dms.refresh();
                    publish_if_changed(dms_seeds, portal_seeds);
                } else {
                    session = None;
                    next_portal_retry = Some(Instant::now() + portal_backoff);
                    portal_backoff = (portal_backoff * 2).min(PORTAL_BACKOFF_MAX);
                }
            }

            let wait = match next_portal_retry {
                Some(at) => DMS_POLL_INTERVAL.min(at.saturating_duration_since(Instant::now())),
                None => DMS_POLL_INTERVAL,
            };

            let mut session_closed = false;
            if let Some(active) = session.as_mut() {
                let next_msg = active.stream.next();
                let timer = futures_timer::Delay::new(wait);
                futures::pin_mut!(next_msg, timer);
                match select(next_msg, timer).await {
                    Either::Left((Some(Ok(msg)), _)) => {
                        if let Ok((ns, key, value)) =
                            msg.body().deserialize::<(String, String, OwnedValue)>()
                            && ns == PORTAL_NAMESPACE
                            && key == PORTAL_ACCENT_KEY
                        {
                            portal_seeds =
                                unpack_portal_rgb(&Value::from(value)).map(Seeds::uniform);
                            let dms_seeds = dms.refresh();
                            publish_if_changed(dms_seeds, portal_seeds);
                        }
                    }
                    Either::Left((Some(Err(_)), _)) | Either::Left((None, _)) => {
                        session_closed = true;
                    }
                    Either::Right(((), _)) => {
                        let dms_seeds = dms.refresh();
                        publish_if_changed(dms_seeds, portal_seeds);
                    }
                }
            } else {
                futures_timer::Delay::new(wait).await;
                let dms_seeds = dms.refresh();
                publish_if_changed(dms_seeds, portal_seeds);
            }

            if session_closed {
                // Session D-Bus stream closed; drop connection and retry with backoff.
                session = None;
                next_portal_retry = Some(Instant::now() + portal_backoff);
                portal_backoff = (portal_backoff * 2).min(PORTAL_BACKOFF_MAX);
            }
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
use linux::watch;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_temp_dir(label: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "bern-dynamic-color-test-{}-{}-{seq}",
            std::process::id(),
            label
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn dms_cache_source_color_reads_distinct_light_and_dark() {
        let dir = unique_temp_dir("distinct");
        let path = dir.join("dms-colors.json");
        std::fs::write(
            &path,
            r##"{"colors":{"light":{"source_color":"#5a689c"},"dark":{"source_color":"#c24d3b"}}}"##,
        )
        .unwrap();
        let seeds = read_dms_file(&path).unwrap();
        assert_eq!(seeds.light, Some((0x5a, 0x68, 0x9c)));
        assert_eq!(seeds.dark, Some((0xc2, 0x4d, 0x3b)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_dms_json_handles_partial_missing_side() {
        let light_only = parse_dms_json(r##"{"colors":{"light":{"source_color":"#112233"}}}"##)
            .expect("light-only DMS json should parse");
        assert_eq!(light_only.light, Some((0x11, 0x22, 0x33)));
        assert_eq!(light_only.dark, None);

        let dark_only = parse_dms_json(
            r##"{"colors":{"light":{"source_color":"invalid"},"dark":{"source_color":"#445566"}}}"##,
        )
        .expect("dark-only DMS json should parse");
        assert_eq!(dark_only.light, None);
        assert_eq!(dark_only.dark, Some((0x44, 0x55, 0x66)));
    }

    #[test]
    fn parse_dms_json_rejects_invalid_json_and_hex() {
        assert_eq!(parse_dms_json("not json"), None);
        assert_eq!(parse_dms_json(r#"{}"#), None);
        assert_eq!(
            parse_dms_json(r##"{"colors":{"light":{"source_color":"5a689c"}}}"##),
            None
        );
        assert_eq!(
            parse_dms_json(r##"{"colors":{"light":{"source_color":"#12345"}}}"##),
            None
        );
        assert_eq!(
            parse_dms_json(r##"{"colors":{"light":{"source_color":"#gggggg"}}}"##),
            None
        );
        assert_eq!(
            parse_dms_json(r##"{"colors":{"light":{"source_color":"#12345678"}}}"##),
            None
        );
    }

    #[test]
    fn unpack_rgb_accepts_unit_range_and_rejects_out_of_range_or_nan() {
        assert_eq!(unpack_rgb([0.0, 0.5, 1.0]), Some((0, 128, 255)));
        assert_eq!(unpack_rgb([0.2, 0.4, 0.8]), Some((51, 102, 204)));

        // XDG portal signals unset accent color with out-of-range values such as -1.0.
        assert_eq!(unpack_rgb([-1.0, -1.0, -1.0]), None);
        assert_eq!(unpack_rgb([-0.01, 0.5, 0.5]), None);
        assert_eq!(unpack_rgb([1.01, 0.5, 0.5]), None);
        assert_eq!(unpack_rgb([0.5, 2.0, 0.5]), None);
        assert_eq!(unpack_rgb([f64::NAN, 0.5, 0.5]), None);
        assert_eq!(unpack_rgb([0.5, f64::INFINITY, 0.5]), None);
        assert_eq!(unpack_rgb([0.5, 0.5, f64::NEG_INFINITY]), None);
    }

    #[test]
    fn xdg_cache_home_empty_string_falls_back_to_home_cache() {
        let path = dms_path_from_env(Some(OsStr::new("")), Some(OsStr::new("/home/tester")))
            .expect("empty XDG_CACHE_HOME should fall back to HOME/.cache");
        assert_eq!(
            path,
            PathBuf::from("/home/tester/.cache/dms/dms-colors.json")
        );

        let explicit = dms_path_from_env(
            Some(OsStr::new("/tmp/custom-cache")),
            Some(OsStr::new("/home/tester")),
        )
        .expect("non-empty XDG_CACHE_HOME should win");
        assert_eq!(
            explicit,
            PathBuf::from("/tmp/custom-cache/dms/dms-colors.json")
        );

        assert_eq!(dms_path_from_env(Some(OsStr::new("")), None), None);
        assert_eq!(
            dms_path_from_env(Some(OsStr::new("")), Some(OsStr::new(""))),
            None
        );
    }

    #[test]
    fn dms_watcher_and_fallback_handle_some_to_none_transition() {
        let dir = unique_temp_dir("fallback");
        let path = dir.join("dms-colors.json");
        let slot = RwLock::new(Seeds::default());
        let portal = Seeds::uniform((0x10, 0x20, 0x30));

        let mut watcher = DmsCacheWatcher::with_path(Some(path.clone()));
        // File initially absent -> falls back to portal.
        assert_eq!(watcher.refresh(), None);
        let initial = resolve_seeds(watcher.cached(), Some(portal));
        assert_eq!(initial, portal);
        assert!(apply_seeds_in(&slot, initial));
        assert!(!apply_seeds_in(&slot, initial));

        // File appears -> DMS wins over portal.
        std::fs::write(
            &path,
            r##"{"colors":{"light":{"source_color":"#aa1122"},"dark":{"source_color":"#3344bb"}}}"##,
        )
        .unwrap();
        let dms_seeds = watcher.refresh().expect("DMS file should be loaded");
        let with_dms = resolve_seeds(Some(dms_seeds), Some(portal));
        assert_eq!(with_dms.light, Some((0xaa, 0x11, 0x22)));
        assert_eq!(with_dms.dark, Some((0x33, 0x44, 0xbb)));
        assert!(apply_seeds_in(&slot, with_dms));

        // File removed -> falls back to cached portal color.
        std::fs::remove_file(&path).unwrap();
        assert_eq!(watcher.refresh(), None);
        let back_to_portal = resolve_seeds(watcher.cached(), Some(portal));
        assert_eq!(back_to_portal, portal);
        assert!(apply_seeds_in(&slot, back_to_portal));

        // Portal also becomes unset -> Some -> None clears SEEDS back to default.
        let cleared = resolve_seeds(watcher.cached(), None);
        assert_eq!(cleared, Seeds::default());
        assert!(apply_seeds_in(&slot, cleared));
        assert_eq!(*slot.read().unwrap(), Seeds::default());
        assert!(!apply_seeds_in(&slot, cleared));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
