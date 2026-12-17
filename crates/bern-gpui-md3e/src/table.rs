//! Material 3 Expressive data table.
//!
//! Uses M3E `SURFACE_CONTAINER_LOW` header with `LabelMedium` column titles,
//! `SURFACE` data rows, `SECONDARY_CONTAINER` selection highlight, M3E hover state layer,
//! `OUTLINE_VARIANT` borders, and full multi-select / Shift-range / double-click / Enter /
//! context-menu / `session` parity.

use bern_gpui::El;
use bern_gpui::entry_list;
use bern_gpui::host_kit::icons;
use bern_gpui::host_kit::px;
use bern_gpui::host_kit::table::{self, TableColumnDef, TableMenuFn, TableProps, TableRowData};
use bern_gpui::host_kit::{Act, Ctx};
use bern_gpui::host_kit::{Actions, Control};
use bern_gpui::protocol::Value;
use gpui::prelude::FluentBuilder;
use gpui::{
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::{shape, state};
use std::rc::Rc;

#[allow(clippy::too_many_arguments)]
pub(crate) fn table_md3e(
    c: &Ctx,
    id: &'static str,
    props: TableProps,
    rows: Vec<TableRowData>,
    columns: Vec<TableColumnDef>,
    var_name: &'static str,
    primary: Option<Act>,
    menu: Option<TableMenuFn>,
) -> El {
    let enabled = c.enabled();
    let table_key = c.key(id);
    let selected = table::read_selection(c, props.selection);
    let selected_summary = selected
        .iter()
        .map(bern_gpui::value::key_text)
        .collect::<Vec<_>>()
        .join(",");

    let select_cli: Option<bern_gpui::host_kit::Select> = props.selection.map(|field| {
        let c = c.clone();
        let row_keys: Vec<(String, Value)> = rows
            .iter()
            .map(|r| (r.key_text.clone(), r.key_value.clone()))
            .collect();
        Rc::new(move |wanted: &str| {
            let Some((_, key_val)) = row_keys.iter().find(|(k, _)| k == wanted) else {
                return false;
            };
            c.write(field, Value::List(vec![key_val.clone()]));
            true
        }) as bern_gpui::host_kit::Select
    });
    let activate_cli: Option<bern_gpui::host_kit::Press> = primary.as_ref().map(|action| {
        let c = c.clone();
        let action = Rc::clone(action);
        Rc::new(move |_: &mut gpui::App| action(&c)) as bern_gpui::host_kit::Press
    });

    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "table",
        label: props.label.clone(),
        value: Some(selected_summary),
        enabled,
        actions: Actions {
            activate: activate_cli,
            select: select_cli,
            ..Actions::default()
        },
    });

    let surface = mat_color(ColorRole::SURFACE);
    let header_bg = mat_color(ColorRole::SURFACE_CONTAINER_LOW);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let selected_bg = mat_color(ColorRole::SECONDARY_CONTAINER);
    let selected_fg = mat_color(ColorRole::ON_SECONDARY_CONTAINER);
    let hover_bg = on_surface.opacity(state::HOVER);

    // Header row.
    let mut header = div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .w_full()
        .min_h(px(36.0))
        .bg(header_bg)
        .border_b_1()
        .border_color(outline_variant);

    for (col_idx, col) in columns.iter().enumerate() {
        let sortable = enabled && col.sort.is_some();
        let col_cell = div()
            .id(c.element_id(&format!("{id}.col.{col_idx}")))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .px(px(12.0))
            .py(px(8.0))
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if col.sorted {
                on_surface
            } else {
                on_surface_variant
            })
            .overflow_hidden()
            .map(|el| match col.width {
                Some(w) => el.w(px(w)).flex_none(),
                None => el.flex_1().min_w(px(60.0)),
            })
            .when(sortable, |el| {
                el.cursor_pointer().hover(move |s| s.bg(hover_bg))
            })
            .child(div().truncate().child(col.title.clone()))
            .when(col.sorted, |el| {
                let arrow = if col.descending {
                    "chevron.down"
                } else {
                    "chevron.up"
                };
                el.child(icons::icon(arrow, 12.0, on_surface_variant))
            });
        let col_cell = if enabled && let Some(sort) = &col.sort {
            let sort = Rc::clone(sort);
            let ctx = c.clone();
            col_cell
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    sort(&ctx);
                })
        } else {
            col_cell
        };
        header = header.child(col_cell);
    }

    let menu_target = format!("{table_key}#table-menu");
    let menu_open = bern_gpui::host_kit::overlay::is_open(&menu_target);

    // Body rows.
    let all_keys: Rc<Vec<Value>> = Rc::new(rows.iter().map(|r| r.key_value.clone()).collect());
    let mut body = div().flex().flex_col().w_full().bg(surface);
    let row_count = rows.len();
    for (row_idx, row) in rows.iter().enumerate() {
        let is_selected = selected
            .iter()
            .any(|k| table::key_matches(k, &row.key_value));
        let row_ctx = c
            .with_key(row.key_text.clone())
            .with_local(var_name, row.item.clone());

        let mut row_el = div()
            .id(c.element_id(&format!("{id}.row.{}", row.key_text)))
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .min_h(px(40.0))
            .text_color(if is_selected { selected_fg } else { on_surface })
            .when(row_idx + 1 < row_count, |el| {
                el.border_b_1().border_color(outline_variant.opacity(0.45))
            })
            .when(is_selected, |el| el.bg(selected_bg))
            .when(!is_selected && enabled, |el| {
                el.cursor_pointer().hover(move |s| s.bg(hover_bg))
            });

        for col in &columns {
            let cell_el = (col.cell)(&row_ctx);
            let cell_wrap = div()
                .flex()
                .flex_row()
                .items_center()
                .px(px(12.0))
                .py(px(6.0))
                .overflow_hidden()
                .map(|el| match col.width {
                    Some(w) => el.w(px(w)).flex_none(),
                    None => el.flex_1().min_w(px(60.0)),
                })
                .child(cell_el);
            row_el = row_el.child(cell_wrap);
        }

        if enabled {
            let selection = props.selection;
            let key_value = row.key_value.clone();
            let all_keys_click = Rc::clone(&all_keys);
            let table_key_click = table_key.clone();
            let c_click = c.clone();
            let primary_click = primary.clone();
            row_el = row_el.on_mouse_down(MouseButton::Left, move |event, _, cx| {
                cx.stop_propagation();
                if let Some(field) = selection {
                    let toggle_mod = if cfg!(target_os = "macos") {
                        event.modifiers.platform
                    } else {
                        event.modifiers.control
                    };
                    let mut next = table::read_selection(&c_click, Some(field));
                    if event.modifiers.shift {
                        let anchor = table::get_anchor(&table_key_click).unwrap_or(row_idx);
                        let (lo, hi) = if anchor <= row_idx {
                            (anchor, row_idx)
                        } else {
                            (row_idx, anchor)
                        };
                        next = all_keys_click[lo..=hi.min(all_keys_click.len().saturating_sub(1))]
                            .to_vec();
                    } else if toggle_mod {
                        if let Some(pos) =
                            next.iter().position(|k| table::key_matches(k, &key_value))
                        {
                            next.remove(pos);
                        } else {
                            next.push(key_value.clone());
                        }
                        table::set_anchor(table_key_click.clone(), row_idx);
                    } else {
                        next = vec![key_value.clone()];
                        table::set_anchor(table_key_click.clone(), row_idx);
                    }
                    c_click.write(field, Value::List(next));
                }
                if event.click_count >= 2
                    && let Some(action) = &primary_click
                {
                    action(&c_click);
                }
            });

            if menu.is_some() {
                let selection = props.selection;
                let key_value = row.key_value.clone();
                let c_menu = c.clone();
                let menu_target_open = menu_target.clone();
                row_el = row_el.on_mouse_down(MouseButton::Right, move |event, _, cx| {
                    cx.stop_propagation();
                    if let Some(field) = selection {
                        let cur = table::read_selection(&c_menu, Some(field));
                        if !cur.iter().any(|k| table::key_matches(k, &key_value)) {
                            c_menu.write(field, Value::List(vec![key_value.clone()]));
                        }
                    }
                    bern_gpui::host_kit::overlay::open_at(&menu_target_open, event.position);
                });
            }
        }
        body = body.child(row_el);
    }

    let menu_panel = if menu_open && let Some(build_menu) = &menu {
        let entries = build_menu(c);
        Some(bern_gpui::host_kit::overlay::panel(
            c,
            &menu_target,
            entry_list(c, &menu_target, entries, false),
        ))
    } else {
        None
    };

    let primary_enter = primary.clone();
    let c_enter = c.clone();
    let container = div()
        .id(c.element_id(id))
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .rounded(shape::RADIUS_MEDIUM)
        .bg(surface)
        .border_1()
        .border_color(outline_variant)
        .overflow_hidden()
        .on_key_down(move |event: &KeyDownEvent, _, _| {
            if enabled
                && event.keystroke.key == "enter"
                && let Some(action) = &primary_enter
            {
                action(&c_enter);
            }
        })
        .child(header)
        .child(
            div()
                .id(c.element_id(&format!("{id}.scroll")))
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .child(body),
        )
        .children(menu_panel);

    c.grow().apply(container).into_any_element()
}
