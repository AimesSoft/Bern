use std::{sync::OnceLock, time::Duration};

/// Retry interval for failed presentations while uncapped pacing is active.
///
/// Successful continuous frames resume through the event-loop ping instead of
/// a timer; this short delay only keeps a persistently failing surface from
/// spinning the main loop as fast as possible.
pub(crate) const UNCAPPED_RETRY_INTERVAL: Duration = Duration::from_micros(50);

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
        None => has_niri_socket || desktop.is_some_and(is_niri_desktop),
    }
}

fn should_set_vblank_mode(uncapped: bool, vblank_mode_is_set: bool) -> bool {
    uncapped && !vblank_mode_is_set
}

/// Whether Wayland windows should run without compositor frame-callback pacing.
///
/// Defaults to on for niri sessions (where frame callbacks/swap blocking cap
/// presentation well below the compositor's ability to present), unless
/// `BERN_GPUI_UNCAPPED` explicitly enables or disables it.
pub(crate) fn uncapped_frame_pacing() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        let enabled = uncapped_frame_pacing_from_env(
            std::env::var("BERN_GPUI_UNCAPPED").ok().as_deref(),
            std::env::var_os("NIRI_SOCKET").is_some_and(|socket| !socket.is_empty()),
            std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
        );
        if should_set_vblank_mode(enabled, std::env::var_os("vblank_mode").is_some()) {
            // Mesa's EGL/GL backend defaults to swap interval 1, which makes
            // presenting block the UI thread until the compositor releases the
            // buffer. Disable it before the first GPU/EGL context is created;
            // an explicit vblank_mode or BERN_GPUI_UNCAPPED value still wins.
            // SAFETY: called once during Wayland startup on the main thread,
            // before any GPU/EGL worker reads this variable.
            unsafe {
                std::env::set_var("vblank_mode", "0");
            }
        }
        enabled
    })
}

#[cfg(test)]
mod tests {
    use super::{should_set_vblank_mode, uncapped_frame_pacing_from_env};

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
    fn detects_niri_from_socket_or_desktop() {
        assert!(uncapped_frame_pacing_from_env(None, true, None));
        assert!(uncapped_frame_pacing_from_env(None, false, Some("niri")));
        assert!(uncapped_frame_pacing_from_env(
            None,
            false,
            Some("niri:GNOME")
        ));
        assert!(!uncapped_frame_pacing_from_env(None, false, Some("sway")));
        assert!(!uncapped_frame_pacing_from_env(None, false, None));
    }

    #[test]
    fn vblank_default_respects_explicit_configuration() {
        assert!(should_set_vblank_mode(true, false));
        assert!(!should_set_vblank_mode(true, true));
        assert!(!should_set_vblank_mode(false, false));
    }
}
