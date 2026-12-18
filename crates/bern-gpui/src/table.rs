//! `Table`: rows of data in columns, keyed by `key`.
//!
//! `selection` holds the keys of the chosen rows (click selects one,
//! Cmd/Ctrl toggles, Shift selects a range); clicking a column heading runs
//! that column's sort action while `sorted` and `descending` draw the sort
//! chevron; secondary click opens the `TableMenu` (adding an unselected row
//! to the selection first); double click or Enter runs the table's primary
//! action.

use crate::ctx::{Act, Ctx, Field};
use crate::menus::{MenuEntry, entry_list};
use crate::protocol::Value;
use crate::session::{Actions, Control};
use crate::units::px;
use crate::{El, icons};
use gpui::prelude::FluentBuilder;
use gpui::{
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Configuration of a `Table`.
#[derive(Clone, Default)]
pub struct TableProps {
    pub label: String,
    pub selection: Option<Field>,
}

/// One column of a `Table`.
pub struct TableColumnDef {
    pub title: String,
    pub width: Option<f32>,
    pub sorted: bool,
    pub descending: bool,
    pub sort: Option<Act>,
    pub cell: Rc<dyn Fn(&Ctx) -> El>,
}

/// One pre-evaluated row of a `Table`.
pub struct TableRowData {
    pub key_text: String,
    pub key_value: Value,
    pub item: Value,
}

const TABLE_CACHE_LIMIT: usize = 128;
const TABLE_DEFAULT_ROW_HEIGHT: f32 = 32.0;
const TABLE_INITIAL_ROWS: usize = 40;
const TABLE_OVERSCAN_ROWS: usize = 6;

#[derive(Clone, Copy, Debug)]
struct TableViewport {
    sight: Option<(f32, f32)>,
    row_height: f32,
}

impl Default for TableViewport {
    fn default() -> Self {
        Self {
            sight: None,
            row_height: TABLE_DEFAULT_ROW_HEIGHT,
        }
    }
}

thread_local! {
    /// Anchor row index for Shift+click range selection, keyed by table target.
    static ANCHOR: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
    /// Virtualized viewport state per table, keyed by `"{window_id}/{table_key}"`.
    static TABLE_VIEWS: RefCell<HashMap<String, TableViewport>> = RefCell::new(HashMap::new());
}

/// Compute the `[start, end)` row range to instantiate for a virtualized table.
pub(crate) fn visible_row_range(
    row_count: usize,
    row_height: f32,
    sight: Option<(f32, f32)>,
    overscan: usize,
) -> std::ops::Range<usize> {
    if row_count == 0 {
        return 0..0;
    }
    let Some((top, bottom)) = sight else {
        return 0..row_count.min(TABLE_INITIAL_ROWS);
    };
    if !row_height.is_finite() || row_height <= 0.0 || !top.is_finite() || !bottom.is_finite() {
        return 0..row_count.min(TABLE_INITIAL_ROWS);
    }
    let first_visible = (top.max(0.0) / row_height).floor() as usize;
    let last_visible = (bottom.max(0.0) / row_height).ceil() as usize;
    let start = first_visible.saturating_sub(overscan).min(row_count);
    let end = last_visible
        .saturating_add(overscan)
        .min(row_count)
        .max(start);
    start..end
}

/// Remove per-window table viewport and selection anchor state when a window closes.
pub(crate) fn forget_window(window_id: &str) {
    let prefix = format!("{window_id}/");
    TABLE_VIEWS.with(|views| {
        views.borrow_mut().retain(|k, _| !k.starts_with(&prefix));
    });
    ANCHOR.with(|anchors| {
        anchors.borrow_mut().retain(|k, _| !k.starts_with(&prefix));
    });
}

pub fn read_selection(c: &Ctx, selection: Option<Field>) -> Vec<Value> {
    selection
        .map(|field| crate::value::as_list(c.read(field)))
        .unwrap_or_default()
}

pub fn key_matches(a: &Value, b: &Value) -> bool {
    a == b || crate::value::key_text(a) == crate::value::key_text(b)
}

pub fn get_anchor(table_key: &str) -> Option<usize> {
    ANCHOR.with(|a| a.borrow().get(table_key).copied())
}

pub fn set_anchor(table_key: String, row_idx: usize) {
    ANCHOR.with(|a| {
        let mut map = a.borrow_mut();
        if map.len() >= TABLE_CACHE_LIMIT && !map.contains_key(&table_key) {
            map.clear();
        }
        map.insert(table_key, row_idx);
    });
}

#[allow(clippy::too_many_arguments)]
pub type TableMenuFn = Rc<dyn Fn(&Ctx) -> Vec<MenuEntry>>;

#[allow(clippy::too_many_arguments)]
pub fn table(
    c: &Ctx,
    id: &'static str,
    props: TableProps,
    rows: Vec<TableRowData>,
    columns: Vec<TableColumnDef>,
    var_name: &'static str,
    primary: Option<Act>,
    menu: Option<TableMenuFn>,
) -> El {
    crate::kit::active().table(c, id, props, rows, columns, var_name, primary, menu)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn default_table(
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
    let table_key = format!("{}/{}", c.win().id, c.key(id));
    let win_id = c.win().id.to_string();
    let selected = read_selection(c, props.selection);
    let selected_summary = selected
        .iter()
        .map(crate::value::key_text)
        .collect::<Vec<_>>()
        .join(",");

    let select_cli: Option<crate::session::Select> = props.selection.map(|field| {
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
        }) as crate::session::Select
    });
    let activate_cli: Option<crate::ctx::Press> = primary.as_ref().map(|action| {
        let c = c.clone();
        let action = Rc::clone(action);
        Rc::new(move |_: &mut gpui::App| action(&c)) as crate::ctx::Press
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

    let text_secondary = c.color("text.secondary");
    let table_ir = bern_surface::controls::table(bern_surface::controls::TableSpec);
    let table_box = crate::surface::as_box(&table_ir);
    let header_box = table_box
        .and_then(|b| b.children.first())
        .and_then(crate::surface::as_box);

    // Header row.
    let mut header = header_box
        .map(|b| crate::surface::apply_box(c, div(), b))
        .unwrap_or_else(div);

    for (col_idx, col) in columns.iter().enumerate() {
        let col_ir =
            bern_surface::controls::table_column_header(bern_surface::controls::TableColumnSpec {
                title: col.title.clone(),
                width: col.width,
                sorted: col.sorted,
                descending: col.descending,
                sortable: enabled && col.sort.is_some(),
            });
        let col_cell = crate::surface::as_box(&col_ir)
            .map(|b| crate::surface::apply_box(c, div(), b))
            .unwrap_or_else(div)
            .id(c.element_id(&format!("{id}.col.{col_idx}")))
            .child(div().truncate().child(col.title.clone()))
            .when(col.sorted, |el| {
                let arrow = if col.descending {
                    "chevron.down"
                } else {
                    "chevron.up"
                };
                el.child(icons::icon(arrow, 11.0, text_secondary))
            });
        let col_cell = if enabled && let Some(sort) = &col.sort {
            let sort = Rc::clone(sort);
            let ctx = c.clone();
            col_cell.on_click(move |_, _, cx| {
                cx.stop_propagation();
                sort(&ctx);
            })
        } else {
            col_cell
        };
        header = header.child(col_cell);
    }

    let menu_target = format!("{table_key}#table-menu");
    let menu_open = crate::overlay::is_open(&menu_target);

    // Virtualized body rows: instantiate only the visible viewport +/- overscan.
    let scale = crate::units::scale();
    let total_rows = rows.len();
    let viewport = TABLE_VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        if views.len() >= TABLE_CACHE_LIMIT && !views.contains_key(&table_key) {
            views.clear();
        }
        *views.entry(table_key.clone()).or_default()
    });
    let row_height = viewport.row_height.max(1.0);
    let visible_range =
        visible_row_range(total_rows, row_height, viewport.sight, TABLE_OVERSCAN_ROWS);
    let all_keys: Rc<Vec<Value>> = Rc::new(rows.iter().map(|r| r.key_value.clone()).collect());
    let top_spacer_h = visible_range.start as f32 * row_height;
    let bottom_spacer_h = (total_rows.saturating_sub(visible_range.end)) as f32 * row_height;
    let mut visible_body = div().flex().flex_col().w_full();
    for (row_idx, row) in rows
        .iter()
        .enumerate()
        .skip(visible_range.start)
        .take(visible_range.end.saturating_sub(visible_range.start))
    {
        let is_selected = selected.iter().any(|k| key_matches(k, &row.key_value));
        let row_ctx = c
            .with_key(row.key_text.clone())
            .with_local(var_name, row.item.clone());
        let row_ir = bern_surface::controls::table_row(bern_surface::controls::TableRowSpec {
            selected: is_selected,
            enabled,
        });
        let mut row_el = crate::surface::as_box(&row_ir)
            .map(|b| crate::surface::apply_box(c, div(), b))
            .unwrap_or_else(div)
            .relative()
            .id(c.element_id(&format!("{id}.row.{}", row.key_text)));

        for col in &columns {
            let cell_el = (col.cell)(&row_ctx);
            let cell_wrap = div()
                .flex()
                .flex_row()
                .items_center()
                .px(px(10.0))
                .py(px(4.0))
                .overflow_hidden()
                .map(|el| match col.width {
                    Some(w) => el.w(px(w)).flex_none(),
                    None => el.flex_1().min_w(px(60.0)),
                })
                .child(cell_el);
            row_el = row_el.child(cell_wrap);
        }

        if row_idx == visible_range.start {
            let measure_key = table_key.clone();
            let measure_win = win_id.clone();
            row_el = row_el.child(
                gpui::canvas(
                    move |bounds, _, _| {
                        let h = f32::from(bounds.size.height) / scale;
                        if !h.is_finite() || h <= 1.0 {
                            return;
                        }
                        let changed = TABLE_VIEWS.with(|views| {
                            let mut views = views.borrow_mut();
                            let entry = views.entry(measure_key.clone()).or_default();
                            if (entry.row_height - h).abs() > 0.5 {
                                entry.row_height = h;
                                true
                            } else {
                                false
                            }
                        });
                        if changed {
                            crate::host::redraw_window(measure_win.clone());
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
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
                    let mut next = read_selection(&c_click, Some(field));
                    if event.modifiers.shift {
                        let anchor = ANCHOR
                            .with(|a| a.borrow().get(&table_key_click).copied())
                            .unwrap_or(row_idx);
                        let (lo, hi) = if anchor <= row_idx {
                            (anchor, row_idx)
                        } else {
                            (row_idx, anchor)
                        };
                        next = all_keys_click[lo..=hi.min(all_keys_click.len().saturating_sub(1))]
                            .to_vec();
                    } else if toggle_mod {
                        if let Some(pos) = next.iter().position(|k| key_matches(k, &key_value)) {
                            next.remove(pos);
                        } else {
                            next.push(key_value.clone());
                        }
                        set_anchor(table_key_click.clone(), row_idx);
                    } else {
                        next = vec![key_value.clone()];
                        set_anchor(table_key_click.clone(), row_idx);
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
                        let cur = read_selection(&c_menu, Some(field));
                        if !cur.iter().any(|k| key_matches(k, &key_value)) {
                            c_menu.write(field, Value::List(vec![key_value.clone()]));
                        }
                    }
                    crate::overlay::open_at(&menu_target_open, event.position);
                });
            }
        }
        visible_body = visible_body.child(row_el);
    }

    let rendered_span = (top_spacer_h, visible_range.end as f32 * row_height);
    let total_height = total_rows as f32 * row_height;
    let probe_key = table_key.clone();
    let probe_win = win_id;
    let range_start = visible_range.start;
    let range_end = visible_range.end;
    let viewport_probe = gpui::canvas(
        move |bounds, window, _| {
            let mask = window.content_mask().bounds;
            let top = (f32::from(mask.origin.y) - f32::from(bounds.origin.y)) / scale;
            let page = f32::from(mask.size.height) / scale;
            if !page.is_finite() || page <= 0.0 || !top.is_finite() {
                return;
            }
            let bottom = top + page;
            let margin = row_height * 2.0;
            let moved = TABLE_VIEWS.with(|views| {
                let mut views = views.borrow_mut();
                let entry = views.entry(probe_key.clone()).or_default();
                let before = entry.sight.replace((top, bottom));
                let covered = (rendered_span.0 <= (top - margin).max(0.0) + 0.5
                    || range_start == 0)
                    && (rendered_span.1 >= (bottom + margin).min(total_height) - 0.5
                        || range_end >= total_rows);
                before.is_none() || !covered
            });
            if moved {
                crate::host::redraw_window(probe_win.clone());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();

    let body = div()
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .child(div().flex_none().h(px(top_spacer_h)))
        .child(visible_body)
        .child(div().flex_none().h(px(bottom_spacer_h)))
        .child(viewport_probe);

    let menu_panel = if menu_open && let Some(build_menu) = &menu {
        let entries = build_menu(c);
        Some(crate::overlay::panel(
            c,
            &menu_target,
            entry_list(c, &menu_target, entries, false),
        ))
    } else {
        None
    };

    let primary_enter = primary.clone();
    let c_enter = c.clone();
    let container = table_box
        .map(|b| crate::surface::apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(id))
        .relative()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_virtualization_limits_rendered_rows_to_viewport_and_overscan() {
        assert_eq!(visible_row_range(0, 32.0, None, 6), 0..0);
        // Unmeasured initial frame caps rows instead of instantiating all 5000.
        assert_eq!(
            visible_row_range(5000, 32.0, None, 6),
            0..TABLE_INITIAL_ROWS
        );
        // Viewport [3200, 3840) at 32pt/row -> rows 100..120 +/- 6 = 94..126.
        assert_eq!(
            visible_row_range(5000, 32.0, Some((3200.0, 3840.0)), 6),
            94..126
        );
        // Clamps cleanly at start and end of table.
        assert_eq!(visible_row_range(20, 32.0, Some((0.0, 160.0)), 6), 0..11);
        assert_eq!(visible_row_range(20, 32.0, Some((500.0, 800.0)), 6), 9..20);
    }
}
