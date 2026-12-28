use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

static DEFAULT_REFRESH_AWARE_PACING: AtomicBool = AtomicBool::new(false);

/// Set the process-wide default for refresh-interval-aware Wayland frame pacing
/// when `BERN_GPUI_UNCAPPED` is active and `BERN_GPUI_FRAME_PACING` is not
/// explicitly set in the environment.
pub fn set_default_refresh_aware_pacing(enabled: bool) {
    DEFAULT_REFRESH_AWARE_PACING.store(enabled, Ordering::Release);
}

fn env_flag_enabled(value: &str) -> bool {
    !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "0" | "false" | "off" | "no"
    )
}

fn is_niri_desktop(desktop: &str) -> bool {
    desktop
        .split(':')
        .any(|entry| entry.trim().eq_ignore_ascii_case("niri"))
}

fn uncapped_frame_pacing_from_env(
    override_value: Option<&str>,
    has_niri_socket: bool,
    desktop: Option<&str>,
) -> bool {
    match override_value {
        Some(value) => env_flag_enabled(value),
        None => match desktop.map(str::trim).filter(|value| !value.is_empty()) {
            // Respect an explicit non-empty `XDG_CURRENT_DESKTOP` so a nested
            // compositor launched from niri (which inherits `NIRI_SOCKET`) is
            // not misclassified as niri.
            Some(current_desktop) => is_niri_desktop(current_desktop),
            None => has_niri_socket,
        },
    }
}

/// Whether active, visible, non-resizing Wayland windows should run without
/// compositor `wl_surface::frame` callback pacing.
///
/// Defaults to on for niri sessions unless `BERN_GPUI_UNCAPPED` explicitly
/// enables or disables it.
pub(crate) fn uncapped_frame_pacing() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        uncapped_frame_pacing_from_env(
            std::env::var("BERN_GPUI_UNCAPPED").ok().as_deref(),
            std::env::var_os("NIRI_SOCKET").is_some_and(|socket| !socket.is_empty()),
            std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
        )
    })
}

fn refresh_aware_frame_pacing_from_env(override_value: Option<&str>, kit_default: bool) -> bool {
    match override_value {
        Some(value) => env_flag_enabled(value),
        None => kit_default,
    }
}

/// Whether uncapped Wayland windows should pace subsequent draws against the
/// display refresh interval using a `calloop` timer.
///
/// Defaults to off for standard GPUI windows so `BERN_GPUI_UNCAPPED` keeps its
/// existing immediate-ping behavior unless `BERN_GPUI_FRAME_PACING` or a kit
/// default explicitly enables it.
pub(crate) fn refresh_aware_frame_pacing() -> bool {
    static ENV_OVERRIDE: OnceLock<Option<String>> = OnceLock::new();
    let env_override = ENV_OVERRIDE.get_or_init(|| std::env::var("BERN_GPUI_FRAME_PACING").ok());
    refresh_aware_frame_pacing_from_env(
        env_override.as_deref(),
        DEFAULT_REFRESH_AWARE_PACING.load(Ordering::Acquire),
    )
}

#[cfg(test)]
mod tests {
    use super::{refresh_aware_frame_pacing_from_env, uncapped_frame_pacing_from_env};

    #[test]
    fn explicit_override_wins_over_desktop_detection() {
        assert!(uncapped_frame_pacing_from_env(Some("1"), false, None));
        assert!(!uncapped_frame_pacing_from_env(
            Some("0"),
            true,
            Some("niri")
        ));
        assert!(!uncapped_frame_pacing_from_env(
            Some("false"),
            true,
            Some("niri")
        ));
        assert!(!uncapped_frame_pacing_from_env(Some("off"), true, None));
        assert!(!uncapped_frame_pacing_from_env(Some(""), true, None));
        assert!(uncapped_frame_pacing_from_env(Some(" TRUE "), false, None));
    }

    #[test]
    fn detects_niri_from_desktop_or_socket_without_misclassifying_nested_compositor() {
        assert!(uncapped_frame_pacing_from_env(None, true, None));
        assert!(uncapped_frame_pacing_from_env(None, true, Some("")));
        assert!(uncapped_frame_pacing_from_env(None, false, Some("niri")));
        assert!(uncapped_frame_pacing_from_env(
            None,
            false,
            Some("niri:GNOME")
        ));
        assert!(uncapped_frame_pacing_from_env(
            None,
            true,
            Some("niri:GNOME")
        ));
        // Nested compositor inside niri inherits NIRI_SOCKET but sets its own XDG_CURRENT_DESKTOP.
        assert!(!uncapped_frame_pacing_from_env(None, true, Some("sway")));
        assert!(!uncapped_frame_pacing_from_env(None, true, Some("KDE")));
        assert!(!uncapped_frame_pacing_from_env(None, false, Some("sway")));
        assert!(!uncapped_frame_pacing_from_env(None, false, None));
    }

    #[test]
    fn refresh_aware_pacing_respects_env_over_kit_over_default_off() {
        assert!(!refresh_aware_frame_pacing_from_env(None, false));
        assert!(refresh_aware_frame_pacing_from_env(None, true));
        assert!(!refresh_aware_frame_pacing_from_env(Some("0"), true));
        assert!(!refresh_aware_frame_pacing_from_env(Some("false"), true));
        assert!(!refresh_aware_frame_pacing_from_env(Some("off"), true));
        assert!(!refresh_aware_frame_pacing_from_env(Some("no"), true));
        assert!(refresh_aware_frame_pacing_from_env(Some("1"), false));
        assert!(refresh_aware_frame_pacing_from_env(Some("true"), false));
    }
}
