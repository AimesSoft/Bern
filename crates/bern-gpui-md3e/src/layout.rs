//! Material 3 Expressive visual subset of `layout.rs`:
//! `divider`, `tabs`, `list`, `inspector`, `preview_list`, and `accordion`.
//!
//! Pure layout primitives (`column`, `row`, `flow`, `stack`, `grid`,
//! `lazy_row`, `lazy_grid`, `scroll`, `adaptive`, `spacer`, `reveal`,
//! `idle_area`, `window_buttons`) remain untouched in `bern_gpui::layout`.

use crate::icons as md3_icons;
use bern_gpui::El;
use bern_gpui::host_kit::Ctx;
use bern_gpui::host_kit::layout::{AccordionProps, Grow, PreviewProps};
use bern_gpui::host_kit::px;
use gpui::prelude::FluentBuilder;
use gpui::{
    ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{DividerOrientation, DividerVariant, MaterialDivider};
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::shape::{RADIUS_FULL, RADIUS_MEDIUM};
use gpui_kit_material::tokens::typography::{TypeRole, rem};
use std::rc::Rc;

/// M3E `Divider` backed by [`MaterialDivider`], matching `c.grow()` orientation
/// (horizontal inside `Column`, vertical inside `Row`).
pub(crate) fn divider(c: &Ctx) -> El {
    let id = ElementId::Name(format!("{}.divider", c.key("divider")).into());
    let vertical = c.grow().height && !c.grow().width;
    let mut el = MaterialDivider::new(id)
        .orientation(if vertical {
            DividerOrientation::Vertical
        } else {
            DividerOrientation::Horizontal
        })
        .variant(DividerVariant::FullWidth)
        .flex_none();
    if vertical {
        el = el.self_stretch();
    }
    el.into_any_element()
}

/// M3E `List`: vertical stack with subtle 4dp item separation.
pub(crate) fn list(c: &Ctx, children: Vec<El>) -> El {
    let element = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(rem(4.0))
        .children(children);
    c.grow().apply(element).into_any_element()
}

/// M3E `Inspector`: trailing side sheet surface (`SURFACE_CONTAINER_LOW` +
/// `OUTLINE_VARIANT` edge) beside `body` while `presented` is true.
pub(crate) fn inspector(
    c: &Ctx,
    presented: bern_gpui::Field,
    width: Option<f32>,
    body: El,
    panel: Vec<El>,
) -> El {
    let open = c.read(presented) == bern_gpui::protocol::Value::Bool(true);
    let panel_width = width.unwrap_or(280.0);
    let mut row = div()
        .flex()
        .flex_row()
        .size_full()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .child(div().flex_1().min_w(px(0.0)).min_h(px(0.0)).child(body));
    if open {
        row = row.child(
            div()
                .id(c.element_id("inspector.panel"))
                .flex()
                .flex_col()
                .flex_none()
                .w(px(panel_width))
                .h_full()
                .bg(mat_color(ColorRole::SURFACE_CONTAINER_LOW))
                .border_l_1()
                .border_color(mat_color(ColorRole::OUTLINE_VARIANT))
                .p(rem(12.0))
                .overflow_y_scroll()
                .children(panel),
        );
    }
    c.grow().apply(row).into_any_element()
}

/// M3E `Tabs`: `SURFACE` tab bar with `OUTLINE_VARIANT` baseline, `PRIMARY`
/// active icon/label + rounded bottom indicator pill, and full `session`
/// registration + `accessory` support.
pub(crate) fn tabs(
    c: &Ctx,
    id: &'static str,
    tabs: Vec<(
        bern_gpui::protocol::Value,
        String,
        Option<&'static str>,
        bool,
    )>,
    selected: bern_gpui::protocol::Value,
    model: bern_gpui::Model,
    content: Vec<El>,
    accessory: Option<Vec<El>>,
) -> El {
    let label_scale = TypeRole::TitleSmall.scale();
    let hover_bg = mat_color(ColorRole::ON_SURFACE).opacity(0.08);
    let active_color = mat_color(ColorRole::PRIMARY);
    let inactive_color = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let enabled = c.enabled();

    let tab_items: Vec<El> = tabs
        .into_iter()
        .enumerate()
        .map(|(index, (value, label, icon, icon_only))| {
            let chosen = value == selected;
            let target = format!("{id}.{index}");
            let ctx = c.clone();
            let model = model.clone();
            let pick = value.clone();
            let choose: Rc<dyn Fn()> = Rc::new(move || model.set(&ctx, pick.clone()));
            c.list(bern_gpui::host_kit::Control {
                target: c.target(&target),
                window: c.win().id.clone(),
                role: "tab",
                label: label.clone(),
                value: Some(chosen.to_string()),
                enabled,
                actions: bern_gpui::host_kit::Actions {
                    activate: Some(Rc::new({
                        let choose = Rc::clone(&choose);
                        move |_: &mut gpui::App| choose()
                    })),
                    ..Default::default()
                },
            });
            let fg = if chosen { active_color } else { inactive_color };
            let mut item = div()
                .id(c.element_id(&target))
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(rem(2.0))
                .min_h(rem(if icon.is_some() && !icon_only {
                    60.0
                } else {
                    48.0
                }))
                .px(rem(12.0))
                .text_size(label_scale.font_size)
                .line_height(label_scale.line_height)
                .font_weight(FontWeight(if chosen { 600.0 } else { 500.0 }))
                .text_color(fg)
                .when(!enabled, |el| el.opacity(0.38))
                .children(icon.map(|icon_name| {
                    md3_icons::icon_or_fallback(icon_name, Some(chosen))
                        .size(px(22.0))
                        .color(fg)
                        .into_any_element()
                }))
                .when(!(icon_only && icon.is_some()), |tab| {
                    tab.child(div().truncate().child(label.clone()))
                })
                .when(chosen, |tab| {
                    tab.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .h(px(3.0))
                            .w(px(36.0))
                            .rounded_t(px(3.0))
                            .bg(active_color),
                    )
                });
            if enabled {
                item = item
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        choose();
                    });
            }
            item.into_any_element()
        })
        .collect();

    let mut bar_row = div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .w_full()
        .bg(mat_color(ColorRole::SURFACE_CONTAINER))
        .border_t_1()
        .border_color(mat_color(ColorRole::OUTLINE_VARIANT))
        .children(tab_items);

    if let Some(acc) = accessory {
        bar_row = bar_row.child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .px(rem(12.0))
                .gap(rem(8.0))
                .children(acc),
        );
    }

    let root = div()
        .flex()
        .flex_col()
        .size_full()
        .min_h(px(0.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .children(content),
        )
        .child(bar_row);

    Grow::ALL.apply(root).into_any_element()
}

/// M3E `PreviewList`: renders whole fitted rows plus an M3E tonal `+N` pill
/// badge when additional rows are omitted.
pub(crate) fn preview_list(
    c: &Ctx,
    id: &str,
    items: Vec<bern_gpui::protocol::Value>,
    key: usize,
    props: PreviewProps,
    row: &dyn Fn(&Ctx, bern_gpui::protocol::Value) -> Vec<El>,
) -> El {
    let target = c.key(id);
    let height = bern_gpui::host_kit::layout::preview_height(&target);
    let step = props.item_height + props.gap;
    let fits = |room: f32| (((room + props.gap) / step).floor().max(0.0)) as usize;
    let total = items.len();
    let shown = match height {
        None => total,
        Some(height) if fits(height / bern_gpui::host_kit::scale()) >= total => total,
        Some(height) => fits(height / bern_gpui::host_kit::scale() - props.more_height - props.gap),
    };
    let measured = target.clone();
    let rows = items.into_iter().take(shown).map(|item| {
        let key = bern_gpui::value::at(item.clone(), &[key]);
        let c = c.with_item(&key);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h(px(props.item_height))
            .overflow_hidden()
            .children(row(&c, item))
    });
    let badge_scale = TypeRole::LabelMedium.scale();
    let element = div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(props.gap))
        .overflow_hidden()
        .children(rows)
        .when(shown < total, |element| {
            element.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .h(px(props.more_height))
                    .child(
                        div()
                            .px(rem(10.0))
                            .py(rem(2.0))
                            .rounded(RADIUS_FULL)
                            .bg(mat_color(ColorRole::SURFACE_CONTAINER_HIGH))
                            .text_size(badge_scale.font_size)
                            .line_height(badge_scale.line_height)
                            .font_weight(FontWeight(f32::from(badge_scale.font_weight)))
                            .text_color(mat_color(ColorRole::ON_SURFACE_VARIANT))
                            .child(format!("+{}", total - shown)),
                    ),
            )
        })
        .child(
            gpui::canvas(
                move |bounds, _, _| {
                    let height = f32::from(bounds.size.height);
                    if bern_gpui::host_kit::layout::record_preview_height(measured.clone(), height)
                    {
                        bern_gpui::host_kit::host::redraw();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        );
    Grow::ALL.apply(element).into_any_element()
}

/// M3E `Accordion`: horizontal spring-animated columns with M3E container
/// rounding and surface elevation separation.
pub(crate) fn accordion(c: &Ctx, props: AccordionProps, columns: Vec<El>) -> El {
    let corner = if props.corner > 0.0 {
        px(props.corner)
    } else {
        px(RADIUS_MEDIUM.as_f32())
    };
    let columns = columns.into_iter().enumerate().map(|(index, column)| {
        let selected = index == props.selected;
        let element = div()
            .flex()
            .flex_col()
            .h_full()
            .rounded(corner)
            .bg(if selected {
                mat_color(ColorRole::SURFACE_CONTAINER)
            } else {
                mat_color(ColorRole::SURFACE_CONTAINER_LOW)
            })
            .overflow_hidden()
            .child(column);
        let open = if selected { 1.0 } else { 0.0 };
        let open = match props.motion {
            Some(curve) => bern_gpui::host_kit::motion::spring_to(
                c,
                &format!("{}#open{index}", c.key(props.id)),
                curve,
                open,
                1.0,
            ),
            None => open,
        };
        let mut element = element
            .flex_basis(px(props.collapsed_width))
            .flex_shrink_0()
            .min_w(px(0.0));
        element.style().flex_grow = Some(open.max(0.0));
        element
    });
    let element = div().flex().flex_row().gap(px(props.gap)).children(columns);
    let element = match props.height {
        Some(height) => element.h(px(height)).w_full(),
        None => c.grow().apply(element.size_full()),
    };
    element.into_any_element()
}
