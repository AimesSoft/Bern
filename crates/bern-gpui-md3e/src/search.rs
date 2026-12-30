//! Material 3 Expressive search bar, search palette, search items and toolbar.
//!
//! Preserves Bern's `PALETTE` keyboard navigation state (`up`/`down`/`enter`/`escape`),
//! `InputState`, `session` control registration, toolbar safe areas (`caption_room`),
//! and window drag regions (`chrome::drag`).

use bern_gpui::El;
use bern_gpui::host_kit::controls::{self, InputKind, InputProps};
use bern_gpui::host_kit::icons;
use bern_gpui::host_kit::px;
use bern_gpui::host_kit::search::{self, SearchItemProps, SearchProps};
use bern_gpui::host_kit::{Act, Ctx, Field};
use bern_gpui::host_kit::{Actions, Control};
use bern_gpui::protocol::Value;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnchoredPositionMode, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, anchored, deferred, div, point,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{IconButton, IconButtonVariant, MaterialDivider};
use gpui_kit_material::icons::Symbol;
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::{elevation, shape, state};
use std::rc::Rc;

/// Material 3 Expressive `Search` (inline docked search bar + results menu, or palette).
pub(crate) fn search_md3e(
    c: &Ctx,
    id: &'static str,
    field: Field,
    props: SearchProps,
    submit: Option<Act>,
    results: Option<bern_gpui::host_kit::Content<'_>>,
) -> El {
    if props.palette {
        return palette_md3e(c, id, field, props, submit, results);
    }
    let key = c.key(id);
    let value = bern_gpui::value::as_text(&c.read(field));
    let input = controls::text_input(
        c,
        id,
        InputProps {
            label: props.prompt.clone(),
            label_hidden: true,
            prompt: props.prompt.clone(),
            kind: InputKind::Search,
            height: props.height,
            font_size: props.font_size,
            auto_focus: props.auto_focus,
            ..InputProps::default()
        },
        field,
        submit,
    );
    if let Some(shortcut) = props.shortcut.as_deref() {
        let key = key.clone();
        let focus: bern_gpui::host_kit::Press = Rc::new(move |_| controls::request_focus(&key));
        controls::register_shortcut(c, Some(shortcut), &focus);
    }
    let width = props.width.or(c.toolbar().then_some(240.0));
    let in_use = controls::focused(&key) && (props.suggest || !value.is_empty());
    let shown = results.filter(|_| in_use || c.listing());
    let height = props.height.unwrap_or(36.0);
    let container_bg = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let outline = mat_color(ColorRole::OUTLINE_VARIANT);
    let on_surface = mat_color(ColorRole::ON_SURFACE);

    let element = div()
        .relative()
        .flex()
        .flex_col()
        .map(|element| match width {
            Some(width) => element.w(px(width)).flex_none(),
            None => element.w_full(),
        })
        .child(input)
        .children(shown.map(|results| {
            let panel = div()
                .id(gpui::ElementId::Name(format!("{key}.results").into()))
                .occlude()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .p(px(6.0))
                .map(|el| match width {
                    Some(w) => el.w(px(w.max(260.0))),
                    None => el.min_w(px(260.0)),
                })
                .max_h(px(360.0))
                .overflow_y_scroll()
                .rounded(shape::RADIUS_EXTRA_LARGE)
                .bg(container_bg)
                .border_1()
                .border_color(outline)
                .text_color(on_surface)
                .shadow(elevation::level3())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(results(&c.in_toolbar(false)));
            deferred(
                anchored()
                    .offset(point(px(0.0), px(height + 6.0)))
                    .snap_to_window_with_margin(px(8.0))
                    .child(panel),
            )
            .with_priority(1)
        }));
    match width {
        Some(_) => element.into_any_element(),
        None => c.grow().apply(element).into_any_element(),
    }
}

/// Material 3 Expressive `Search(style: palette)`: 28dp pill trigger + elevated M3E SearchView modal.
fn palette_md3e(
    c: &Ctx,
    id: &'static str,
    field: Field,
    props: SearchProps,
    submit: Option<Act>,
    results: Option<bern_gpui::host_kit::Content<'_>>,
) -> El {
    let key = format!("{}/{}", c.win().id, c.key(id));
    let field_key = c.key(&format!("{id}.palette"));
    let open: bern_gpui::host_kit::Press = {
        let c = c.clone();
        let key = key.clone();
        let field_key = field_key.clone();
        Rc::new(move |_| {
            c.write(field, Value::Text(String::new()));
            search::set_palette_open(key.clone());
            controls::request_focus(&field_key);
        })
    };
    let is_open = search::open_key().as_deref() == Some(&key);
    let value = bern_gpui::value::as_text(&c.read(field));
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "search",
        label: props.prompt.clone(),
        value: Some(value),
        enabled: c.enabled(),
        actions: Actions {
            activate: Some(Rc::clone(&open)),
            edit: Some({
                let c = c.clone();
                Rc::new(move |text| {
                    c.write(field, Value::Text(text));
                })
            }),
            submit: submit.clone().map(|submit| {
                let c = c.clone();
                Rc::new(move || submit(&c)) as Rc<dyn Fn()>
            }),
            ..Actions::default()
        },
    });
    let enabled = c.enabled();
    if enabled {
        controls::register_shortcut(c, props.shortcut.as_deref(), &open);
    }

    let surface_high = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let surface_highest = mat_color(ColorRole::SURFACE_CONTAINER_HIGHEST);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let hover_bg = on_surface.opacity(state::HOVER);

    let trigger = {
        let open = Rc::clone(&open);
        let styled = if props.icon_only {
            div()
                .id(c.element_id(id))
                .size(px(36.0))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .when(is_open, |el| el.invisible())
                .when(enabled, |el| {
                    el.cursor_pointer().hover(move |s| s.bg(hover_bg))
                })
                .when(!enabled, |el| el.opacity(state::DISABLED_CONTENT))
                .child(icons::icon("magnifyingglass", 18.0, on_surface))
        } else {
            // Material 3 Expressive SearchBar pill trigger (28dp full pill on SURFACE_CONTAINER_HIGH).
            div()
                .id(c.element_id(id))
                .h(px(36.0))
                .min_w(px(220.0))
                .px(px(14.0))
                .rounded(px(28.0))
                .bg(surface_high)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .text_size(px(14.0))
                .text_color(on_surface_variant)
                .when(is_open, |el| el.invisible())
                .when(enabled, |el| {
                    el.cursor_pointer().hover(move |s| s.bg(surface_highest))
                })
                .when(!enabled, |el| el.opacity(state::DISABLED_CONTENT))
                .child(icons::icon("magnifyingglass", 18.0, on_surface_variant))
                .child(div().flex_1().truncate().child(props.prompt.clone()))
                .children(props.shortcut.as_deref().map(|shortcut| {
                    div()
                        .flex_none()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(6.0))
                        .bg(mat_color(ColorRole::SURFACE_CONTAINER_LOW))
                        .border_1()
                        .border_color(outline_variant)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(on_surface_variant)
                        .child(search::shortcut_text(shortcut))
                }))
        };
        styled
            .when(enabled, |trigger| {
                trigger
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        open(cx)
                    })
            })
            .relative()
            .child({
                let key = key.clone();
                gpui::canvas(
                    move |bounds, _, _| {
                        search::record_field_bounds(key.clone(), bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
            })
    };

    if !is_open && !c.listing() {
        return trigger.into_any_element();
    }

    let highlight = search::palette_highlight();
    search::begin_collecting(highlight);
    let list = results
        .map(|results| results(&c.in_toolbar(false)))
        .unwrap_or_default();
    let items = search::take_collected();
    if !c.listing() {
        search::finish_collecting(items);
    }
    if !is_open {
        return trigger.into_any_element();
    }

    let submit: Option<Act> = submit.map(|submit| {
        Rc::new(move |c: &Ctx| {
            if search::palette_items_len() == 0 {
                submit(c);
            }
        }) as Act
    });

    let input = controls::text_input(
        c,
        &format!("{id}.palette"),
        InputProps {
            label: props.panel_prompt.clone().unwrap_or(props.prompt.clone()),
            label_hidden: true,
            prompt: props.panel_prompt.clone().unwrap_or(props.prompt.clone()),
            kind: InputKind::Search,
            height: Some(48.0),
            font_size: Some(16.0),
            bare: true,
            ..InputProps::default()
        },
        field,
        submit,
    );

    let window_width = c.win().width.get();
    let window_height = c.win().height.get();
    let width = props.width.unwrap_or(640.0).min(window_width - 32.0);
    let height = props.height.unwrap_or(480.0).min(window_height - 48.0);
    let closing = search::palette_closing();
    let grown = bern_gpui::host_kit::motion::spring_from(
        c,
        &format!("{key}#grown"),
        Some(0.0),
        search::GROWTH,
        if closing { 0.0 } else { 1.0 },
        1.0,
    );
    if closing && grown <= 0.001 {
        search::clear_palette();
        bern_gpui::host_kit::host::redraw();
    }

    let close_btn = div()
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            IconButton::new(format!("{key}.close"), Symbol::CLOSE, "Close")
                .variant(IconButtonVariant::Standard)
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                    search::close();
                }),
        );

    let close_win = Rc::clone(c.win());
    let panel = div()
        .id(gpui::ElementId::Name(format!("{key}.palette").into()))
        .occlude()
        .flex()
        .flex_col()
        .w(px(width))
        .h(px(height))
        .rounded(px(28.0))
        .bg(surface_high)
        .border_1()
        .border_color(outline_variant)
        .text_color(on_surface)
        .shadow(elevation::level4())
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down_out(move |_, _, _| {
            if !close_win.has_pending_close() {
                search::close();
            }
        })
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .px(px(16.0))
                .py(px(6.0))
                .child(icons::icon("magnifyingglass", 20.0, on_surface_variant))
                .child(div().flex_1().min_w(px(0.0)).child(input))
                .child(close_btn),
        )
        .child(MaterialDivider::new(format!("{key}.divider")))
        .child(
            div()
                .id("results")
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(2.0))
                .min_h(px(0.0))
                .overflow_y_scroll()
                .p(px(8.0))
                .children(list),
        );

    let top = 56.0;
    let field_bounds = search::field_bounds(&key);
    let shown = match field_bounds {
        Some(field) if grown < 0.999 => {
            let mix = |from: f32, to: f32| from + (to - from) * grown;
            let (left, panel_top) = ((window_width - width) / 2.0, top);
            div()
                .absolute()
                .left(gpui::px(mix(f32::from(field.origin.x), left)))
                .top(gpui::px(mix(f32::from(field.origin.y), panel_top)))
                .w(gpui::px(mix(f32::from(field.size.width), width).max(0.0)))
                .h(gpui::px(mix(f32::from(field.size.height), height).max(0.0)))
                .rounded(gpui::px(28.0))
                .overflow_hidden()
                .child(panel)
                .into_any_element()
        }
        _ => div()
            .absolute()
            .top(px(top))
            .w(px(window_width))
            .flex()
            .flex_col()
            .items_center()
            .child(panel)
            .into_any_element(),
    };

    let scrim = mat_color(ColorRole::SCRIM).opacity(0.32);
    div()
        .relative()
        .flex_none()
        .child(trigger)
        .child(
            deferred(
                anchored()
                    .position_mode(AnchoredPositionMode::Window)
                    .position(point(px(c.win().inset.get()), px(c.win().inset.get())))
                    .child(
                        div()
                            .relative()
                            .w(px(window_width))
                            .h(px(window_height + 100.0))
                            .child(
                                div()
                                    .absolute()
                                    .size_full()
                                    .when(!closing, |el| el.occlude())
                                    .bg(scrim)
                                    .opacity(grown.clamp(0.0, 1.0)),
                            )
                            .child(shown),
                    ),
            )
            .with_priority(2),
        )
        .into_any_element()
}

/// Material 3 Expressive `SearchItem` styled as an M3E `ListItem` row.
pub(crate) fn search_item_md3e(
    c: &Ctx,
    id: &'static str,
    props: SearchItemProps,
    action: Option<Act>,
    content: Option<Vec<El>>,
) -> El {
    let run = controls::press(c, props.pick, action);
    let choose: bern_gpui::host_kit::Press = Rc::new(move |cx| {
        search::close();
        run(cx);
    });
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "button",
        label: props.label.clone(),
        value: None,
        enabled: c.enabled(),
        actions: Actions {
            activate: Some(Rc::clone(&choose)),
            ..Actions::default()
        },
    });

    let place = props
        .navigation
        .then(|| search::collect_nav_item(Rc::clone(&choose)))
        .flatten();
    let highlighted = place.is_some_and(|(_, highlighted)| highlighted);

    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let secondary_container = mat_color(ColorRole::SECONDARY_CONTAINER);
    let on_secondary_container = mat_color(ColorRole::ON_SECONDARY_CONTAINER);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let hover_bg = on_surface.opacity(state::HOVER);
    let press_bg = on_surface.opacity(state::PRESS);
    let fg = if highlighted {
        on_secondary_container
    } else {
        on_surface
    };
    let sub_fg = if highlighted {
        on_secondary_container.opacity(0.8)
    } else {
        on_surface_variant
    };

    let element = div()
        .id(c.element_id(id))
        .w_full()
        .min_h(px(40.0))
        .px(px(12.0))
        .py(px(6.0))
        .rounded(shape::RADIUS_MEDIUM)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .text_color(fg)
        .cursor_pointer()
        .when(highlighted, |el| el.bg(secondary_container))
        .when(!highlighted, |el| {
            el.hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(press_bg))
        })
        .when_some(place, |element, (index, _)| {
            element.on_hover(move |hovered, _, _| {
                if *hovered {
                    search::set_palette_highlight(index);
                }
            })
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            choose(cx)
        });

    let element = match content {
        Some(content) => element.children(content),
        None => element
            .text_size(px(14.0))
            .font_weight(if highlighted {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .children(props.icon.map(|icon| icons::icon(icon, 18.0, sub_fg)))
            .child(div().flex_1().truncate().child(props.label))
            .children(
                props
                    .detail
                    .map(|detail| div().text_size(px(12.0)).text_color(sub_fg).child(detail)),
            )
            .children(props.hint.map(|hint| {
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(6.0))
                    .bg(mat_color(ColorRole::SURFACE_CONTAINER_LOW))
                    .border_1()
                    .border_color(outline_variant)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(on_surface_variant)
                    .child(hint)
            })),
    };
    element.into_any_element()
}

/// Material 3 Expressive `Toolbar` (TopAppBar surface + safe areas + drag regions).
pub(crate) fn toolbar_md3e(c: &Ctx, leading: Vec<El>, trailing: Vec<El>) -> El {
    if c.win().immersive.get() {
        return div().into_any_element();
    }
    let gap = 8.0;
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    if !(c.is_under_bars() && c.win().title_bar.get() > 0.0) {
        return div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(gap))
            .w_full()
            .min_h(px(52.0))
            .px(px(16.0))
            .py(px(6.0))
            .text_color(on_surface)
            .children(leading)
            .child(div().flex_1())
            .children(trailing)
            .into_any_element();
    }
    // Under the title bar: preserve bar_toolbar_built, caption safe room, and drag regions verbatim.
    bern_gpui::host_kit::search::mark_bar_toolbar_built(c);
    let (start, end) = c.win().caption.get();
    let end_room = |caption: f32| {
        let room = div().flex_none().h_full();
        if caption > 0.0 {
            room.w(px(caption - gap))
        } else {
            bern_gpui::host_kit::chrome::drag(room.w(px(12.0 - gap)))
        }
    };
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(gap))
        .w_full()
        .h(px(bern_gpui::host_kit::chrome::TOOLBAR_ROW))
        .text_color(on_surface)
        .child(end_room(start))
        .children(leading)
        .child(bern_gpui::host_kit::chrome::drag(div().flex_1().h_full()))
        .children(trailing)
        .child(end_room(end))
        .into_any_element()
}
