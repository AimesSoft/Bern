//! Unified self-drawn color palette over [`bern_theme::Snapshot`].
//!
//! Both Web and GPUI (and any future self-drawn canvas renderer) resolve
//! colors through [`SurfacePalette`], eliminating drift between targets:
//!
//! - Translucent neutral overlays, fills, hairlines, and the default sidebar
//!   tint derive from `text.primary` with identical alpha steps so cards,
//!   hover states, and sidebars blend smoothly over blurred backdrops while
//!   preserving contrast on plain light/dark canvases.
//! - Slider thumbs use pure white pills with subtle hairline outlines and
//!   elevation shadows in both light and dark modes.
//! - Runtime palette overrides (`WindowSet(palette:)`) apply identically
//!   before derived fallbacks.

use crate::ir::{ColorValue, Rgba8};
use bern_theme::{ContrastPolicy, Mode, RECIPES, Snapshot, Srgb};
use std::collections::BTreeMap;

/// Translucent alpha channels for neutral tints derived from `text.primary`.
pub const HOVER_OVERLAY_ALPHA: u8 = 15; // ~5.9%
pub const PRESSED_OVERLAY_ALPHA: u8 = 31; // ~12.2%
pub const DISABLED_SURFACE_ALPHA: u8 = 13; // ~5.1%
pub const SEPARATOR_ALPHA: u8 = 31; // ~12.2%
pub const SIDEBAR_LIGHT_ALPHA: u8 = 9; // ~3.5%
pub const SIDEBAR_DARK_ALPHA: u8 = 12; // ~4.7%

/// Translucent glass-like surface tokens for inline controls, fields, cards,
/// and floating popups. Inline surfaces remain crisp on plain canvases, while
/// `popup` uses a more transparent tint tuned to pair with real-time Gaussian
/// [`crate::BackdropBlur`] behind floating overlays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TranslucentSurfaces {
    pub control: Rgba8,
    pub control_hover: Rgba8,
    pub control_pressed: Rgba8,
    pub control_border: Rgba8,
    pub field: Rgba8,
    pub card: Rgba8,
    pub card_selected: Rgba8,
    pub popup: Rgba8,
    pub popup_border: Rgba8,
}

pub const TRANSLUCENT_SURFACES_LIGHT: TranslucentSurfaces = TranslucentSurfaces {
    control: Rgba8::new(255, 255, 255, 160),         // ~62.7%
    control_hover: Rgba8::new(242, 242, 247, 200),   // ~78.4%
    control_pressed: Rgba8::new(226, 226, 234, 222), // ~87.1%
    control_border: Rgba8::new(0, 0, 0, 31),         // ~12.2%
    field: Rgba8::new(255, 255, 255, 150),           // ~58.8%
    card: Rgba8::new(255, 255, 255, 156),            // ~61.2%
    card_selected: Rgba8::new(255, 255, 255, 232),   // ~91.0%
    popup: Rgba8::new(250, 250, 253, 194),           // ~76.1%, paired with real-time backdrop blur
    popup_border: Rgba8::new(0, 0, 0, 32),           // ~12.5%
};

pub const TRANSLUCENT_SURFACES_DARK: TranslucentSurfaces = TranslucentSurfaces {
    control: Rgba8::new(255, 255, 255, 24),         // ~9.4%
    control_hover: Rgba8::new(255, 255, 255, 41),   // ~16.1%
    control_pressed: Rgba8::new(255, 255, 255, 58), // ~22.7%
    control_border: Rgba8::new(255, 255, 255, 36),  // ~14.1%
    field: Rgba8::new(255, 255, 255, 18),           // ~7.1%
    card: Rgba8::new(255, 255, 255, 16),            // ~6.3%
    card_selected: Rgba8::new(255, 255, 255, 38),   // ~14.9%
    popup: Rgba8::new(26, 26, 32, 184),             // ~72.2%, paired with real-time backdrop blur
    popup_border: Rgba8::new(255, 255, 255, 42),    // ~16.5%
};

/// Frosted glass surface tokens (`glass: true`), shared across self-drawn targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassTokens {
    pub background: Rgba8,
    pub hover: Rgba8,
    pub active: Rgba8,
    pub border: Rgba8,
    pub shadow: Rgba8,
    pub panel_background: Rgba8,
    pub panel_shadow: Rgba8,
    pub item_hover: Rgba8,
    pub item_active: Rgba8,
}

pub const DEFAULT_GLASS_LIGHT: GlassTokens = GlassTokens {
    background: Rgba8::new(255, 255, 255, 166),
    hover: Rgba8::new(255, 255, 255, 204),
    active: Rgba8::new(238, 238, 242, 219),
    border: Rgba8::new(0, 0, 0, 26),
    shadow: Rgba8::new(0, 0, 0, 20),
    panel_background: Rgba8::new(250, 250, 252, 194),
    panel_shadow: Rgba8::new(0, 0, 0, 46),
    item_hover: Rgba8::new(0, 0, 0, 15),
    item_active: Rgba8::new(0, 0, 0, 28),
};

pub const DEFAULT_GLASS_DARK: GlassTokens = GlassTokens {
    background: Rgba8::new(20, 20, 24, 133),
    hover: Rgba8::new(36, 36, 42, 163),
    active: Rgba8::new(50, 50, 58, 184),
    border: Rgba8::new(255, 255, 255, 41),
    shadow: Rgba8::new(0, 0, 0, 71),
    panel_background: Rgba8::new(22, 22, 26, 184),
    panel_shadow: Rgba8::new(0, 0, 0, 140),
    item_hover: Rgba8::new(255, 255, 255, 31),
    item_active: Rgba8::new(255, 255, 255, 51),
};

/// Resolved self-drawn palette for one mode, contrast policy, and seed.
#[derive(Clone, Debug)]
pub struct SurfacePalette {
    snapshot: Snapshot,
    overrides: BTreeMap<String, (Rgba8, Rgba8)>,
}

impl SurfacePalette {
    pub fn from_snapshot(snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            overrides: BTreeMap::new(),
        }
    }

    pub fn generate(seed: Option<Srgb>, mode: Mode, contrast: ContrastPolicy) -> Self {
        Self::from_snapshot(bern_theme::generate(seed, mode, contrast))
    }

    /// Attach runtime role overrides (`WindowSet(palette:)`: role -> `(light, dark)`).
    pub fn with_overrides(mut self, overrides: BTreeMap<String, (Rgba8, Rgba8)>) -> Self {
        self.overrides = overrides;
        self
    }

    pub fn set_overrides(&mut self, overrides: BTreeMap<String, (Rgba8, Rgba8)>) {
        self.overrides = overrides;
    }

    pub fn mode(&self) -> Mode {
        self.snapshot.mode
    }

    pub fn is_dark(&self) -> bool {
        self.snapshot.mode == Mode::Dark
    }

    pub fn contrast(&self) -> ContrastPolicy {
        self.snapshot.contrast
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn glass(&self) -> GlassTokens {
        if self.is_dark() {
            DEFAULT_GLASS_DARK
        } else {
            DEFAULT_GLASS_LIGHT
        }
    }

    pub fn surfaces(&self) -> TranslucentSurfaces {
        if self.is_dark() {
            TRANSLUCENT_SURFACES_DARK
        } else {
            TRANSLUCENT_SURFACES_LIGHT
        }
    }

    /// Look up the canonical role name for a self-drawn recipe slot.
    ///
    /// Maps standard inline controls, input fields, segmented controls, chips,
    /// and floating popups/dialogs onto translucent glass-like surface tokens
    /// so blurred backdrops bleed softly through without losing legibility on
    /// plain light/dark canvases.
    pub fn slot_role(recipe: &str, state: &str, slot: &str) -> &'static str {
        match (recipe, state, slot) {
            ("button.standard", "rest", "background") => return "control.surface",
            ("button.standard", "hover", "background") => return "control.surface.hover",
            ("button.standard", "pressed", "background") => return "control.surface.pressed",
            ("button.standard", "rest" | "hover" | "pressed", "border") => {
                return "control.surface.border";
            }
            ("field", "rest" | "focus" | "error", "background") => return "field.surface",
            ("field", "rest", "border") => return "control.surface.border",
            ("menu", "popup", "background") | ("dialog", "open", "background") => {
                return "popup.surface";
            }
            ("menu", "popup", "border") | ("dialog", "open", "border") => return "popup.border",
            ("segmented", "rest", "track") => return "card.surface",
            ("segmented", "rest" | "selected", "border") => return "control.surface.border",
            ("segmented", "selected", "background") => return "card.selected",
            ("chip", "rest", "background") => return "control.surface",
            ("chip", "rest", "border") => return "control.surface.border",
            ("chip", "hover", "background") => return "control.surface.hover",
            _ => {}
        }
        RECIPES
            .iter()
            .find(|candidate| candidate.name == recipe)
            .and_then(|recipe| {
                let find = |state: &str| {
                    recipe.state(state).and_then(|state| {
                        state
                            .slots
                            .iter()
                            .find(|(name, _)| *name == slot)
                            .map(|(_, role)| *role)
                    })
                };
                find(state).or_else(|| find("rest"))
            })
            .unwrap_or("transparent")
    }

    /// Resolve a semantic role name to an 8-bit RGBA color, returning `None` if unknown.
    pub fn try_role(&self, role: &str) -> Option<Rgba8> {
        if role == "transparent" {
            return Some(Rgba8::TRANSPARENT);
        }
        if let Some((light, dark)) = self.overrides.get(role) {
            return Some(if self.is_dark() { *dark } else { *light });
        }

        if role == "selection.on_container" {
            return Some(self.role("text.primary"));
        }
        if role == "selection.container" || role == "selection.container.hover" {
            let accent = self.role("accent");
            let base = self.role("surface.panel");
            let t = if role == "selection.container" {
                0.26_f32
            } else {
                0.34_f32
            };
            let mix = |a: u8, b: u8| (f32::from(a) * (1.0 - t) + f32::from(b) * t).round() as u8;
            return Some(Rgba8::new(
                mix(base.r, accent.r),
                mix(base.g, accent.g),
                mix(base.b, accent.b),
                255,
            ));
        }

        // Canonical derived aliases shared by Web and GPUI.
        let mapped = match role {
            "fill.subtle" => "hover.overlay",
            "fill.strong" => "pressed.overlay",
            "selection.background" => "accent",
            "selection.foreground" => "on_accent",
            other => other,
        };
        if let Some((light, dark)) = self.overrides.get(mapped) {
            return Some(if self.is_dark() { *dark } else { *light });
        }

        // Self-drawn slider vertical-pill tokens: solid pure white thumb with
        // subtle dark outline and soft elevation shadow in both light and dark.
        match mapped {
            "slider.thumb" => return Some(Rgba8::WHITE),
            "slider.thumb.border" => {
                return Some(if self.is_dark() {
                    Rgba8::new(0, 0, 0, 56) // ~22%
                } else {
                    Rgba8::new(0, 0, 0, 36) // ~14%
                });
            }
            "slider.thumb.shadow" => {
                return Some(if self.is_dark() {
                    Rgba8::new(0, 0, 0, 102) // ~40%
                } else {
                    Rgba8::new(0, 0, 0, 46) // ~18%
                });
            }
            "sidebar.surface" => {
                let base = self.text_primary_srgb();
                let alpha = if self.is_dark() {
                    SIDEBAR_DARK_ALPHA
                } else {
                    SIDEBAR_LIGHT_ALPHA
                };
                return Some(Rgba8::from_srgb(base, alpha));
            }
            "control.surface" => return Some(self.surfaces().control),
            "control.surface.hover" => return Some(self.surfaces().control_hover),
            "control.surface.pressed" => return Some(self.surfaces().control_pressed),
            "control.surface.border" => return Some(self.surfaces().control_border),
            "field.surface" => return Some(self.surfaces().field),
            "card.surface" => return Some(self.surfaces().card),
            "card.selected" => return Some(self.surfaces().card_selected),
            "popup.surface" => return Some(self.surfaces().popup),
            "popup.border" => return Some(self.surfaces().popup_border),
            "glass.bg" => return Some(self.glass().background),
            "glass.hover" => return Some(self.glass().hover),
            "glass.active" => return Some(self.glass().active),
            "glass.border" => return Some(self.glass().border),
            "glass.shadow" => return Some(self.glass().shadow),
            "glass.panel.bg" => return Some(self.glass().panel_background),
            "glass.panel.shadow" => return Some(self.glass().panel_shadow),
            "glass.item.hover" => return Some(self.glass().item_hover),
            "glass.item.active" => return Some(self.glass().item_active),
            _ => {}
        }

        // Translucent neutral tints over `text.primary` so cards, hover rows,
        // pressed fills, and hairlines blend over blurred backdrops while
        // keeping neutral steps on plain canvases.
        if let Some(alpha) = match mapped {
            "hover.overlay" => Some(HOVER_OVERLAY_ALPHA),
            "pressed.overlay" => Some(PRESSED_OVERLAY_ALPHA),
            "disabled.surface" => Some(DISABLED_SURFACE_ALPHA),
            "separator" => Some(SEPARATOR_ALPHA),
            _ => None,
        } {
            let base = self.text_primary_srgb();
            return Some(Rgba8::from_srgb(base, alpha));
        }

        self.snapshot
            .tokens
            .iter()
            .find(|token| token.name == mapped)
            .map(|token| Rgba8::from_srgb(token.color, token.alpha))
    }

    /// Resolve a role name, falling back to diagnostic magenta on unknown names.
    pub fn role(&self, role: &str) -> Rgba8 {
        self.try_role(role)
            .unwrap_or(Rgba8::new(0xff, 0x00, 0xff, 0xff))
    }

    /// Resolve a recipe slot directly to RGBA.
    pub fn slot(&self, recipe: &str, state: &str, slot: &str) -> Rgba8 {
        self.role(Self::slot_role(recipe, state, slot))
    }

    /// Resolve any [`ColorValue`] in the Surface IR.
    pub fn resolve(&self, value: ColorValue) -> Rgba8 {
        match value {
            ColorValue::Transparent => Rgba8::TRANSPARENT,
            ColorValue::Role(role) => self.role(role),
            ColorValue::RoleAlpha(role, alpha) => self.role(role).with_alpha_f32(alpha),
            ColorValue::Recipe {
                recipe,
                state,
                slot,
            } => self.slot(recipe, state, slot),
            ColorValue::Fixed { light, dark } => {
                if self.is_dark() {
                    dark
                } else {
                    light
                }
            }
            ColorValue::Rgba(rgba) => rgba,
        }
    }

    /// All resolved CSS-exportable surface tokens (`(name, rgba)`) in deterministic order.
    pub fn resolved_tokens(&self) -> Vec<(&'static str, Rgba8)> {
        let mut out = Vec::with_capacity(self.snapshot.tokens.len() + 21);
        for token in &self.snapshot.tokens {
            out.push((token.name, self.role(token.name)));
        }
        for extra in [
            "fill.subtle",
            "fill.strong",
            "selection.background",
            "selection.foreground",
            "selection.container",
            "selection.on_container",
            "selection.container.hover",
            "sidebar.surface",
            "control.surface",
            "control.surface.hover",
            "control.surface.pressed",
            "control.surface.border",
            "field.surface",
            "card.surface",
            "card.selected",
            "popup.surface",
            "popup.border",
            "slider.thumb",
            "slider.thumb.border",
            "slider.thumb.shadow",
            "glass.bg",
            "glass.hover",
            "glass.active",
            "glass.border",
            "glass.shadow",
            "glass.panel.bg",
            "glass.panel.shadow",
            "glass.item.hover",
            "glass.item.active",
        ] {
            out.push((extra, self.role(extra)));
        }
        out
    }

    fn text_primary_srgb(&self) -> Srgb {
        self.snapshot
            .token("text.primary")
            .unwrap_or(if self.is_dark() {
                Srgb::WHITE
            } else {
                Srgb::BLACK
            })
    }
}
