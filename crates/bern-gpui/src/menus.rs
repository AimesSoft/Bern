//! `Menu`: a button that opens a list of commands, and the option labels of
//! pickers; `ContextMenu`: the commands a button opens with a secondary
//! click; `ControlGroup`: controls on one capsule surface.

use crate::ctx::Ctx;
use crate::look::{self, Colors, Shape};
use crate::session::{Actions, Control};
use crate::units::px;
use crate::{El, icons};
use gpui::prelude::FluentBuilder;
use gpui::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div,
};
use std::rc::Rc;

/// One entry of a menu: a command, or a separator.
#[derive(Clone)]
pub enum MenuEntry {
    Item {
        id: &'static str,
        label: String,
        icon: Option<&'static str>,
        destructive: bool,
        checked: Option<bool>,
        enabled: bool,
        press: crate::ctx::Press,
    },
    Divider,
}

/// A menu item: its action, with the open panel or clipboard paste first.
#[allow(clippy::too_many_arguments)]
pub fn menu_item(
    c: &Ctx,
    id: &'static str,
    label: String,
    icon: Option<&'static str>,
    destructive: bool,
    checked: Option<bool>,
    enabled: bool,
    pick: Option<crate::FilePrompt>,
    paste: Option<crate::Field>,
    shortcut: Option<String>,
    action: Option<crate::Act>,
) -> MenuEntry {
    let enabled = enabled && c.enabled();
    let (set_file, file_kinds) = crate::controls::file_actions(c, pick.as_ref(), action.as_ref());
    let press = crate::controls::press_with_paste(c, pick, paste, action);
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "menu_item",
        label: label.clone(),
        value: checked.map(|on| if on { "checked" } else { "unchecked" }.to_string()),
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&press)),
            set_file,
            file_kinds,
            ..Actions::default()
        },
    });
    if enabled {
        crate::controls::register_shortcut(c, shortcut.as_deref(), &press);
    }
    MenuEntry::Item {
        id,
        label,
        icon,
        destructive,
        checked,
        enabled,
        press,
    }
}

/// How a `Menu`'s button shows.
#[derive(Clone, Copy, Debug, Default)]
pub struct MenuProps {
    pub icon: Option<&'static str>,
    /// The icon alone, as an icon button (or plain text without arrow when no icon).
    pub icon_only: bool,
    pub shape: Shape,
    pub height: Option<f32>,
    /// Leave disabled items out instead of dimming them.
    pub hide_disabled: bool,
    /// Render the trigger label in bold.
    pub bold: bool,
    /// Preferred side (`"above"` or `"below"`).
    pub placement: Option<&'static str>,
}

/// `Menu`: a button that opens its commands below it.
pub fn menu(
    c: &Ctx,
    id: &'static str,
    label: String,
    props: MenuProps,
    entries: Vec<MenuEntry>,
) -> El {
    crate::kit::active().menu(c, id, label, props, entries)
}

pub(crate) fn default_menu(
    c: &Ctx,
    id: &'static str,
    label: String,
    props: MenuProps,
    entries: Vec<MenuEntry>,
) -> El {
    let target = c.key(id);
    let open = crate::overlay::is_open(&target);
    let enabled = c.enabled();
    let toggle = {
        let target = target.clone();
        Rc::new(move |_: &mut App| {
            crate::overlay::set_open(&target, !crate::overlay::is_open(&target))
        })
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "menu",
        label: label.clone(),
        value: Some(open.to_string()),
        enabled,
        actions: Actions {
            activate: Some(toggle.clone()),
            ..Actions::default()
        },
    });
    let weight = if props.bold {
        FontWeight::BOLD
    } else {
        FontWeight::MEDIUM
    };
    let button = if props.icon_only && props.icon.is_some() {
        let side = props.height.unwrap_or(36.0);
        let recipe = if props.height.is_some() {
            "button.standard"
        } else {
            "icon_button"
        };
        let colors = Colors::recipe(
            c,
            recipe,
            if enabled { "rest" } else { "disabled" },
            props.height.is_some(),
        );
        let hover = if props.height.is_some() {
            c.slot(recipe, "hover", "background")
        } else {
            c.color("hover.overlay")
        };
        look::paint(
            div()
                .id(c.element_id(id))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(side))
                .rounded(px(if props.height.is_some() {
                    side / 2.0
                } else {
                    8.0
                })),
            colors,
        )
        .hover(move |style| style.bg(hover))
        .children(
            props
                .icon
                .map(|icon| icons::icon(icon, 18.0, colors.foreground)),
        )
    } else if props.icon_only {
        let (height, padding, text) = look::metrics(None, props.shape);
        let height = props.height.unwrap_or(height);
        let colors = Colors::recipe(
            c,
            "icon_button",
            if enabled { "rest" } else { "disabled" },
            false,
        );
        let hover = c.color("hover.overlay");
        look::paint(
            div()
                .id(c.element_id(id))
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(height))
                .px(px(padding.min(10.0)))
                .rounded(px(if props.shape == Shape::Default {
                    8.0
                } else {
                    height / 2.0
                }))
                .text_size(px(text))
                .font_weight(weight),
            colors,
        )
        .hover(move |style| style.bg(hover))
        .child(label)
    } else {
        let (height, padding, text) = look::metrics(None, props.shape);
        let height = props.height.unwrap_or(height);
        let colors = Colors::recipe(
            c,
            "button.standard",
            if enabled { "rest" } else { "disabled" },
            true,
        );
        let hover = c.slot("button.standard", "hover", "background");
        look::paint(
            div()
                .id(c.element_id(id))
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(px(6.0))
                .h(px(height))
                .px(px(padding))
                .rounded(px(if props.shape == Shape::Default {
                    8.0
                } else {
                    height / 2.0
                }))
                .text_size(px(text))
                .font_weight(weight),
            colors,
        )
        .hover(move |style| style.bg(hover))
        .children(
            props
                .icon
                .map(|icon| icons::icon(icon, text + 2.5, colors.foreground)),
        )
        .child(label)
        .child(icons::icon("chevron.down", 12.0, c.color("icon.secondary")))
    };
    let button = if enabled {
        button
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                toggle(cx)
            })
    } else {
        button
    };
    div()
        .relative()
        .flex_none()
        .child(button)
        .child(crate::overlay::opener_place(&target))
        .when(open, |element| {
            let list = entry_list(c, &target, entries, props.hide_disabled);
            element.child(crate::overlay::panel_placed(
                c,
                &target,
                list,
                props.placement,
            ))
        })
        .into_any_element()
}

/// `ContextMenu` of a `Button`: a secondary click on the button (GPUI
/// takes a Control-click on macOS for one) opens its commands where the
/// pointer is.
pub fn context_menu(
    c: &Ctx,
    id: &'static str,
    button: &dyn Fn(&Ctx) -> El,
    entries: Vec<MenuEntry>,
) -> El {
    crate::kit::active().context_menu(c, id, button, entries)
}

pub(crate) fn default_context_menu(
    c: &Ctx,
    id: &'static str,
    button: &dyn Fn(&Ctx) -> El,
    entries: Vec<MenuEntry>,
) -> El {
    let target = format!("{}#context", c.key(id));
    // The button takes the room the wrapper is given.
    let grow = c.grow();
    let button = button(&c.grown(crate::Grow {
        flex: false,
        width: grow.width || grow.flex,
        height: grow.height || grow.flex,
        keep: false,
    }));
    let open = crate::overlay::is_open(&target);
    let opener = target.clone();
    let wrapper = div()
        .flex()
        .flex_col()
        .flex_none()
        .on_mouse_down(gpui::MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            crate::overlay::open_at(&opener, event.position);
        })
        .child(button);
    let wrapper = c.grow().apply(wrapper);
    if !open {
        return wrapper.into_any_element();
    }
    let list = entry_list(c, &target, entries, false);
    wrapper
        .child(crate::overlay::panel(c, &target, list))
        .into_any_element()
}

/// The rows of a menu's panel; choosing one closes the panel `target`.
pub fn entry_list(
    c: &Ctx,
    target: &str,
    entries: Vec<MenuEntry>,
    hide_disabled: bool,
) -> gpui::Stateful<gpui::Div> {
    crate::kit::active().entry_list(c, target, entries, hide_disabled)
}

pub(crate) fn default_entry_list(
    c: &Ctx,
    target: &str,
    entries: Vec<MenuEntry>,
    hide_disabled: bool,
) -> gpui::Stateful<gpui::Div> {
    let check_color = c.slot("menu", "selected", "check");
    let error = c.color("status.error");
    let disabled = c.color("disabled.foreground");
    let any_checked = entries.iter().any(|entry| {
        matches!(entry, MenuEntry::Item { checked: Some(_), enabled, .. } if !hide_disabled || *enabled)
    });
    let mut item_idx = 0usize;
    div()
        .id(gpui::ElementId::Name(format!("{target}.entries").into()))
        .flex()
        .flex_col()
        .min_w(px(200.0))
        .min_h(px(0.0))
        .overflow_y_scroll()
        .p(px(4.0))
        .children(
            entries
                .into_iter()
                .filter(|entry| {
                    !hide_disabled || !matches!(entry, MenuEntry::Item { enabled: false, .. })
                })
                .map(|entry| match entry {
                    MenuEntry::Divider => div()
                        .my(px(4.0))
                        .h(px(1.0))
                        .bg(c.color("separator"))
                        .into_any_element(),
                    MenuEntry::Item {
                        id,
                        label,
                        icon,
                        destructive,
                        checked,
                        enabled,
                        press,
                    } => {
                        item_idx += 1;
                        let ir = bern_surface::controls::menu_item(
                            bern_surface::controls::MenuItemSpec {
                                label: label.clone(),
                                icon,
                                checked,
                                reserve_check_column: any_checked,
                                destructive,
                                enabled,
                            },
                        );
                        let color = match (enabled, destructive) {
                            (false, _) => disabled,
                            (true, true) => error,
                            (true, false) => c.color("text.primary"),
                        };
                        let mark_color = if enabled { check_color } else { disabled };
                        let close = target.to_string();
                        crate::surface::as_box(&ir)
                            .map(|b| crate::surface::apply_box(c, div(), b))
                            .unwrap_or_else(div)
                            .id(gpui::ElementId::Name(
                                format!("{target}.item.{item_idx}.{id}").into(),
                            ))
                            .when(any_checked, |row| {
                                row.child(
                                    div().size(px(14.0)).flex_none().when(
                                        checked == Some(true),
                                        |mark| {
                                            mark.child(icons::icon("checkmark", 14.0, mark_color))
                                        },
                                    ),
                                )
                            })
                            .children(icon.map(|icon| icons::icon(icon, 16.0, color)))
                            .child(label)
                            .when(enabled, |row| {
                                row.on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    crate::overlay::set_open(&close, false);
                                    press(cx);
                                })
                            })
                            .into_any_element()
                    }
                }),
        )
}

/// `ControlGroup`: related controls side by side on one capsule surface.
pub fn control_group(c: &Ctx, height: Option<f32>, children: Vec<El>) -> El {
    crate::kit::active().control_group(c, height, children)
}

pub(crate) fn default_control_group(c: &Ctx, height: Option<f32>, children: Vec<El>) -> El {
    let ir =
        bern_surface::controls::control_group(bern_surface::controls::ControlGroupSpec { height });
    crate::surface::GpuiRenderer::new(c)
        .slot("content", children)
        .render(&ir)
}

#[cfg(test)]
mod tests {
    #[test]
    fn default_menu_builds_entry_list_lazily_inside_when_open() {
        // Verify source invariant: `default_menu` must not eagerly call
        // `entry_list` before `.when(open, ...)`.
        let src = include_str!("menus.rs");
        let start = src
            .find("pub(crate) fn default_menu(")
            .expect("default_menu exists");
        let end = src[start..]
            .find("pub fn context_menu(")
            .expect("context_menu follows default_menu");
        let body = &src[start..start + end];
        let when_pos = body.find(".when(open,").expect(".when(open) guard");
        let entry_pos = body.find("entry_list(").expect("entry_list call");
        assert!(
            entry_pos > when_pos,
            "entry_list must only be built inside .when(open, ...)"
        );
    }
}
