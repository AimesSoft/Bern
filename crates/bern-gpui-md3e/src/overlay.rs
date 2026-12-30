//! Material 3 Expressive overlay surfaces and controls:
//! `panel_with`, `popover_button`, `menu_button`, `modal`, and `split_button`.
//!
//! Uses M3E `SURFACE_CONTAINER_HIGH` elevation-3 surfaces, 28dp dialog corners
//! (`RADIUS_EXTRA_LARGE`), 16dp popover/menu surfaces (`RADIUS_LARGE`),
//! `MaterialButton`/`IconButton`/`SplitButton` triggers, and M3E `SCRIM`
//! overlays while keeping 100% of Bern's `overlay` placement math,
//! `POPOVER_STACK` nested-popover light-dismiss, `Esc` dismissal, and `session`
//! contracts.

use crate::icons as md3_icons;
use bern_gpui::host_kit::Ctx;
use bern_gpui::host_kit::layout::color;
use bern_gpui::host_kit::overlay::{
    self, Entry, POPOVER_GAP, POPOVER_MARGIN, POPOVER_MIN_MAX_HEIGHT,
};
use bern_gpui::host_kit::px;
use bern_gpui::host_kit::{Actions, Control};
use bern_gpui::{El, ModalProps, PopoverProps, SplitProps, Style};

/// Material 3 Expressive dialog outer corner radius (`RADIUS_EXTRA_LARGE`).
pub(crate) const MODAL_CORNER: f32 = 28.0;
/// Material 3 Expressive popover/menu outer corner radius (`RADIUS_LARGE`).
pub(crate) const POPUP_CORNER: f32 = 16.0;
use gpui::prelude::FluentBuilder;
use gpui::{
    Anchor, AnchoredPositionMode, ElementId, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, StatefulInteractiveElement, Styled, anchored, deferred, div, point,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{
    ButtonShape, ButtonSize, ButtonVariant, IconButton, IconButtonVariant, MaterialButton,
    SplitButton,
};
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::elevation;
use gpui_kit_material::tokens::shape::{RADIUS_MEDIUM, RADIUS_SMALL};
use gpui_kit_material::tokens::typography::{TypeRole, rem};
use std::rc::Rc;

pub(crate) fn panel_with(
    c: &Ctx,
    target: &str,
    content: El,
    dismiss: Option<bern_gpui::host_kit::Press>,
    style: Option<&'static Style>,
    placement: Option<&'static str>,
) -> El {
    // While an in-window close confirmation is active, suppress transient popup
    // deferred panels without mutating model-backed open state so nested
    // round-2 deferred hitboxes cannot occlude the confirmation dialog.
    if c.has_pending_close() {
        return div().into_any_element();
    }
    let close = target.to_string();
    let win = Rc::clone(c.win());
    let window_width = c.win().width.get();
    let window_height = c.win().height.get();
    let inset = c.win().inset.get();
    let top_edge = inset + c.win().title_bar.get();
    let bottom_edge = top_edge + window_height;
    let place = overlay::opener_bounds(target);
    let (placed, max_height) = match place {
        Some(button) => {
            let gap = gpui::px(POPOVER_GAP);
            let (above, avail) = overlay::compute_popover_placement(
                placement,
                f32::from(button.top()),
                f32::from(button.bottom()),
                top_edge,
                bottom_edge,
            );
            let middle = inset + window_width / 2.0;
            let trailing = f32::from(button.center().x) > middle;
            let x = if trailing {
                button.right()
            } else {
                button.left()
            };
            let (anchor, y) = if above {
                (
                    if trailing {
                        Anchor::BottomRight
                    } else {
                        Anchor::BottomLeft
                    },
                    button.top() - gap,
                )
            } else {
                (
                    if trailing {
                        Anchor::TopRight
                    } else {
                        Anchor::TopLeft
                    },
                    button.bottom() + gap,
                )
            };
            (
                anchored()
                    .position_mode(AnchoredPositionMode::Window)
                    .anchor(anchor)
                    .position(point(x, y)),
                avail,
            )
        }
        None => {
            let above = placement == Some("above");
            let fallback_max =
                (window_height - POPOVER_GAP - POPOVER_MARGIN * 2.0).max(POPOVER_MIN_MAX_HEIGHT);
            (
                anchored()
                    .anchor(if above {
                        Anchor::BottomLeft
                    } else {
                        Anchor::TopLeft
                    })
                    .offset(point(
                        px(0.0),
                        px(if above { -POPOVER_GAP } else { POPOVER_GAP }),
                    )),
                fallback_max,
            )
        }
    };

    let panel_scheme = crate::theme::scheme_for(c.theme().dark, c.theme().seed);
    let scheme_role = |role: ColorRole| gpui_kit_material::theme::rgba(panel_scheme.get(role));
    let bg = style
        .and_then(|s| s.background)
        .map(|bg| color(c, bg))
        .unwrap_or_else(|| scheme_role(ColorRole::SURFACE_CONTAINER_HIGH));
    let fg = style
        .and_then(|s| s.foreground)
        .map(|fg| color(c, fg))
        .unwrap_or_else(|| scheme_role(ColorRole::ON_SURFACE));
    let border = scheme_role(ColorRole::OUTLINE_VARIANT);

    let depth = overlay::popover_stack_depth();
    let panel_box = div()
        .id(ElementId::Name(format!("{target}.panel").into()))
        .occlude()
        .flex()
        .flex_col()
        .rounded(px(POPUP_CORNER))
        .bg(bg)
        .text_color(fg)
        .border_1()
        .border_color(border)
        .shadow(elevation::level3())
        .overflow_hidden()
        .max_h(px(max_height))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down_out(move |_, _, cx| {
            if win.has_pending_close() || overlay::has_open_descendant(&close) {
                return;
            }
            overlay::clear_open_popover(&close);
            match &dismiss {
                Some(dismiss) => dismiss(cx),
                None => overlay::set_open(&close, false),
            }
        })
        .child(content);

    let scoped_panel: gpui::AnyElement = if c.theme().dark != gpui_kit_material::theme::is_dark() {
        gpui_kit_material::scope::Scope::new(ElementId::Name(format!("{target}.scope").into()))
            .scheme(panel_scheme)
            .child(panel_box)
            .into_any_element()
    } else {
        panel_box.into_any_element()
    };

    deferred(
        placed
            .snap_to_window_with_margin(px(POPOVER_MARGIN))
            .child(scoped_panel),
    )
    .with_priority(1 + depth)
    .into_any_element()
}

pub(crate) fn popover_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    icon: Option<&'static str>,
    props: PopoverProps,
    content: &mut dyn FnMut() -> Vec<El>,
) -> El {
    let target = c.key(id);
    let open = match &props.presented {
        Some(model) => model.value(c) == bern_gpui::protocol::Value::Bool(true),
        None => overlay::is_open(&target),
    };
    let enabled = c.enabled();
    let toggle: bern_gpui::host_kit::Press = match &props.presented {
        Some(model) => {
            let c = c.clone();
            let model = model.clone();
            Rc::new(move |_| model.set(&c, bern_gpui::protocol::Value::Bool(!open)))
        }
        None => {
            let target = target.clone();
            Rc::new(move |_| overlay::set_open(&target, !overlay::is_open(&target)))
        }
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "popover_button",
        label: label.clone(),
        value: Some(open.to_string()),
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&toggle)),
            ..Actions::default()
        },
    });
    if enabled {
        bern_gpui::host_kit::controls::register_shortcut(c, props.shortcut.as_deref(), &toggle);
    }

    let grow = c.grow();
    let compact_h = props.height.filter(|&h| h <= 30.0);
    // Keep MD3E's native Material 3 Expressive round shape for `Shape::Default`
    // (matching `controls::button`, `controls::icon_button`, and `menus`) so
    // non-target callers without an explicit `shape:` keep their existing look.
    let btn_shape = match props.shape {
        bern_gpui::host_kit::look::Shape::Default
        | bern_gpui::host_kit::look::Shape::Capsule
        | bern_gpui::host_kit::look::Shape::Chip => ButtonShape::Round,
    };
    let btn_size = match props.height {
        Some(h) if h <= 34.0 => ButtonSize::ExtraSmall,
        Some(h) if h >= 52.0 => ButtonSize::Medium,
        Some(_) => ButtonSize::Small,
        None if matches!(props.shape, bern_gpui::host_kit::look::Shape::Chip) => {
            ButtonSize::ExtraSmall
        }
        None => ButtonSize::Small,
    };

    let trigger: El = match icon {
        Some(icon_name) => {
            let inner_btn: El = if let Some(icon_px) = props.size {
                let icon_fg = if !enabled {
                    mat_color(ColorRole::ON_SURFACE).opacity(0.38)
                } else if props.plain {
                    mat_color(if open {
                        ColorRole::PRIMARY
                    } else {
                        ColorRole::ON_SURFACE_VARIANT
                    })
                } else if open {
                    // `ButtonVariant::Tonal` with `selected(true)` paints a
                    // `ColorRole::SECONDARY` container; pair with `ON_SECONDARY`.
                    mat_color(ColorRole::ON_SECONDARY)
                } else {
                    mat_color(ColorRole::ON_SECONDARY_CONTAINER)
                };
                let mut btn = MaterialButton::new(c.element_id(id))
                    .variant(if props.plain {
                        ButtonVariant::Text
                    } else {
                        ButtonVariant::Tonal
                    })
                    .button_size(btn_size)
                    .shape(btn_shape)
                    .toggle(true)
                    .selected(open)
                    .disabled(!enabled)
                    .accessibility_label(label)
                    .min_w(px(0.0))
                    .px(px(6.0))
                    .when_some(compact_h, |el, h| {
                        el.size(px(h)).px(px(0.0)).overflow_hidden()
                    })
                    .child(md3_icons::render_icon(icon_name, icon_px, icon_fg));
                if enabled {
                    let pressed = Rc::clone(&toggle);
                    btn = btn.on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        pressed(cx);
                    });
                }
                btn.into_any_element()
            } else {
                let mut btn = IconButton::new(
                    c.element_id(id),
                    md3_icons::icon_or_fallback(icon_name, Some(open)),
                    label,
                )
                .variant(if props.plain {
                    IconButtonVariant::Standard
                } else {
                    IconButtonVariant::Tonal
                })
                .button_size(btn_size)
                .shape(btn_shape)
                .toggle(true)
                .selected(open)
                .disabled(!enabled)
                .when_some(compact_h, |el, h| {
                    el.size(px(h)).min_w(px(0.0)).overflow_hidden()
                });
                if enabled {
                    let pressed = Rc::clone(&toggle);
                    btn = btn.on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        pressed(cx);
                    });
                }
                btn.into_any_element()
            };
            div()
                .min_w(px(0.0))
                .when(!grow.width && !grow.flex, |el| el.flex_none())
                .when(enabled, |el| {
                    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                })
                .child(inner_btn)
                .into_any_element()
        }
        None => {
            let mut btn = MaterialButton::new(c.element_id(id))
                .variant(if props.plain {
                    ButtonVariant::Text
                } else {
                    ButtonVariant::Tonal
                })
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
                })
                .child(
                    div()
                        .min_w(px(0.0))
                        .max_w(gpui::relative(1.0))
                        .truncate()
                        .child(label),
                );
            if enabled {
                let pressed = Rc::clone(&toggle);
                btn = btn.on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    pressed(cx);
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
        }
    };

    let panel_ctx = match props.dark {
        Some(dark) => c.with_appearance(dark),
        None => c.clone(),
    };
    let close: Option<bern_gpui::host_kit::Press> =
        props.presented.as_ref().map(|_| Rc::clone(&toggle));
    if open {
        overlay::record_open_popover(&target);
    } else {
        overlay::clear_open_popover(&target);
    }

    grow.apply(
        div()
            .relative()
            .min_w(px(0.0))
            .when(!grow.width && !grow.flex, |el| {
                el.flex_none().max_w(gpui::relative(1.0))
            })
            .child(trigger)
            .child(overlay::opener_place(&target))
            .when(open, |element| {
                let children = overlay::with_popover_scope(&target, content);
                let body = div()
                    .flex()
                    .flex_col()
                    .min_h(px(0.0))
                    .flex_shrink(1.0)
                    .children(children);
                element.child(panel_with(
                    &panel_ctx,
                    &target,
                    body.into_any_element(),
                    close,
                    props.style,
                    props.placement,
                ))
            }),
    )
    .into_any_element()
}

pub(crate) fn menu_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    _shape: bern_gpui::host_kit::look::Shape,
    height: Option<f32>,
    items: Vec<Entry>,
) -> El {
    let target = c.key(id);
    let open = overlay::is_open(&target);
    let enabled = c.enabled();
    let grow = c.grow();
    let compact_h = height.filter(|&h| h <= 30.0);
    let btn_size = match height {
        Some(h) if h <= 34.0 => ButtonSize::ExtraSmall,
        _ => ButtonSize::Small,
    };
    let chevron_el = div().flex_none().child(md3_icons::render_icon(
        if open { "chevron.up" } else { "chevron.down" },
        if compact_h.is_some() { 14.0 } else { 16.0 },
        mat_color(ColorRole::ON_SURFACE_VARIANT),
    ));
    let mut btn = MaterialButton::new(c.element_id(id))
        .variant(ButtonVariant::Outlined)
        .button_size(btn_size)
        .shape(ButtonShape::Round)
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
            el.max_w(gpui::relative(1.0)).min_w(px(0.0))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .min_w(px(0.0))
                .gap(px(4.0))
                .child(div().flex_auto().min_w(px(0.0)).truncate().child(label))
                .child(chevron_el),
        );
    if enabled {
        let target = target.clone();
        btn = btn.on_click(move |_, _, cx| {
            cx.stop_propagation();
            overlay::set_open(&target, !overlay::is_open(&target));
        });
    }
    let trigger = div()
        .min_w(px(0.0))
        .when(grow.width || grow.flex, |el| el.w_full())
        .when(!grow.width && !grow.flex, |el| {
            el.flex_none().max_w(gpui::relative(1.0))
        })
        .when(enabled, |el| {
            el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        })
        .child(btn);

    let hover = mat_color(ColorRole::ON_SURFACE).opacity(0.08);
    let selected_bg = mat_color(ColorRole::SECONDARY_CONTAINER);
    let selected_fg = mat_color(ColorRole::ON_SECONDARY_CONTAINER);
    let normal_fg = mat_color(ColorRole::ON_SURFACE);
    let scale = TypeRole::LabelLarge.scale();

    let list = div()
        .id(ElementId::Name(format!("{target}.list").into()))
        .flex()
        .flex_col()
        .min_w(px(196.0))
        .min_h(px(0.0))
        .overflow_y_scroll()
        .p(rem(6.0))
        .gap(rem(2.0))
        .children(
            items
                .into_iter()
                .enumerate()
                .map(|(index, (text, checked, choose))| {
                    let close = target.clone();
                    let fg = if checked { selected_fg } else { normal_fg };
                    div()
                        .id(ElementId::Name(format!("{target}.{index}").into()))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(10.0))
                        .min_h(rem(38.0))
                        .px(rem(12.0))
                        .rounded(RADIUS_SMALL)
                        .text_size(scale.font_size)
                        .line_height(scale.line_height)
                        .font_weight(FontWeight(f32::from(scale.font_weight)))
                        .text_color(fg)
                        .when(checked, |el| el.bg(selected_bg))
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .child(div().size(px(16.0)).flex_none().when(checked, |mark| {
                            mark.child(md3_icons::render_icon("checkmark", 16.0, fg))
                        }))
                        .child(text)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            overlay::set_open(&close, false);
                            choose();
                        })
                }),
        );

    grow.apply(
        div()
            .relative()
            .min_w(px(0.0))
            .when(!grow.width && !grow.flex, |el| {
                el.flex_none().max_w(gpui::relative(1.0))
            })
            .child(trigger)
            .child(overlay::opener_place(&target))
            .when(open, |element| {
                element.child(panel_with(
                    c,
                    &target,
                    list.into_any_element(),
                    None,
                    None,
                    None,
                ))
            }),
    )
    .into_any_element()
}

/// M3E `Modal`: 28dp `RADIUS_EXTRA_LARGE` dialog surface on
/// `SURFACE_CONTAINER_HIGH` with `elevation::level3()` over a 32% `SCRIM`.
pub(crate) fn modal(c: &Ctx, props: ModalProps, content: Vec<El>) -> El {
    let compact = bern_gpui::value::truthy(&c.window("compact"));
    let cover = props.cover_compact && compact;
    let dismiss: Option<bern_gpui::host_kit::Press> = props.dismiss.map(|act| {
        let c = c.clone();
        Rc::new(move |_: &mut gpui::App| act(&c)) as bern_gpui::host_kit::Press
    });
    if let Some(dismiss) = &dismiss {
        bern_gpui::host_kit::controls::register_shortcut(c, Some("escape"), dismiss);
    }
    let pose = props.pose;
    let scale = pose.scale.max(0.001);
    let window_width = c.win().width.get() / scale;
    let window_height = c.win().height.get() / scale;
    let clamped_w = props.width.unwrap_or(560.0).min(window_width - 32.0);
    let clamped_h = props.height.map(|h| h.min(window_height - 32.0));

    let mut card = div()
        .id("bern-modal")
        .occlude()
        .flex()
        .flex_col()
        .bg(mat_color(ColorRole::SURFACE_CONTAINER_HIGH))
        .text_color(mat_color(ColorRole::ON_SURFACE))
        .overflow_hidden()
        .relative()
        .left(px(pose.x / scale))
        .top(px(pose.y / scale))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    if cover {
        card = card.size_full();
    } else {
        card = card
            .w(px(clamped_w))
            .max_h(px(window_height - 32.0))
            .rounded(px(MODAL_CORNER))
            .border_1()
            .border_color(mat_color(ColorRole::OUTLINE_VARIANT))
            .shadow(elevation::level3());
        if let Some(h) = clamped_h {
            card = card.h(px(h));
        }
    }

    let top = c.win().title_bar.get() / scale;
    let inset = c.win().inset.get() / scale;
    let scrim_color = mat_color(ColorRole::SCRIM).opacity(0.32);
    // Cover the entire window (including unified/inline title-bar content) so
    // underlying chrome items are dimmed and cannot be clicked through, while
    // dismissing only on bubble-phase left clicks on the scrim so higher-priority
    // window caption buttons (priority 10) and close confirmations (usize::MAX)
    // can stop propagation without dismissing the modal.
    let scrim = div()
        .id("bern-modal-scrim")
        .occlude()
        .w(px(window_width))
        .h(px(window_height + top))
        .pt(px(top))
        .flex()
        .items_center()
        .justify_center()
        .bg(scrim_color)
        .opacity(pose.opacity)
        .on_any_mouse_down(move |event, _, cx| {
            cx.stop_propagation();
            if event.button == MouseButton::Left
                && let Some(dismiss) = &dismiss
            {
                dismiss(cx);
            }
        })
        .child(card.children(content));

    deferred(
        anchored()
            .position_mode(AnchoredPositionMode::Window)
            .position(point(px(inset), px(inset)))
            .child(scrim),
    )
    .with_priority(2)
    .into_any_element()
}

/// M3E `SplitButton`: directly integrates [`gpui_kit_material::components::SplitButton`]
/// (primary toggle segment + trailing dropdown segment) while preserving Bern's
/// `session` controls (`id` + `id.more`), keyboard shortcut, and popover panel.
pub(crate) fn split_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    model: bern_gpui::Model,
    props: SplitProps,
    content: &mut dyn FnMut() -> Vec<El>,
) -> El {
    let enabled = c.enabled();
    let on = model.value(c) == bern_gpui::protocol::Value::Bool(true);
    let toggle_main: Rc<dyn Fn(bool)> = {
        let c = c.clone();
        let model = model.clone();
        Rc::new(move |next| model.set(&c, bern_gpui::protocol::Value::Bool(next)))
    };
    let activate_main: bern_gpui::host_kit::Press = {
        let toggle_main = Rc::clone(&toggle_main);
        Rc::new(move |_| toggle_main(!on))
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "toggle_button",
        label: label.clone(),
        value: Some(on.to_string()),
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&activate_main)),
            set_bool: Some(Rc::clone(&toggle_main)),
            ..Actions::default()
        },
    });
    if enabled && let Some(shortcut) = props.shortcut.as_deref() {
        bern_gpui::host_kit::controls::register_shortcut(c, Some(shortcut), &activate_main);
    }

    let more = format!("{id}.more");
    let target = c.key(&more);
    let open = overlay::is_open(&target);
    let flip_more: bern_gpui::host_kit::Press = {
        let target = target.clone();
        Rc::new(move |_| overlay::set_open(&target, !overlay::is_open(&target)))
    };
    c.list(Control {
        target: c.target(&more),
        window: c.win().id.clone(),
        role: "popover_button",
        label: props.more_label.clone(),
        value: Some(open.to_string()),
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&flip_more)),
            ..Actions::default()
        },
    });

    let btn_size = match props.height {
        Some(h) if h <= 34.0 => ButtonSize::ExtraSmall,
        Some(h) if h >= 52.0 => ButtonSize::Medium,
        Some(_) => ButtonSize::Small,
        None if matches!(props.shape, bern_gpui::host_kit::look::Shape::Chip) => {
            ButtonSize::ExtraSmall
        }
        None => ButtonSize::Small,
    };
    let mut split = SplitButton::new(c.element_id(id), label, props.more_label)
        .variant(if on {
            ButtonVariant::Filled
        } else {
            ButtonVariant::Tonal
        })
        .button_size(btn_size)
        .open(open)
        .disabled(!enabled);

    if let Some(icon_name) = props.icon {
        split = split.icon(md3_icons::icon_or_fallback(icon_name, Some(on)));
    }
    if enabled {
        let target_toggle = target.clone();
        split = split
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                toggle_main(!on);
            })
            .on_toggle(move |next, _, _| {
                overlay::set_open(&target_toggle, *next);
            });
    }

    let _ = RADIUS_MEDIUM;
    div()
        .relative()
        .flex_none()
        .when(enabled, |el| {
            el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        })
        .child(split)
        .child(overlay::opener_place(&target))
        .when(open, |element| {
            let body = div()
                .flex()
                .flex_col()
                .min_h(px(0.0))
                .flex_shrink(1.0)
                .children(content());
            element.child(panel_with(
                c,
                &target,
                body.into_any_element(),
                None,
                None,
                None,
            ))
        })
        .into_any_element()
}
