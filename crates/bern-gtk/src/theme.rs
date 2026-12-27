//! Colors of semantic roles, and the accent and appearance chosen at run
//! time.
//!
//! Colors come from libadwaita: a role names one of its named colors (with
//! the opacity libadwaita itself uses for dimmed text and subtle fills), so
//! roles follow the system's appearance, contrast and accent. Drawings and
//! style overrides resolve roles the same way. A part with its own
//! `appearance` resolves the neutral roles from libadwaita 1.5's light or
//! dark palette instead of the window's.

use adw::prelude::*;
use std::cell::{Cell, RefCell};

/// A color of a style or drawing: a role, or a fixed pair for light and
/// dark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    Role(&'static str),
    Fixed((u8, u8, u8), (u8, u8, u8)),
}

/// A role as a libadwaita named color and an opacity.
fn named(role: &str) -> (&'static str, f64) {
    match role {
        "surface.canvas" => ("window_bg_color", 1.0),
        "surface.panel" => ("card_bg_color", 1.0),
        "surface.raised" => ("popover_bg_color", 1.0),
        "text.primary" | "icon.primary" | "selection.foreground" => ("window_fg_color", 1.0),
        "text.secondary" | "icon.secondary" => ("window_fg_color", 0.55),
        "text.placeholder" | "disabled.foreground" => ("window_fg_color", 0.5),
        "accent" => ("accent_bg_color", 1.0),
        "on_accent" => ("accent_fg_color", 1.0),
        "status.success" => ("success_bg_color", 1.0),
        "status.warning" => ("warning_bg_color", 1.0),
        "status.error" => ("error_bg_color", 1.0),
        "on_error" => ("error_fg_color", 1.0),
        "control.border" | "control.track" | "fill.strong" => ("window_fg_color", 0.15),
        "control.thumb" => ("view_bg_color", 1.0),
        "focus.indicator" => ("accent_color", 0.5),
        "selection.background" => ("accent_bg_color", 0.25),
        "selection.container" => ("accent_bg_color", 0.25),
        "selection.on_container" => ("window_fg_color", 1.0),
        "selection.container.hover" => ("accent_bg_color", 0.32),
        "disabled.surface" => ("window_fg_color", 0.05),
        "fill.subtle" => ("window_fg_color", 0.07),
        _ => ("window_fg_color", 1.0),
    }
}

/// libadwaita 1.5's own values of the neutral named colors, for parts
/// with an appearance of their own: `(name, light, dark)` as RGBA.
const PALETTE: &[(&str, [f64; 4], [f64; 4])] = &[
    (
        "window_bg_color",
        [0.980, 0.980, 0.980, 1.0],
        [0.141, 0.141, 0.141, 1.0],
    ),
    (
        "window_fg_color",
        [0.0, 0.0, 0.0, 0.8],
        [1.0, 1.0, 1.0, 1.0],
    ),
    (
        "view_bg_color",
        [1.0, 1.0, 1.0, 1.0],
        [0.118, 0.118, 0.118, 1.0],
    ),
    ("view_fg_color", [0.0, 0.0, 0.0, 0.8], [1.0, 1.0, 1.0, 1.0]),
    ("card_bg_color", [1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 0.08]),
    ("card_fg_color", [0.0, 0.0, 0.0, 0.8], [1.0, 1.0, 1.0, 1.0]),
    (
        "popover_bg_color",
        [1.0, 1.0, 1.0, 1.0],
        [0.220, 0.220, 0.220, 1.0],
    ),
    (
        "popover_fg_color",
        [0.0, 0.0, 0.0, 0.8],
        [1.0, 1.0, 1.0, 1.0],
    ),
    (
        "headerbar_bg_color",
        [0.922, 0.922, 0.922, 1.0],
        [0.188, 0.188, 0.188, 1.0],
    ),
];

fn palette(name: &str, dark: bool) -> Option<[f64; 4]> {
    PALETTE
        .iter()
        .find(|(candidate, _, _)| *candidate == name)
        .map(|(_, light, night)| if dark { *night } else { *light })
}

fn css_rgba([r, g, b, a]: [f64; 4]) -> String {
    format!(
        "rgba({}, {}, {}, {:.3})",
        (r * 255.0).round(),
        (g * 255.0).round(),
        (b * 255.0).round(),
        a
    )
}

/// A color as a CSS expression for GTK's style sheets; `part` is the
/// appearance of the part it shows in, when it has one.
pub(crate) fn css(color: &Color, part: Option<bool>) -> String {
    match color {
        Color::Role(role) => {
            if let Some((light, dark)) =
                CUSTOM_PALETTE.with(|palette| palette.borrow().get(*role).copied())
            {
                return css(&Color::Fixed(light, dark), part);
            }
            let (name, alpha) = named(role);
            match part.and_then(|dark| palette(name, dark)) {
                Some([r, g, b, a]) => css_rgba([r, g, b, a * alpha]),
                None if alpha >= 1.0 => format!("@{name}"),
                None => format!("alpha(@{name}, {alpha})"),
            }
        }
        Color::Fixed(light, dark) => {
            let (r, g, b) = if part.unwrap_or_else(is_dark) {
                *dark
            } else {
                *light
            };
            format!("rgb({r}, {g}, {b})")
        }
    }
}

/// The color text and icons take on `background`, when the background is a
/// role with a pair.
pub(crate) fn pair(background: &Color) -> Option<Color> {
    match background {
        Color::Role("accent") => Some(Color::Role("on_accent")),
        Color::Role("status.error") => Some(Color::Role("on_error")),
        Color::Role("selection.container") | Color::Role("selection.container.hover") => {
            Some(Color::Role("selection.on_container"))
        }
        _ => None,
    }
}

pub fn is_dark() -> bool {
    adw::StyleManager::default().is_dark()
}

/// The appearance of the part `widget` shows in: `Some(true)` inside a
/// dark part, `Some(false)` inside a light one.
pub(crate) fn part_of(widget: &gtk::Widget) -> Option<bool> {
    let mut current = Some(widget.clone());
    while let Some(widget) = current {
        if widget.has_css_class("bern-appearance-window") {
            if let Some(root) = widget.root() {
                let root_widget: gtk::Widget = root.upcast();
                if root_widget.has_css_class("bern-force-dark") {
                    return Some(true);
                }
                if root_widget.has_css_class("bern-force-light") {
                    return Some(false);
                }
            }
            return Some(is_dark());
        }
        if widget.has_css_class("bern-appearance-dark") || widget.has_css_class("bern-force-dark") {
            return Some(true);
        }
        if widget.has_css_class("bern-appearance-light") || widget.has_css_class("bern-force-light")
        {
            return Some(false);
        }
        current = widget.parent();
    }
    None
}

/// A color as RGBA for drawing in `widget`.
pub fn rgba(color: &Color, widget: &gtk::Widget) -> gtk::gdk::RGBA {
    let part = part_of(widget);
    match color {
        Color::Role(role) => {
            if let Some((light, dark)) =
                CUSTOM_PALETTE.with(|palette| palette.borrow().get(*role).copied())
            {
                return rgba(&Color::Fixed(light, dark), widget);
            }
            let (name, alpha) = named(role);
            let base = match part.and_then(|dark| palette(name, dark)) {
                Some([r, g, b, a]) => gtk::gdk::RGBA::new(r as f32, g as f32, b as f32, a as f32),
                None => lookup(widget, name),
            };
            gtk::gdk::RGBA::new(
                base.red(),
                base.green(),
                base.blue(),
                base.alpha() * alpha as f32,
            )
        }
        Color::Fixed(light, dark) => {
            let (r, g, b) = if part.unwrap_or_else(is_dark) {
                *dark
            } else {
                *light
            };
            gtk::gdk::RGBA::new(
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                1.0,
            )
        }
    }
}

/// A libadwaita named color as the style machinery resolves it now.
#[allow(deprecated)]
fn lookup(widget: &gtk::Widget, name: &str) -> gtk::gdk::RGBA {
    widget
        .style_context()
        .lookup_color(name)
        .or_else(|| {
            palette(name, is_dark())
                .map(|[r, g, b, a]| gtk::gdk::RGBA::new(r as f32, g as f32, b as f32, a as f32))
        })
        .unwrap_or(gtk::gdk::RGBA::new(0.5, 0.5, 0.5, 1.0))
}

// MARK: - Theme changes

thread_local! {
    static TICK: crate::reactive::Version = crate::reactive::Version::new();
    static WATCHING: Cell<bool> = const { Cell::new(false) };
}

/// Record a dependency on the colors behind the roles: the system's
/// appearance, contrast and accent, and the application's choices.
pub fn track() {
    watch();
    TICK.with(crate::reactive::Version::track);
}

fn bump() {
    TICK.with(crate::reactive::Version::bump);
}

/// Notify theme-tracking observers (e.g. after a per-window appearance flip).
pub(crate) fn notify_changed() {
    glib::idle_add_local_once(bump);
}

pub(crate) fn watch() {
    if WATCHING.with(|watching| watching.replace(true)) {
        return;
    }
    let manager = adw::StyleManager::default();
    manager.connect_dark_notify(|_| {
        crate::style::reload();
        reload_accent();
        crate::host::sync_app_icon();
        // After GTK restyled with the new colors.
        glib::idle_add_local_once(bump);
    });
    manager.connect_high_contrast_notify(|_| {
        glib::idle_add_local_once(bump);
    });
}

// MARK: - Accent and appearance chosen at run time

/// A fixed color for light and for dark.
type Pair = ((u8, u8, u8), (u8, u8, u8));

/// The accents of `style!`, by enum variant: `(variant, light, dark)`.
pub type Accents = &'static [(u32, (u8, u8, u8), (u8, u8, u8))];

thread_local! {
    static CUSTOM_PALETTE: RefCell<std::collections::BTreeMap<String, Pair>> = const { RefCell::new(std::collections::BTreeMap::new()) };
    static CHOICE_ACCENT: RefCell<Option<Pair>> = const { RefCell::new(None) };
    static DYNAMIC_COLOR: Cell<bool> = const { Cell::new(true) };
    static FALLBACK_ACCENT: Cell<Option<Pair>> = const { Cell::new(None) };
    static ACCENT_CSS: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
    static FONT_FAMILY: RefCell<String> = const { RefCell::new(String::new()) };
    static FONT_CSS: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

fn luminance((r, g, b): (u8, u8, u8)) -> f64 {
    let channel = |value: u8| {
        let value = f64::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// Mix `color` toward `toward` by `amount`.
fn mix((r, g, b): (u8, u8, u8), toward: f64, amount: f64) -> (u8, u8, u8) {
    let channel =
        |value: u8| (f64::from(value) + (toward * 255.0 - f64::from(value)) * amount).round() as u8;
    (channel(r), channel(g), channel(b))
}

/// CSS that sets libadwaita's named `colors`, each a name and a value.
///
/// Libadwaita's rules read CSS variables since 1.6. Its own stylesheet takes
/// them from the named colors, but a distribution's may set them outright,
/// as Ubuntu's Yaru does, so each color is set both ways. GTK before 4.16
/// has no variables.
pub(crate) fn named_colors(colors: &[(&str, String)]) -> String {
    colors_sheet(colors, gtk::check_version(4, 16, 0).is_none())
}

fn colors_sheet(colors: &[(&str, String)], variables: bool) -> String {
    let mut css = String::new();
    for (name, value) in colors {
        css.push_str(&format!("@define-color {name} {value};\n"));
    }
    if variables && !colors.is_empty() {
        css.push_str(":root {\n");
        for (name, value) in colors {
            css.push_str(&format!("  --{}: {value};\n", name.replace('_', "-")));
            // Yaru's own names for the same colors.
            let yaru: &[&str] = match *name {
                "accent_bg_color" => &["--yaru-accent-bg-color"],
                "accent_color" => &[
                    "--yaru-accent-color",
                    "--yaru-link-color",
                    "--yaru-link-visited-color",
                ],
                _ => &[],
            };
            for variable in yaru {
                css.push_str(&format!("  {variable}: {value};\n"));
            }
        }
        css.push_str("}\n");
    }
    css
}

fn effective_accent(
    palette: &std::collections::BTreeMap<String, Pair>,
    choice: Option<Pair>,
    dynamic_color: bool,
    fallback: Option<Pair>,
) -> Option<Pair> {
    palette
        .get("accent")
        .copied()
        .or(choice)
        .or(if dynamic_color { None } else { fallback })
}

fn build_accent_css(
    palette: &std::collections::BTreeMap<String, Pair>,
    choice: Option<Pair>,
    dynamic_color: bool,
    fallback: Option<Pair>,
    night: bool,
    variables: bool,
) -> String {
    let rgb = |(r, g, b): (u8, u8, u8)| format!("rgb({r}, {g}, {b})");
    let mut colors: Vec<(&str, String)> = Vec::new();
    if let Some((light, dark)) = effective_accent(palette, choice, dynamic_color, fallback) {
        let background = if night { dark } else { light };
        // Text in the accent color stays readable on the window: a
        // little darker on light windows, lighter on dark ones.
        let text = if night {
            mix(background, 1.0, 0.3)
        } else {
            mix(background, 0.0, 0.2)
        };
        let foreground = if luminance(background) > 0.4 {
            "rgba(0, 0, 0, 0.8)"
        } else {
            "#ffffff"
        };
        colors.push(("accent_bg_color", rgb(background)));
        colors.push(("accent_color", rgb(text)));
        colors.push(("accent_fg_color", foreground.to_string()));
        // Breeze/KDE GTK theme aliases for selection and focus decorations.
        colors.push(("theme_selected_bg_color", rgb(background)));
        colors.push(("theme_selected_fg_color", foreground.to_string()));
        colors.push(("theme_selected_bg_color_breeze", rgb(background)));
        colors.push(("theme_selected_fg_color_breeze", foreground.to_string()));
        colors.push(("theme_button_decoration_focus_breeze", rgb(text)));
        colors.push(("theme_button_decoration_hover_breeze", rgb(text)));
        colors.push(("theme_button_decoration_focus_backdrop_breeze", rgb(text)));
        colors.push(("theme_button_decoration_hover_backdrop_breeze", rgb(text)));
        colors.push(("theme_unfocused_selected_bg_color_breeze", rgb(background)));
        colors.push((
            "theme_button_foreground_active_breeze",
            foreground.to_string(),
        ));
    }
    let mut css = String::new();
    for (role, (light, dark)) in palette.iter() {
        let color = if night { *dark } else { *light };
        let token = role.replace('.', "_");
        css.push_str(&format!(
            "@define-color bern_palette_{token} {};\n",
            rgb(color)
        ));
        if role == "accent" {
            // `effective_accent()` already emitted the contrast-adjusted
            // `accent_color` and Breeze decoration aliases above.
            continue;
        }
        let aliases: &[&str] = match role.as_str() {
            "surface.canvas" => &["window_bg_color"],
            "surface.panel" => &["card_bg_color", "view_bg_color"],
            "surface.raised" => &["popover_bg_color"],
            "surface.host" => &["headerbar_bg_color"],
            "on_accent" => &[
                "accent_fg_color",
                "theme_selected_fg_color",
                "theme_selected_fg_color_breeze",
                "theme_button_foreground_active_breeze",
            ],
            "text.primary" => &[
                "window_fg_color",
                "card_fg_color",
                "view_fg_color",
                "popover_fg_color",
            ],
            _ => &[],
        };
        for alias in aliases {
            colors.push((*alias, rgb(color)));
        }
    }
    css.push_str(&colors_sheet(&colors, variables));
    css
}

fn reload_accent() {
    let dynamic_color = DYNAMIC_COLOR.with(|value| value.get());
    let fallback = FALLBACK_ACCENT.with(|accent| accent.get());
    let css = CUSTOM_PALETTE.with(|palette| {
        CHOICE_ACCENT.with(|choice| {
            build_accent_css(
                &palette.borrow(),
                *choice.borrow(),
                dynamic_color,
                fallback,
                is_dark(),
                gtk::check_version(4, 16, 0).is_none(),
            )
        })
    });
    ACCENT_CSS.with(|provider| {
        let mut provider = provider.borrow_mut();
        let provider = provider.get_or_insert_with(|| {
            let provider = gtk::CssProvider::new();
            if let Some(display) = gtk::gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
                );
            }
            provider
        });
        provider.load_from_string(&css);
    });
}

/// Follow the system accent at runtime (`WindowSet(dynamic_color:)`), or
/// fall back to the application's configured brand/Adwaita accent when disabled.
pub(crate) fn set_dynamic_color(enabled: bool) {
    watch();
    let changed = DYNAMIC_COLOR.with(|value| value.replace(enabled) != enabled);
    if changed {
        reload_accent();
        crate::style::reload();
        reload_popover_parts();
        glib::idle_add_local_once(bump);
    }
}

pub(crate) fn set_fallback_accent(accent: Pair) {
    let changed = FALLBACK_ACCENT.with(|value| value.replace(Some(accent)) != Some(accent));
    if changed && !DYNAMIC_COLOR.with(|value| value.get()) {
        reload_accent();
        crate::style::reload();
        reload_popover_parts();
        glib::idle_add_local_once(bump);
    }
}

fn update_choice_accent(accents: Accents, variant: Option<u32>) -> bool {
    let chosen = variant.and_then(|variant| {
        accents
            .iter()
            .find(|(candidate, _, _)| *candidate == variant)
            .map(|(_, light, dark)| (*light, *dark))
    });
    CHOICE_ACCENT.with(|accent| accent.replace(chosen) != chosen)
}

/// Show the accent of `variant` from `accents`, or the system's.
pub(crate) fn set_accent(accents: Accents, variant: Option<u32>) {
    watch();
    if update_choice_accent(accents, variant) {
        reload_accent();
        glib::idle_add_local_once(bump);
    }
}

/// `light`, `dark`, or anything else for the system's appearance.
pub(crate) fn set_appearance(name: &str) {
    watch();
    // The development override stays in charge.
    if std::env::var_os("BERN_APPEARANCE").is_some() {
        return;
    }
    let scheme = match name {
        "light" => adw::ColorScheme::ForceLight,
        "dark" => adw::ColorScheme::ForceDark,
        _ => adw::ColorScheme::Default,
    };
    let manager = adw::StyleManager::default();
    if manager.color_scheme() != scheme {
        manager.set_color_scheme(scheme);
    }
}

fn css_escape_font_family(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch.is_control() {
            continue;
        }
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            _ => out.push(ch),
        }
    }
    out
}

fn font_family_sheet(family: &str) -> String {
    let trimmed = family.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let escaped = css_escape_font_family(trimmed);
    format!(
        "window.bern-custom-font {{ font-family: '{escaped}'; }}\n\
         window.bern-custom-font .monospace, window.bern-custom-font .bern-text-code {{ font-family: monospace; }}\n"
    )
}

/// Apply or clear the window-wide font family (`WindowSet(font_family:)`).
/// Empty string restores the platform default with no active CSS rules.
pub(crate) fn set_font_family(name: &str) {
    let trimmed = name.trim();
    let changed = FONT_FAMILY.with(|current| {
        let mut current = current.borrow_mut();
        if current.as_str() == trimmed {
            false
        } else {
            current.clear();
            current.push_str(trimmed);
            true
        }
    });
    if changed {
        let css = font_family_sheet(trimmed);
        FONT_CSS.with(|provider| {
            let mut provider = provider.borrow_mut();
            if css.is_empty() {
                if let Some(existing) = provider.as_ref() {
                    existing.load_from_string("");
                }
            } else {
                let target = provider.get_or_insert_with(|| {
                    let provider = gtk::CssProvider::new();
                    if let Some(display) = gtk::gdk::Display::default() {
                        gtk::style_context_add_provider_for_display(
                            &display,
                            &provider,
                            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION - 2,
                        );
                    }
                    provider
                });
                target.load_from_string(&css);
            }
        });
    }
    let active = !trimmed.is_empty();
    for toplevel in gtk::Window::list_toplevels() {
        if let Ok(window) = toplevel.downcast::<gtk::Window>() {
            if window.has_css_class("bern-overlay") {
                continue;
            }
            if active {
                window.add_css_class("bern-custom-font");
            } else {
                window.remove_css_class("bern-custom-font");
            }
        }
    }
}

// MARK: - Parts with an appearance of their own

/// Names that keep following the window: the accent the application or
/// the system chose.
const LIVE: &[&str] = &["accent_bg_color", "accent_fg_color", "accent_color"];

fn resource(path: &str) -> Option<String> {
    gio::resources_lookup_data(path, gio::ResourceLookupFlags::NONE)
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// `@define-color name value;` lines.
fn definitions(css: &str, into: &mut std::collections::HashMap<String, String>) {
    for line in css.lines() {
        if let Some(rest) = line.trim().strip_prefix("@define-color ")
            && let Some((name, value)) = rest.split_once(char::is_whitespace)
        {
            into.insert(
                name.to_string(),
                value.trim().trim_end_matches(';').trim().to_string(),
            );
        }
    }
}

/// `text` with every `@name` it uses replaced by its value, but for the
/// accent, which stays live.
fn resolve(text: &str, names: &std::collections::HashMap<String, String>, depth: usize) -> String {
    let mut out = String::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if c != '@' {
            out.push(c);
            continue;
        }
        let start = at + 1;
        let mut end = start;
        while let Some((index, next)) = chars.peek().copied() {
            if next.is_ascii_alphanumeric() || next == '_' {
                end = index + next.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        let name = &text[start..end];
        match names.get(name) {
            Some(value) if depth < 8 && !LIVE.contains(&name) => {
                out.push_str(&resolve(value, names, depth + 1));
            }
            _ => {
                out.push('@');
                out.push_str(name);
            }
        }
    }
    out
}

/// Split a selector list at the commas outside parentheses.
fn selectors(list: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for (index, c) in list.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(list[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(list[start..].trim());
    parts
}

/// Pre-parsed libadwaita base stylesheet so `base.css` is read and tokenized
/// at most once per process instead of re-parsed on every part/popover/tint.
struct ParsedAdwaita {
    dark_names: std::collections::HashMap<String, String>,
    light_names: std::collections::HashMap<String, String>,
    root_vars_dark: String,
    root_vars_light: String,
    non_root_blocks: Vec<(Vec<String>, String)>,
    has_non_root_at_refs: bool,
    accent_blocks: Vec<(Vec<String>, String)>,
}

fn strip_css_comments(input: &str) -> String {
    let mut css = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(open) = rest.find("/*") {
        css.push_str(&rest[..open]);
        rest = rest[open..]
            .find("*/")
            .map_or("", |close| &rest[open + close + 2..]);
    }
    css.push_str(rest);
    css
}

fn parse_blocks(css: &str) -> Vec<(Vec<String>, String)> {
    let mut blocks = Vec::new();
    let mut text = css;
    loop {
        let text_trimmed = text.trim_start();
        if text_trimmed.is_empty() {
            break;
        }
        text = text_trimmed;
        if text.starts_with("@define-color") {
            text = text.find(';').map_or("", |end| &text[end + 1..]);
            continue;
        }
        let Some(open) = text.find('{') else { break };
        let head = text[..open].trim();
        let mut depth = 0;
        let mut close = None;
        for (index, c) in text[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + index);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(close) = close else { break };
        let body = &text[open + 1..close];
        text = &text[close + 1..];
        if head.starts_with('@') {
            continue;
        }
        let sels: Vec<String> = selectors(head)
            .into_iter()
            .filter(|selector| !selector.is_empty())
            .map(str::to_string)
            .collect();
        if !sels.is_empty() {
            blocks.push((sels, body.to_string()));
        }
    }
    blocks
}

fn body_uses_non_live_at(body: &str, names: &std::collections::HashMap<String, String>) -> bool {
    let mut chars = body.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if c != '@' {
            continue;
        }
        let start = at + 1;
        let mut end = start;
        while let Some((index, next)) = chars.peek().copied() {
            if next.is_ascii_alphanumeric() || next == '_' {
                end = index + next.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        let name = &body[start..end];
        if !LIVE.contains(&name) && names.contains_key(name) {
            return true;
        }
    }
    false
}

fn collect_accent_names(
    dark_names: &std::collections::HashMap<String, String>,
    light_names: &std::collections::HashMap<String, String>,
) -> std::collections::HashSet<String> {
    let mut set: std::collections::HashSet<String> =
        ["accent_bg_color", "accent_color", "accent_fg_color"]
            .into_iter()
            .map(str::to_string)
            .collect();
    loop {
        let mut added = false;
        for table in [dark_names, light_names] {
            for (name, value) in table {
                if set.contains(name) {
                    continue;
                }
                if body_uses_any_at_name(value, &set) {
                    set.insert(name.clone());
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }
    set
}

fn body_uses_any_at_name(body: &str, names: &std::collections::HashSet<String>) -> bool {
    let mut chars = body.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if ch != '@' {
            continue;
        }
        let start = at + 1;
        let mut end = start;
        while let Some((index, next)) = chars.peek().copied() {
            if next.is_ascii_alphanumeric() || next == '_' {
                end = index + next.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        if names.contains(&body[start..end]) {
            return true;
        }
    }
    false
}

impl ParsedAdwaita {
    fn from_sheets(base: &str, defaults_dark: &str, defaults_light: &str) -> Self {
        let mut dark_names = std::collections::HashMap::new();
        definitions(base, &mut dark_names);
        definitions(defaults_dark, &mut dark_names);

        let mut light_names = std::collections::HashMap::new();
        definitions(base, &mut light_names);
        definitions(defaults_light, &mut light_names);

        let base_blocks = parse_blocks(&strip_css_comments(base));
        let dark_def_blocks = parse_blocks(&strip_css_comments(defaults_dark));
        let light_def_blocks = parse_blocks(&strip_css_comments(defaults_light));

        let accent_names = collect_accent_names(&dark_names, &light_names);
        let mut root_vars_dark = String::new();
        let mut root_vars_light = String::new();
        let mut non_root_blocks = Vec::new();
        let mut has_non_root_at_refs = false;
        let mut accent_blocks = Vec::new();

        for (sels, body) in base_blocks {
            if sels.iter().all(|s| s == ":root") {
                root_vars_dark.push_str(&resolve(&body, &dark_names, 0));
                root_vars_light.push_str(&resolve(&body, &light_names, 0));
                continue;
            }
            if !has_non_root_at_refs
                && (body_uses_non_live_at(&body, &dark_names)
                    || body_uses_non_live_at(&body, &light_names))
            {
                has_non_root_at_refs = true;
            }
            if body_uses_any_at_name(&body, &accent_names) {
                accent_blocks.push((sels.clone(), body.clone()));
            }
            non_root_blocks.push((sels, body));
        }
        for (sels, body) in dark_def_blocks {
            if sels.iter().all(|s| s == ":root") {
                root_vars_dark.push_str(&resolve(&body, &dark_names, 0));
            }
        }
        for (sels, body) in light_def_blocks {
            if sels.iter().all(|s| s == ":root") {
                root_vars_light.push_str(&resolve(&body, &light_names, 0));
            }
        }

        Self {
            dark_names,
            light_names,
            root_vars_dark,
            root_vars_light,
            non_root_blocks,
            has_non_root_at_refs,
            accent_blocks,
        }
    }

    fn scoped_sheet(&self, dark: bool, scope: &str, supports_css_vars: bool) -> String {
        let names = if dark {
            &self.dark_names
        } else {
            &self.light_names
        };
        let root_vars = if dark {
            &self.root_vars_dark
        } else {
            &self.root_vars_light
        };
        let window_fg = names
            .get("window_fg_color")
            .map(|value| resolve(value, names, 0))
            .unwrap_or_else(|| "white".into());
        let mut out = String::new();
        if supports_css_vars && !root_vars.trim().is_empty() {
            out.push_str(&format!("{scope} {{ color: {window_fg}; {root_vars} }}\n"));
            // On libadwaita 1.6+ / GTK 4.16+, all theme colors flow through CSS
            // custom properties on `:root`; setting them on `{scope}` re-themes
            // the entire subtree without duplicating thousands of selectors.
            if !self.has_non_root_at_refs {
                return out;
            }
        } else {
            out.push_str(&format!("{scope} {{ color: {window_fg}; }}\n"));
        }
        for (sels, body) in &self.non_root_blocks {
            let scoped: Vec<String> = sels
                .iter()
                .map(|selector| format!("{scope} {selector}"))
                .collect();
            out.push_str(&format!(
                "{} {{{}}}\n",
                scoped.join(", "),
                resolve(body, names, 0)
            ));
        }
        out
    }

    fn tint_sheet(&self, dark: bool, class: &str, color: &str, foreground: &str) -> String {
        let mut css = format!(
            ".{class} {{ --accent-bg-color: {color}; --accent-color: {color}; --accent-fg-color: {foreground}; --accent-standalone-color: {color}; --yaru-accent-bg-color: {color}; --yaru-accent-color: {color}; }}\n"
        );
        if self.accent_blocks.is_empty() {
            return css;
        }
        let names = if dark {
            &self.dark_names
        } else {
            &self.light_names
        };
        for (sels, body) in &self.accent_blocks {
            let scoped: Vec<String> = sels
                .iter()
                .map(|selector| format!(".{class} {selector}"))
                .collect();
            let resolved = resolve(body, names, 0)
                .replace("@accent_bg_color", color)
                .replace("@accent_color", color)
                .replace("@accent_fg_color", foreground);
            css.push_str(&format!("{} {{{resolved}}}\n", scoped.join(", ")));
        }
        css
    }
}

thread_local! {
    static PARSED_ADWAITA: RefCell<Option<Option<ParsedAdwaita>>> = const { RefCell::new(None) };
    static SCOPED_CACHE: RefCell<std::collections::HashMap<(bool, String), String>> =
        RefCell::new(std::collections::HashMap::new());
    static POPOVER_PARTS: RefCell<Vec<(bool, gtk::CssProvider)>> = const { RefCell::new(Vec::new()) };
}

fn with_parsed_adwaita<R>(f: impl FnOnce(Option<&ParsedAdwaita>) -> R) -> R {
    PARSED_ADWAITA.with(|cell| {
        let mut guard = cell.borrow_mut();
        let entry = guard.get_or_insert_with(|| {
            let base = resource("/org/gnome/Adwaita/styles/base.css")?;
            let dark = resource("/org/gnome/Adwaita/styles/defaults-dark.css")?;
            let light = resource("/org/gnome/Adwaita/styles/defaults-light.css")?;
            Some(ParsedAdwaita::from_sheets(&base, &dark, &light))
        });
        f(entry.as_ref())
    })
}

/// libadwaita's own rules for the descendants of `scope`, with the named
/// colors of the other appearance: the part looks as the whole window would
/// in that appearance.
fn part_sheet(dark: bool) -> String {
    scoped_part_sheet(
        dark,
        if dark {
            ".bern-appearance-dark"
        } else {
            ".bern-appearance-light"
        },
    )
}

pub(crate) fn scoped_part_sheet(dark: bool, scope: &str) -> String {
    let key = (dark, scope.to_string());
    if let Some(cached) = SCOPED_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let supports_css_vars = gtk::check_version(4, 16, 0).is_none();
    let sheet = with_parsed_adwaita(|parsed| {
        parsed
            .map(|parsed| parsed.scoped_sheet(dark, scope, supports_css_vars))
            .unwrap_or_default()
    });
    SCOPED_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, sheet.clone());
    });
    sheet
}

/// Install a shared reusable popover appearance class (`.bern-popover-dark` or
/// `.bern-popover-light`) once per appearance at `APPLICATION + 2` so popovers
/// with `window_theme` or local `appearance` never add per-widget `CssProvider`s.
pub(crate) fn use_popover_appearance(dark: bool) -> &'static str {
    let class = if dark {
        "bern-popover-dark"
    } else {
        "bern-popover-light"
    };
    let exists = POPOVER_PARTS.with(|parts| parts.borrow().iter().any(|(mode, _)| *mode == dark));
    if exists {
        return class;
    }
    let scope = format!(".{class}");
    let css = scoped_part_sheet(dark, &scope) + &crate::style::scoped_colors(&scope, dark);
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
        );
    }
    POPOVER_PARTS.with(|parts| parts.borrow_mut().push((dark, provider)));
    class
}

fn reload_popover_parts() {
    POPOVER_PARTS.with(|parts| {
        for (dark, provider) in parts.borrow().iter() {
            let scope = if *dark {
                ".bern-popover-dark"
            } else {
                ".bern-popover-light"
            };
            let css = scoped_part_sheet(*dark, scope) + &crate::style::scoped_colors(scope, *dark);
            provider.load_from_string(&css);
        }
    });
}

thread_local! {
    static PARTS: RefCell<Vec<(bool, gtk::CssProvider)>> = const { RefCell::new(Vec::new()) };
}

/// Make parts with `appearance` look dark or light: once per appearance,
/// libadwaita's rules for that appearance, scoped to such parts.
pub(crate) fn use_part(dark: bool) {
    if PARTS.with(|parts| parts.borrow().iter().any(|(mode, _)| *mode == dark)) {
        return;
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&part_sheet(dark));
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION - 1,
        );
    }
    PARTS.with(|parts| parts.borrow_mut().push((dark, provider)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn roles_name_libadwaita_colors() {
        assert_eq!(
            css(&Color::Role("surface.canvas"), None),
            "@window_bg_color"
        );
        assert_eq!(
            css(&Color::Role("text.secondary"), None),
            "alpha(@window_fg_color, 0.55)"
        );
        assert_eq!(
            css(&Color::Role("selection.background"), None),
            "alpha(@accent_bg_color, 0.25)"
        );
        assert_eq!(
            css(&Color::Role("selection.container"), None),
            "alpha(@accent_bg_color, 0.25)"
        );
        assert_eq!(
            css(&Color::Role("selection.on_container"), None),
            "@window_fg_color"
        );
        assert_eq!(
            css(&Color::Role("selection.container.hover"), None),
            "alpha(@accent_bg_color, 0.32)"
        );
        // A role the runtime does not know is the window's text color.
        assert_eq!(css(&Color::Role("brand.unknown"), None), "@window_fg_color");
    }

    #[test]
    fn parts_take_neutral_colors_from_their_own_palette() {
        let canvas = Color::Role("surface.canvas");
        assert_eq!(css(&canvas, Some(false)), "rgba(250, 250, 250, 1.000)");
        assert_eq!(css(&canvas, Some(true)), "rgba(36, 36, 36, 1.000)");
        let secondary = Color::Role("text.secondary");
        assert_eq!(css(&secondary, Some(false)), "rgba(0, 0, 0, 0.440)");
        assert_eq!(css(&secondary, Some(true)), "rgba(255, 255, 255, 0.550)");
        assert_eq!(
            css(&Color::Role("surface.panel"), Some(true)),
            "rgba(255, 255, 255, 0.080)"
        );
        // The accent keeps following the window.
        assert_eq!(css(&Color::Role("accent"), Some(true)), "@accent_bg_color");
        assert_eq!(
            css(&Color::Role("focus.indicator"), Some(false)),
            "alpha(@accent_color, 0.5)"
        );
    }

    #[test]
    fn fixed_colors_follow_the_part() {
        let color = Color::Fixed((1, 2, 3), (250, 251, 252));
        assert_eq!(css(&color, Some(false)), "rgb(1, 2, 3)");
        assert_eq!(css(&color, Some(true)), "rgb(250, 251, 252)");
    }

    #[test]
    fn colors_reach_the_named_colors_and_the_variables() {
        let colors = [
            ("accent_bg_color", "rgb(1, 2, 3)".to_string()),
            ("accent_color", "rgb(4, 5, 6)".to_string()),
            ("window_bg_color", "rgb(7, 8, 9)".to_string()),
        ];
        let css = colors_sheet(&colors, true);
        assert!(css.contains("@define-color accent_bg_color rgb(1, 2, 3);"));
        assert!(css.contains("--accent-bg-color: rgb(1, 2, 3);"));
        assert!(css.contains("--yaru-accent-bg-color: rgb(1, 2, 3);"));
        assert!(css.contains("--accent-color: rgb(4, 5, 6);"));
        assert!(css.contains("--yaru-link-color: rgb(4, 5, 6);"));
        assert!(css.contains("--window-bg-color: rgb(7, 8, 9);"));

        // GTK before 4.16 would warn of the variables.
        let old = colors_sheet(&colors, false);
        assert!(old.contains("@define-color window_bg_color rgb(7, 8, 9);"));
        assert!(!old.contains(":root"));
        assert_eq!(colors_sheet(&[], true), "");
    }

    #[test]
    fn accent_and_error_backgrounds_pair_with_their_text() {
        assert_eq!(pair(&Color::Role("accent")), Some(Color::Role("on_accent")));
        assert_eq!(
            pair(&Color::Role("status.error")),
            Some(Color::Role("on_error"))
        );
        assert_eq!(pair(&Color::Role("status.success")), None);
        assert_eq!(pair(&Color::Fixed((0, 0, 0), (0, 0, 0))), None);
    }

    #[test]
    fn luminance_and_mixing() {
        assert_eq!(luminance((0, 0, 0)), 0.0);
        assert!((luminance((255, 255, 255)) - 1.0).abs() < 1e-9);
        assert!((luminance((255, 0, 0)) - 0.2126).abs() < 1e-9);
        // sRGB's linear segment near black.
        assert!((luminance((0, 10, 0)) - 0.7152 * (10.0 / 255.0) / 12.92).abs() < 1e-12);
        assert_eq!(mix((0, 0, 0), 1.0, 0.5), (128, 128, 128));
        assert_eq!(mix((200, 100, 50), 0.0, 0.2), (160, 80, 40));
        assert_eq!(mix((12, 34, 56), 1.0, 0.0), (12, 34, 56));
        assert_eq!(mix((12, 34, 56), 1.0, 1.0), (255, 255, 255));
    }

    #[test]
    fn color_definitions_are_read_line_by_line() {
        let mut names = HashMap::new();
        definitions(
            "@define-color accent_bg_color #3584e4;\n  @define-color window_fg_color   rgba(0, 0, 0, 0.8) ;\nbutton { color: red; }\n@define-color lonely\n",
            &mut names,
        );
        assert_eq!(names.len(), 2);
        assert_eq!(names["accent_bg_color"], "#3584e4");
        assert_eq!(names["window_fg_color"], "rgba(0, 0, 0, 0.8)");
        // Later sheets override earlier ones, as defaults-dark.css does.
        definitions("@define-color accent_bg_color #78aeed;", &mut names);
        assert_eq!(names["accent_bg_color"], "#78aeed");
    }

    #[test]
    fn named_colors_resolve_but_for_the_accent() {
        let names: HashMap<String, String> = [
            ("a", "@b"),
            ("b", "#fff"),
            ("accent_bg_color", "#00f"),
            ("loop", "@loop"),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
        assert_eq!(
            resolve(
                "color: @a; background: @accent_bg_color; border-color: @unknown;",
                &names,
                0
            ),
            "color: #fff; background: @accent_bg_color; border-color: @unknown;"
        );
        assert_eq!(resolve("mix(@b,@b,0.5)", &names, 0), "mix(#fff,#fff,0.5)");
        assert_eq!(resolve("a @ b — ü", &names, 0), "a @ b — ü");
        // A definition naming itself stops instead of recursing for ever.
        assert_eq!(resolve("@loop", &names, 0), "@loop");
    }

    #[test]
    fn selector_lists_split_outside_parentheses() {
        assert_eq!(
            selectors("button, :is(.a, .b) > label,row "),
            ["button", ":is(.a, .b) > label", "row"]
        );
        assert_eq!(selectors("window"), ["window"]);
    }

    #[test]
    fn parsed_adwaita_uses_css_variables_without_selector_explosion() {
        let base = "/* header */\n\
            @define-color window_bg_color #ffffff;\n\
            @define-color window_fg_color #000000;\n\
            :root { --window-bg-color: @window_bg_color; --window-fg-color: @window_fg_color; --accent-bg-color: @accent_bg_color; }\n\
            button { padding: 6px; background: var(--window-bg-color); }\n\
            entry { color: var(--window-fg-color); }\n";
        let dark = "@define-color window_bg_color #242424;\n@define-color window_fg_color #ffffff;\n:root { --dim-opacity: 0.55; }\n";
        let light = "@define-color window_bg_color #fafafa;\n@define-color window_fg_color rgba(0, 0, 0, 0.8);\n:root { --dim-opacity: 0.5; }\n";
        let parsed = ParsedAdwaita::from_sheets(base, dark, light);
        assert!(!parsed.has_non_root_at_refs);

        let dark_sheet = parsed.scoped_sheet(true, ".bern-appearance-dark", true);
        assert!(dark_sheet.contains(".bern-appearance-dark {"));
        assert!(dark_sheet.contains("--window-bg-color: #242424;"));
        assert!(dark_sheet.contains("--accent-bg-color: @accent_bg_color;"));
        assert!(dark_sheet.contains("--dim-opacity: 0.55;"));
        assert!(!dark_sheet.contains(".bern-appearance-dark button"));

        let tint = parsed.tint_sheet(true, "bern-tint-accent-true", "rgb(10, 20, 30)", "black");
        assert!(tint.contains(".bern-tint-accent-true { --accent-bg-color: rgb(10, 20, 30);"));
        assert!(!tint.contains(".bern-tint-accent-true button"));
    }

    #[test]
    fn breeze_aliases_are_emitted_for_active_accent() {
        let palette = std::collections::BTreeMap::new();
        let css = build_accent_css(
            &palette,
            Some(((0x10, 0x20, 0x30), (0x40, 0x50, 0x60))),
            true,
            None,
            false,
            true,
        );
        for alias in [
            "@define-color accent_bg_color rgb(16, 32, 48);",
            "@define-color theme_selected_bg_color rgb(16, 32, 48);",
            "@define-color theme_selected_bg_color_breeze rgb(16, 32, 48);",
            "@define-color theme_selected_fg_color_breeze #ffffff;",
            "@define-color theme_button_decoration_focus_breeze ",
            "@define-color theme_button_decoration_hover_breeze ",
            "@define-color theme_button_decoration_focus_backdrop_breeze ",
            "@define-color theme_button_decoration_hover_backdrop_breeze ",
            "@define-color theme_unfocused_selected_bg_color_breeze rgb(16, 32, 48);",
            "@define-color theme_button_foreground_active_breeze #ffffff;",
        ] {
            assert!(css.contains(alias), "missing `{alias}` in:\n{css}");
        }
    }

    #[test]
    fn clearing_runtime_palette_restores_empty_css_when_no_choice_accent() {
        CUSTOM_PALETTE.with(|p| p.borrow_mut().clear());
        CHOICE_ACCENT.with(|a| *a.borrow_mut() = None);

        assert!(update_custom_palette(
            r##"{"accent":{"light":"#006A60","dark":"#4FDAC8"},"surface.canvas":{"light":"#F4FBF8","dark":"#101815"}}"##
        ));
        let active_css = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| build_accent_css(&p.borrow(), *a.borrow(), true, None, false, true))
        });
        assert!(active_css.contains("@define-color accent_bg_color rgb(0, 106, 96);"));
        assert!(active_css.contains("@define-color window_bg_color rgb(244, 251, 248);"));

        assert!(update_custom_palette(""));
        let cleared_css = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| build_accent_css(&p.borrow(), *a.borrow(), true, None, false, true))
        });
        assert_eq!(cleared_css, "");
    }

    #[test]
    fn custom_palette_choice_accent_and_dynamic_color_priority_matrix() {
        const ACCENTS: Accents = &[(1, (0x12, 0x34, 0x56), (0x78, 0x9A, 0xBC))];
        const ADWAITA_BLUE: Pair = ((0x35, 0x84, 0xE4), (0x78, 0xAE, 0xED));
        CUSTOM_PALETTE.with(|p| p.borrow_mut().clear());
        CHOICE_ACCENT.with(|a| *a.borrow_mut() = None);

        // 1. Dynamic color enabled with no palette or choice leaves accent to system (None / empty CSS).
        let system_effective = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| effective_accent(&p.borrow(), *a.borrow(), true, Some(ADWAITA_BLUE)))
        });
        assert_eq!(system_effective, None);
        let system_css = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT.with(|a| {
                build_accent_css(
                    &p.borrow(),
                    *a.borrow(),
                    true,
                    Some(ADWAITA_BLUE),
                    false,
                    true,
                )
            })
        });
        assert_eq!(system_css, "");

        // 2. Dynamic color disabled falls back to Adwaita Blue (light and dark).
        let fallback_effective = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| effective_accent(&p.borrow(), *a.borrow(), false, Some(ADWAITA_BLUE)))
        });
        assert_eq!(fallback_effective, Some(ADWAITA_BLUE));
        let fallback_light = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT.with(|a| {
                build_accent_css(
                    &p.borrow(),
                    *a.borrow(),
                    false,
                    Some(ADWAITA_BLUE),
                    false,
                    false,
                )
            })
        });
        assert!(fallback_light.contains("@define-color accent_bg_color rgb(53, 132, 228);"));
        let fallback_dark = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT.with(|a| {
                build_accent_css(
                    &p.borrow(),
                    *a.borrow(),
                    false,
                    Some(ADWAITA_BLUE),
                    true,
                    false,
                )
            })
        });
        assert!(fallback_dark.contains("@define-color accent_bg_color rgb(120, 174, 237);"));

        // 3. WindowSet(accent:) overrides disabled-dynamic fallback.
        assert!(update_choice_accent(ACCENTS, Some(1)));
        let choice_wins = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| effective_accent(&p.borrow(), *a.borrow(), false, Some(ADWAITA_BLUE)))
        });
        assert_eq!(choice_wins, Some(((0x12, 0x34, 0x56), (0x78, 0x9A, 0xBC))));

        // 4. Runtime palette accent overrides both WindowSet(accent:) and fallback.
        assert!(update_custom_palette(
            r##"{"accent":{"light":"#AA2233","dark":"#FF6677"}}"##
        ));
        let palette_wins = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| effective_accent(&p.borrow(), *a.borrow(), false, Some(ADWAITA_BLUE)))
        });
        assert_eq!(palette_wins, Some(((0xAA, 0x22, 0x33), (0xFF, 0x66, 0x77))));

        // 5. Clearing runtime palette restores WindowSet(accent:) without wiping it.
        assert!(update_custom_palette(""));
        let restored_choice = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| effective_accent(&p.borrow(), *a.borrow(), false, Some(ADWAITA_BLUE)))
        });
        assert_eq!(
            restored_choice,
            Some(((0x12, 0x34, 0x56), (0x78, 0x9A, 0xBC)))
        );

        // 6. Clearing WindowSet(accent:) while runtime palette is set leaves palette accent intact.
        assert!(update_custom_palette(
            r##"{"accent":{"light":"#AA2233","dark":"#FF6677"}}"##
        ));
        assert!(update_choice_accent(ACCENTS, None));
        let palette_survives = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| effective_accent(&p.borrow(), *a.borrow(), false, Some(ADWAITA_BLUE)))
        });
        assert_eq!(
            palette_survives,
            Some(((0xAA, 0x22, 0x33), (0xFF, 0x66, 0x77)))
        );

        // Cleanup thread-local test state.
        CUSTOM_PALETTE.with(|p| p.borrow_mut().clear());
        CHOICE_ACCENT.with(|a| *a.borrow_mut() = None);
    }

    #[test]
    fn runtime_palette_accent_emits_single_contrast_adjusted_definitions() {
        CUSTOM_PALETTE.with(|p| p.borrow_mut().clear());
        CHOICE_ACCENT.with(|a| *a.borrow_mut() = None);

        assert!(update_custom_palette(
            r##"{"accent":{"light":"#3366CC","dark":"#6699FF"}}"##
        ));

        let light_css = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| build_accent_css(&p.borrow(), *a.borrow(), true, None, false, true))
        });
        let (lr, lg, lb) = mix((0x33, 0x66, 0xCC), 0.0, 0.2);
        assert_eq!(
            light_css.matches("@define-color accent_bg_color ").count(),
            1,
            "duplicate accent_bg_color in light CSS:\n{light_css}"
        );
        assert_eq!(
            light_css.matches("@define-color accent_color ").count(),
            1,
            "duplicate accent_color in light CSS:\n{light_css}"
        );
        assert!(
            light_css.contains(&format!(
                "@define-color accent_color rgb({lr}, {lg}, {lb});"
            )),
            "light accent_color lost mix() contrast adjustment:\n{light_css}"
        );

        let dark_css = CUSTOM_PALETTE.with(|p| {
            CHOICE_ACCENT
                .with(|a| build_accent_css(&p.borrow(), *a.borrow(), true, None, true, true))
        });
        let (dr, dg, db) = mix((0x66, 0x99, 0xFF), 1.0, 0.3);
        assert_eq!(
            dark_css.matches("@define-color accent_bg_color ").count(),
            1,
            "duplicate accent_bg_color in dark CSS:\n{dark_css}"
        );
        assert_eq!(
            dark_css.matches("@define-color accent_color ").count(),
            1,
            "duplicate accent_color in dark CSS:\n{dark_css}"
        );
        assert!(
            dark_css.contains(&format!(
                "@define-color accent_color rgb({dr}, {dg}, {db});"
            )),
            "dark accent_color lost mix() contrast adjustment:\n{dark_css}"
        );

        CUSTOM_PALETTE.with(|p| p.borrow_mut().clear());
        CHOICE_ACCENT.with(|a| *a.borrow_mut() = None);
    }
}

fn parse_palette_json(value: &str) -> Option<std::collections::BTreeMap<String, Pair>> {
    if value.trim().is_empty() {
        return Some(std::collections::BTreeMap::new());
    }
    let input = serde_json::from_str::<
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    >(value)
    .ok()?;
    fn rgb(value: &str) -> Option<(u8, u8, u8)> {
        if value.len() != 7 || !value.starts_with('#') {
            return None;
        }
        let n = u32::from_str_radix(&value[1..], 16).ok()?;
        Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }
    let colors = input
        .into_iter()
        .filter_map(|(role, pair)| {
            if !role
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
            {
                return None;
            }
            Some((role, (rgb(pair.get("light")?)?, rgb(pair.get("dark")?)?)))
        })
        .collect();
    Some(colors)
}

fn update_custom_palette(value: &str) -> bool {
    let Some(colors) = parse_palette_json(value) else {
        return false;
    };
    CUSTOM_PALETTE.with(|palette| *palette.borrow_mut() = colors);
    true
}

/// Palette values are strict hex pairs; role names cannot inject CSS.
pub(crate) fn set_palette(value: &str) {
    if !update_custom_palette(value) {
        return;
    }
    watch();
    reload_accent();
    crate::style::reload();
    reload_popover_parts();
    glib::idle_add_local_once(bump);
}

thread_local! {
    static TINTS: RefCell<std::collections::HashMap<String, gtk::CssProvider>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Scoped copies of native CSS replace only the accent roles of this subtree.
pub(crate) fn use_tint(role: &'static str, dark: bool) -> String {
    let class = format!("bern-tint-{}-{}", role.replace('.', "-"), dark);
    if TINTS.with(|tints| tints.borrow().contains_key(&class)) {
        return class;
    }
    let provider = gtk::CssProvider::new();
    let (name, _) = named(role);
    let tint = PALETTE
        .iter()
        .find(|entry| entry.0 == name)
        .map(|entry| if dark { entry.2 } else { entry.1 });
    let color = tint
        .map(|c| {
            format!(
                "rgba({},{},{},{})",
                c[0] * 255.0,
                c[1] * 255.0,
                c[2] * 255.0,
                c[3]
            )
        })
        .unwrap_or_else(|| format!("@{name}"));
    let foreground = if dark { "black" } else { "white" };
    let css = with_parsed_adwaita(|parsed| match parsed {
        Some(parsed) => parsed.tint_sheet(dark, &class, &color, foreground),
        None => format!(
            ".{class} {{ --accent-bg-color: {color}; --accent-color: {color}; --accent-fg-color: {foreground}; --accent-standalone-color: {color}; }}\n"
        ),
    });
    provider.load_from_string(&css);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    TINTS.with(|tints| tints.borrow_mut().insert(class.clone(), provider));
    class
}

/// Color a widget's foreground (text and symbolic icons) with a theme role,
/// updating with light/dark appearance and runtime accent or palette changes
/// through the shared deduplicated dynamic CSS pool (zero per-widget providers).
pub(crate) fn apply_role_color(widget: &gtk::Widget, role: &'static str) {
    let weak = widget.downgrade();
    let applied: RefCell<Option<String>> = RefCell::new(None);
    crate::reactive::effect(move || {
        track();
        let Some(widget) = weak.upgrade() else {
            return;
        };
        let part = part_of(&widget);
        let value = css(&Color::Role(role), part);
        let next =
            crate::style::dynamic_class_with(&format!("&, & label, & image {{ color: {value}; }}"));
        let mut current = applied.borrow_mut();
        if current.as_deref() != Some(next.as_str()) {
            if let Some(prev) = current.replace(next.clone()) {
                widget.remove_css_class(&prev);
            }
            widget.add_css_class(&next);
        }
    });
}
