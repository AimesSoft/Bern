//! Style overrides of `style!` on buttons and sidebar items.
//!
//! Colors, borders, corners, padding, sizes and shadows become a style
//! sheet of the application's priority, one class per style and one per
//! state, so the theme's own look stays wherever a style says nothing.
//! GTK's state flags (hover, pressed, keyboard focus, disabled, selected)
//! set the state classes; looks of several states merge in the order
//! selected, hover, pressed, focus, disabled. Colors change with a short
//! CSS transition; scale, offset and opacity spring on the control's
//! motion box with the state's motion, and settle back with `settle`.

use crate::motion::{Curve, Edge, MotionBox};
use crate::theme::{self, Color};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What one state shows.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub background: Option<Color>,
    pub foreground: Option<Color>,
    pub border: Option<(Color, f64)>,
    /// A selected item filled with the color.
    pub fill: Option<Color>,
    /// A selected item marked by a bar on one edge.
    pub indicator: Option<(Color, Edge, f64)>,
    /// Blur radius, distance down, opacity.
    pub shadow: Option<(f64, f64, f64)>,
    pub scale: Option<(f64, f64)>,
    pub offset: Option<(f64, f64)>,
    pub opacity: Option<f64>,
    /// The spring of this state's transform.
    pub motion: Option<Curve>,
    /// The theme's own look in this state.
    pub system: bool,
    /// No feedback in this state.
    pub quiet: bool,
}

impl Look {
    pub const NONE: Look = Look {
        background: None,
        foreground: None,
        border: None,
        fill: None,
        indicator: None,
        shadow: None,
        scale: None,
        offset: None,
        opacity: None,
        motion: None,
        system: false,
        quiet: false,
    };
}

/// A style of one control kind, or one variant of it.
#[derive(Debug)]
pub struct StyleDef {
    /// Its class is `bern-style-<name>`.
    pub name: &'static str,
    pub base: Look,
    pub corner: Option<f64>,
    pub padding: Option<f64>,
    /// `small`, `regular`, `large` or `extra_large`.
    pub size: Option<&'static str>,
    /// Whether the style draws the control rather than keeping its look.
    pub draws: bool,
    pub hover: Option<Look>,
    pub pressed: Option<Look>,
    pub selected: Option<Look>,
    pub focus: Option<Look>,
    pub disabled: Option<Look>,
    pub settle: Option<Curve>,
}

const STATES: [&str; 5] = ["selected", "hover", "pressed", "focus", "disabled"];

impl StyleDef {
    fn state(&self, name: &str) -> Option<&Look> {
        match name {
            "selected" => self.selected.as_ref(),
            "hover" => self.hover.as_ref(),
            "pressed" => self.pressed.as_ref(),
            "focus" => self.focus.as_ref(),
            "disabled" => self.disabled.as_ref(),
            _ => None,
        }
    }

    /// Whether the style draws no surface in any state: no background,
    /// border or fill, as bare glyphs and text over a picture. Its shadow
    /// is then cast by what it shows, not by its box.
    fn bare(&self) -> bool {
        std::iter::once(&self.base)
            .chain(STATES.iter().filter_map(|state| self.state(state)))
            .all(|look| look.background.is_none() && look.border.is_none() && look.fill.is_none())
    }
}

/// A shadow cast by what is drawn: blur radius, distance down, opacity.
pub(crate) type Shadow = (f64, f64, f64);

/// Runs `draw` with `shadow` cast by what it draws (a glyph, the letters
/// of a title, a seek bar), as SwiftUI's `shadow` is, instead of by the
/// widget's box as CSS draws it.
pub(crate) fn cast(snapshot: &gtk::Snapshot, shadow: Option<Shadow>, draw: impl FnOnce()) {
    let Some((radius, y, opacity)) = shadow else {
        draw();
        return;
    };
    let color = gtk::gdk::RGBA::new(0.0, 0.0, 0.0, opacity as f32);
    snapshot.push_shadow(&[gtk::gsk::Shadow::new(color, 0.0, y as f32, radius as f32)]);
    draw();
    snapshot.pop();
}

/// The weight and size `text { … }` gives a text style: its name, one of
/// `ultralight` … `black`, and its size in points.
pub type TextStyle = (&'static str, &'static str, Option<f64>);

thread_local! {
    static STYLES: Cell<&'static [StyleDef]> = const { Cell::new(&[]) };
    static TEXT: Cell<&'static [TextStyle]> = const { Cell::new(&[]) };
    static PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
    /// Rules made at run time for values the declaration gives, such as a
    /// row height: one class per distinct body.
    static RULES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static RULE_INDEX: RefCell<std::collections::HashMap<String, usize>> =
        RefCell::new(std::collections::HashMap::new());
    /// Pooled high-priority (`APPLICATION + 2`) dynamic stylesheet shared by
    /// foreground role colors, compact color pickers, and local popover styles
    /// so widgets never add/remove individual `Display` `CssProvider`s.
    static DYNAMIC_PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
    static DYNAMIC_RULES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static DYNAMIC_INDEX: RefCell<std::collections::HashMap<String, usize>> =
        RefCell::new(std::collections::HashMap::new());
}

/// The class of a rule with this body, made the first time it is asked
/// for. Only for values written in the declaration: each new one writes
/// the style sheet again.
pub(crate) fn class_for(body: &str) -> String {
    class_with(&format!("& {{ {body} }}"))
}

/// The class of rules where `&` stands for the class's selector.
pub(crate) fn class_with(rules: &str) -> String {
    let (class, added) = RULE_INDEX.with(|index| {
        let mut index = index.borrow_mut();
        if let Some(&pos) = index.get(rules) {
            return (format!("bern-rule-{pos}"), false);
        }
        let pos = RULES.with(|existing| {
            let mut existing = existing.borrow_mut();
            let pos = existing.len();
            existing.push(rules.to_string());
            pos
        });
        index.insert(rules.to_string(), pos);
        (format!("bern-rule-{pos}"), true)
    });
    if added {
        reload();
    }
    class
}

fn build_dynamic_sheet(rules: &[String]) -> String {
    let mut css = String::new();
    for (index, template) in rules.iter().enumerate() {
        css.push_str(&template.replace('&', &format!(".bern-dyn-{index}")));
        css.push('\n');
    }
    css
}

/// Deduplicated class in the shared `APPLICATION + 2` dynamic stylesheet where
/// `&` stands for the class selector. Reloads the single shared provider only
/// when an unseen rule fingerprint is registered; widget teardown never removes
/// a display provider or triggers a global CSS cascade invalidation.
pub(crate) fn dynamic_class_with(rules: &str) -> String {
    let (class, added) = DYNAMIC_INDEX.with(|index| {
        let mut index = index.borrow_mut();
        if let Some(&pos) = index.get(rules) {
            return (format!("bern-dyn-{pos}"), false);
        }
        let pos = DYNAMIC_RULES.with(|existing| {
            let mut existing = existing.borrow_mut();
            let pos = existing.len();
            existing.push(rules.to_string());
            pos
        });
        index.insert(rules.to_string(), pos);
        (format!("bern-dyn-{pos}"), true)
    });
    if added {
        reload_dynamic();
    }
    class
}

fn reload_dynamic() {
    let css = DYNAMIC_RULES.with(|rules| build_dynamic_sheet(&rules.borrow()));
    DYNAMIC_PROVIDER.with(|provider| {
        let mut provider = provider.borrow_mut();
        let provider = provider.get_or_insert_with(|| {
            let provider = gtk::CssProvider::new();
            if let Some(display) = gtk::gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
                );
            }
            provider
        });
        provider.load_from_string(&css);
    });
}

/// The CSS weight of a text style's weight.
fn weight(name: &str) -> Option<u16> {
    Some(match name {
        "ultralight" => 100,
        "thin" => 200,
        "light" => 300,
        "regular" => 400,
        "medium" => 500,
        "semibold" => 600,
        "bold" => 700,
        "heavy" => 800,
        "black" => 900,
        _ => return None,
    })
}

/// The class a `Text` or `Label` of `style` carries for the weights of
/// `text { … }`.
pub(crate) fn text_class(style: &str) -> String {
    format!("bern-text-{style}")
}

fn shadows(look: &Look, part: Option<bool>) -> Option<String> {
    let mut shadows = Vec::new();
    if let Some((radius, y, opacity)) = look.shadow {
        shadows.push(format!("0 {y}px {radius}px rgba(0, 0, 0, {opacity})"));
    }
    if let Some((color, edge, width)) = &look.indicator {
        let offset = match edge {
            Edge::Leading => format!("{width}px 0"),
            Edge::Trailing => format!("-{width}px 0"),
            Edge::Top => format!("0 {width}px"),
            Edge::Bottom => format!("0 -{width}px"),
        };
        shadows.push(format!("inset {offset} 0 0 {}", theme::css(color, part)));
    }
    (!shadows.is_empty()).then(|| shadows.join(", "))
}

/// The declarations of one look; `base` is the style's resting look, for
/// states that show no feedback. A `bare` style's shadow is not the box's:
/// its widget casts it from its content.
fn declarations(look: &Look, base: &Look, part: Option<bool>, bare: bool) -> String {
    let mut out = String::new();
    if look.system {
        return out;
    }
    if look.quiet {
        let background = base
            .background
            .map(|color| theme::css(&color, part))
            .unwrap_or_else(|| "transparent".into());
        out.push_str(&format!(
            "background-color: {background}; background-image: none; box-shadow: none; "
        ));
        return out;
    }
    let fill = look.fill.or(look.background);
    if let Some(color) = fill {
        out.push_str(&format!(
            "background-color: {}; background-image: none; ",
            theme::css(&color, part)
        ));
    }
    let foreground = look
        .foreground
        .or_else(|| fill.and_then(|fill| theme::pair(&fill)));
    if let Some(color) = foreground {
        out.push_str(&format!("color: {}; ", theme::css(&color, part)));
    }
    if let Some((color, width)) = &look.border {
        out.push_str(&format!(
            "border: {width}px solid {}; ",
            theme::css(color, part)
        ));
    }
    let boxed = if bare {
        Look {
            shadow: None,
            ..*look
        }
    } else {
        *look
    };
    if let Some(shadows) = shadows(&boxed, part) {
        out.push_str(&format!("box-shadow: {shadows}; "));
    }
    out
}

fn size_declarations(size: &str) -> &'static str {
    match size {
        "small" => "min-height: 24px; padding: 2px 10px; font-size: smaller; ",
        "large" => "min-height: 44px; padding: 10px 22px; font-size: larger; ",
        "extra_large" => "min-height: 52px; padding: 14px 28px; font-size: x-large; ",
        _ => "",
    }
}

/// The style sheet of every style, for the current appearance and for
/// parts with an appearance of their own.
fn sheet(styles: &[StyleDef], text: &[TextStyle]) -> String {
    let dark = gtk::is_initialized() && theme::is_dark();
    sheet_for(styles, text, dark)
}

fn sheet_for(styles: &[StyleDef], text: &[TextStyle], dark: bool) -> String {
    const SHADOW_DARK: &str = "0 1px 3px rgba(0, 0, 0, 0.72), 0 0 1px rgba(0, 0, 0, 0.50)";
    const SHADOW_LIGHT: &str = "0 1px 2px rgba(255, 255, 255, 0.65), 0 1px 3px rgba(0, 0, 0, 0.24)";
    const OUTLINE_DARK: &str = "-1px -1px 0 rgba(0, 0, 0, 0.88), 0 -1px 0 rgba(0, 0, 0, 0.88), 1px -1px 0 rgba(0, 0, 0, 0.88), -1px 0 0 rgba(0, 0, 0, 0.88), 1px 0 0 rgba(0, 0, 0, 0.88), -1px 1px 0 rgba(0, 0, 0, 0.88), 0 1px 0 rgba(0, 0, 0, 0.88), 1px 1px 0 rgba(0, 0, 0, 0.88)";
    const OUTLINE_LIGHT: &str = "-1px -1px 0 rgba(255, 255, 255, 0.90), 0 -1px 0 rgba(255, 255, 255, 0.90), 1px -1px 0 rgba(255, 255, 255, 0.90), -1px 0 0 rgba(255, 255, 255, 0.90), 1px 0 0 rgba(255, 255, 255, 0.90), -1px 1px 0 rgba(255, 255, 255, 0.90), 0 1px 0 rgba(255, 255, 255, 0.90), 1px 1px 0 rgba(255, 255, 255, 0.90)";

    let default_shadow = if dark { SHADOW_DARK } else { SHADOW_LIGHT };
    let default_outline = if dark { OUTLINE_DARK } else { OUTLINE_LIGHT };
    let default_acrylic_bg = if dark {
        "rgba(30, 30, 34, 0.82)"
    } else {
        "rgba(248, 248, 250, 0.84)"
    };
    let default_solid_bg = if dark { "#222226" } else { "#f6f6f7" };
    let default_border = if dark {
        "rgba(255, 255, 255, 0.14)"
    } else {
        "rgba(0, 0, 0, 0.12)"
    };
    let default_fg = if dark {
        "rgba(255, 255, 255, 0.94)"
    } else {
        "rgba(0, 0, 0, 0.88)"
    };

    let mut css = String::from(
        // A styled sidebar row leaves its look to the content it holds.
        ".navigation-sidebar > row.bern-styled-row { padding: 0; background: none; box-shadow: none; }\n\
         .navigation-sidebar > row.bern-styled-row:focus-visible { outline-offset: -2px; }\n\
         .navigation-sidebar > row:selected .bern-sidebar-label { font-weight: 700; }\n\
         label.bern-bold, .bern-bold, .bern-bold label { font-weight: 700; }\n\
         .bern-sidebar-content { padding: 8px 10px; border-radius: 6px; min-height: 20px; }\n\
         .bern-sidebar-content.bern-hover { background-color: alpha(currentColor, 0.07); }\n\
         .bern-sidebar-content.bern-selected { background-color: alpha(currentColor, 0.1); }\n\
         .bern-sidebar-content.bern-pressed { background-color: alpha(currentColor, 0.16); }\n\
         .bern-content-button { padding: 0; min-width: 0; min-height: 0; background: none; box-shadow: none; border-radius: 0; }\n\
         .bern-content-plain:active { filter: brightness(0.85); }\n\
         window.bern-borderless { background: transparent; background-color: transparent; box-shadow: none; }\n\
         window.bern-borderless > overlay, window.bern-borderless toastoverlay, .bern-borderless-root { background: transparent; background-color: transparent; }\n\
         .bern-borderless-surface { border-radius: 12px; }\n\
         .bern-attached-bar { background: transparent; border-radius: 10px; }\n",
    );
    css.push_str(&format!(
        ".bern-borderless-surface.bern-backdrop-default {{ background-color: @window_bg_color; border: 1px solid {default_border}; color: @window_fg_color; }}\n\
         .bern-backdrop-acrylic {{ background-color: {default_acrylic_bg}; border: 1px solid {default_border}; color: {default_fg}; }}\n\
         .bern-backdrop-solid {{ background-color: {default_solid_bg}; border: 1px solid {default_border}; color: {default_fg}; }}\n\
         .bern-force-dark .bern-borderless-surface.bern-backdrop-default, .bern-force-dark.bern-borderless-surface.bern-backdrop-default {{ background-color: #242424; border: 1px solid rgba(255, 255, 255, 0.14); color: rgba(255, 255, 255, 0.94); }}\n\
         .bern-force-dark .bern-backdrop-acrylic, .bern-force-dark.bern-backdrop-acrylic {{ background-color: rgba(30, 30, 34, 0.82); border: 1px solid rgba(255, 255, 255, 0.14); color: rgba(255, 255, 255, 0.94); }}\n\
         .bern-force-dark .bern-backdrop-solid, .bern-force-dark.bern-backdrop-solid {{ background-color: #222226; border: 1px solid rgba(255, 255, 255, 0.14); color: rgba(255, 255, 255, 0.94); }}\n\
         window.bern-force-dark:not(.bern-borderless) {{ background-color: #242424; color: #ffffff; }}\n\
         window.bern-force-dark:not(.bern-borderless).bern-backdrop-acrylic {{ background-color: rgba(30, 30, 34, 0.86); }}\n\
         window.bern-force-dark:not(.bern-borderless).bern-backdrop-solid {{ background-color: #222226; }}\n\
         .bern-force-light .bern-borderless-surface.bern-backdrop-default, .bern-force-light.bern-borderless-surface.bern-backdrop-default {{ background-color: #fafafa; border: 1px solid rgba(0, 0, 0, 0.12); color: rgba(0, 0, 0, 0.88); }}\n\
         .bern-force-light .bern-backdrop-acrylic, .bern-force-light.bern-backdrop-acrylic {{ background-color: rgba(248, 248, 250, 0.84); border: 1px solid rgba(0, 0, 0, 0.12); color: rgba(0, 0, 0, 0.88); }}\n\
         .bern-force-light .bern-backdrop-solid, .bern-force-light.bern-backdrop-solid {{ background-color: #f6f6f7; border: 1px solid rgba(0, 0, 0, 0.12); color: rgba(0, 0, 0, 0.88); }}\n\
         window.bern-force-light:not(.bern-borderless) {{ background-color: #fafafa; color: rgba(0, 0, 0, 0.80); }}\n\
         window.bern-force-light:not(.bern-borderless).bern-backdrop-acrylic {{ background-color: rgba(248, 248, 250, 0.88); }}\n\
         window.bern-force-light:not(.bern-borderless).bern-backdrop-solid {{ background-color: #f6f6f7; }}\n\
         label.bern-text-effect-shadow, .bern-text-effect-shadow {{ text-shadow: {default_shadow}; }}\n\
         label.bern-text-effect-outline, .bern-text-effect-outline {{ text-shadow: {default_outline}; }}\n\
         .bern-force-dark label.bern-text-effect-shadow, .bern-force-dark .bern-text-effect-shadow, .bern-appearance-dark label.bern-text-effect-shadow, .bern-appearance-dark .bern-text-effect-shadow {{ text-shadow: {SHADOW_DARK}; }}\n\
         .bern-force-dark label.bern-text-effect-outline, .bern-force-dark .bern-text-effect-outline, .bern-appearance-dark label.bern-text-effect-outline, .bern-appearance-dark .bern-text-effect-outline {{ text-shadow: {OUTLINE_DARK}; }}\n\
         .bern-force-light label.bern-text-effect-shadow, .bern-force-light .bern-text-effect-shadow, .bern-appearance-light label.bern-text-effect-shadow, .bern-appearance-light .bern-text-effect-shadow {{ text-shadow: {SHADOW_LIGHT}; }}\n\
         .bern-force-light label.bern-text-effect-outline, .bern-force-light .bern-text-effect-outline, .bern-appearance-light label.bern-text-effect-outline, .bern-appearance-light .bern-text-effect-outline {{ text-shadow: {OUTLINE_LIGHT}; }}\n"
    ));
    css.push_str(crate::scene::SHEET);
    for (style, name, size) in text {
        let Some(weight) = weight(name) else { continue };
        css.push_str(&format!(
            ".{} {{ font-weight: {weight}; ",
            text_class(style)
        ));
        if let Some(size) = size {
            css.push_str(&format!("font-size: {size}px; "));
        }
        css.push_str("}\n");
    }
    RULES.with(|rules| {
        for (index, template) in rules.borrow().iter().enumerate() {
            css.push_str(&template.replace('&', &format!(".bern-rule-{index}")));
            css.push('\n');
        }
    });
    for (scope, part) in [
        ("", None),
        (".bern-appearance-dark ", Some(true)),
        (".bern-appearance-light ", Some(false)),
    ] {
        for style in styles {
            let class = format!("{scope}.bern-style-{}", style.name);
            let bare = style.bare();
            let mut base = declarations(&style.base, &Look::NONE, part, bare);
            if part.is_none() {
                base.push_str(
                    "transition: background-color 150ms ease-out, color 150ms ease-out, box-shadow 150ms ease-out, border-color 150ms ease-out; ",
                );
                if let Some(corner) = style.corner {
                    base.push_str(&format!("border-radius: {corner}px; "));
                }
                if let Some(size) = style.size {
                    base.push_str(size_declarations(size));
                }
                if let Some(padding) = style.padding {
                    base.push_str(&format!("padding: {padding}px; "));
                }
            }
            if !base.is_empty() {
                css.push_str(&format!("{class} {{ {base}}}\n"));
            }
            if let Some(fg) = style.base.foreground {
                let knob = theme::css(&fg, part);
                let sw_class = format!("{scope}switch.bern-switch-{}", style.name);
                let row_class = format!("{scope}.bern-switch-{} switch", style.name);
                css.push_str(&format!(
                    "{sw_class}:checked > slider, {row_class}:checked > slider {{ background-color: {knob}; }}\n"
                ));
            }
            for state in STATES {
                if let Some(look) = style.state(state) {
                    let body = declarations(look, &style.base, part, bare);
                    if !body.is_empty() {
                        css.push_str(&format!("{class}.bern-{state} {{ {body}}}\n"));
                    }
                }
            }
        }
    }
    css
}

/// Re-resolve styled descendants inside a popup that follows its window,
/// even when its trigger is nested in a part with a fixed appearance.
pub(crate) fn scoped_colors(scope: &str, dark: bool) -> String {
    let mut css = String::new();
    for style in STYLES.with(Cell::get) {
        let class = format!("{scope} .bern-style-{}", style.name);
        let bare = style.bare();
        css.push_str(&format!(
            "{class} {{ {} }}\n",
            declarations(&style.base, &Look::NONE, Some(dark), bare)
        ));
        if let Some(fg) = style.base.foreground {
            let knob = theme::css(&fg, Some(dark));
            css.push_str(&format!(
                "{scope} switch.bern-switch-{}:checked > slider, {scope} .bern-switch-{} switch:checked > slider {{ background-color: {knob}; }}\n",
                style.name, style.name
            ));
        }
        for state in STATES {
            if let Some(look) = style.state(state) {
                css.push_str(&format!(
                    "{class}.bern-{state} {{ {} }}\n",
                    declarations(look, &style.base, Some(dark), bare)
                ));
            }
        }
    }
    css
}

/// Install the styles of the application; called once at startup.
pub fn install(styles: &'static [StyleDef], text: &'static [TextStyle]) {
    STYLES.with(|cell| cell.set(styles));
    TEXT.with(|cell| cell.set(text));
    reload();
}

/// Write the style sheet again, as after the appearance changed.
pub(crate) fn reload() {
    let styles = STYLES.with(Cell::get);
    let css = sheet(styles, TEXT.with(Cell::get));
    PROVIDER.with(|provider| {
        let mut provider = provider.borrow_mut();
        let provider = provider.get_or_insert_with(|| {
            let provider = gtk::CssProvider::new();
            if let Some(display) = gtk::gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }
            provider
        });
        provider.load_from_string(&css);
    });
}

fn look_has_transform(look: &Look) -> bool {
    look.scale.is_some() || look.offset.is_some() || look.opacity.is_some()
}

/// Whether a stack surface needs an outer [`MotionBox`] wrapper: for
/// geometric transforms (e.g. `hover: scale(...)`) or to cast a bare dynamic
/// or rounded-corner shadow outside the stack's `Overflow::Hidden` clip.
pub(crate) fn stack_needs_motion(style: &StyleDef) -> bool {
    let has_transform =
        look_has_transform(&style.base) || style.hover.as_ref().is_some_and(look_has_transform);
    let has_bare_outer_shadow = style.bare()
        && (style
            .hover
            .as_ref()
            .is_some_and(|look| look.shadow.is_some())
            || (style.corner.is_some() && style.base.shadow.is_some()));
    has_transform || has_bare_outer_shadow
}

/// Resolved transform, shadow, and motion curve for a stack surface.
struct StackEffective {
    scale: (f64, f64),
    offset: (f64, f64),
    opacity: f64,
    shadow: Option<Shadow>,
    moving: Option<Curve>,
}

/// Effective transform, shadow, and motion curve for a stack surface at rest
/// or while hovered.
fn stack_effective(style: &StyleDef, hovered: bool) -> StackEffective {
    let mut scale = (1.0, 1.0);
    let mut offset = (0.0, 0.0);
    let mut opacity = 1.0;
    let mut shadow = style.base.shadow;
    let mut moving = style.base.motion;
    if !style.base.system && !style.base.quiet {
        if let Some(value) = style.base.scale {
            scale = value;
        }
        if let Some(value) = style.base.offset {
            offset = value;
        }
        if let Some(value) = style.base.opacity {
            opacity = value;
        }
    }
    if hovered && let Some(hover) = style.hover.as_ref() {
        if hover.shadow.is_some() {
            shadow = hover.shadow;
        }
        if !hover.system && !hover.quiet {
            if let Some(value) = hover.scale {
                scale = value;
            }
            if let Some(value) = hover.offset {
                offset = value;
            }
            if let Some(value) = hover.opacity {
                opacity = value;
            }
            if hover.motion.is_some() {
                moving = hover.motion;
            }
        }
    }
    StackEffective {
        scale,
        offset,
        opacity,
        shadow,
        moving,
    }
}

/// Show `style` on a surface: a stack's background, foreground and
/// corners. The corners clip what the layers draw. Without a surface of
/// its own, its shadow is cast by what its layers draw. Returns the widget
/// to place in the parent (either `widget` directly, or an outer
/// [`MotionBox`] when transforms or outer bare shadows require one).
pub(crate) fn surface(style: &'static StyleDef, widget: &crate::layout::Layers) -> gtk::Widget {
    pane_surface(style, widget);
    let motion = stack_needs_motion(style).then(|| MotionBox::wrap(widget));
    let bare = style.bare();
    if bare {
        if let Some(motion) = &motion {
            widget.set_shadow(None);
            motion.set_shadow(style.base.shadow);
        } else {
            widget.set_shadow(style.base.shadow);
        }
    } else {
        widget.set_solid(true);
    }

    let has_transform =
        look_has_transform(&style.base) || style.hover.as_ref().is_some_and(look_has_transform);
    let layer = if has_transform {
        motion.as_ref().map(|motion| motion.layer("state"))
    } else {
        None
    };

    if let Some(layer) = &layer {
        let rest = stack_effective(style, false);
        layer.sx.set(rest.scale.0);
        layer.sy.set(rest.scale.1);
        layer.x.set(rest.offset.0);
        layer.y.set(rest.offset.1);
        layer.opacity.set(rest.opacity);
    }

    if style.hover.is_some() {
        widget.set_solid(true);
        let hovered = Rc::new(Cell::new(false));
        let last: Rc<Cell<Option<Curve>>> = Rc::new(Cell::new(None));
        let weak_widget = widget.downgrade();
        let weak_motion = motion.as_ref().map(MotionBox::downgrade);
        let apply_hover: Rc<dyn Fn(bool)> = Rc::new(move |want: bool| {
            let Some(widget) = weak_widget.upgrade() else {
                return;
            };
            let enabled = widget.can_target()
                && widget.is_sensitive()
                && !widget.state_flags().contains(gtk::StateFlags::INSENSITIVE);
            let active = want && enabled;
            if hovered.replace(active) == active {
                return;
            }
            if active {
                widget.add_css_class("bern-hover");
            } else {
                widget.remove_css_class("bern-hover");
            }
            let effective = stack_effective(style, active);
            if bare {
                if let Some(motion) = weak_motion.as_ref().and_then(|weak| weak.upgrade()) {
                    motion.set_shadow(effective.shadow);
                } else {
                    widget.set_shadow(effective.shadow);
                }
            }
            if let Some(layer) = &layer {
                let curve = if crate::motion::reduced() {
                    None
                } else if active {
                    if effective.moving.is_some() {
                        last.set(effective.moving);
                    }
                    effective.moving.or(style.settle).or(last.get())
                } else {
                    style.settle.or(last.get())
                };
                let to = |spring: &crate::motion::Spring, value: f64| {
                    if (spring.target() - value).abs() > f64::EPSILON {
                        spring.to(value, curve, None);
                    }
                };
                to(&layer.sx, effective.scale.0);
                to(&layer.sy, effective.scale.1);
                to(&layer.x, effective.offset.0);
                to(&layer.y, effective.offset.1);
                to(&layer.opacity, effective.opacity);
            }
        });

        let controller = gtk::EventControllerMotion::new();
        let on_enter = Rc::clone(&apply_hover);
        controller.connect_enter(move |_, _, _| on_enter(true));
        let on_leave = Rc::clone(&apply_hover);
        controller.connect_leave(move |_| on_leave(false));
        widget.add_controller(controller);

        let on_target = Rc::clone(&apply_hover);
        widget.connect_notify_local(Some("can-target"), move |widget, _| {
            if !widget.can_target() {
                on_target(false);
            }
        });
        let on_sensitive = Rc::clone(&apply_hover);
        widget.connect_notify_local(Some("sensitive"), move |widget, _| {
            if !widget.is_sensitive() {
                on_sensitive(false);
            }
        });
        let on_flags = Rc::clone(&apply_hover);
        widget.connect_state_flags_changed(move |widget, _| {
            if widget.state_flags().contains(gtk::StateFlags::INSENSITIVE) {
                on_flags(false);
            }
        });
        let on_unmap = Rc::clone(&apply_hover);
        widget.connect_unmap(move |_| on_unmap(false));
    }

    match motion {
        Some(motion) => motion.upcast(),
        None => widget.clone().upcast(),
    }
}

pub(crate) fn pane_surface(style: &'static StyleDef, widget: &impl IsA<gtk::Widget>) {
    widget.add_css_class(&format!("bern-style-{}", style.name));
    if style.corner.is_some() {
        widget.set_overflow(gtk::Overflow::Hidden);
    }
}

/// Show `style` on a control: `states` is the widget whose GTK state flags
/// say which states hold, `styled` the widget that draws the look, and
/// `motion` the box its transform springs on.
pub(crate) fn apply(
    style: &'static StyleDef,
    states: &gtk::Widget,
    styled: &gtk::Widget,
    motion: &MotionBox,
) {
    styled.add_css_class(&format!("bern-style-{}", style.name));
    let layer = motion.layer("state");
    // A bare control's shadow is cast by its glyph or text, drawn by its
    // motion box, as on the other targets; CSS would shade its box.
    let casting = style.bare().then(|| motion.downgrade());
    if casting.is_some() {
        motion.set_shadow(style.base.shadow);
    }
    let last: Rc<Cell<Option<Curve>>> = Rc::new(Cell::new(None));
    let shown: Rc<RefCell<[bool; 5]>> = Rc::new(RefCell::new([false; 5]));
    let update = {
        let styled = styled.clone();
        move |flags: gtk::StateFlags| {
            let held = [
                flags.contains(gtk::StateFlags::SELECTED)
                    || flags.contains(gtk::StateFlags::CHECKED),
                flags.contains(gtk::StateFlags::PRELIGHT),
                flags.contains(gtk::StateFlags::ACTIVE),
                flags.contains(gtk::StateFlags::FOCUS_VISIBLE),
                flags.contains(gtk::StateFlags::INSENSITIVE),
            ];
            if *shown.borrow() == held {
                return;
            }
            *shown.borrow_mut() = held;
            for (state, on) in STATES.iter().zip(held) {
                let class = format!("bern-{state}");
                if on {
                    styled.add_css_class(&class);
                } else {
                    styled.remove_css_class(&class);
                }
            }
            let looks: Vec<&Look> = std::iter::once(&style.base)
                .chain(
                    STATES
                        .iter()
                        .zip(held)
                        .filter(|(_, on)| *on)
                        .filter_map(|(state, _)| style.state(state)),
                )
                .collect();
            if let Some(motion) = casting.as_ref().and_then(|motion| motion.upgrade()) {
                motion.set_shadow(looks.iter().rev().find_map(|look| look.shadow));
            }
            let mut scale = (1.0, 1.0);
            let mut offset = (0.0, 0.0);
            let mut opacity = 1.0;
            for look in &looks {
                if look.system || look.quiet {
                    continue;
                }
                if let Some(value) = look.scale {
                    scale = value;
                }
                if let Some(value) = look.offset {
                    offset = value;
                }
                if let Some(value) = look.opacity {
                    opacity = value;
                }
            }
            // The motion of the topmost state that moves; back at rest,
            // `settle`.
            let moving = looks.iter().rev().find_map(|look| look.motion);
            let curve = moving.or(style.settle).or(last.get());
            if moving.is_some() {
                last.set(moving);
            }
            let to = |spring: &crate::motion::Spring, value: f64| {
                if (spring.target() - value).abs() > f64::EPSILON {
                    spring.to(value, curve, None);
                }
            };
            to(&layer.sx, scale.0);
            to(&layer.sy, scale.1);
            to(&layer.x, offset.0);
            to(&layer.y, offset.1);
            to(&layer.opacity, opacity);
        }
    };
    let update = Rc::new(update);
    update(states.state_flags());
    let changed = Rc::clone(&update);
    let handler =
        states.connect_state_flags_changed(move |widget, _| changed(widget.state_flags()));
    let watched = states.downgrade();
    crate::reactive::on_cleanup(move || {
        if let Some(widget) = watched.upgrade() {
            widget.disconnect(handler);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCENT: Color = Color::Role("accent");

    fn style(name: &'static str, base: Look) -> StyleDef {
        StyleDef {
            name,
            base,
            corner: None,
            padding: None,
            size: None,
            draws: true,
            hover: None,
            pressed: None,
            selected: None,
            focus: None,
            disabled: None,
            settle: None,
        }
    }

    #[test]
    fn sizes_set_height_padding_and_font() {
        assert_eq!(
            size_declarations("small"),
            "min-height: 24px; padding: 2px 10px; font-size: smaller; "
        );
        assert!(size_declarations("extra_large").starts_with("min-height: 52px; "));
        assert_eq!(size_declarations("regular"), "");
    }

    #[test]
    fn shadows_and_indicators_share_the_box_shadow() {
        let shadow = Look {
            shadow: Some((8.0, 2.0, 0.2)),
            ..Look::NONE
        };
        assert_eq!(
            shadows(&shadow, None).as_deref(),
            Some("0 2px 8px rgba(0, 0, 0, 0.2)")
        );
        let bar = |edge| Look {
            indicator: Some((ACCENT, edge, 3.0)),
            ..Look::NONE
        };
        for (edge, offset) in [
            (Edge::Leading, "3px 0"),
            (Edge::Trailing, "-3px 0"),
            (Edge::Top, "0 3px"),
            (Edge::Bottom, "0 -3px"),
        ] {
            assert_eq!(
                shadows(&bar(edge), None),
                Some(format!("inset {offset} 0 0 @accent_bg_color"))
            );
        }
        let both = Look {
            shadow: shadow.shadow,
            ..bar(Edge::Leading)
        };
        assert_eq!(
            shadows(&both, None).as_deref(),
            Some("0 2px 8px rgba(0, 0, 0, 0.2), inset 3px 0 0 0 @accent_bg_color")
        );
        assert_eq!(shadows(&Look::NONE, None), None);
    }

    #[test]
    fn looks_declare_fill_text_and_border() {
        let accent = Look {
            background: Some(ACCENT),
            border: Some((Color::Role("control.border"), 1.0)),
            ..Look::NONE
        };
        assert_eq!(
            declarations(&accent, &Look::NONE, None, false),
            "background-color: @accent_bg_color; background-image: none; color: @accent_fg_color; border: 1px solid alpha(@window_fg_color, 0.15); "
        );
        // A selected fill covers the background; a foreground of its own
        // wins over the fill's pair.
        let selected = Look {
            background: Some(Color::Role("surface.panel")),
            fill: Some(Color::Role("status.error")),
            foreground: Some(Color::Role("text.primary")),
            ..Look::NONE
        };
        assert_eq!(
            declarations(&selected, &Look::NONE, None, false),
            "background-color: @error_bg_color; background-image: none; color: @window_fg_color; "
        );
        let panel = Look {
            background: Some(Color::Role("surface.panel")),
            ..Look::NONE
        };
        assert_eq!(
            declarations(&panel, &Look::NONE, None, false),
            "background-color: @card_bg_color; background-image: none; "
        );
    }

    #[test]
    fn system_and_quiet_states() {
        let base = Look {
            background: Some(Color::Role("surface.panel")),
            ..Look::NONE
        };
        let system = Look {
            system: true,
            background: Some(ACCENT),
            ..Look::NONE
        };
        assert_eq!(declarations(&system, &base, None, false), "");
        // No feedback: the resting background, nothing drawn over it.
        let quiet = Look {
            quiet: true,
            background: Some(ACCENT),
            ..Look::NONE
        };
        assert_eq!(
            declarations(&quiet, &base, None, false),
            "background-color: @card_bg_color; background-image: none; box-shadow: none; "
        );
        assert_eq!(
            declarations(&quiet, &Look::NONE, None, false),
            "background-color: transparent; background-image: none; box-shadow: none; "
        );
    }

    #[test]
    fn the_sheet_has_a_rule_per_style_and_state() {
        let mut pill = style(
            "pill",
            Look {
                background: Some(ACCENT),
                ..Look::NONE
            },
        );
        pill.corner = Some(12.0);
        pill.size = Some("small");
        pill.padding = Some(4.0);
        pill.hover = Some(Look {
            background: Some(Color::Role("status.success")),
            ..Look::NONE
        });
        pill.pressed = Some(Look {
            system: true,
            ..Look::NONE
        });
        let css = sheet(&[pill, style("plain", Look::NONE)], &[]);
        let rule = |selector: &str| {
            css.lines()
                .find(|line| line.starts_with(&format!("{selector} {{")))
                .map(str::to_string)
        };
        let base = rule(".bern-style-pill").expect("the pill's rule");
        assert!(base.starts_with(
            ".bern-style-pill { background-color: @accent_bg_color; background-image: none; color: @accent_fg_color; transition: "
        ));
        // The declared padding comes after the size's.
        assert!(base.ends_with(
            "border-radius: 12px; min-height: 24px; padding: 2px 10px; font-size: smaller; padding: 4px; }"
        ));
        assert_eq!(
            rule(".bern-style-pill.bern-hover").as_deref(),
            Some(
                ".bern-style-pill.bern-hover { background-color: @success_bg_color; background-image: none; }"
            )
        );
        // A state with the theme's own look adds no rule.
        assert_eq!(rule(".bern-style-pill.bern-pressed"), None);
        // Parts with an appearance of their own restate only the colors.
        assert_eq!(
            rule(".bern-appearance-dark .bern-style-pill").as_deref(),
            Some(
                ".bern-appearance-dark .bern-style-pill { background-color: @accent_bg_color; background-image: none; color: @accent_fg_color; }"
            )
        );
        assert!(rule(".bern-style-plain").is_some_and(|rule| rule.contains("transition: ")));
        assert_eq!(rule(".bern-appearance-light .bern-style-plain"), None);
    }

    /// A style without a surface in any state casts its shadow from what
    /// it shows; one with a surface keeps the box's shadow.
    #[test]
    fn a_bare_style_leaves_its_shadow_to_the_content() {
        let shadow = Some((3.0, 1.0, 0.9));
        let mut glyph = style(
            "glyph",
            Look {
                shadow,
                foreground: Some(Color::Role("text.primary")),
                ..Look::NONE
            },
        );
        glyph.pressed = Some(Look {
            scale: Some((0.9, 0.9)),
            ..Look::NONE
        });
        assert!(glyph.bare());
        let mut card = style(
            "card",
            Look {
                shadow,
                ..Look::NONE
            },
        );
        card.hover = Some(Look {
            background: Some(Color::Role("fill.subtle")),
            ..Look::NONE
        });
        assert!(!card.bare());
        let css = sheet(&[glyph, card], &[]);
        let rule = |selector: &str| {
            css.lines()
                .find(|line| line.starts_with(&format!("{selector} {{")))
                .unwrap_or_default()
                .to_string()
        };
        assert!(!rule(".bern-style-glyph").contains("0 1px 3px"));
        assert!(rule(".bern-style-card").contains("box-shadow: 0 1px 3px rgba(0, 0, 0, 0.9); "));
    }

    #[test]
    fn dynamic_sheet_deduplicates_fingerprints_and_formats_selectors() {
        let rules = vec![
            "&, & label, & image { color: @window_fg_color; }".to_string(),
            "& > contents { background-color: rgb(10, 20, 30); }".to_string(),
        ];
        let css = build_dynamic_sheet(&rules);
        assert!(css.contains(
            ".bern-dyn-0, .bern-dyn-0 label, .bern-dyn-0 image { color: @window_fg_color; }"
        ));
        assert!(css.contains(".bern-dyn-1 > contents { background-color: rgb(10, 20, 30); }"));
    }

    #[test]
    fn stack_hover_scale_and_shadow_gate_motion_wrapper_and_resolve_looks() {
        let plain_card = StyleDef {
            name: "stackPlain",
            base: Look {
                background: Some(Color::Role("surface.panel")),
                ..Look::NONE
            },
            corner: Some(8.0),
            padding: None,
            size: None,
            draws: true,
            hover: Some(Look {
                background: Some(Color::Role("fill.subtle")),
                ..Look::NONE
            }),
            pressed: None,
            selected: None,
            focus: None,
            disabled: None,
            settle: None,
        };
        let static_bare_shadow = StyleDef {
            name: "stackBareStatic",
            base: Look {
                shadow: Some((10.0, 2.0, 0.45)),
                ..Look::NONE
            },
            corner: None,
            padding: None,
            size: None,
            draws: false,
            hover: None,
            pressed: None,
            selected: None,
            focus: None,
            disabled: None,
            settle: None,
        };
        let poster_hover = StyleDef {
            name: "stackPoster",
            base: Look::NONE,
            corner: Some(10.0),
            padding: None,
            size: None,
            draws: false,
            hover: Some(Look {
                scale: Some((1.03, 1.03)),
                shadow: Some((16.0, 6.0, 0.3)),
                motion: Some((0.22, 0.85)),
                ..Look::NONE
            }),
            pressed: None,
            selected: None,
            focus: None,
            disabled: None,
            settle: Some((0.22, 0.85)),
        };
        let surface_hover = StyleDef {
            name: "stackSurfaceHover",
            base: Look {
                background: Some(Color::Role("surface.panel")),
                shadow: Some((4.0, 1.0, 0.12)),
                ..Look::NONE
            },
            corner: Some(12.0),
            padding: None,
            size: None,
            draws: true,
            hover: Some(Look {
                scale: Some((1.02, 1.02)),
                shadow: Some((18.0, 6.0, 0.28)),
                motion: Some((0.22, 0.85)),
                ..Look::NONE
            }),
            pressed: None,
            selected: None,
            focus: None,
            disabled: None,
            settle: Some((0.22, 0.85)),
        };
        let rounded_bare_shadow = StyleDef {
            name: "stackRoundedBare",
            base: Look {
                shadow: Some((8.0, 2.0, 0.2)),
                ..Look::NONE
            },
            corner: Some(10.0),
            padding: None,
            size: None,
            draws: false,
            hover: None,
            pressed: None,
            selected: None,
            focus: None,
            disabled: None,
            settle: None,
        };

        assert!(!stack_needs_motion(&plain_card));
        assert!(!stack_needs_motion(&static_bare_shadow));
        assert!(stack_needs_motion(&poster_hover));
        assert!(stack_needs_motion(&surface_hover));
        assert!(stack_needs_motion(&rounded_bare_shadow));

        let rest = stack_effective(&poster_hover, false);
        assert_eq!(rest.scale, (1.0, 1.0));
        assert_eq!(rest.shadow, None);

        let hover = stack_effective(&poster_hover, true);
        assert_eq!(hover.scale, (1.03, 1.03));
        assert_eq!(hover.shadow, Some((16.0, 6.0, 0.3)));
        assert_eq!(hover.moving, Some((0.22, 0.85)));

        let surf_rest = stack_effective(&surface_hover, false);
        assert_eq!(surf_rest.scale, (1.0, 1.0));
        assert_eq!(surf_rest.shadow, Some((4.0, 1.0, 0.12)));

        let surf_hover = stack_effective(&surface_hover, true);
        assert_eq!(surf_hover.scale, (1.02, 1.02));
        assert_eq!(surf_hover.shadow, Some((18.0, 6.0, 0.28)));

        // A bare stack leaves hover shadows to MotionBox; a surfaced stack emits CSS box-shadow.
        let css = sheet_for(&[poster_hover, surface_hover], &[], false);
        assert!(!css.contains(".bern-style-stackPoster.bern-hover"));
        assert!(css.contains(
            ".bern-style-stackSurfaceHover.bern-hover { box-shadow: 0 6px 18px rgba(0, 0, 0, 0.28); }"
        ));
    }
}
