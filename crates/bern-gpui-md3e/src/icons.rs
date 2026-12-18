//! Bern semantic icon name -> Material Symbols mapping for `gpui-md3e`.
//!
//! Maps Bern's SF Symbols catalog names and common semantic aliases to
//! `gpui_kit_material::icons::Symbol` (Rounded style, optional filled state).
//! Any icon name not present in the mapping gracefully falls back to Bern's
//! bundled SVG asset (`icons/<name>.svg`) via [`bern_gpui::CompositeAssets`],
//! guaranteeing zero missing icons.

use crate::material_svgs::MATERIAL_ROUNDED_PATHS;
use bern_gpui::host_kit::px;
use gpui::{AnyElement, InteractiveElement, IntoElement, Rgba, SharedString, Styled, svg};
use gpui_kit_material::icons::{Icon as MaterialIcon, Style, Symbol};
use std::borrow::Cow;

/// `(bern_icon_name, material_symbol_name, filled)`
const ICON_MAP: &[(&str, &str, bool)] = &[
    // Navigation & arrows
    ("arrow.clockwise", "refresh", false),
    ("arrow.counterclockwise", "undo", false),
    ("arrow.down", "arrow_downward", false),
    ("arrow.down.circle", "download", false),
    (
        "arrow.down.right.and.arrow.up.left",
        "close_fullscreen",
        false,
    ),
    ("arrow.down.to.line", "download", false),
    ("arrow.left", "arrow_back", false),
    ("arrow.right", "arrow_forward", false),
    ("arrow.triangle.2.circlepath", "sync", false),
    ("arrow.triangle.branch", "alt_route", false),
    ("arrow.up", "arrow_upward", false),
    ("arrow.up.arrow.down", "swap_vert", false),
    ("arrow.up.left.and.arrow.down.right", "open_in_full", false),
    ("arrow.up.right.square", "open_in_new", false),
    ("arrow.uturn.backward", "undo", false),
    ("arrow.uturn.forward", "redo", false),
    ("chevron.down", "keyboard_arrow_down", false),
    ("chevron.left", "chevron_left", false),
    ("chevron.right", "chevron_right", false),
    ("chevron.up", "keyboard_arrow_up", false),
    ("chevron.up.chevron.down", "unfold_more", false),
    ("sidebar.left", "dock_to_left", false),
    ("sidebar.right", "dock_to_right", false),
    ("sidebar.trailing", "dock_to_right", false),
    ("line.3.horizontal", "menu", false),
    ("line.3.horizontal.decrease", "filter_list", false),
    ("line.2.horizontal", "drag_handle", false),
    ("house", "home", false),
    ("house.fill", "home", true),
    // Common actions & window controls
    ("plus", "add", false),
    ("plus.circle", "add_circle", false),
    ("plus.circle.fill", "add_circle", true),
    ("minus", "remove", false),
    ("minus.circle", "remove_circle", false),
    ("xmark", "close", false),
    ("xmark.circle", "cancel", false),
    ("xmark.circle.fill", "cancel", true),
    ("checkmark", "check", false),
    ("checkmark.circle", "check_circle", false),
    ("checkmark.circle.fill", "check_circle", true),
    ("checkmark.seal", "verified", false),
    ("magnifyingglass", "search", false),
    ("ellipsis", "more_horiz", false),
    ("ellipsis.circle", "more_vert", false),
    ("pencil", "edit", false),
    ("pencil.line", "edit", false),
    ("square.and.pencil", "edit_square", false),
    ("trash", "delete", false),
    ("trash.fill", "delete", true),
    ("square.and.arrow.up", "share", false),
    ("doc.on.doc", "content_copy", false),
    ("scissors", "content_cut", false),
    ("link", "link", false),
    ("power", "power_settings_new", false),
    ("rectangle.portrait.and.arrow.right", "logout", false),
    ("viewfinder", "fullscreen", false),
    ("pip.enter", "picture_in_picture", false),
    // Media & playback
    ("play", "play_arrow", false),
    ("play.fill", "play_arrow", true),
    ("play.circle", "play_circle", false),
    ("play.circle.fill", "play_circle", true),
    ("play.rectangle", "smart_display", false),
    ("play.rectangle.fill", "smart_display", true),
    ("pause", "pause", false),
    ("pause.fill", "pause", true),
    ("pause.circle", "pause_circle", false),
    ("pause.circle.fill", "pause_circle", true),
    ("stop", "stop", false),
    ("stop.fill", "stop", true),
    ("backward.fill", "fast_rewind", true),
    ("forward.fill", "fast_forward", true),
    ("backward.end.fill", "skip_previous", true),
    ("forward.end.fill", "skip_next", true),
    ("gobackward.10", "replay_10", false),
    ("goforward.10", "forward_10", false),
    ("repeat", "repeat", false),
    ("repeat.1", "repeat_one", false),
    ("shuffle", "shuffle", false),
    ("speaker", "volume_mute", false),
    ("speaker.fill", "volume_mute", true),
    ("speaker.slash", "volume_off", false),
    ("speaker.slash.fill", "volume_off", true),
    ("speaker.wave.1", "volume_down", false),
    ("speaker.wave.1.fill", "volume_down", true),
    ("speaker.wave.2", "volume_up", false),
    ("speaker.wave.2.fill", "volume_up", true),
    ("speaker.wave.3", "volume_up", false),
    ("speaker.wave.3.fill", "volume_up", true),
    ("music.note", "music_note", false),
    ("music.note.list", "queue_music", false),
    ("headphones", "headphones", false),
    ("hifispeaker", "speaker", false),
    ("waveform", "graphic_eq", false),
    ("film", "movie", false),
    ("film.fill", "movie", true),
    ("film.stack", "video_library", false),
    ("video", "videocam", false),
    ("video.fill", "videocam", true),
    ("tv", "tv", false),
    ("captions.bubble", "subtitles", false),
    ("captions.bubble.fill", "subtitles", true),
    ("text.rectangle", "subtitles", false),
    ("quote.bubble", "lyrics", false),
    ("quote.bubble.fill", "lyrics", true),
    ("speedometer", "speed", false),
    // Favorites, ratings & social
    ("heart", "favorite", false),
    ("heart.fill", "favorite", true),
    ("star", "star", false),
    ("star.fill", "star", true),
    ("star.slash", "star", false),
    ("hand.thumbsup", "thumb_up", false),
    ("hand.thumbsdown", "thumb_down", false),
    ("hand.tap", "touch_app", false),
    ("bell", "notifications", false),
    ("bell.fill", "notifications", true),
    ("bubble.left.and.bubble.right", "forum", false),
    ("text.bubble", "chat", false),
    ("text.bubble.fill", "chat", true),
    ("envelope", "mail", false),
    ("paperplane", "send", false),
    ("person", "person", false),
    ("person.fill", "person", true),
    ("person.circle", "account_circle", false),
    ("person.crop.circle", "account_circle", false),
    ("face.smiling", "mood", false),
    ("phone", "phone", false),
    ("phone.fill", "call", true),
    // Settings, theme & security
    ("gear", "settings", false),
    ("gearshape", "settings", false),
    ("gearshape.2", "settings", false),
    ("slider.horizontal.3", "tune", false),
    ("dial.low", "tune", false),
    ("switch.2", "toggle_on", false),
    ("paintbrush", "palette", false),
    ("paintpalette", "palette", false),
    ("circle.lefthalf.filled", "contrast", false),
    ("sun.max", "light_mode", false),
    ("sun.max.fill", "light_mode", true),
    ("sun.min", "brightness_low", false),
    ("sun.min.fill", "brightness_low", true),
    ("moon", "dark_mode", false),
    ("moon.fill", "dark_mode", true),
    ("lock", "lock", false),
    ("lock.fill", "lock", true),
    ("lock.open", "lock_open", false),
    ("shield", "shield", false),
    ("eye", "visibility", false),
    ("eye.slash", "visibility_off", false),
    ("key", "key", false),
    // Files, folders & workspace
    ("folder", "folder", false),
    ("folder.fill", "folder", true),
    ("folder.badge.plus", "create_new_folder", false),
    ("doc", "draft", false),
    ("doc.text", "description", false),
    ("note.text", "article", false),
    ("archivebox", "archive", false),
    ("archivebox.fill", "archive", true),
    ("tray", "inbox", false),
    ("tray.fill", "inbox", true),
    ("tray.full", "inbox", true),
    ("list.bullet", "format_list_bulleted", false),
    ("list.bullet.rectangle", "list_alt", false),
    ("square.grid.2x2", "grid_view", false),
    ("square.grid.2x2.fill", "grid_view", true),
    ("rectangle.grid.2x2", "grid_view", false),
    ("square.grid.3x3", "grid_on", false),
    ("square.grid.3x3.fill", "grid_on", true),
    ("square.on.square", "filter_none", false),
    ("square", "crop_square", false),
    ("circle", "radio_button_unchecked", false),
    ("circle.fill", "circle", true),
    ("photo", "image", false),
    ("photo.fill", "image", true),
    ("photo.on.rectangle", "photo_library", false),
    ("camera", "photo_camera", false),
    ("tag", "sell", false),
    ("tag.fill", "sell", true),
    ("bookmark", "bookmark", false),
    ("bookmark.fill", "bookmark", true),
    // Status, network, devices & utilities
    ("info", "info", false),
    ("info.circle", "info", false),
    ("info.circle.fill", "info", true),
    ("exclamationmark.triangle", "warning", false),
    ("exclamationmark.circle", "error", false),
    ("globe", "language", false),
    ("wifi", "wifi", false),
    ("server.rack", "dns", false),
    ("dot.radiowaves.left.and.right", "sensors", false),
    ("iphone", "smartphone", false),
    ("keyboard", "keyboard", false),
    ("calendar", "calendar_month", false),
    ("clock", "schedule", false),
    ("clock.arrow.circlepath", "history", false),
    ("location", "location_on", false),
    ("mappin", "location_on", false),
    ("map", "map", false),
    ("scope", "my_location", false),
    ("cart", "shopping_cart", false),
    ("chart.bar", "bar_chart", false),
    ("hammer", "build", false),
    ("wrench", "build", false),
    ("puzzlepiece.extension", "extension", false),
    ("sparkles", "auto_awesome", false),
    ("qrcode", "qr_code", false),
    ("qrcode.viewfinder", "qr_code_scanner", false),
    ("character.phonetic", "translate", false),
    ("character.cursor.ibeam", "title", false),
    ("textformat", "format_size", false),
    ("textformat.size", "format_size", false),
    ("textformat.size.larger", "text_increase", false),
    ("textformat.size.smaller", "text_decrease", false),
    // Generic semantic aliases
    ("search", "search", false),
    ("settings", "settings", false),
    ("close", "close", false),
    ("back", "arrow_back", false),
    ("menu", "menu", false),
    ("share", "share", false),
    ("download", "download", false),
    ("upload", "upload", false),
    ("edit", "edit", false),
    ("delete", "delete", false),
    ("add", "add", false),
    ("check", "check", false),
    ("refresh", "refresh", false),
    ("home", "home", false),
    ("warning", "warning", false),
    ("error", "error", false),
    ("volume", "volume_up", false),
    ("mute", "volume_off", false),
];

/// Look up a pre-extracted Rounded Material Symbol path by its canonical
/// `gpui-material-symbols` asset path:
/// `material-symbols/{style}/{symbol_name}/{fill}/{weight}/{grade}/{opsz}.svg`.
pub(crate) fn load_bundled_material_svg(path: &str) -> Option<Cow<'static, [u8]>> {
    let rest = path.strip_prefix("material-symbols/")?;
    let rest = rest.strip_suffix(".svg")?;
    let mut parts = rest.split('/');
    let style = parts.next()?;
    #[cfg(feature = "embedded-symbols")]
    if style != "rounded" {
        return None;
    }
    #[cfg(not(feature = "embedded-symbols"))]
    let _ = style;
    let symbol_name = parts.next()?;
    let fill = parts.next()?;
    let _weight = parts.next()?;
    let _grade = parts.next()?;
    let _opsz = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let idx = MATERIAL_ROUNDED_PATHS
        .binary_search_by_key(&symbol_name, |(name, _, _)| *name)
        .ok()?;
    let (_, regular_d, filled_d) = MATERIAL_ROUNDED_PATHS[idx];
    let d = if fill == "1" && !filled_d.is_empty() {
        filled_d
    } else {
        regular_d
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 960"><path fill="black" transform="translate(0 960) scale(1 -1)" d="{d}"/></svg>"#
    );
    Some(Cow::Owned(svg.into_bytes()))
}

pub(crate) fn list_bundled_material_svgs(prefix: &str) -> Vec<SharedString> {
    if !prefix.is_empty()
        && !"material-symbols/rounded/".starts_with(prefix)
        && !prefix.starts_with("material-symbols/")
    {
        return Vec::new();
    }
    MATERIAL_ROUNDED_PATHS
        .iter()
        .map(|(name, _, _)| format!("material-symbols/rounded/{name}/0/400/0/24.svg"))
        .filter(|path| path.starts_with(prefix))
        .map(SharedString::from)
        .collect()
}

#[cfg(not(feature = "embedded-symbols"))]
fn has_bundled_symbol(symbol_name: &str) -> bool {
    MATERIAL_ROUNDED_PATHS
        .binary_search_by_key(&symbol_name, |(name, _, _)| *name)
        .is_ok()
}

/// Resolve a Bern semantic icon name to `(Symbol, filled)` if present in the
/// Material Symbols catalog.
pub(crate) fn resolve_symbol(name: &str) -> Option<(Symbol, bool)> {
    if let Some((_, symbol_name, filled)) = ICON_MAP.iter().find(|(bern, _, _)| *bern == name)
        && let Some(symbol) = Symbol::named(symbol_name)
    {
        return Some((symbol, *filled));
    }
    // Direct pass-through if the caller already gave a valid Material symbol name
    // that is available in the bundled table (or when full `embedded-symbols` is enabled).
    #[cfg(not(feature = "embedded-symbols"))]
    if !has_bundled_symbol(name) {
        return None;
    }
    Symbol::named(name).map(|symbol| (symbol, false))
}

/// Build a [`gpui_kit_material::icons::Icon`] for a Bern icon name, falling
/// back to Bern's bundled `icons/<name>.svg` asset if no Material Symbol
/// matches.
pub(crate) fn icon_or_fallback(name: &str, filled_override: Option<bool>) -> MaterialIcon {
    match resolve_symbol(name) {
        Some((symbol, default_filled)) => {
            let filled = filled_override.unwrap_or(default_filled);
            MaterialIcon::from(symbol.icon().style(Style::Rounded).filled(filled))
        }
        None => MaterialIcon::new(SharedString::from(format!("icons/{name}.svg"))),
    }
}

/// Render a Bern icon name at `size` points in `color`, preferring Material
/// Symbols (Rounded) when mapped and gracefully falling back to Bern's bundled
/// SVG asset otherwise.
pub(crate) fn render_icon(name: &str, size: f32, color: Rgba) -> AnyElement {
    let blur = bern_gpui::host_kit::filters::building_blur();
    if blur > 0.05 {
        return bern_gpui::host_kit::filters::blurred_icon(name, size, color, blur);
    }
    let path: SharedString = match resolve_symbol(name) {
        Some((symbol, filled)) => symbol
            .icon()
            .style(Style::Rounded)
            .filled(filled)
            .asset_path()
            .into(),
        None => format!("icons/{name}.svg").into(),
    };
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
        .into_any_element()
}

/// Render a Bern icon name at `size` points in `color`, optionally switching to
/// `hover_color` when the named GPUI `group` is hovered or active.
///
/// GPUI's `Svg::paint` only draws when `style.text.color` is explicitly set on
/// the `Svg` element itself (it does not inherit a parent `div`'s `text_color`),
/// so callers must always supply an explicit color rather than omitting it.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
pub(crate) fn render_icon_grouped(
    name: &str,
    size: f32,
    color: Rgba,
    hover_group: Option<(&'static str, Rgba)>,
) -> AnyElement {
    let path: SharedString = match resolve_symbol(name) {
        Some((symbol, filled)) => symbol
            .icon()
            .style(Style::Rounded)
            .filled(filled)
            .asset_path()
            .into(),
        None => format!("icons/{name}.svg").into(),
    };
    let mut glyph = svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color);
    if let Some((group, hover_color)) = hover_group {
        glyph = glyph.group_hover(group, move |s| s.text_color(hover_color));
    }
    glyph.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AssetSource;

    #[test]
    fn every_mapped_icon_exists_in_pinned_material_symbols_catalog() {
        let assets = crate::CompositeAssets::new(&[]);
        for &(bern_name, symbol_name, filled) in ICON_MAP {
            let symbol = Symbol::named(symbol_name).unwrap_or_else(|| {
                panic!("Bern icon `{bern_name}` mapped to unknown Material symbol `{symbol_name}`")
            });
            let path = symbol
                .icon()
                .style(Style::Rounded)
                .filled(filled)
                .asset_path();
            assert!(
                assets.load(&path).unwrap().is_some(),
                "Material symbol asset missing for `{bern_name}` -> `{symbol_name}` ({path})"
            );
        }
        assert!(ICON_MAP.len() >= 180);
    }

    #[test]
    fn unmapped_icon_falls_back_gracefully() {
        assert!(resolve_symbol("custom.app.nonexistent.icon").is_none());
        let _ = icon_or_fallback("custom.app.nonexistent.icon", None);
    }
}
