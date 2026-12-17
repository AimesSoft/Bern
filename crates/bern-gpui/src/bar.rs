//! `MenuBar`: the application's menus in the macOS menu bar, beside the
//! system's standard menus. A `CommandMenu` with a `role` adds its items to
//! the system's menu of that name where SwiftUI puts them (`host::
//! set_menus`); one without is a menu of its own between the View and
//! Window menus. The items are built with the primary window's context each
//! time it draws, and the menus are set again when what they show changes.

use crate::ctx::{Ctx, Press};
#[cfg(not(target_os = "macos"))]
use crate::units::px;
#[cfg(not(target_os = "macos"))]
use gpui::prelude::FluentBuilder;
#[cfg(not(target_os = "macos"))]
use gpui::{
    Anchor, AnchoredPositionMode, Bounds, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, StatefulInteractiveElement, Styled, anchored, canvas, deferred, div,
    point,
};
use gpui::{App, KeyBinding, Menu, MenuItem, SharedString};
use std::cell::RefCell;
#[cfg(not(target_os = "macos"))]
use std::collections::HashMap;
use std::collections::HashSet;

/// A menu of the menu bar: its title, and the system's menu it adds to.
#[derive(Clone)]
pub struct BarMenu {
    label: String,
    role: Option<&'static str>,
    entries: Vec<BarEntry>,
}

/// An item of a menu bar menu.
#[derive(Clone)]
pub enum BarEntry {
    Item {
        target: String,
        label: String,
        /// GPUI keystrokes, such as `cmd-shift-o`.
        keys: Option<String>,
        enabled: bool,
        checked: bool,
        press: Press,
    },
    Menu {
        label: String,
        entries: Vec<BarEntry>,
    },
    Divider,
}

/// A `CommandMenu` directly in the `MenuBar`.
pub fn bar_menu(label: String, role: Option<&'static str>, entries: Vec<BarEntry>) -> BarMenu {
    BarMenu {
        label,
        role,
        entries,
    }
}

/// A `CommandMenu` inside another: a submenu.
pub fn bar_submenu(label: String, entries: Vec<BarEntry>) -> BarEntry {
    BarEntry::Menu { label, entries }
}

/// A `CommandItem`: its action, with the open panel or clipboard paste first.
#[allow(clippy::too_many_arguments)]
pub fn bar_item(
    c: &Ctx,
    id: &'static str,
    label: String,
    shortcut: Option<String>,
    enabled: bool,
    checked: bool,
    pick: Option<crate::FilePrompt>,
    paste: Option<crate::Field>,
    action: Option<crate::Act>,
) -> BarEntry {
    BarEntry::Item {
        target: c.target(id),
        label,
        keys: shortcut
            .as_deref()
            .map(keystroke)
            .filter(|keys| !keys.is_empty()),
        enabled: enabled && c.enabled(),
        checked,
        press: crate::controls::press_with_paste(c, pick, paste, action),
    }
}

/// A Bern shortcut (`cmd+shift+o`, `return`) as GPUI keystrokes.
fn keystroke(shortcut: &str) -> String {
    let mut parts = Vec::new();
    for part in shortcut.split('+') {
        let mapped = match part.trim().to_lowercase().as_str() {
            "return" => "enter".to_string(),
            "delete" => "backspace".to_string(),
            #[cfg(not(target_os = "macos"))]
            "cmd" => "ctrl".to_string(),
            other => other.to_string(),
        };
        if !mapped.is_empty() && !parts.contains(&mapped) {
            parts.push(mapped);
        }
    }
    parts.join("-")
}

/// A command of the menu bar: the item, and the keys it has now, so keys
/// it no longer has pass on to the window.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = bern, no_json)]
pub(crate) struct BarCommand {
    target: SharedString,
    keys: SharedString,
}

/// The command of an item that is greyed out. Nothing handles it, so the
/// system shows the item disabled, still with its keys, and the keys pass
/// on.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = bern, no_json)]
pub(crate) struct DisabledCommand {
    target: SharedString,
    keys: SharedString,
}

thread_local! {
    /// The menus as the primary window last built them.
    static MENUS: RefCell<Vec<BarMenu>> = const { RefCell::new(Vec::new()) };
    /// What the menu bar shows of them, to set it again only on a change.
    static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
    /// The keys bound so far, with their item.
    static BOUND: RefCell<HashSet<(String, String)>> = RefCell::new(HashSet::new());
}

/// Run the commands of the menu bar's items.
pub(crate) fn install(cx: &mut App) {
    cx.on_action(
        |command: &BarCommand, cx| match press(&command.target, &command.keys) {
            Some(press) => press(cx),
            None => cx.propagate(),
        },
    );
}

/// The action of the enabled item `target` while its keys are `keys`.
fn press(target: &str, keys: &str) -> Option<Press> {
    fn find(entries: &[BarEntry], target: &str, keys: &str) -> Option<Press> {
        entries.iter().find_map(|entry| match entry {
            BarEntry::Item {
                target: own,
                keys: own_keys,
                enabled: true,
                press,
                ..
            } if own == target && own_keys.as_deref().unwrap_or_default() == keys => {
                Some(press.clone())
            }
            BarEntry::Menu { entries, .. } => find(entries, target, keys),
            _ => None,
        })
    }
    MENUS.with(|menus| {
        menus
            .borrow()
            .iter()
            .find_map(|menu| find(&menu.entries, target, keys))
    })
}

/// Show `menus`, which the primary window built, setting the menu bar
/// again when what it shows differs.
pub(crate) fn show(menus: Vec<BarMenu>, cx: &mut App) {
    let mut shown = crate::text::language();
    let mut bindings = Vec::new();
    fn walk(entries: &[BarEntry], shown: &mut String, bindings: &mut Vec<KeyBinding>) {
        for entry in entries {
            match entry {
                BarEntry::Item {
                    target,
                    label,
                    keys,
                    enabled,
                    checked,
                    ..
                } => {
                    let keys = keys.clone().unwrap_or_default();
                    shown.push_str(&format!("|{target}:{label}:{keys}:{enabled}:{checked}"));
                    if !keys.is_empty()
                        && BOUND
                            .with(|bound| bound.borrow_mut().insert((keys.clone(), target.clone())))
                    {
                        // Keys without a command key leave text fields
                        // their typing.
                        let context = (!["cmd-", "ctrl-", "alt-"]
                            .iter()
                            .any(|modifier| keys.contains(modifier)))
                        .then_some("!Input");
                        let (target, keys_text) = (
                            SharedString::from(target.clone()),
                            SharedString::from(keys.clone()),
                        );
                        // Bound once for good: each pair of keys and item
                        // is bound only the first time it shows.
                        let keys: &'static str = Box::leak(keys.into_boxed_str());
                        bindings.push(KeyBinding::new(
                            keys,
                            BarCommand {
                                target: target.clone(),
                                keys: keys_text.clone(),
                            },
                            context,
                        ));
                        bindings.push(KeyBinding::new(
                            keys,
                            DisabledCommand {
                                target,
                                keys: keys_text,
                            },
                            context,
                        ));
                    }
                }
                BarEntry::Menu { label, entries } => {
                    shown.push_str(&format!("|{label}["));
                    walk(entries, shown, bindings);
                    shown.push(']');
                }
                BarEntry::Divider => shown.push_str("|-"),
            }
        }
    }
    for menu in &menus {
        shown.push_str(&format!("#{}:{:?}", menu.label, menu.role));
        walk(&menu.entries, &mut shown, &mut bindings);
    }
    MENUS.with(|current| *current.borrow_mut() = menus);
    let changed = SHOWN.with(|current| {
        let changed = *current.borrow() != shown;
        *current.borrow_mut() = shown;
        changed
    });
    if !bindings.is_empty() {
        cx.bind_keys(bindings);
    }
    if changed {
        cx.defer(|cx| crate::host::set_menus(crate::host::host().def, cx));
    }
}

/// The items of the menus with `role`, each menu's after a separator.
pub(crate) fn items(role: &str) -> Vec<MenuItem> {
    MENUS.with(|menus| {
        let mut items = Vec::new();
        for menu in menus.borrow().iter().filter(|menu| menu.role == Some(role)) {
            if !items.is_empty() {
                items.push(MenuItem::separator());
            }
            items.extend(menu.entries.iter().map(item));
        }
        items
    })
}

/// The menus of the application's own, without a role.
pub(crate) fn own_menus() -> Vec<Menu> {
    MENUS.with(|menus| {
        menus
            .borrow()
            .iter()
            .filter(|menu| menu.role.is_none())
            .map(|menu| Menu::new(menu.label.clone()).items(menu.entries.iter().map(item)))
            .collect()
    })
}

fn item(entry: &BarEntry) -> MenuItem {
    match entry {
        BarEntry::Item {
            target,
            label,
            keys,
            enabled,
            checked,
            ..
        } => {
            let (target, keys) = (
                SharedString::from(target.clone()),
                SharedString::from(keys.clone().unwrap_or_default()),
            );
            let item = if *enabled {
                MenuItem::action(label.clone(), BarCommand { target, keys })
            } else {
                MenuItem::action(label.clone(), DisabledCommand { target, keys }).disabled(true)
            };
            item.checked(*checked)
        }
        BarEntry::Menu { label, entries } => {
            MenuItem::submenu(Menu::new(label.clone()).items(entries.iter().map(item)))
        }
        BarEntry::Divider => MenuItem::separator(),
    }
}

#[cfg(not(target_os = "macos"))]
const BAR_HEIGHT: f32 = 28.0;

#[cfg(not(target_os = "macos"))]
thread_local! {
    /// Index of the currently expanded top-level menu in `bar_strip`, if any.
    static OPEN_MENU: RefCell<Option<usize>> = const { RefCell::new(None) };
    /// Active submenu index path beneath the open top-level menu.
    static OPEN_SUBMENUS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// Window-space bounds of each top-level menu button, for dropdown anchoring.
    static BUTTON_BOUNDS: RefCell<Vec<Option<Bounds<Pixels>>>> = const { RefCell::new(Vec::new()) };
    /// Window-space bounds of submenu trigger rows, keyed by submenu path.
    static SUBMENU_BOUNDS: RefCell<HashMap<Vec<usize>, Bounds<Pixels>>> =
        RefCell::new(HashMap::new());
}

#[cfg(not(target_os = "macos"))]
#[derive(Clone, Copy)]
struct BarPalette {
    bar_bg: gpui::Rgba,
    fg: gpui::Rgba,
    fg_muted: gpui::Rgba,
    fg_disabled: gpui::Rgba,
    bar_border: gpui::Rgba,
    menu_bg: gpui::Rgba,
    menu_border: gpui::Rgba,
    divider: gpui::Rgba,
    bar_hover: gpui::Rgba,
    bar_active: gpui::Rgba,
    item_hover: gpui::Rgba,
    check: gpui::Rgba,
}

#[cfg(not(target_os = "macos"))]
fn bar_palette(c: &Ctx) -> BarPalette {
    #[cfg(feature = "md3e")]
    {
        use gpui_kit_material::color::ColorRole;
        use gpui_kit_material::theme as mat_theme;
        let _ = c;
        let bar_bg = mat_theme::color(ColorRole::SURFACE_CONTAINER);
        let fg = mat_theme::color(ColorRole::ON_SURFACE);
        let fg_muted = mat_theme::color(ColorRole::ON_SURFACE_VARIANT);
        let mut fg_disabled = fg;
        fg_disabled.a = 0.38;
        let outline = mat_theme::color(ColorRole::OUTLINE_VARIANT);
        let mut divider = outline;
        divider.a = 0.55;
        let menu_bg = mat_theme::color(ColorRole::SURFACE_CONTAINER_HIGH);
        BarPalette {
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
            check: mat_theme::color(ColorRole::PRIMARY),
        }
    }
    #[cfg(not(feature = "md3e"))]
    {
        BarPalette {
            bar_bg: c.color("surface.panel"),
            fg: c.color("text.primary"),
            fg_muted: c.color("text.secondary"),
            fg_disabled: c.color("disabled.foreground"),
            bar_border: c.color("separator"),
            menu_bg: c.color("popup.surface"),
            menu_border: c.color("popup.border"),
            divider: c.color("separator"),
            bar_hover: c.color("hover.overlay"),
            bar_active: c.color("pressed.overlay"),
            item_hover: c.color("hover.overlay"),
            check: c.color("accent"),
        }
    }
}

/// Close any expanded dropdown in the desktop menu bar; returns whether one was open.
#[cfg(not(target_os = "macos"))]
pub(crate) fn close_menu() -> bool {
    let was_open = OPEN_MENU.with(|slot| slot.borrow_mut().take().is_some());
    OPEN_SUBMENUS.with(|slot| slot.borrow_mut().clear());
    if was_open {
        crate::host::redraw();
    }
    was_open
}

#[cfg(not(target_os = "macos"))]
fn resolved_menu_title(label: &str, role: Option<&'static str>) -> String {
    if !label.trim().is_empty() {
        return label.to_string();
    }
    match role {
        Some("application" | "app") => crate::text::tr(crate::host::host().def.name),
        Some("file") => crate::text::tr("bern.menu.file"),
        Some("edit") => crate::text::tr("bern.menu.edit"),
        Some("view") => crate::text::tr("bern.menu.view"),
        Some("window") => crate::text::tr("bern.window.switcher"),
        Some("help" | "about") => crate::text::tr("bern.menu.help"),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

#[cfg(not(target_os = "macos"))]
fn format_shortcut(keys: &str) -> String {
    keys.split('-')
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            "ctrl" | "cmd" => "Ctrl".to_string(),
            "shift" => "Shift".to_string(),
            "alt" => "Alt".to_string(),
            "enter" => "Enter".to_string(),
            "backspace" => "Backspace".to_string(),
            "escape" => "Esc".to_string(),
            "space" => "Space".to_string(),
            "tab" => "Tab".to_string(),
            "up" => "↑".to_string(),
            "down" => "↓".to_string(),
            "left" => "←".to_string(),
            "right" => "→".to_string(),
            other if other.len() == 1 => other.to_ascii_uppercase(),
            other
                if other.starts_with('f')
                    && other[1..].bytes().all(|b| b.is_ascii_digit())
                    && other.len() > 1 =>
            {
                other.to_ascii_uppercase()
            }
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(not(target_os = "macos"))]
fn render_menu_panel(
    entries: &[BarEntry],
    path: &[usize],
    anchor: Option<Bounds<Pixels>>,
    is_submenu: bool,
    palette: BarPalette,
    open_submenus: &[usize],
    max_height: f32,
) -> gpui::AnyElement {
    let any_checked = entries
        .iter()
        .any(|entry| matches!(entry, BarEntry::Item { checked: true, .. }));
    let depth = path.len().saturating_sub(1);
    let path_tag = path
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join("-");

    let mut list = div()
        .id(gpui::ElementId::Name(
            format!("bern-menu-bar-panel-{path_tag}").into(),
        ))
        .flex()
        .flex_col()
        .w_full()
        .max_h(px(max_height.max(120.0)))
        .overflow_y_scroll()
        .p(px(5.0));

    let mut open_child: Option<(Vec<usize>, Vec<BarEntry>)> = None;

    for (item_idx, entry) in entries.iter().enumerate() {
        match entry {
            BarEntry::Divider => {
                list = list.child(div().my(px(4.0)).h(px(1.0)).w_full().bg(palette.divider));
            }
            BarEntry::Item {
                label,
                keys,
                enabled,
                checked,
                press,
                ..
            } => {
                let row_fg = if *enabled {
                    palette.fg
                } else {
                    palette.fg_disabled
                };
                let key_fg = if *enabled {
                    palette.fg_muted
                } else {
                    palette.fg_disabled
                };
                let check_fg = if *enabled {
                    palette.check
                } else {
                    palette.fg_disabled
                };
                let shortcut_text = keys
                    .as_deref()
                    .filter(|k| !k.is_empty())
                    .map(format_shortcut);
                let mut row = div()
                    .id(gpui::ElementId::Name(
                        format!("bern-menu-bar-row-{path_tag}-{item_idx}").into(),
                    ))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(28.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .text_size(px(13.0))
                    .text_color(row_fg)
                    .when(any_checked, |row| {
                        row.child(
                            div()
                                .w(px(14.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.0))
                                .text_color(check_fg)
                                .when(*checked, |mark| mark.child("✓")),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .child(label.clone()),
                    )
                    .when_some(shortcut_text, |row, shortcut| {
                        row.child(
                            div()
                                .flex_none()
                                .pl(px(12.0))
                                .text_size(px(11.0))
                                .text_color(key_fg)
                                .child(shortcut),
                        )
                    });
                if *enabled {
                    let press = press.clone();
                    let hover_bg = palette.item_hover;
                    row = row
                        .hover(move |s| s.bg(hover_bg))
                        .on_hover(move |hovered, _, _| {
                            if *hovered {
                                let trimmed = OPEN_SUBMENUS.with(|slot| {
                                    let mut stack = slot.borrow_mut();
                                    if stack.len() > depth {
                                        stack.truncate(depth);
                                        true
                                    } else {
                                        false
                                    }
                                });
                                if trimmed {
                                    crate::host::redraw();
                                }
                            }
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            close_menu();
                            press(cx);
                        });
                }
                list = list.child(row);
            }
            BarEntry::Menu {
                label,
                entries: sub_entries,
            } => {
                let mut child_sub_path = open_submenus[..depth.min(open_submenus.len())].to_vec();
                child_sub_path.push(item_idx);
                let mut full_child_path = path.to_vec();
                full_child_path.push(item_idx);
                let is_sub_open = open_submenus.get(depth) == Some(&item_idx);
                if is_sub_open && !sub_entries.is_empty() {
                    open_child = Some((full_child_path.clone(), sub_entries.clone()));
                }
                let hover_bg = palette.item_hover;
                let row_bg = if is_sub_open {
                    palette.item_hover
                } else {
                    gpui::rgba(0)
                };
                let hover_sub = child_sub_path.clone();
                let click_sub = child_sub_path;
                let bounds_key = full_child_path;
                let row = div()
                    .id(gpui::ElementId::Name(
                        format!("bern-menu-bar-sub-{path_tag}-{item_idx}").into(),
                    ))
                    .relative()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(28.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .bg(row_bg)
                    .text_size(px(13.0))
                    .text_color(palette.fg)
                    .hover(move |s| s.bg(hover_bg))
                    .when(any_checked, |row| row.child(div().w(px(14.0)).flex_none()))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .child(label.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .pl(px(12.0))
                            .text_size(px(11.0))
                            .text_color(palette.fg_muted)
                            .child("▸"),
                    )
                    .on_hover(move |hovered, _, _| {
                        if *hovered {
                            let changed = OPEN_SUBMENUS.with(|slot| {
                                let mut stack = slot.borrow_mut();
                                if *stack != hover_sub {
                                    *stack = hover_sub.clone();
                                    true
                                } else {
                                    false
                                }
                            });
                            if changed {
                                crate::host::redraw();
                            }
                        }
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        OPEN_SUBMENUS.with(|slot| {
                            let mut stack = slot.borrow_mut();
                            if *stack == click_sub {
                                stack.pop();
                            } else {
                                *stack = click_sub.clone();
                            }
                        });
                        crate::host::redraw();
                    })
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                SUBMENU_BOUNDS.with(|slot| {
                                    slot.borrow_mut().insert(bounds_key.clone(), bounds);
                                });
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    );
                list = list.child(row);
            }
        }
    }

    let placed = match anchor {
        Some(bounds) if is_submenu => anchored()
            .position_mode(AnchoredPositionMode::Window)
            .anchor(Anchor::TopLeft)
            .position(point(bounds.right() + px(2.0), bounds.top() - px(4.0))),
        Some(bounds) => anchored()
            .position_mode(AnchoredPositionMode::Window)
            .anchor(Anchor::TopLeft)
            .position(point(bounds.left(), bounds.bottom() + px(2.0))),
        None => anchored().anchor(Anchor::TopLeft),
    };

    #[cfg(feature = "md3e")]
    let (panel_radius, panel_shadow) = (
        px(10.0),
        gpui_kit_material::tokens::elevation::level3(),
    );
    #[cfg(not(feature = "md3e"))]
    let (panel_radius, panel_shadow) = (
        px(8.0),
        vec![gpui::BoxShadow {
            color: gpui::rgba(0x0000_0048).into(),
            offset: point(px(0.0), px(6.0)),
            blur_radius: px(18.0),
            spread_radius: px(0.0),
            inset: false,
        }],
    );

    let panel_shell = div()
        .occlude()
        .flex()
        .flex_col()
        .min_w(px(208.0))
        .max_w(px(340.0))
        .rounded(panel_radius)
        .border_1()
        .border_color(palette.menu_border)
        .bg(palette.menu_bg)
        .text_color(palette.fg)
        .shadow(panel_shadow)
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .child(list);

    let priority = 11 + depth;
    let panel = deferred(
        placed
            .snap_to_window_with_margin(px(6.0))
            .child(panel_shell),
    )
    .with_priority(priority)
    .into_any_element();

    if let Some((child_path, child_entries)) = open_child {
        let sub_anchor = SUBMENU_BOUNDS.with(|slot| slot.borrow().get(&child_path).copied());
        let sub_panel = render_menu_panel(
            &child_entries,
            &child_path,
            sub_anchor,
            true,
            palette,
            open_submenus,
            max_height,
        );
        div()
            .absolute()
            .size_0()
            .child(panel)
            .child(sub_panel)
            .into_any_element()
    } else {
        panel
    }
}

/// Whether the desktop menu bar currently has at least one visible menu.
#[cfg(not(target_os = "macos"))]
pub(crate) fn has_visible_menus() -> bool {
    MENUS.with(|menus| {
        menus.borrow().iter().any(|menu| {
            let title = resolved_menu_title(&menu.label, menu.role);
            !title.is_empty() && !menu.entries.is_empty()
        })
    })
}

/// Compact desktop horizontal menu bar for Linux and Windows when the primary
/// window declares a `MenuBar`; returns `None` when no menus are declared.
///
/// When `inline_in_titlebar` is `Some((bar_height, leading_room, trailing_room))`,
/// the menu strip occupies the unified title bar's row directly alongside the
/// window caption buttons, with the remaining free space acting as the window
/// drag region.
#[cfg(not(target_os = "macos"))]
pub(crate) fn bar_strip(
    c: &Ctx,
    inline_in_titlebar: Option<(f32, f32, f32)>,
) -> Option<crate::El> {
    let visible: Vec<(String, Vec<BarEntry>)> = MENUS.with(|menus| {
        menus
            .borrow()
            .iter()
            .filter_map(|menu| {
                let title = resolved_menu_title(&menu.label, menu.role);
                if title.is_empty() || menu.entries.is_empty() {
                    None
                } else {
                    Some((title, menu.entries.clone()))
                }
            })
            .collect()
    });
    if visible.is_empty() {
        return None;
    }

    let open_menu = OPEN_MENU.with(|slot| {
        let mut cur = slot.borrow_mut();
        if let Some(idx) = *cur
            && idx >= visible.len()
        {
            *cur = None;
            OPEN_SUBMENUS.with(|subs| subs.borrow_mut().clear());
        }
        *cur
    });
    let open_submenus = OPEN_SUBMENUS.with(|slot| slot.borrow().clone());
    let palette = bar_palette(c);

    let win_width = c.win().width.get();
    let win_height = c.win().height.get();
    let inset = c.win().inset.get();
    let top = c.win().title_bar.get();
    let is_inline = inline_in_titlebar.is_some();
    let (strip_h, lead_room, trail_room) = match inline_in_titlebar {
        Some((h, lead, trail)) => (h, lead.max(0.0), trail.max(0.0)),
        None => (BAR_HEIGHT, 0.0, 0.0),
    };
    let button_h = if is_inline { 24.0 } else { 22.0 };
    let max_menu_height = if is_inline {
        (win_height - 16.0).max(120.0)
    } else {
        (win_height - BAR_HEIGHT - 16.0).max(120.0)
    };

    let mut strip = div()
        .id("bern-menu-bar")
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .w_full()
        .h(px(strip_h))
        .overflow_hidden()
        .bg(palette.bar_bg)
        .border_b_1()
        .border_color(palette.bar_border)
        .text_color(palette.fg)
        .on_mouse_down(MouseButton::Left, |_, _, _| {
            close_menu();
        });

    let mut track = div()
        .flex()
        .flex_row()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .items_center()
        .overflow_hidden()
        .gap(px(2.0))
        .when(!is_inline || lead_room <= 0.0, |el| el.pl(px(6.0)))
        .when(!is_inline || trail_room <= 0.0, |el| el.pr(px(6.0)));

    let mut open_dropdown: Option<gpui::AnyElement> = None;

    for (idx, (title, entries)) in visible.into_iter().enumerate() {
        let is_open = open_menu == Some(idx);
        let btn_bg = if is_open {
            palette.bar_active
        } else {
            gpui::rgba(0)
        };
        let hover_bg = if is_open {
            palette.bar_active
        } else {
            palette.bar_hover
        };
        let button = div()
            .id(gpui::ElementId::Name(
                format!("bern-menu-bar-top-{idx}").into(),
            ))
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .h(px(button_h))
            .px(px(8.0))
            .rounded(px(4.0))
            .bg(btn_bg)
            .text_size(px(12.0))
            .font_weight(FontWeight::NORMAL)
            .text_color(palette.fg)
            .hover(move |s| s.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let was_same = OPEN_MENU.with(|slot| *slot.borrow() == Some(idx));
                if was_same {
                    close_menu();
                } else {
                    OPEN_MENU.with(|slot| *slot.borrow_mut() = Some(idx));
                    OPEN_SUBMENUS.with(|slot| slot.borrow_mut().clear());
                    crate::host::redraw();
                }
            })
            .on_hover(move |hovered, _, _| {
                if *hovered {
                    let switched = OPEN_MENU.with(|slot| {
                        let mut cur = slot.borrow_mut();
                        if cur.is_some() && *cur != Some(idx) {
                            *cur = Some(idx);
                            true
                        } else {
                            false
                        }
                    });
                    if switched {
                        OPEN_SUBMENUS.with(|slot| slot.borrow_mut().clear());
                        crate::host::redraw();
                    }
                }
            })
            .child(title)
            .child(
                canvas(
                    move |bounds, _, _| {
                        BUTTON_BOUNDS.with(|slot| {
                            let mut vec = slot.borrow_mut();
                            if vec.len() <= idx {
                                vec.resize(idx + 1, None);
                            }
                            vec[idx] = Some(bounds);
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        track = track.child(button);

        if is_open {
            let anchor = BUTTON_BOUNDS.with(|slot| slot.borrow().get(idx).copied().flatten());
            open_dropdown = Some(render_menu_panel(
                &entries,
                &[idx],
                anchor,
                false,
                palette,
                &open_submenus,
                max_menu_height,
            ));
        }
    }

    if is_inline {
        track = track.child(crate::chrome::drag(
            div().flex_1().min_w(px(0.0)).h_full(),
        ));
    }

    if is_inline && lead_room > 0.0 {
        strip = strip.child(div().flex_none().w(px(lead_room)).h_full());
    }
    strip = strip.child(track);
    if is_inline && trail_room > 0.0 {
        strip = strip.child(div().flex_none().w(px(trail_room)).h_full());
    }

    if let Some(dropdown) = open_dropdown {
        let backdrop_y = if is_inline {
            inset + strip_h
        } else {
            inset + top + BAR_HEIGHT
        };
        let backdrop_h = if is_inline {
            win_height.max(0.0)
        } else {
            (win_height - BAR_HEIGHT).max(0.0)
        };
        let backdrop = deferred(
            anchored()
                .position_mode(AnchoredPositionMode::Window)
                .anchor(Anchor::TopLeft)
                .position(point(px(inset), px(backdrop_y)))
                .child(
                    div()
                        .id("bern-menu-bar-backdrop")
                        .w(px(win_width))
                        .h(px(backdrop_h))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                            close_menu();
                        })
                        .on_mouse_down(MouseButton::Right, |_, _, cx| {
                            cx.stop_propagation();
                            close_menu();
                        }),
                ),
        )
        .with_priority(10);
        strip = strip.child(backdrop).child(dropdown);
    }

    Some(strip.into_any_element())
}
