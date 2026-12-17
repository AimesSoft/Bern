//! Material 3 Expressive navigation surfaces and controls:
//! `navigation`, `nav_link`, `sidebar`, `sidebar_item`, and `detail`.
//!
//! Adopts M3E NavigationDrawer aesthetics (`SURFACE_CONTAINER_LOW` rail/drawer
//! ground, full-pill `SECONDARY_CONTAINER` / `ON_SECONDARY_CONTAINER` active
//! indicator, auto-filled Material Symbols on selected destinations, and
//! `LabelLarge` / `TitleMedium` typography) while preserving 100% of Bern's
//! `SplitView`, unified title-bar under-bars flow, `style!` overrides, and
//! `session` registry contracts.

use crate::icons as md3_icons;
use bern_gpui::El;
use bern_gpui::host_kit::controls::States;
use bern_gpui::host_kit::layout::{Style, color};
use bern_gpui::host_kit::look::{Colors, ControlStyle, Look};
use bern_gpui::host_kit::px;
use bern_gpui::host_kit::{Actions, Control};
use bern_gpui::host_kit::{Ctx, Field, Model};
use bern_gpui::protocol::Value;
use gpui::prelude::FluentBuilder;
use gpui::{
    FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{
    ButtonSize, DividerVariant, IconButton, IconButtonVariant, MaterialDivider,
};
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::shape::{RADIUS_FULL, RADIUS_MEDIUM};
use gpui_kit_material::tokens::typography::{TypeRole, rem};
use std::rc::Rc;

pub(crate) fn navigation(
    c: &Ctx,
    id: Option<&'static str>,
    path: Field,
    depth: usize,
    title: Option<String>,
    content: Vec<El>,
) -> El {
    let nav_id = id.unwrap_or("navigation");
    let back_fn: Rc<dyn Fn() -> bool> = {
        let c = c.clone();
        Rc::new(move || {
            let mut routes = bern_gpui::value::as_list(c.read(path));
            if routes.pop().is_some() {
                c.write(path, Value::List(routes));
                true
            } else {
                false
            }
        })
    };
    c.list(Control {
        target: c.target(nav_id),
        window: c.win().id.clone(),
        role: "navigation",
        label: title.clone().unwrap_or_default(),
        value: Some(depth.to_string()),
        enabled: c.enabled(),
        actions: Actions {
            back: Some(Rc::clone(&back_fn)),
            ..Actions::default()
        },
    });
    let body = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .children(content);
    let element = div().flex().flex_col().size_full();
    if depth == 0 {
        return c.grow().apply(element.child(body)).into_any_element();
    }
    let back: bern_gpui::host_kit::Press = {
        let back_fn = Rc::clone(&back_fn);
        Rc::new(move |_| {
            back_fn();
        })
    };
    let done_label = bern_gpui::text::tr("bern.window.done");
    c.list(Control {
        target: c.target("back"),
        window: c.win().id.clone(),
        role: "button",
        label: done_label.clone(),
        value: None,
        enabled: c.enabled(),
        actions: Actions {
            activate: Some(Rc::clone(&back)),
            back: Some(back_fn),
            ..Actions::default()
        },
    });
    let back_btn = div()
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            IconButton::new(
                c.element_id("back"),
                md3_icons::icon_or_fallback("arrow.left", None),
                done_label,
            )
            .variant(IconButtonVariant::Standard)
            .button_size(ButtonSize::ExtraSmall)
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                back(cx);
            }),
        );
    let title_scale = TypeRole::TitleLarge.scale();
    let bar = div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .bg(mat_color(ColorRole::SURFACE))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(8.0))
                .h(rem(52.0))
                .px(rem(12.0))
                .child(back_btn)
                .children(title.map(|t| {
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(title_scale.font_size)
                        .line_height(title_scale.line_height)
                        .font_weight(FontWeight(f32::from(title_scale.font_weight)))
                        .text_color(mat_color(ColorRole::ON_SURFACE))
                        .child(t)
                })),
        )
        .child(
            MaterialDivider::new(c.element_id(&format!("{nav_id}.bar_divider")))
                .variant(DividerVariant::FullWidth),
        );
    c.grow()
        .apply(element.child(bar).child(body))
        .into_any_element()
}

pub(crate) fn nav_link(
    c: &Ctx,
    id: &'static str,
    label: String,
    route: Value,
    children: Vec<El>,
) -> El {
    let Some(path) = c.nav() else {
        return div()
            .flex()
            .flex_col()
            .children(children)
            .into_any_element();
    };
    let push: bern_gpui::host_kit::Press = {
        let c = c.clone();
        Rc::new(move |_| {
            let mut routes = bern_gpui::value::as_list(c.read(path));
            routes.push(route.clone());
            c.write(path, Value::List(routes));
        })
    };
    let enabled = c.enabled();
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "link",
        label,
        value: None,
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&push)),
            ..Actions::default()
        },
    });
    let in_section = c.in_section_row() && c.sidebar().is_none();
    let hover = mat_color(ColorRole::ON_SURFACE).opacity(0.08);
    let pressed = mat_color(ColorRole::ON_SURFACE).opacity(0.12);
    let mut row = div()
        .id(c.element_id(id))
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(12.0))
        .w_full()
        .min_h(rem(44.0))
        .when(!in_section, |el| {
            el.px(rem(16.0)).py(rem(10.0)).rounded(RADIUS_MEDIUM)
        })
        .when(in_section, |el| el.py(rem(4.0)))
        .when(!enabled, |el| el.opacity(0.38))
        .child(div().flex_1().min_w(px(0.0)).children(children))
        .child(md3_icons::render_icon(
            "chevron.right",
            18.0,
            mat_color(ColorRole::ON_SURFACE_VARIANT),
        ));
    if enabled {
        row = row
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                push(cx);
            });
    }
    row.into_any_element()
}

pub(crate) fn sidebar(
    c: &Ctx,
    width: Option<f32>,
    header: Vec<El>,
    items: Vec<El>,
    footer: Vec<El>,
    style: Option<&'static Style>,
) -> El {
    let top = if c.win().inline_menu.get() {
        0.0
    } else {
        c.win().title_bar.get()
    };
    let under_bar = top > 0.0 && !c.in_modal_content();
    let width = width.unwrap_or(256.0);
    let bg = style
        .and_then(|s| s.background)
        .map(|bg| color(c, bg))
        .unwrap_or_else(|| mat_color(ColorRole::SURFACE_CONTAINER_LOW));
    let border = mat_color(ColorRole::OUTLINE_VARIANT);

    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(width))
        .h_full()
        .bg(bg)
        .border_r_1()
        .border_color(border)
        .when(under_bar, |el| {
            el.mt(px(-top))
                .pt(px(top))
                .h(px(c.win().height.get() + top))
        })
        .when(!header.is_empty(), |element| {
            element.child(
                div()
                    .flex()
                    .flex_col()
                    .px(rem(12.0))
                    .pt(rem(12.0))
                    .pb(rem(4.0))
                    .children(header),
            )
        })
        .child(
            div()
                .id(c.element_id("sidebar"))
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .gap(rem(2.0))
                .px(rem(12.0))
                .py(rem(8.0))
                .overflow_y_scroll()
                .children(items),
        )
        .when(!footer.is_empty(), |element| {
            element.child(
                div()
                    .flex()
                    .flex_col()
                    .px(rem(12.0))
                    .py(rem(10.0))
                    .children(footer),
            )
        })
        .into_any_element()
}

pub(crate) fn sidebar_item(
    c: &Ctx,
    value: Value,
    label: String,
    icon: Option<&'static str>,
    badge: Option<i64>,
    style: Option<&'static ControlStyle>,
) -> El {
    let model = match c.sidebar() {
        Some(selection) => Model::Field(selection, None),
        None => Model::Controlled(Value::Unit, Rc::new(|_, _| {})),
    };
    let selected = model.value(c) == value;
    let target = format!("item.{}", bern_gpui::value::key_text(&value));
    let choose: bern_gpui::host_kit::Press = {
        let c = c.clone();
        let value = value.clone();
        Rc::new(move |_| model.set(&c, value.clone()))
    };
    c.list(Control {
        target: c.target(&target),
        window: c.win().id.clone(),
        role: "sidebar_item",
        label: label.clone(),
        value: Some(selected.to_string()),
        enabled: c.enabled(),
        actions: Actions {
            activate: Some(Rc::clone(&choose)),
            ..Actions::default()
        },
    });

    // M3E NavigationDrawer destination tokens: full-pill secondary-container
    // indicator when active, on-surface-variant when inactive, auto-filled
    // Material Symbol on selection.
    let rest_default = Colors {
        background: if selected {
            mat_color(ColorRole::SECONDARY_CONTAINER)
        } else {
            gpui::transparent_black().into()
        },
        foreground: if selected {
            mat_color(ColorRole::ON_SECONDARY_CONTAINER)
        } else {
            mat_color(ColorRole::ON_SURFACE_VARIANT)
        },
        border: None,
        shadow: None,
        opacity: 1.0,
    };
    let base = Colors {
        background: gpui::transparent_black().into(),
        foreground: mat_color(ColorRole::ON_SURFACE_VARIANT),
        border: None,
        shadow: None,
        opacity: 1.0,
    }
    .with(c, style.map(|s| &s.base));
    let rest = if selected {
        let chosen = style
            .and_then(|s| s.selected)
            .filter(|look| !look.none && (look.fill.is_some() || look.background.is_some()));
        match chosen {
            Some(look) => base.with(c, Some(&look)),
            None => rest_default,
        }
    } else {
        base
    };
    let state = |rules: Option<&Look>, default: Option<Colors>| match rules {
        Some(rules) if rules.none => None,
        Some(rules) => Some(default.unwrap_or(rest).with(c, Some(rules))),
        None => default,
    };
    let hover_bg = if selected {
        gpui_kit_material::theme::blend(
            rest.background,
            mat_color(ColorRole::ON_SECONDARY_CONTAINER),
            0.08,
        )
    } else {
        mat_color(ColorRole::ON_SURFACE).opacity(0.08)
    };
    let pressed_bg = if selected {
        gpui_kit_material::theme::blend(
            rest.background,
            mat_color(ColorRole::ON_SECONDARY_CONTAINER),
            0.12,
        )
    } else {
        mat_color(ColorRole::ON_SURFACE).opacity(0.12)
    };
    let hover_default = Some(Colors {
        background: hover_bg,
        foreground: if selected {
            rest.foreground
        } else {
            mat_color(ColorRole::ON_SURFACE)
        },
        ..rest
    });
    let pressed_default = Some(Colors {
        background: pressed_bg,
        foreground: if selected {
            rest.foreground
        } else {
            mat_color(ColorRole::ON_SURFACE)
        },
        ..rest
    });
    let hover = state(style.and_then(|s| s.hover.as_ref()), hover_default);
    let pressed = state(style.and_then(|s| s.pressed.as_ref()), pressed_default);

    let corner = style.and_then(|s| s.corner);
    let padding = style.and_then(|s| s.padding).unwrap_or(16.0);
    let label_scale = if selected {
        TypeRole::LabelLarge.emphasized()
    } else {
        TypeRole::LabelLarge.scale()
    };
    let badge_scale = TypeRole::LabelMedium.scale();
    let foreground = rest.foreground;
    let build = move || {
        let mut el = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(rem(12.0))
            .h(rem(44.0))
            .px(px(padding))
            .text_size(label_scale.font_size)
            .line_height(label_scale.line_height)
            .font_weight(FontWeight(f32::from(label_scale.font_weight)));
        el = match corner {
            Some(r) => el.rounded(px(r)),
            None => el.rounded(RADIUS_FULL),
        };
        el.children(icon.map(|icon_name| {
            let mat_icon = md3_icons::icon_or_fallback(icon_name, Some(selected))
                .size(px(20.0))
                .color(foreground);
            mat_icon.into_any_element()
        }))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(label.clone()),
        )
        .children(badge.filter(|count| *count > 0).map(|count| {
            div()
                .flex_none()
                .text_size(badge_scale.font_size)
                .line_height(badge_scale.line_height)
                .font_weight(FontWeight(f32::from(badge_scale.font_weight)))
                .text_color(if selected {
                    mat_color(ColorRole::ON_SECONDARY_CONTAINER)
                } else {
                    mat_color(ColorRole::ON_SURFACE_VARIANT)
                })
                .child(count.to_string())
        }))
    };

    if !c.enabled() {
        return bern_gpui::host_kit::look::paint(build().id(c.element_id(&target)), rest)
            .opacity(0.38)
            .flex_shrink_0()
            .into_any_element();
    }
    let states = States {
        rest,
        hover,
        pressed,
    };
    bern_gpui::host_kit::controls::painted(c, &target, build, states, style, choose)
        .cursor_pointer()
        .flex_shrink_0()
        .into_any_element()
}

pub(crate) fn detail(
    c: &Ctx,
    title: Option<String>,
    collapsed: Option<Field>,
    content: Vec<El>,
    footer: Vec<El>,
    style: Option<&'static Style>,
) -> El {
    let toggle = collapsed.map(|field| {
        let folded = c.read(field) == Value::Bool(true);
        let label = bern_gpui::text::tr(if folded {
            "bern.navigation.show_sidebar"
        } else {
            "bern.navigation.hide_sidebar"
        });
        let flip: bern_gpui::host_kit::Press = {
            let c = c.clone();
            Rc::new(move |_| {
                let now = c.read(field) == Value::Bool(true);
                c.write(field, Value::Bool(!now));
            })
        };
        c.list(Control {
            target: c.target("sidebar_toggle"),
            window: c.win().id.clone(),
            role: "button",
            label: label.clone(),
            value: Some(if folded { "collapsed" } else { "expanded" }.to_string()),
            enabled: c.enabled(),
            actions: Actions {
                activate: Some(Rc::clone(&flip)),
                ..Actions::default()
            },
        });
        div()
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                IconButton::new(
                    c.element_id("sidebar_toggle"),
                    md3_icons::icon_or_fallback("sidebar.left", None),
                    label,
                )
                .variant(IconButtonVariant::Standard)
                .button_size(ButtonSize::ExtraSmall)
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    flip(cx);
                }),
            )
            .into_any_element()
    });

    let bg = style.and_then(|s| s.background).map(|bg| color(c, bg));
    let has_header = title.is_some() || toggle.is_some();
    let title_scale = TypeRole::TitleLarge.scale();

    let mut column = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .size_full()
        .when_some(bg, |el, bg| el.bg(bg));

    if has_header {
        column = column
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap(rem(10.0))
                    .h(rem(56.0))
                    .px(rem(16.0))
                    .children(toggle)
                    .children(title.map(|t| {
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(title_scale.font_size)
                            .line_height(title_scale.line_height)
                            .font_weight(FontWeight(f32::from(title_scale.font_weight)))
                            .text_color(mat_color(ColorRole::ON_SURFACE))
                            .child(t)
                    })),
            )
            .child(
                MaterialDivider::new(c.element_id("detail.header_divider"))
                    .variant(DividerVariant::FullWidth),
            );
    }

    column = column.child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .children(content),
    );

    if !footer.is_empty() {
        column = column.child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .w_full()
                .min_w(px(0.0))
                .bg(mat_color(ColorRole::SURFACE_CONTAINER_LOW))
                .children(footer),
        );
    }

    column.into_any_element()
}
