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

fn is_neutral_rgb((r, g, b): SeedRgb) -> bool {
    r.max(g).max(b) - r.min(g).min(b) <= 6
}

fn variant_for_seed(rgb: SeedRgb) -> Variant {
    if is_neutral_rgb(rgb) {
        Variant::Monochrome
    } else {
        Variant::TonalSpot
    }
}

fn seed_scheme(dark: bool, rgb: SeedRgb) -> Scheme {
    SeedScheme::new(srgb_to_hex(rgb))
        .variant(variant_for_seed(rgb))
        .spec(SpecVersion::Spec2025)
        .dark(dark)
        .contrast(0.0)
        .scheme()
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
    let rev = bern_gpui::host_kit::theme::palette_revision();
    let key = (dark, seed, rev);
    SCHEME_CACHE.with(|cache| {
        if let Some(existing) = cache.borrow().get(&key) {
            return *existing;
        }
        let mut scheme = match seed {
            Some(rgb) => seed_scheme(dark, rgb),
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
/// [`Scheme`] via [`Scheme::with_role`], automatically deriving harmonized
/// accent container roles and the 5-step surface container ladder for roles
/// not explicitly overridden.
fn apply_palette_overrides(mut scheme: Scheme, dark: bool) -> Scheme {
    let mut explicit = HashSet::<ColorRole>::new();
    let mut accent_override: Option<SeedRgb> = None;

    let mut set = |scheme: &mut Scheme, role: ColorRole, color: Color| {
        *scheme = scheme.with_role(role, color);
        explicit.insert(role);
    };

    bern_gpui::host_kit::theme::for_each_palette_override(|role, (light_rgb, dark_rgb)| {
        let rgb = if dark { dark_rgb } else { light_rgb };
        let color = srgb_to_kit(rgb);
        match role {
            "accent" | "primary" => {
                set(&mut scheme, ColorRole::PRIMARY, color);
                accent_override = Some(rgb);
            }
            "accent.text" => {
                set(&mut scheme, ColorRole::PRIMARY, color);
                accent_override.get_or_insert(rgb);
            }
            "on_accent" | "on_primary" => {
                set(&mut scheme, ColorRole::ON_PRIMARY, color);
            }
            "primary_container" => {
                set(&mut scheme, ColorRole::PRIMARY_CONTAINER, color);
            }
            "on_primary_container" => {
                set(&mut scheme, ColorRole::ON_PRIMARY_CONTAINER, color);
            }
            "secondary" => {
                set(&mut scheme, ColorRole::SECONDARY, color);
            }
            "on_secondary" => {
                set(&mut scheme, ColorRole::ON_SECONDARY, color);
            }
            "secondary_container" | "selection.container" => {
                set(&mut scheme, ColorRole::SECONDARY_CONTAINER, color);
            }
            "on_secondary_container" | "selection.on_container" => {
                set(&mut scheme, ColorRole::ON_SECONDARY_CONTAINER, color);
            }
            "tertiary" => {
                set(&mut scheme, ColorRole::TERTIARY, color);
            }
            "on_tertiary" => {
                set(&mut scheme, ColorRole::ON_TERTIARY, color);
            }
            "tertiary_container" => {
                set(&mut scheme, ColorRole::TERTIARY_CONTAINER, color);
            }
            "on_tertiary_container" => {
                set(&mut scheme, ColorRole::ON_TERTIARY_CONTAINER, color);
            }
            "surface.canvas" | "background" | "canvas" | "surface" => {
                set(&mut scheme, ColorRole::SURFACE, color);
            }
            "surface.host" | "surface_container_lowest" => {
                set(&mut scheme, ColorRole::SURFACE_CONTAINER_LOWEST, color);
            }
            "surface_container_low" => {
                set(&mut scheme, ColorRole::SURFACE_CONTAINER_LOW, color);
            }
            "surface.panel" | "surface.card" | "card.surface" => {
                set(&mut scheme, ColorRole::SURFACE_CONTAINER, color);
            }
            "surface.raised" | "popup.surface" => {
                set(&mut scheme, ColorRole::SURFACE_CONTAINER_HIGH, color);
            }
            "field.surface" | "surface_container_highest" => {
                set(&mut scheme, ColorRole::SURFACE_CONTAINER_HIGHEST, color);
            }
            "surface_dim" => {
                set(&mut scheme, ColorRole::SURFACE_DIM, color);
            }
            "surface_bright" => {
                set(&mut scheme, ColorRole::SURFACE_BRIGHT, color);
            }
            "text.primary" | "icon.primary" | "on_surface" => {
                set(&mut scheme, ColorRole::ON_SURFACE, color);
            }
            "text.secondary" | "icon.secondary" | "text.placeholder" | "on_surface_variant" => {
                set(&mut scheme, ColorRole::ON_SURFACE_VARIANT, color);
            }
            "border" | "control.border" | "outline" => {
                set(&mut scheme, ColorRole::OUTLINE, color);
            }
            "separator" | "popup.border" | "control.surface.border" | "outline_variant" => {
                set(&mut scheme, ColorRole::OUTLINE_VARIANT, color);
            }
            "status.danger" | "status.error" | "status.error.surface" | "error" => {
                set(&mut scheme, ColorRole::ERROR, color);
            }
            "on_error" => {
                set(&mut scheme, ColorRole::ON_ERROR, color);
            }
            "status.success" | "success" => {
                set(&mut scheme, ColorRole::SUCCESS, color);
            }
            "status.warning" | "warning" => {
                set(&mut scheme, ColorRole::WARNING, color);
            }
            "scrim" => {
                set(&mut scheme, ColorRole::SCRIM, color);
            }
            _ => {}
        }
    });

    if let Some(accent_rgb) = accent_override
        && (!explicit.contains(&ColorRole::PRIMARY_CONTAINER)
            || !explicit.contains(&ColorRole::SECONDARY_CONTAINER))
    {
        let derived = seed_scheme(dark, accent_rgb);
        if !explicit.contains(&ColorRole::ON_PRIMARY) {
            let primary = scheme.get(ColorRole::PRIMARY);
            let candidate = derived.get(ColorRole::ON_PRIMARY);
            let on_primary = if primary.contrast(candidate) >= 3.0 {
                candidate
            } else {
                let light_ink = Color::hex(0xffffff);
                let dark_ink = Color::hex(0x111111);
                if primary.contrast(light_ink) >= primary.contrast(dark_ink) {
                    light_ink
                } else {
                    dark_ink
                }
            };
            scheme = scheme.with_role(ColorRole::ON_PRIMARY, on_primary);
        }
        for role in [
            ColorRole::PRIMARY_CONTAINER,
            ColorRole::ON_PRIMARY_CONTAINER,
            ColorRole::SECONDARY,
            ColorRole::ON_SECONDARY,
            ColorRole::SECONDARY_CONTAINER,
            ColorRole::ON_SECONDARY_CONTAINER,
            ColorRole::TERTIARY,
            ColorRole::ON_TERTIARY,
            ColorRole::TERTIARY_CONTAINER,
            ColorRole::ON_TERTIARY_CONTAINER,
        ] {
            if !explicit.contains(&role) {
                scheme = scheme.with_role(role, derived.get(role));
            }
        }
        if !explicit.contains(&ColorRole::PRIMARY_CONTAINER) {
            scheme = scheme.with_role(
                ColorRole::SELECTION,
                scheme.get(ColorRole::PRIMARY_CONTAINER),
            );
        }
    }

    let surface_overridden = explicit.contains(&ColorRole::SURFACE)
        || explicit.contains(&ColorRole::SURFACE_CONTAINER)
        || explicit.contains(&ColorRole::SURFACE_CONTAINER_HIGH);
    if surface_overridden {
        let ink = if explicit.contains(&ColorRole::ON_SURFACE) {
            scheme.get(ColorRole::ON_SURFACE)
        } else if dark {
            Color::hex(0xe6e6e6)
        } else {
            Color::hex(0x1b1b1b)
        };
        let surface = if explicit.contains(&ColorRole::SURFACE) {
            scheme.get(ColorRole::SURFACE)
        } else if explicit.contains(&ColorRole::SURFACE_CONTAINER) {
            let base = scheme.get(ColorRole::SURFACE_CONTAINER);
            let target = if dark {
                Color::hex(0x000000)
            } else {
                Color::hex(0xffffff)
            };
            base.blend(target, if dark { 0.22 } else { 0.45 })
        } else {
            let high = scheme.get(ColorRole::SURFACE_CONTAINER_HIGH);
            let target = if dark {
                Color::hex(0x000000)
            } else {
                Color::hex(0xffffff)
            };
            high.blend(target, if dark { 0.36 } else { 0.60 })
        };
        if !explicit.contains(&ColorRole::SURFACE) {
            scheme = scheme.with_role(ColorRole::SURFACE, surface);
        }

        let container = if explicit.contains(&ColorRole::SURFACE_CONTAINER) {
            scheme.get(ColorRole::SURFACE_CONTAINER)
        } else if explicit.contains(&ColorRole::SURFACE_CONTAINER_HIGH) {
            surface.blend(scheme.get(ColorRole::SURFACE_CONTAINER_HIGH), 0.5)
        } else {
            surface.blend(ink, if dark { 0.045 } else { 0.035 })
        };
        if !explicit.contains(&ColorRole::SURFACE_CONTAINER) {
            scheme = scheme.with_role(ColorRole::SURFACE_CONTAINER, container);
        }

        let high = if explicit.contains(&ColorRole::SURFACE_CONTAINER_HIGH) {
            scheme.get(ColorRole::SURFACE_CONTAINER_HIGH)
        } else {
            container.blend(ink, if dark { 0.05 } else { 0.035 })
        };
        if !explicit.contains(&ColorRole::SURFACE_CONTAINER_HIGH) {
            scheme = scheme.with_role(ColorRole::SURFACE_CONTAINER_HIGH, high);
        }

        let lowest = if dark {
            surface.blend(Color::hex(0x000000), 0.30)
        } else {
            surface.blend(Color::hex(0xffffff), 0.65)
        };
        let low = surface.blend(container, 0.5);
        let highest = high.blend(ink, if dark { 0.06 } else { 0.04 });
        let dim = if dark {
            surface.blend(Color::hex(0x000000), 0.12)
        } else {
            high.blend(ink, 0.06)
        };
        let bright = if dark {
            high.blend(ink, 0.10)
        } else {
            surface.blend(Color::hex(0xffffff), 0.35)
        };

        for (role, value) in [
            (ColorRole::SURFACE_CONTAINER_LOWEST, lowest),
            (ColorRole::SURFACE_CONTAINER_LOW, low),
            (ColorRole::SURFACE_CONTAINER_HIGHEST, highest),
            (ColorRole::SURFACE_DIM, dim),
            (ColorRole::SURFACE_BRIGHT, bright),
            (ColorRole::SURFACE_VARIANT, highest),
        ] {
            if !explicit.contains(&role) {
                scheme = scheme.with_role(role, value);
            }
        }
        if !explicit.contains(&ColorRole::SURFACE_CONTAINER_LOWEST) {
            scheme = scheme.with_role(
                ColorRole::INSET,
                scheme.get(ColorRole::SURFACE_CONTAINER_LOWEST),
            );
        }
        if !explicit.contains(&ColorRole::OUTLINE_VARIANT) {
            let outline_variant = container.blend(ink, if dark { 0.16 } else { 0.14 });
            scheme = scheme
                .with_role(ColorRole::OUTLINE_VARIANT, outline_variant)
                .with_role(ColorRole::CARD_LINE, outline_variant);
        }
        if !explicit.contains(&ColorRole::OUTLINE) {
            let outline = container.blend(ink, if dark { 0.34 } else { 0.32 });
            scheme = scheme.with_role(ColorRole::OUTLINE, outline);
        }
    }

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
        "selection.container" => role_rgba(ColorRole::SECONDARY_CONTAINER),
        "selection.on_container" => role_rgba(ColorRole::ON_SECONDARY_CONTAINER),
        "selection.container.hover" => mat_theme::blend(
            role_rgba(ColorRole::SECONDARY_CONTAINER),
            role_rgba(ColorRole::ON_SECONDARY_CONTAINER),
            0.08,
        ),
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

/// Colors for the dark floating media control overlay mounted over video
/// frames. Always derives the played-track accent from the dark MD3E scheme
/// (Tone 80) so light-mode windows retain high contrast on the dark pill bar.
pub(crate) struct MediaOverlayPalette {
    pub(crate) primary: Rgba,
    pub(crate) fg: Rgba,
    pub(crate) muted_fg: Rgba,
    pub(crate) bar_bg: Rgba,
    pub(crate) track_inactive: Rgba,
    pub(crate) hover_bg: Rgba,
}

pub(crate) fn media_overlay_palette(seed: Option<SeedRgb>) -> MediaOverlayPalette {
    let dark_scheme = scheme_for(true, seed);
    MediaOverlayPalette {
        primary: mat_theme::rgba(dark_scheme.get(ColorRole::PRIMARY)),
        fg: gpui::rgba(0xffffffff),
        muted_fg: gpui::rgba(0xffffffc4),
        bar_bg: gpui::rgba(0x141418d9),
        track_inactive: gpui::rgba(0xffffff3d),
        hover_bg: gpui::rgba(0xffffff24),
    }
}

/// Return the derived MD3E [`Scheme`] with one semantic [`ColorRole`]
/// overridden by a Bern `Rgba` value (used by scoped per-control style
/// overrides such as `Switch(look:)`).
pub(crate) fn scheme_with_role_rgba(
    dark: bool,
    seed: Option<SeedRgb>,
    role: ColorRole,
    color: Rgba,
) -> Scheme {
    let r = (color.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (color.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (color.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    scheme_for(dark, seed).with_role(role, srgb_to_kit((r, g, b)))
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

pub(crate) fn menu_bar_palette(
    dark: bool,
    seed: Option<SeedRgb>,
) -> bern_gpui::kit::MenuBarPalette {
    let scheme = scheme_for(dark, seed);
    let color = |role: ColorRole| mat_theme::rgba(scheme.get(role));
    let bar_bg = color(ColorRole::SURFACE_CONTAINER);
    let fg = color(ColorRole::ON_SURFACE);
    let fg_muted = color(ColorRole::ON_SURFACE_VARIANT);
    let mut fg_disabled = fg;
    fg_disabled.a = 0.38;
    let outline = color(ColorRole::OUTLINE_VARIANT);
    let mut divider = outline;
    divider.a = 0.55;
    let menu_bg = color(ColorRole::SURFACE_CONTAINER_HIGH);
    bern_gpui::kit::MenuBarPalette {
        bar_bg,
        fg,
        fg_muted,
        fg_disabled,
        bar_border: outline,
        menu_bg,
        menu_border: outline,
        divider,
        bar_hover: mat_theme::blend(bar_bg, fg, 0.08),
        bar_active: mat_theme::blend(bar_bg, fg, 0.12),
        item_hover: mat_theme::blend(menu_bg, fg, 0.08),
        check: color(ColorRole::PRIMARY),
    }
}

pub(crate) fn render_menu_bar_panel(
    palette: &bern_gpui::kit::MenuBarPalette,
    list: bern_gpui::El,
) -> bern_gpui::El {
    use bern_gpui::host_kit::px;
    use gpui::{InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div};

    div()
        .occlude()
        .flex()
        .flex_col()
        .min_w(px(208.0))
        .max_w(px(340.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(palette.menu_border)
        .bg(palette.menu_bg)
        .text_color(palette.fg)
        .shadow(gpui_kit_material::tokens::elevation::level3())
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .child(list)
        .into_any_element()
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
        bern_gpui::host_kit::theme::set_palette(
            r##"{"accent":{"light":"#112233","dark":"#445566"},"surface.canvas":{"light":"#fefefe","dark":"#101112"}}"##,
        );
        let light = scheme_for(false, None);
        let dark = scheme_for(true, None);
        assert_eq!(light.get(ColorRole::PRIMARY), Color::hex(0x112233));
        assert_eq!(dark.get(ColorRole::PRIMARY), Color::hex(0x445566));
        assert_eq!(light.get(ColorRole::SURFACE), Color::hex(0xfefefe));
        assert_eq!(dark.get(ColorRole::SURFACE), Color::hex(0x101112));
        // Clean up global TLS state for sibling tests.
        bern_gpui::host_kit::theme::set_palette("");
    }

    fn channel_spread(color: Color) -> f32 {
        color.r.max(color.g).max(color.b) - color.r.min(color.g).min(color.b)
    }

    #[test]
    fn neutral_seed_uses_monochrome_without_color_cast() {
        bern_gpui::host_kit::theme::set_palette("");
        for dark in [false, true] {
            let scheme = scheme_for(dark, Some((0xea, 0xea, 0xea)));
            for role in [
                ColorRole::PRIMARY,
                ColorRole::PRIMARY_CONTAINER,
                ColorRole::SECONDARY,
                ColorRole::SECONDARY_CONTAINER,
                ColorRole::TERTIARY,
                ColorRole::TERTIARY_CONTAINER,
                ColorRole::SURFACE,
                ColorRole::SURFACE_CONTAINER,
                ColorRole::SURFACE_CONTAINER_LOW,
                ColorRole::SURFACE_CONTAINER_HIGH,
                ColorRole::SURFACE_CONTAINER_HIGHEST,
                ColorRole::OUTLINE_VARIANT,
            ] {
                let spread = channel_spread(scheme.get(role));
                assert!(
                    spread <= 0.02,
                    "dark={dark} role={role:?} should stay neutral, got spread={spread} color={:?}",
                    scheme.get(role)
                );
            }
        }
    }

    #[test]
    fn colored_seed_keeps_tonal_spot_derivation() {
        bern_gpui::host_kit::theme::set_palette("");
        let rgb = (0x3b, 0x82, 0xf6);
        for dark in [false, true] {
            let actual = scheme_for(dark, Some(rgb));
            let expected = SeedScheme::new(srgb_to_hex(rgb))
                .variant(Variant::TonalSpot)
                .spec(SpecVersion::Spec2025)
                .dark(dark)
                .contrast(0.0)
                .scheme();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn partial_palette_override_harmonizes_accent_and_surface_ladder() {
        bern_gpui::host_kit::theme::set_palette(
            r##"{
                "accent": { "light": "#222222", "dark": "#EAEAEA" },
                "surface.canvas": { "light": "#F8F8F8", "dark": "#141414" },
                "surface.panel": { "light": "#F0F0F0", "dark": "#1C1C1C" },
                "surface.raised": { "light": "#E8E8E8", "dark": "#262626" },
                "text.primary": { "light": "#1A1A1A", "dark": "#ECECEC" }
            }"##,
        );
        for dark in [false, true] {
            let scheme = scheme_for(dark, None);
            for role in [
                ColorRole::PRIMARY_CONTAINER,
                ColorRole::ON_PRIMARY_CONTAINER,
                ColorRole::SECONDARY,
                ColorRole::SECONDARY_CONTAINER,
                ColorRole::TERTIARY,
                ColorRole::TERTIARY_CONTAINER,
                ColorRole::SURFACE_CONTAINER_LOWEST,
                ColorRole::SURFACE_CONTAINER_LOW,
                ColorRole::SURFACE_CONTAINER_HIGHEST,
                ColorRole::SURFACE_DIM,
                ColorRole::SURFACE_BRIGHT,
                ColorRole::OUTLINE_VARIANT,
            ] {
                let spread = channel_spread(scheme.get(role));
                assert!(
                    spread <= 0.02,
                    "dark={dark} derived {role:?} should stay neutral without baseline tint, got {:?}",
                    scheme.get(role)
                );
            }
            let lowest = scheme.get(ColorRole::SURFACE_CONTAINER_LOWEST).luminance();
            let surface = scheme.get(ColorRole::SURFACE).luminance();
            let low = scheme.get(ColorRole::SURFACE_CONTAINER_LOW).luminance();
            let container = scheme.get(ColorRole::SURFACE_CONTAINER).luminance();
            let high = scheme.get(ColorRole::SURFACE_CONTAINER_HIGH).luminance();
            let highest = scheme.get(ColorRole::SURFACE_CONTAINER_HIGHEST).luminance();
            if dark {
                assert!(
                    lowest < surface
                        && surface < low
                        && low < container
                        && container < high
                        && high < highest
                );
            } else {
                assert!(
                    lowest > surface
                        && surface > low
                        && low > container
                        && container > high
                        && high > highest
                );
            }
        }
        // Explicit overrides for container/outline must be respected untouched.
        bern_gpui::host_kit::theme::set_palette(
            r##"{
                "accent": { "light": "#222222", "dark": "#EAEAEA" },
                "primary_container": { "light": "#336699", "dark": "#224466" },
                "surface.canvas": { "light": "#F8F8F8", "dark": "#141414" },
                "outline_variant": { "light": "#AA5500", "dark": "#552200" }
            }"##,
        );
        let light = scheme_for(false, None);
        assert_eq!(
            light.get(ColorRole::PRIMARY_CONTAINER),
            Color::hex(0x336699)
        );
        assert_eq!(light.get(ColorRole::OUTLINE_VARIANT), Color::hex(0xaa5500));
        bern_gpui::host_kit::theme::set_palette("");
    }
}
