//! System dynamic color seeds on Linux.
//!
//! Priority:
//! 1. DankMaterialShell's wallpaper-derived palette cache (`dms-colors.json`,
//!    `colors.{light,dark}.source_color`).
//! 2. The XDG desktop portal accent color
//!    (`org.freedesktop.appearance accent-color`).
//!
//! A background thread polls the chosen source and asks every window to
//! render again when the seed changes.

use std::sync::{OnceLock, RwLock};
use std::time::Duration;

pub type Rgb = (u8, u8, u8);

/// The dynamic seeds in the light and dark appearances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seeds {
    pub light: Option<Rgb>,
    pub dark: Option<Rgb>,
}

impl Seeds {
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

/// Start polling for dynamic colors. Safe to call once per process.
pub fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("bern-dynamic-color".into())
        .spawn(watch);
}

fn watch() {
    let mut last: Option<Seeds> = None;
    loop {
        let next = read_dms().or_else(read_portal);
        if let Some(next) = next
            && last != Some(next)
        {
            if let Ok(mut current) = state().write() {
                *current = next;
            }
            crate::host::redraw();
            last = Some(next);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Read DankMaterialShell's dynamic palette cache.
fn read_dms() -> Option<Seeds> {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".cache"))
        })?;
    read_dms_file(&cache.join("dms").join("dms-colors.json"))
}

fn read_dms_file(path: &std::path::Path) -> Option<Seeds> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let colors = value.get("colors")?;
    let parse = |appearance: &str| -> Option<Rgb> {
        let hex = colors
            .get(appearance)?
            .get("source_color")?
            .as_str()?
            .strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let n = u32::from_str_radix(hex, 16).ok()?;
        Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
    };
    let light = parse("light");
    let dark = parse("dark");
    if light.is_none() && dark.is_none() {
        return None;
    }
    Some(Seeds { light, dark })
}

/// Read the XDG desktop portal accent color.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn read_portal() -> Option<Seeds> {
    use zbus::zvariant::{OwnedValue, Value};

    fn unpack_f64(value: &Value<'_>) -> Option<f64> {
        match value {
            Value::F64(v) => Some(*v),
            Value::Value(inner) => unpack_f64(inner),
            _ => None,
        }
    }

    fn unpack_rgb(value: &Value<'_>) -> Option<Rgb> {
        match value {
            Value::Value(inner) => unpack_rgb(inner),
            Value::Structure(structure) => {
                let fields = structure.fields();
                if fields.len() == 1 {
                    return unpack_rgb(&fields[0]);
                }
                if fields.len() != 3 {
                    return None;
                }
                let channels = [
                    unpack_f64(&fields[0])?,
                    unpack_f64(&fields[1])?,
                    unpack_f64(&fields[2])?,
                ];
                Some((
                    (channels[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (channels[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (channels[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                ))
            }
            _ => None,
        }
    }

    futures::executor::block_on(async {
        let conn = zbus::Connection::session().await.ok()?;
        let reply = conn
            .call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.portal.Settings"),
                "Read",
                &("org.freedesktop.appearance", "accent-color"),
            )
            .await
            .ok()?;
        let value: OwnedValue = reply.body().deserialize().ok()?;
        let rgb = unpack_rgb(&Value::from(value))?;
        Some(Seeds::uniform(rgb))
    })
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn read_portal() -> Option<Seeds> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dms_cache_source_color_reads_both_appearances() {
        let dir =
            std::env::temp_dir().join(format!("bern-dynamic-color-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dms-colors.json");
        std::fs::write(
            &path,
            r##"{"colors":{"light":{"source_color":"#5a689c"},"dark":{"source_color":"#5a689c"}}}"##,
        )
        .unwrap();
        let seeds = read_dms_file(&path).unwrap();
        assert_eq!(seeds.light, Some((0x5a, 0x68, 0x9c)));
        assert_eq!(seeds.dark, Some((0x5a, 0x68, 0x9c)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
