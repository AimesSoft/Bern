//! Material 3 Expressive form and grouped section cards.
//!
//! Uses M3E `SURFACE_CONTAINER_LOW` 16dp grouped cards, `TitleSmall` headers,
//! `BodySmall` footers, `HeadlineSmall` form titles, and `MaterialDivider` between rows.

use bern_gpui::El;
use bern_gpui::host_kit::Ctx;
use bern_gpui::host_kit::layout::styled;
use bern_gpui::host_kit::px;
use bern_gpui::{FormProps, SectionProps};
use bern_surface::controls::form::{
    SECTION_ROW_MIN_HEIGHT, SECTION_ROW_PADDING_X, SECTION_ROW_PADDING_Y,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::MaterialDivider;
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::shape;

/// Material 3 Expressive `Form`.
pub(crate) fn form_md3e(c: &Ctx, props: FormProps, title: Option<String>, children: Vec<El>) -> El {
    let title = title.filter(|_| !c.in_modal_content());
    let gap = if props.gap > 0.0 { props.gap } else { 20.0 };
    let on_surface = mat_color(ColorRole::ON_SURFACE);

    let scroll = div()
        .id(c.element_id("form"))
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .px(px(24.0))
        .py(px(20.0))
        .gap(px(gap))
        .text_color(on_surface)
        .overflow_y_scroll()
        .children(title.map(|title| {
            div()
                .pb(px(4.0))
                .text_size(px(24.0))
                .line_height(px(32.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(on_surface)
                .child(title)
        }))
        .children(children);

    let element = styled(c, div(), props.style)
        .flex()
        .flex_col()
        .size_full()
        .child(scroll);
    c.faded(c.grow().apply(element)).into_any_element()
}

/// Material 3 Expressive `Section`: grouped M3E card (`SURFACE_CONTAINER_LOW`, 16dp corners)
/// with `TitleSmall` header and `MaterialDivider` hairlines between rows.
pub(crate) fn section_md3e(
    c: &Ctx,
    title: Option<String>,
    footer: Option<String>,
    props: SectionProps,
    rows: Vec<El>,
) -> El {
    let form = c.form();
    let props = if c.sidebar().is_some() {
        SectionProps {
            plain: true,
            ..props
        }
    } else {
        props
    };

    let padding_x = props
        .padding_x
        .or(form.padding_x)
        .unwrap_or(SECTION_ROW_PADDING_X.max(16.0));
    let padding_y = props
        .padding_y
        .or(form.padding_y)
        .unwrap_or(SECTION_ROW_PADDING_Y.max(10.0));
    let row_height = form.row_height.unwrap_or(SECTION_ROW_MIN_HEIGHT.max(44.0));
    let primary = mat_color(ColorRole::PRIMARY);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let card_bg = mat_color(ColorRole::SURFACE_CONTAINER_LOW);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);

    let count = rows.len();
    let mut row_items: Vec<El> = Vec::with_capacity(if props.plain { count } else { count * 2 });
    let section_key = c.key("section");
    for (index, row) in rows.into_iter().enumerate() {
        let wrapped = div().flex().flex_col().justify_center().child(row);
        if props.plain {
            row_items.push(wrapped.py(px(4.0)).into_any_element());
        } else {
            row_items.push(
                wrapped
                    .min_h(px(row_height))
                    .px(px(padding_x))
                    .py(px(padding_y))
                    .into_any_element(),
            );
            if index + 1 < count {
                row_items.push(
                    div()
                        .px(px(padding_x))
                        .child(MaterialDivider::new(format!("{section_key}.div.{index}")))
                        .into_any_element(),
                );
            }
        }
    }

    let body = if props.plain {
        div()
            .flex()
            .flex_col()
            .w_full()
            .text_color(on_surface)
            .children(row_items)
    } else {
        div()
            .flex()
            .flex_col()
            .w_full()
            .rounded(shape::RADIUS_LARGE)
            .bg(card_bg)
            .border_1()
            .border_color(outline_variant.opacity(0.6))
            .text_color(on_surface)
            .overflow_hidden()
            .children(row_items)
    };

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(8.0))
        .when_some(title, |el, title| {
            let color = if c.sidebar().is_some() {
                on_surface_variant
            } else {
                primary
            };
            el.child(
                div()
                    .px(px(if props.plain { 4.0 } else { 12.0 }))
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(title),
            )
        })
        .child(body)
        .when_some(footer, |el, footer| {
            el.child(
                div()
                    .px(px(if props.plain { 4.0 } else { 12.0 }))
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(on_surface_variant)
                    .child(footer),
            )
        })
        .into_any_element()
}
