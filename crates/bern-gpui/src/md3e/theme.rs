//! Material 3 Expressive dynamic color (HCT) theme derivation,
//! `WindowSet(palette:)` runtime overrides, Bern role projection, and safe
//! pre-frame synchronization with `gpui-kit-material`'s Component theme.

use gpui::{App, Rgba, Window, WindowId};
use gpui_kit_material::color::dynamic::{SeedScheme, SpecVersion, Variant};
use gpui_kit_material::color::themes::{Contrast, ThemeId, ThemeMode};
use gpui_kit_material::color::{Color, ColorRole, Scheme};
use gpui_kit_material::motion::{self, MotionScheme};
use gpui_kit_material::theme as mat_theme;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

type SeedRgb = (u8, u8, u8);
type SchemeCacheKey = (bool, Option<SeedRgb>, u64);

thread_local! {
    /// Cached derived MD3E schemes keyed by `(dark, seed, palette_revision)`.
    static SCHEME_CACHE: RefCell<HashMap<SchemeCacheKey, Scheme>> = RefCell::new(HashMap::new());
    /// Target scheme last requested for the active window transition driver.
    static PENDING_TARGET: RefCell<Option<Scheme>> = const { RefCell::new(None) };
    /// Windows that currently have an `on_next_frame` theme advance callback
    /// queued (scoped per `WindowId` so closing one window never stalls others).
    static SCHEDULED_WINDOWS: RefCell<HashSet<WindowId>> = RefCell::new(HashSet::new());
    /// Last applied target scheme to avoid redundant `on_next_frame` scheduling.
    static LAST_SYNCED_TARGET: RefCell<Option<Scheme>> = const { RefCell::new(None) };
}

fn srgb_to_hex((r, g, b): SeedRgb) -> u32 {
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

fn srgb_to_kit((r, g, b): SeedRgb) -> Color {
    Color::hex(srgb_to_hex((r, g, b)))
}

fn with_alpha(mut color: Rgba, alpha: f32) -> Rgba {
    color.a = alpha;
    color
}

/// Apply the current motion preference (`Expressive` normally, `Standard` when
/// system reduce-motion is enabled).
pub(crate) fn init_motion(cx: &App) {
    let scheme = if cx.reduce_motion() {
        MotionScheme::Standard
    } else {
        MotionScheme::Expressive
    };
    motion::set_motion_scheme(scheme);
}

/// Derive a full Material 3 Expressive [`Scheme`] from the application's seed
/// color using HCT dynamic color generation (`SpecVersion::Spec2025`), then
/// layer any active `WindowSet(palette:)` runtime role overrides on top.
pub(crate) fn scheme_for(dark: bool, seed: Option<SeedRgb>) -> Scheme {
    let rev = crate::theme::palette_revision();
    let key = (dark, seed, rev);
    SCHEME_CACHE.with(|cache| {
        if let Some(existing) = cache.borrow().get(&key) {
            return *existing;
        }
        let mut scheme = match seed {
            Some(rgb) => SeedScheme::new(srgb_to_hex(rgb))
                .variant(Variant::TonalSpot)
                .spec(SpecVersion::Spec2025)
                .dark(dark)
                .contrast(0.0)
                .scheme(),
            None => {
                let mode = if dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                };
                ThemeId::Baseline.scheme(mode, Contrast::Standard)
            }
        };
        scheme = apply_palette_overrides(scheme, dark);
        let mut map = cache.borrow_mut();
        if map.len() > 64 {
            map.clear();
        }
        map.insert(key, scheme);
        scheme
    })
}

/// Overlay Bern `WindowSet(palette:)` JSON entries onto the derived MD3E
/// [`Scheme`] via [`Scheme::with_role`].
fn apply_palette_overrides(mut scheme: Scheme, dark: bool) -> Scheme {
    crate::theme::for_each_palette_override(|role, (light_rgb, dark_rgb)| {
        let color = srgb_to_kit(if dark { dark_rgb } else { light_rgb });
        match role {
            "accent" | "accent.text" | "primary" => {
                scheme = scheme.with_role(ColorRole::PRIMARY, color);
            }
            "on_accent" | "on_primary" => {
                scheme = scheme.with_role(ColorRole::ON_PRIMARY, color);
            }
            "primary_container" => {
                scheme = scheme.with_role(ColorRole::PRIMARY_CONTAINER, color);
            }
            "on_primary_container" => {
                scheme = scheme.with_role(ColorRole::ON_PRIMARY_CONTAINER, color);
            }
            "secondary" => {
                scheme = scheme.with_role(ColorRole::SECONDARY, color);
            }
            "secondary_container" => {
                scheme = scheme.with_role(ColorRole::SECONDARY_CONTAINER, color);
            }
            "tertiary" => {
                scheme = scheme.with_role(ColorRole::TERTIARY, color);
            }
            "surface.canvas" | "background" | "canvas" | "surface" => {
                scheme = scheme.with_role(ColorRole::SURFACE, color);
            }
            "surface.host" => {
                scheme = scheme.with_role(ColorRole::SURFACE_CONTAINER_LOWEST, color);
            }
            "surface.panel" | "surface.card" | "card.surface" => {
                scheme = scheme.with_role(ColorRole::SURFACE_CONTAINER, color);
            }
            "surface.raised" | "popup.surface" => {
                scheme = scheme.with_role(ColorRole::SURFACE_CONTAINER_HIGH, color);
            }
            "field.surface" => {
                scheme = scheme.with_role(ColorRole::SURFACE_CONTAINER_HIGHEST, color);
            }
            "text.primary" | "icon.primary" | "on_surface" => {
                scheme = scheme.with_role(ColorRole::ON_SURFACE, color);
            }
            "text.secondary" | "icon.secondary" | "text.placeholder" | "on_surface_variant" => {
                scheme = scheme.with_role(ColorRole::ON_SURFACE_VARIANT, color);
            }
            "border" | "control.border" | "outline" => {
                scheme = scheme.with_role(ColorRole::OUTLINE, color);
            }
            "separator" | "popup.border" | "control.surface.border" | "outline_variant" => {
                scheme = scheme.with_role(ColorRole::OUTLINE_VARIANT, color);
            }
            "status.danger" | "status.error" | "status.error.surface" | "error" => {
                scheme = scheme.with_role(ColorRole::ERROR, color);
            }
            "on_error" => {
                scheme = scheme.with_role(ColorRole::ON_ERROR, color);
            }
            "status.success" | "success" => {
                scheme = scheme.with_role(ColorRole::SUCCESS, color);
            }
            "status.warning" | "warning" => {
                scheme = scheme.with_role(ColorRole::WARNING, color);
            }
            "scrim" => {
                scheme = scheme.with_role(ColorRole::SCRIM, color);
            }
            _ => {}
        }
    });
    scheme
}

/// Project a Bern semantic theme role name onto the derived MD3E [`Scheme`] so
/// containers, dividers, cards, backgrounds, scrollbars, and custom surfaces
/// harmonize with Material 3 Expressive components.
///
/// Returns `None` for roles that retain `SurfacePalette`'s dedicated contract
/// (such as `slider.thumb.*` or specialized glass highlights).
pub(crate) fn bern_role_color(scheme: &Scheme, role: &str) -> Option<Rgba> {
    let role_rgba = |r: ColorRole| mat_theme::rgba(scheme.get(r));
    let on_surface = role_rgba(ColorRole::ON_SURFACE);
    let primary = role_rgba(ColorRole::PRIMARY);
    let error = role_rgba(ColorRole::ERROR);
    let surface_container = role_rgba(ColorRole::SURFACE_CONTAINER);
    let surface_container_high = role_rgba(ColorRole::SURFACE_CONTAINER_HIGH);
    let surface_container_highest = role_rgba(ColorRole::SURFACE_CONTAINER_HIGHEST);

    let color = match role {
        // Core surfaces
        "surface.canvas" => role_rgba(ColorRole::SURFACE),
        "surface.host" => role_rgba(ColorRole::SURFACE_CONTAINER_LOWEST),
        "surface.panel" | "card.surface" => surface_container,
        "surface.raised" | "popup.surface" => surface_container_high,
        "field.surface" => surface_container_highest,
        "card.selected" => role_rgba(ColorRole::SECONDARY_CONTAINER),
        "control.surface" => role_rgba(ColorRole::SURFACE_CONTAINER_LOW),
        "control.surface.hover" => mat_theme::blend(
            role_rgba(ColorRole::SURFACE_CONTAINER_LOW),
            on_surface,
            0.08,
        ),
        "control.surface.pressed" => mat_theme::blend(
            role_rgba(ColorRole::SURFACE_CONTAINER_LOW),
            on_surface,
            0.12,
        ),
        "control.surface.border" | "popup.border" => role_rgba(ColorRole::OUTLINE_VARIANT),

        // Translucent state layers & structural hairlines (preserving Bern's
        // translucent state-layer contract: alpha in (0.0, 0.2) and subtle < strong).
        "hover.overlay" | "fill.subtle" => with_alpha(on_surface, 0.08),
        "pressed.overlay" | "fill.strong" => with_alpha(on_surface, 0.12),
        "disabled.surface" => with_alpha(on_surface, 0.10),
        "separator" => with_alpha(role_rgba(ColorRole::OUTLINE_VARIANT), 0.16),
        "sidebar.surface" => with_alpha(on_surface, if scheme.is_dark() { 0.06 } else { 0.04 }),

        // Text & icons
        "text.primary" | "icon.primary" => on_surface,
        "text.secondary" | "icon.secondary" => role_rgba(ColorRole::ON_SURFACE_VARIANT),
        "text.placeholder" => with_alpha(role_rgba(ColorRole::ON_SURFACE_VARIANT), 0.72),
        "disabled.foreground" => with_alpha(on_surface, 0.38),

        // Accent & selection
        "accent" | "accent.text" | "focus.indicator" | "selection.background" => primary,
        "on_accent" | "selection.foreground" => role_rgba(ColorRole::ON_PRIMARY),
        "button.prominent.hover" => {
            mat_theme::blend(primary, role_rgba(ColorRole::ON_PRIMARY), 0.08)
        }
        "button.prominent.pressed" => {
            mat_theme::blend(primary, role_rgba(ColorRole::ON_PRIMARY), 0.12)
        }
        "button.standard.hover" => with_alpha(on_surface, 0.08),
        "button.standard.pressed" => with_alpha(on_surface, 0.12),

        // Controls & media tracks
        "control.border" => role_rgba(ColorRole::OUTLINE),
        "control.track" => role_rgba(ColorRole::SURFACE_CONTAINER_HIGHEST),
        "control.thumb" => role_rgba(ColorRole::ON_PRIMARY),
        "media.track" => role_rgba(ColorRole::SURFACE_CONTAINER_HIGHEST),
        "media.played" => primary,

        // Status
        "status.error" | "status.error.surface" => error,
        "on_error" => role_rgba(ColorRole::ON_ERROR),
        "button.destructive.hover" => mat_theme::blend(error, role_rgba(ColorRole::ON_ERROR), 0.08),
        "button.destructive.pressed" => {
            mat_theme::blend(error, role_rgba(ColorRole::ON_ERROR), 0.12)
        }
        "status.success" => role_rgba(ColorRole::SUCCESS),
        "status.warning" => role_rgba(ColorRole::WARNING),

        // Scrim & glass containers
        "scrim" => with_alpha(role_rgba(ColorRole::SCRIM), 0.32),
        "glass.bg" | "glass.panel.bg" => with_alpha(surface_container_high, 0.86),
        "glass.hover" | "glass.item.hover" => with_alpha(on_surface, 0.08),
        "glass.active" | "glass.item.active" => with_alpha(on_surface, 0.12),
        "glass.border" => with_alpha(role_rgba(ColorRole::OUTLINE_VARIANT), 0.55),

        _ => return None,
    };
    Some(color)
}

/// Synchronize `gpui-kit-material`'s TLS paint scheme and schedule a safe,
/// non-reentrant `window.on_next_frame` callback to advance the global
/// `gpui-component` theme projection smoothly.
///
/// Safe to call during `Render::render`: it never mutates GPUI global state
/// synchronously while rendering.
pub(crate) fn sync_window_theme(
    dark: bool,
    seed: Option<SeedRgb>,
    window: &mut Window,
    cx: &mut App,
) {
    init_motion(cx);
    let target = scheme_for(dark, seed);

    // Update the TLS active scheme immediately (does not mutate GPUI globals)
    // so MD3E widgets rendered in this frame paint with current roles.
    let current_is_same = LAST_SYNCED_TARGET.with(|slot| *slot.borrow() == Some(target));
    if !current_is_same {
        LAST_SYNCED_TARGET.with(|slot| *slot.borrow_mut() = Some(target));
        PENDING_TARGET.with(|slot| *slot.borrow_mut() = Some(target));
        // Advance TLS paint directly without touching GPUI globals during render.
        let _ = mat_theme::apply_scheme(target, window, cx);
        schedule_component_theme_advance(window);
    } else if mat_theme::scheme() != target {
        // Transition still in flight: ensure next-frame driver is scheduled.
        PENDING_TARGET.with(|slot| *slot.borrow_mut() = Some(target));
        schedule_component_theme_advance(window);
    }
}

fn schedule_component_theme_advance(window: &mut Window) {
    let win_id = window.window_handle().window_id();
    let inserted = SCHEDULED_WINDOWS.with(|set| set.borrow_mut().insert(win_id));
    if !inserted {
        return;
    }
    window.on_next_frame(move |window, cx| {
        SCHEDULED_WINDOWS.with(|set| set.borrow_mut().remove(&win_id));
        let Some(target) = PENDING_TARGET.with(|slot| *slot.borrow()) else {
            return;
        };
        init_motion(cx);
        let running = mat_theme::advance_component_theme(target, 1.0, window, cx);
        if running {
            schedule_component_theme_advance(window);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hct_seed_generates_distinct_light_and_dark_schemes() {
        let light = scheme_for(false, Some((0x3b, 0x82, 0xf6)));
        let dark = scheme_for(true, Some((0x3b, 0x82, 0xf6)));
        assert!(!light.is_dark());
        assert!(dark.is_dark());
        assert_ne!(
            light.get(ColorRole::SURFACE),
            dark.get(ColorRole::SURFACE),
            "light and dark HCT surfaces must differ"
        );
        assert_ne!(
            light.get(ColorRole::PRIMARY),
            dark.get(ColorRole::PRIMARY),
            "light and dark HCT primary tones must adapt"
        );
    }

    #[test]
    fn runtime_palette_override_applies_to_md3e_scheme() {
        crate::theme::set_palette(
            r##"{"accent":{"light":"#112233","dark":"#445566"},"surface.canvas":{"light":"#fefefe","dark":"#101112"}}"##,
        );
        let light = scheme_for(false, None);
        let dark = scheme_for(true, None);
        assert_eq!(light.get(ColorRole::PRIMARY), Color::hex(0x112233));
        assert_eq!(dark.get(ColorRole::PRIMARY), Color::hex(0x445566));
        assert_eq!(light.get(ColorRole::SURFACE), Color::hex(0xfefefe));
        assert_eq!(dark.get(ColorRole::SURFACE), Color::hex(0x101112));
        // Clean up global TLS state for sibling tests.
        crate::theme::set_palette("");
    }
}
