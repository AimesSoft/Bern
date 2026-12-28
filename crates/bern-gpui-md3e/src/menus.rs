//! Material 3 Expressive menus and grouped controls:
//! `menu`, `context_menu`, `entry_list`, and `control_group`.
//!
//! Uses M3E `MaterialButton` / `IconButton` triggers, `SURFACE_CONTAINER` menu
//! lists with `LabelLarge` typography, `MaterialDivider` separators, Material
//! checkmarks, error tone for destructive items, and M3E `ControlGroup`
//! capsule framing, while preserving Bern's `overlay` state, `Esc` dismissal,
//! keyboard shortcuts, and `session` control registration.

use crate::icons as md3_icons;
use bern_gpui::El;
use bern_gpui::host_kit::Ctx;
use bern_gpui::host_kit::look::Shape;
use bern_gpui::host_kit::px;
use bern_gpui::host_kit::{Actions, Control};
use bern_gpui::{MenuEntry, MenuProps};
use gpui::prelude::FluentBuilder;
use gpui::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Stateful, StatefulInteractiveElement, Styled, div,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{
    ButtonShape, ButtonSize, ButtonVariant, DividerVariant, IconButton, IconButtonVariant,
    MaterialButton, MaterialDivider,
};
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::shape::{RADIUS_FULL, RADIUS_SMALL};
use gpui_kit_material::tokens::typography::{TypeRole, rem};
use std::rc::Rc;

pub(crate) fn menu(
    c: &Ctx,
    id: &'static str,
    label: String,
    props: MenuProps,
    entries: Vec<MenuEntry>,
) -> El {
    let target = c.key(id);
    let open = bern_gpui::host_kit::overlay::is_open(&target);
    let enabled = c.enabled();
    let toggle: Rc<dyn Fn(&mut App)> = {
        let target = target.clone();
        Rc::new(move |_: &mut App| {
            bern_gpui::host_kit::overlay::set_open(
                &target,
                !bern_gpui::host_kit::overlay::is_open(&target),
            )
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
            activate: Some(Rc::clone(&toggle)),
            ..Actions::default()
        },
    });

    let grow = c.grow();
    let compact_h = props.height.filter(|&h| h <= 30.0);
    let btn_size = match props.height {
        Some(h) if h <= 34.0 => ButtonSize::ExtraSmall,
        Some(h) if h >= 52.0 => ButtonSize::Medium,
        _ => ButtonSize::Small,
    };
    let btn_shape = match props.shape {
        Shape::Default => ButtonShape::Round,
        Shape::Capsule | Shape::Chip => ButtonShape::Round,
    };

    let trigger: El = if props.icon_only
        && let Some(icon_name) = props.icon
    {
        let variant = if props.height.is_some() {
            IconButtonVariant::Tonal
        } else {
            IconButtonVariant::Standard
        };
        let mut btn = IconButton::new(
            c.element_id(id),
            md3_icons::icon_or_fallback(icon_name, None),
            label,
        )
        .variant(variant)
        .button_size(btn_size)
        .shape(btn_shape)
        .toggle(true)
        .selected(open)
        .disabled(!enabled)
        .when_some(compact_h, |el, h| {
            el.size(px(h)).min_w(px(0.0)).overflow_hidden()
        });
        if enabled {
            let toggle = Rc::clone(&toggle);
            btn = btn.on_click(move |_, _, cx| {
                cx.stop_propagation();
                toggle(cx);
            });
        }
        div()
            .min_w(px(0.0))
            .when(!grow.width && !grow.flex, |el| el.flex_none())
            .when(enabled, |el| {
                el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .child(btn)
            .into_any_element()
    } else if props.icon_only {
        let mut btn = MaterialButton::new(c.element_id(id))
            .variant(ButtonVariant::Text)
            .button_size(btn_size)
            .shape(btn_shape)
            .disabled(!enabled)
            .accessibility_label(label.clone())
            .when_some(compact_h, |el, h| {
                el.h(px(h)).min_w(px(0.0)).overflow_hidden().px(px(6.0))
            })
            .when(compact_h.is_some_and(|h| h <= 26.0), |el| {
                el.text_size(px(12.0)).line_height(px(16.0))
            })
            .when(grow.width || grow.flex, |el| el.w_full().min_w(px(0.0)))
            .when(!grow.width && !grow.flex, |el| {
                el.max_w(gpui::relative(1.0))
            })
            .child(
                div()
                    .min_w(px(0.0))
                    .max_w(gpui::relative(1.0))
                    .truncate()
                    .when(props.bold, |el| el.font_weight(FontWeight::BOLD))
                    .child(label),
            );
        if enabled {
            let toggle = Rc::clone(&toggle);
            btn = btn.on_click(move |_, _, cx| {
                cx.stop_propagation();
                toggle(cx);
            });
        }
        div()
            .min_w(px(0.0))
            .when(grow.width || grow.flex, |el| el.w_full())
            .when(!grow.width && !grow.flex, |el| {
                el.flex_none().max_w(gpui::relative(1.0))
            })
            .when(enabled, |el| {
                el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .child(btn)
            .into_any_element()
    } else {
        let chevron_el = div().flex_none().child(md3_icons::render_icon(
            if open { "chevron.up" } else { "chevron.down" },
            if compact_h.is_some() { 14.0 } else { 16.0 },
            if open {
                mat_color(ColorRole::ON_SECONDARY_CONTAINER)
            } else {
                mat_color(ColorRole::ON_SURFACE_VARIANT)
            },
        ));
        let mut btn = MaterialButton::new(c.element_id(id))
            .variant(ButtonVariant::Tonal)
            .button_size(btn_size)
            .shape(btn_shape)
            .toggle(true)
            .selected(open)
            .disabled(!enabled)
            .accessibility_label(label.clone())
            .when_some(compact_h, |el, h| {
                el.h(px(h)).min_w(px(0.0)).overflow_hidden().px(px(6.0))
            })
            .when(compact_h.is_some_and(|h| h <= 26.0), |el| {
                el.text_size(px(12.0)).line_height(px(16.0))
            })
            .when(grow.width || grow.flex, |el| el.w_full().min_w(px(0.0)))
            .when(!grow.width && !grow.flex, |el| {
                el.max_w(gpui::relative(1.0))
            });
        if let Some(icon_name) = props.icon {
            btn = btn.icon(md3_icons::icon_or_fallback(icon_name, None));
        }
        btn = btn.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .min_w(px(0.0))
                .gap(px(4.0))
                .child(
                    div()
                        .flex_auto()
                        .min_w(px(0.0))
                        .truncate()
                        .when(props.bold, |el| el.font_weight(FontWeight::BOLD))
                        .child(label),
                )
                .child(chevron_el),
        );
        if enabled {
            let toggle = Rc::clone(&toggle);
            btn = btn.on_click(move |_, _, cx| {
                cx.stop_propagation();
                toggle(cx);
            });
        }
        div()
            .min_w(px(0.0))
            .when(grow.width || grow.flex, |el| el.w_full())
            .when(!grow.width && !grow.flex, |el| {
                el.flex_none().max_w(gpui::relative(1.0))
            })
            .when(enabled, |el| {
                el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .child(btn)
            .into_any_element()
    };

    let list = entry_list(c, &target, entries, props.hide_disabled);
    grow.apply(
        div()
            .relative()
            .min_w(px(0.0))
            .when(!grow.width && !grow.flex, |el| {
                el.flex_none().max_w(gpui::relative(1.0))
            })
            .child(trigger)
            .child(bern_gpui::host_kit::overlay::opener_place(&target))
            .when(open, |element| {
                element.child(bern_gpui::host_kit::overlay::panel_placed(
                    c,
                    &target,
                    list,
                    props.placement,
                ))
            }),
    )
    .into_any_element()
}

pub(crate) fn context_menu(
    c: &Ctx,
    id: &'static str,
    button: &dyn Fn(&Ctx) -> El,
    entries: Vec<MenuEntry>,
) -> El {
    let target = format!("{}#context", c.key(id));
    let grow = c.grow();
    let button = button(&c.grown(bern_gpui::Grow {
        flex: false,
        width: grow.width || grow.flex,
        height: grow.height || grow.flex,
        keep: false,
    }));
    let open = bern_gpui::host_kit::overlay::is_open(&target);
    let opener = target.clone();
    let wrapper = div()
        .flex()
        .flex_col()
        .flex_none()
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            bern_gpui::host_kit::overlay::open_at(&opener, event.position);
        })
        .child(button);
    let wrapper = c.grow().apply(wrapper);
    if !open {
        return wrapper.into_any_element();
    }
    let list = entry_list(c, &target, entries, false);
    wrapper
        .child(bern_gpui::host_kit::overlay::panel(c, &target, list))
        .into_any_element()
}

/// M3E styled menu items list: `LabelLarge` typography, 40dp minimum touch
/// rows, `SECONDARY_CONTAINER` selected highlight, `ON_SURFACE` 8%/12% state
/// layers, `ERROR` destructive tone, and `MaterialDivider` separators.
pub(crate) fn entry_list(
    _c: &Ctx,
    target: &str,
    entries: Vec<MenuEntry>,
    hide_disabled: bool,
) -> Stateful<gpui::Div> {
    let any_checked = entries.iter().any(|entry| {
        matches!(entry, MenuEntry::Item { checked: Some(_), enabled, .. } if !hide_disabled || *enabled)
    });
    let label_scale = TypeRole::LabelLarge.scale();
    let hover_bg = mat_color(ColorRole::ON_SURFACE).opacity(0.08);
    let pressed_bg = mat_color(ColorRole::ON_SURFACE).opacity(0.12);
    let selected_bg = mat_color(ColorRole::SECONDARY_CONTAINER);
    let selected_fg = mat_color(ColorRole::ON_SECONDARY_CONTAINER);
    let normal_fg = mat_color(ColorRole::ON_SURFACE);
    let error_fg = mat_color(ColorRole::ERROR);
    let disabled_fg = mat_color(ColorRole::ON_SURFACE).opacity(0.38);

    let mut div_idx = 0usize;
    let mut item_idx = 0usize;
    div()
        .id(ElementId::Name(format!("{target}.entries").into()))
        .flex()
        .flex_col()
        .min_w(px(208.0))
        .min_h(px(0.0))
        .overflow_y_scroll()
        .p(rem(6.0))
        .gap(rem(2.0))
        .children(
            entries
                .into_iter()
                .filter(|entry| {
                    !hide_disabled || !matches!(entry, MenuEntry::Item { enabled: false, .. })
                })
                .map(|entry| match entry {
                    MenuEntry::Divider => {
                        div_idx += 1;
                        div()
                            .py(rem(4.0))
                            .child(
                                MaterialDivider::new(ElementId::Name(
                                    format!("{target}.div.{div_idx}").into(),
                                ))
                                .variant(DividerVariant::FullWidth),
                            )
                            .into_any_element()
                    }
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
                        let is_checked = checked == Some(true);
                        let fg = match (enabled, destructive, is_checked) {
                            (false, _, _) => disabled_fg,
                            (true, true, _) => error_fg,
                            (true, false, true) => selected_fg,
                            (true, false, false) => normal_fg,
                        };
                        let close = target.to_string();
                        let mut row = div()
                            .id(ElementId::Name(
                                format!("{target}.item.{item_idx}.{id}").into(),
                            ))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rem(12.0))
                            .min_h(rem(40.0))
                            .px(rem(12.0))
                            .rounded(RADIUS_SMALL)
                            .text_size(label_scale.font_size)
                            .line_height(label_scale.line_height)
                            .font_weight(FontWeight(f32::from(label_scale.font_weight)))
                            .text_color(fg)
                            .when(is_checked && enabled && !destructive, |el| {
                                el.bg(selected_bg)
                            })
                            .when(any_checked, |el| {
                                el.child(
                                    div()
                                        .size(px(18.0))
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(is_checked, |mark| {
                                            mark.child(md3_icons::render_icon(
                                                "checkmark",
                                                16.0,
                                                fg,
                                            ))
                                        }),
                                )
                            })
                            .children(
                                icon.map(|icon_name| md3_icons::render_icon(icon_name, 18.0, fg)),
                            )
                            .child(div().flex_1().truncate().child(label));

                        if enabled {
                            row = row
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .active(move |s| s.bg(pressed_bg))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    bern_gpui::host_kit::overlay::set_open(&close, false);
                                    press(cx);
                                });
                        }
                        row.into_any_element()
                    }
                }),
        )
}

/// M3E `ControlGroup`: connected capsule surface grouping related controls.
pub(crate) fn control_group(_c: &Ctx, height: Option<f32>, children: Vec<El>) -> El {
    let mut row = div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(2.0))
        .p(px(3.0))
        .rounded(RADIUS_FULL)
        .bg(mat_color(ColorRole::SURFACE_CONTAINER_HIGH))
        .border_1()
        .border_color(mat_color(ColorRole::OUTLINE_VARIANT))
        .children(children);
    if let Some(h) = height {
        row = row.h(px(h));
    }
    row.into_any_element()
}
