//! Material 3 Expressive high-frequency controls:
//! `Tooltip`, `Banner`, `Disclosure`, `NumberInput`, `Alert`, `DatePicker`,
//! `TimePicker`, `EmptyState`, `Badge`, `Avatar`, `TreeView`, `SplitPane`,
//! `Reorderable`, `BottomSheet`, and `Refreshable`.

use bern_gpui::host_kit::controls::ButtonProps;
use bern_gpui::host_kit::extra::{
    self, AlertActionSpec, AvatarProps, BottomSheetProps, DatePickerProps, NumberInputProps,
    ReorderableProps, SplitPaneProps, TimePickerProps, TooltipProps, TreeViewProps,
};
use bern_gpui::host_kit::icons;
use bern_gpui::host_kit::px;
use bern_gpui::host_kit::{Act, Ctx, Model, Press};
use bern_gpui::host_kit::{Actions, Control};
use bern_gpui::protocol::Value;
use bern_gpui::{El, Prominence, Role};
use bern_surface::controls::{BadgeTone, BannerSeverity};
use gpui::prelude::*;
use gpui::{
    Anchor, AnchoredPositionMode, App, Bounds, Context, Entity, FontWeight, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, SharedString, Window, anchored,
    canvas, deferred, div, point,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{
    Avatar, Badge, BadgeColor, Date, DateFormat, DatePicker, DatePickerLabels, DatePickerState,
    DateSelection, IconButton, IconButtonVariant, LoadingIndicator, Time, TimeFormat, TimePicker,
    TimePickerLabels, TimePickerState, Weekday, monogram_initials,
};
use gpui_kit_material::icons::Symbol;
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::{elevation, shape, state};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

thread_local! {
    static DATE_PICKER_STATES: RefCell<HashMap<String, Entity<DatePickerState>>> =
        RefCell::new(HashMap::new());
    static TIME_PICKER_STATES: RefCell<HashMap<String, Entity<TimePickerState>>> =
        RefCell::new(HashMap::new());
}

// ---------------------------------------------------------------------------
// Tooltip (M3E INVERSE_SURFACE / INVERSE_ON_SURFACE)
// ---------------------------------------------------------------------------

struct Md3TooltipBubble {
    text: String,
    keys: Option<String>,
    detail: Option<String>,
}

impl Md3TooltipBubble {
    fn view(&self) -> El {
        let bg = mat_color(ColorRole::INVERSE_SURFACE);
        let fg = mat_color(ColorRole::INVERSE_ON_SURFACE);
        let key_bg = fg.opacity(0.14);
        let has_detail = self.detail.is_some();
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .when(has_detail, |el| el.w(px(268.0)).px(px(12.0)).py(px(8.0)))
            .when(!has_detail, |el| {
                el.max_w(px(280.0)).px(px(10.0)).py(px(6.0))
            })
            .rounded(shape::RADIUS_SMALL)
            .bg(bg)
            .text_color(fg)
            .shadow(elevation::level2())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .min_w(px(0.0))
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.text.clone()),
                    )
                    .when_some(self.keys.clone(), |el, keys| {
                        el.child(
                            div()
                                .flex_none()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .bg(key_bg)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(fg)
                                .child(keys),
                        )
                    }),
            )
            .when_some(self.detail.clone(), |el, detail| {
                el.child(
                    div()
                        .w_full()
                        .min_w(px(0.0))
                        .text_size(px(11.5))
                        .line_height(px(16.0))
                        .text_color(fg.opacity(0.84))
                        .child(detail),
                )
            })
            .into_any_element()
    }
}

impl Render for Md3TooltipBubble {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.view()
    }
}

pub(crate) fn tooltip_md3e(c: &Ctx, key: &'static str, props: TooltipProps, child: El) -> El {
    let formatted_keys = props
        .keys
        .as_deref()
        .map(extra::format_shortcut_keys)
        .filter(|s| !s.is_empty());
    let detail = props.detail.filter(|d| !d.trim().is_empty());
    let has_detail = detail.is_some();
    if props.placement.is_none() && !has_detail {
        let text = props.content;
        let keys = formatted_keys;
        return c
            .grow()
            .apply(div().id(c.element_id(key)))
            .tooltip(move |_window, cx: &mut App| {
                let text = text.clone();
                let keys = keys.clone();
                cx.new(move |_| Md3TooltipBubble {
                    text,
                    keys,
                    detail: None,
                })
                .into()
            })
            .child(child)
            .into_any_element();
    }
    let target = c.key(key);
    let hovered = extra::tooltip_is_hovered(&target);
    let expanded = has_detail && extra::tooltip_is_expanded(&target);
    let bubble = Md3TooltipBubble {
        text: props.content,
        keys: formatted_keys,
        detail: if expanded { detail } else { None },
    };
    let delay_ms = props.detail_delay.unwrap_or(500.0).max(0.0);
    let target_hover = target.clone();
    let target_down = target.clone();
    let target_bounds = target.clone();
    let above = props.placement != Some("below");
    let bounds = extra::tooltip_bounds(&target);
    c.grow()
        .apply(div().id(c.element_id(key)).relative())
        .on_hover(move |inside, _window, cx| {
            extra::tooltip_handle_hover(&target_hover, *inside, has_detail, delay_ms, cx);
        })
        .capture_any_mouse_down(move |_, _, _| {
            extra::tooltip_handle_mouse_down(&target_down);
        })
        .child(
            canvas(
                move |b, _, _| {
                    extra::tooltip_record_bounds(target_bounds.clone(), b);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(child)
        .when(hovered, |el| {
            let placed = match bounds {
                Some(rect) => {
                    let gap = px(6.0);
                    let anchor = if above {
                        Anchor::BottomLeft
                    } else {
                        Anchor::TopLeft
                    };
                    let y = if above {
                        rect.top() - gap
                    } else {
                        rect.bottom() + gap
                    };
                    anchored()
                        .position_mode(AnchoredPositionMode::Window)
                        .anchor(anchor)
                        .position(point(rect.left(), y))
                }
                None => anchored()
                    .anchor(if above {
                        Anchor::BottomLeft
                    } else {
                        Anchor::TopLeft
                    })
                    .offset(point(px(0.0), px(if above { -6.0 } else { 6.0 }))),
            };
            el.child(
                deferred(
                    placed
                        .snap_to_window_with_margin(px(8.0))
                        .child(bubble.view()),
                )
                .with_priority(2),
            )
        })
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Banner (M3E tonal status container + IconButton dismiss)
// ---------------------------------------------------------------------------

pub(crate) fn banner_md3e(
    c: &Ctx,
    props: extra::BannerProps,
    dismiss: Option<Act>,
    actions: Vec<El>,
) -> El {
    let severity = BannerSeverity::parse(props.severity);
    let (bg_role, fg_role, default_icon) = match severity {
        BannerSeverity::Error => (
            ColorRole::ERROR_CONTAINER,
            ColorRole::ON_ERROR_CONTAINER,
            "exclamationmark.octagon",
        ),
        BannerSeverity::Warning => (
            ColorRole::TERTIARY_CONTAINER,
            ColorRole::ON_TERTIARY_CONTAINER,
            "exclamationmark.triangle",
        ),
        BannerSeverity::Success => (
            ColorRole::PRIMARY_CONTAINER,
            ColorRole::ON_PRIMARY_CONTAINER,
            "checkmark.circle",
        ),
        BannerSeverity::Info => (
            ColorRole::SECONDARY_CONTAINER,
            ColorRole::ON_SECONDARY_CONTAINER,
            "info.circle",
        ),
    };
    let bg = mat_color(bg_role);
    let fg = mat_color(fg_role);
    let icon_name = props.icon.unwrap_or(default_icon);

    let dismiss_btn: Option<El> = dismiss.map(|on_dismiss| {
        let close_label = props
            .dismiss_label
            .clone()
            .unwrap_or_else(|| props.content.clone());
        let c_run = c.clone();
        let run: Press = Rc::new(move |_| on_dismiss(&c_run));
        if let Some(id) = props.id {
            c.list(Control {
                target: c.target(id),
                window: c.win().id.clone(),
                role: "button",
                label: close_label.clone(),
                value: None,
                enabled: c.enabled(),
                actions: Actions {
                    activate: Some(Rc::clone(&run)),
                    ..Actions::default()
                },
            });
        }
        let close_id = props.id.unwrap_or("banner.close");
        div()
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                IconButton::new(c.element_id(close_id), Symbol::CLOSE, close_label)
                    .variant(IconButtonVariant::Standard)
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        run(cx);
                    }),
            )
            .into_any_element()
    });

    let has_actions = !actions.is_empty();
    div()
        .w_full()
        .px(px(16.0))
        .py(px(12.0))
        .rounded(shape::RADIUS_LARGE)
        .bg(bg)
        .text_color(fg)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .child(div().flex_none().child(icons::icon(icon_name, 20.0, fg)))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .when_some(props.title, |el, title| {
                    el.child(
                        div()
                            .text_size(px(14.0))
                            .line_height(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                })
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(19.0))
                        .child(props.content),
                ),
        )
        .when(has_actions, |el| {
            el.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap(px(8.0))
                    .children(actions),
            )
        })
        .children(dismiss_btn)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Disclosure (M3E expandable container)
// ---------------------------------------------------------------------------

pub(crate) fn disclosure_md3e(
    c: &Ctx,
    id: &'static str,
    label: String,
    icon: Option<&'static str>,
    model: Option<Model>,
    then: Option<Act>,
    children: &mut dyn FnMut() -> Vec<El>,
) -> El {
    let key = c.key(id);
    let expanded = match &model {
        Some(m) => bern_gpui::value::truthy(&m.value(c)),
        None => extra::disclosure_open(&key),
    };
    let set_open: Rc<dyn Fn(bool)> = {
        let c = c.clone();
        let key = key.clone();
        let model = model.clone();
        let then = then.clone();
        Rc::new(move |next: bool| {
            if let Some(m) = &model {
                if bern_gpui::value::truthy(&m.value(&c)) != next {
                    m.set(&c, Value::Bool(next));
                }
            } else if extra::disclosure_open(&key) != next {
                extra::set_disclosure_open(&key, next);
                if let Some(act) = &then {
                    act(&c);
                }
            }
        })
    };
    let toggle: Press = {
        let set_open = Rc::clone(&set_open);
        Rc::new(move |_| set_open(!expanded))
    };
    let enabled = c.enabled();
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "disclosure",
        label: label.clone(),
        value: Some(if expanded { "true" } else { "false" }.to_string()),
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&toggle)),
            set_bool: Some(Rc::clone(&set_open)),
            ..Actions::default()
        },
    });

    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let hover_bg = on_surface.opacity(state::HOVER);
    let chevron = if expanded {
        "chevron.down"
    } else {
        "chevron.right"
    };

    let header = div()
        .id(c.element_id(id))
        .w_full()
        .min_h(px(40.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(shape::RADIUS_MEDIUM)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    toggle(cx);
                })
        })
        .when(!enabled, |el| el.opacity(state::DISABLED_CONTENT))
        .child(icons::icon(chevron, 16.0, on_surface_variant))
        .children(icon.map(|ic| icons::icon(ic, 18.0, on_surface_variant)))
        .child(
            div()
                .flex_1()
                .text_size(px(14.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(on_surface)
                .child(label),
        );

    let mut col = div().flex().flex_col().w_full().gap(px(4.0)).child(header);
    if expanded {
        col = col.child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .pl(px(28.0))
                .py(px(4.0))
                .gap(px(6.0))
                .children(children()),
        );
    }
    col.into_any_element()
}

// ---------------------------------------------------------------------------
// NumberInput (M3E pill stepper)
// ---------------------------------------------------------------------------

pub(crate) fn number_input_md3e(
    c: &Ctx,
    id: &'static str,
    props: NumberInputProps,
    model: Model,
) -> El {
    let enabled = props.enabled && c.enabled();
    let prec = props.precision.min(6);
    let factor = 10_f64.powi(prec as i32);
    let min = props.min;
    let max = props.max;
    let step = props.step;
    let clamp_round = move |raw: f64| -> f64 {
        let mut v = raw;
        if let Some(lo) = min {
            v = v.max(lo);
        }
        if let Some(hi) = max {
            v = v.min(hi);
        }
        (v * factor).round() / factor
    };
    let current = clamp_round(bern_gpui::value::as_f64(&model.value(c)));
    let formatted = if prec == 0 {
        format!("{}", current.round() as i64)
    } else {
        format!("{current:.*}", prec as usize)
    };
    let commit: Rc<dyn Fn(f64)> = {
        let c = c.clone();
        let model = model.clone();
        Rc::new(move |raw: f64| {
            if !raw.is_finite() {
                return;
            }
            let next = clamp_round(raw);
            if (bern_gpui::value::as_f64(&model.value(&c)) - next).abs() > 1e-12 {
                model.set(&c, Value::Float(next));
            }
        })
    };
    let commit_edit = Rc::clone(&commit);
    let commit_num = Rc::clone(&commit);
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "number_input",
        label: props.label.clone(),
        value: Some(bern_gpui::value::number(current)),
        enabled,
        actions: Actions {
            edit: Some(Rc::new(move |text| {
                if let Ok(v) = text.trim().parse::<f64>() {
                    commit_edit(v);
                }
            })),
            set_number: Some(Rc::new(move |v| commit_num(v))),
            ..Actions::default()
        },
    });

    let can_dec = enabled && min.is_none_or(|lo| current > lo);
    let can_inc = enabled && max.is_none_or(|hi| current < hi);
    let surface_high = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let hover_bg = on_surface.opacity(state::HOVER);
    let press_bg = on_surface.opacity(state::PRESS);

    let dec_commit = Rc::clone(&commit);
    let inc_commit = Rc::clone(&commit);
    let dec_btn = div()
        .id(c.element_id(&format!("{id}.dec")))
        .size(px(24.0))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .when(can_dec, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(press_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    dec_commit(current - step);
                })
        })
        .when(!can_dec, |el| el.opacity(state::DISABLED_CONTENT))
        .child(icons::icon("minus", 13.0, on_surface));

    let inc_btn = div()
        .id(c.element_id(&format!("{id}.inc")))
        .size(px(24.0))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .when(can_inc, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(press_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    inc_commit(current + step);
                })
        })
        .when(!can_inc, |el| el.opacity(state::DISABLED_CONTENT))
        .child(icons::icon("plus", 13.0, on_surface));

    let controls_row = div()
        .flex()
        .flex_row()
        .flex_shrink_1()
        .min_w(px(0.0))
        .items_center()
        .gap(px(2.0))
        .px(px(2.0))
        .py(px(2.0))
        .rounded_full()
        .bg(surface_high)
        .border_1()
        .border_color(outline_variant)
        .when(!enabled, |el| el.opacity(state::DISABLED_CONTENT))
        .child(dec_btn)
        .child(
            div()
                .min_w(px(34.0))
                .px(px(4.0))
                .text_center()
                .truncate()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(on_surface)
                .child(formatted),
        )
        .child(inc_btn);

    if props.label_hidden {
        return c.grow().apply(controls_row).into_any_element();
    }
    c.grow()
        .apply(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .w_full()
                .min_w(px(0.0))
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(14.0))
                        .text_color(on_surface)
                        .child(props.label),
                )
                .child(controls_row),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Alert (M3E 28dp Dialog)
// ---------------------------------------------------------------------------

pub(crate) fn alert_md3e(
    c: &Ctx,
    title: String,
    message: Option<String>,
    actions: Vec<AlertActionSpec>,
    dismiss: Option<Act>,
) -> El {
    let window_width = c.win().width.get();
    let window_height = c.win().height.get();
    let top = c.win().title_bar.get();
    let inset = c.win().inset.get();
    let width = 400.0_f32.min((window_width - 32.0).max(240.0));

    let buttons: Vec<El> = actions
        .into_iter()
        .map(|spec| {
            let (role, prominence) = match spec.role {
                "destructive" => (Role::Destructive, Prominence::Standard),
                "cancel" => (Role::Cancel, Prominence::Plain),
                _ => (Role::Normal, Prominence::Prominent),
            };
            bern_gpui::host_kit::controls::button(
                c,
                spec.id,
                ButtonProps {
                    label: spec.label,
                    role,
                    prominence,
                    enabled: spec.enabled,
                    ..ButtonProps::default()
                },
                spec.action,
            )
        })
        .collect();

    if let Some(on_dismiss) = &dismiss {
        let c_esc = c.clone();
        let on_dismiss = Rc::clone(on_dismiss);
        let esc_press: Press = Rc::new(move |_| on_dismiss(&c_esc));
        bern_gpui::host_kit::controls::register_shortcut(c, Some("escape"), &esc_press);
    }

    let surface_high = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let scrim_bg = mat_color(ColorRole::SCRIM).opacity(0.32);

    let card = div()
        .id("bern-alert")
        .occlude()
        .w(px(width))
        .p(px(24.0))
        .rounded(px(28.0))
        .bg(surface_high)
        .border_1()
        .border_color(outline_variant)
        .shadow(elevation::level4())
        .flex()
        .flex_col()
        .gap(px(16.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .text_size(px(22.0))
                .line_height(px(28.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(on_surface)
                .child(title),
        )
        .when_some(message, |el, msg| {
            el.child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(on_surface_variant)
                    .child(msg),
            )
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .pt(px(8.0))
                .children(buttons),
        );

    let c_dismiss = c.clone();
    let mut scrim = div()
        .id("bern-alert-scrim")
        .occlude()
        .w(px(window_width))
        .h(px(window_height + top))
        .pt(px(top))
        .flex()
        .items_center()
        .justify_center()
        .bg(scrim_bg)
        .child(card);
    if let Some(on_dismiss) = dismiss {
        scrim = scrim.on_mouse_down(MouseButton::Left, move |_, _, _| on_dismiss(&c_dismiss));
    }
    deferred(
        anchored()
            .position_mode(AnchoredPositionMode::Window)
            .position(point(px(inset), px(inset)))
            .child(scrim),
    )
    .with_priority(3)
    .into_any_element()
}

// ---------------------------------------------------------------------------
// DatePicker (M3E stepper pill + docked gpui_kit_material::components::DatePicker popover)
// ---------------------------------------------------------------------------

pub(crate) fn ymd_to_jiff_date((y, m, d): (i64, i64, i64)) -> Option<Date> {
    let year = i16::try_from(y.clamp(1, 9999)).ok()?;
    let month = i8::try_from(m.clamp(1, 12)).ok()?;
    let day = i8::try_from(d.clamp(1, extra::days_in_month(y, m))).ok()?;
    Date::new(year, month, day).ok()
}

pub(crate) fn jiff_date_to_ymd(date: Date) -> (i64, i64, i64) {
    (
        i64::from(date.year()),
        i64::from(date.month()),
        i64::from(date.day()),
    )
}

fn default_date_picker_labels() -> DatePickerLabels {
    let s = SharedString::new_static;
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const MONTHS_SHORT: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    DatePickerLabels {
        title: s("Select date"),
        no_selection: s("Select date"),
        input_headline: s("Enter date"),
        confirm: s("OK"),
        cancel: s("Cancel"),
        clear: s("Clear"),
        save: s("Save"),
        close: s("Close"),
        previous_month: s("Previous month"),
        next_month: s("Next month"),
        previous_year: s("Previous year"),
        next_year: s("Next year"),
        switch_to_input: s("Switch to text input"),
        switch_to_calendar: s("Switch to calendar"),
        choose_year: s("Choose year"),
        choose_month: s("Choose month"),
        date_field: s("Date"),
        start_field: s("Start date"),
        end_field: s("End date"),
        input_placeholder: s("YYYY MM DD"),
        invalid_input: s("Use YYYY MM DD"),
        weekday: Rc::new(|day: Weekday| match day {
            Weekday::Sunday => SharedString::new_static("S"),
            Weekday::Monday => SharedString::new_static("M"),
            Weekday::Tuesday => SharedString::new_static("T"),
            Weekday::Wednesday => SharedString::new_static("W"),
            Weekday::Thursday => SharedString::new_static("T"),
            Weekday::Friday => SharedString::new_static("F"),
            Weekday::Saturday => SharedString::new_static("S"),
        }),
        month: Rc::new(|m: u32| {
            SharedString::new_static(MONTHS.get(m.saturating_sub(1) as usize).unwrap_or(&""))
        }),
        month_short: Rc::new(|m: u32| {
            SharedString::new_static(
                MONTHS_SHORT
                    .get(m.saturating_sub(1) as usize)
                    .unwrap_or(&""),
            )
        }),
        month_year: Rc::new(|year: i32, m: u32| {
            let name = MONTHS.get(m.saturating_sub(1) as usize).unwrap_or(&"");
            format!("{name} {year}").into()
        }),
        headline: Rc::new(|date: Date| {
            let name = MONTHS_SHORT
                .get((date.month() - 1).max(0) as usize)
                .unwrap_or(&"");
            format!("{name} {}, {}", date.day(), date.year()).into()
        }),
        range_headline: Rc::new(|start, end| format!("{start:?} - {end:?}").into()),
        accessible_date: Rc::new(|date: Date| {
            format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day()).into()
        }),
        number: Rc::new(|n: i32| n.to_string().into()),
        format_input: Rc::new(|date: Date| DateFormat::YearMonthDay.format(date)),
        parse_input: Rc::new(|text: &str| DateFormat::YearMonthDay.parse(text)),
    }
}

#[derive(gpui::IntoElement)]
struct Md3DockedDatePickerElement {
    id: gpui::ElementId,
    state_key: String,
    current: (i64, i64, i64),
    on_commit: Rc<dyn Fn((i64, i64, i64))>,
}

impl RenderOnce for Md3DockedDatePickerElement {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let initial_date =
            ymd_to_jiff_date(self.current).unwrap_or_else(|| Date::new(2026, 1, 1).unwrap());
        let state = DATE_PICKER_STATES.with(|map| {
            let mut map = map.borrow_mut();
            map.entry(self.state_key.clone())
                .or_insert_with(|| {
                    cx.new(|cx| {
                        DatePickerState::new(default_date_picker_labels(), initial_date, cx)
                            .selection(DateSelection::Single(Some(initial_date)))
                    })
                })
                .clone()
        });
        // Convergence guard: only mutate DatePickerState when the model's date differs.
        let wanted = DateSelection::Single(Some(initial_date));
        if state.read(cx).value() != wanted {
            state.update(cx, |s, cx| s.set_value(wanted, cx));
        }

        let on_commit = self.on_commit;
        let close_key = self.state_key.clone();
        let close_key_cancel = self.state_key.clone();
        div()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                DatePicker::new(self.id, &state)
                    .docked()
                    .show_clear(false)
                    .show_actions(true)
                    .on_confirm(move |selection, _, _| {
                        if let Some(date) = selection.start() {
                            on_commit(jiff_date_to_ymd(date));
                        }
                        bern_gpui::host_kit::overlay::set_open(&close_key, false);
                    })
                    .on_cancel(move |_, _| {
                        bern_gpui::host_kit::overlay::set_open(&close_key_cancel, false)
                    }),
            )
    }
}

pub(crate) fn date_picker_md3e(
    c: &Ctx,
    id: &'static str,
    props: DatePickerProps,
    model: Model,
) -> El {
    let enabled = props.enabled && c.enabled();
    let min_ymd = props.min.as_ref().map(extra::date_ymd);
    let max_ymd = props.max.as_ref().map(extra::date_ymd);
    let clamp = move |mut ymd: (i64, i64, i64)| -> (i64, i64, i64) {
        if let Some(lo) = min_ymd
            && ymd < lo
        {
            ymd = lo;
        }
        if let Some(hi) = max_ymd
            && ymd > hi
        {
            ymd = hi;
        }
        ymd
    };
    let current = clamp(extra::date_ymd(&model.value(c)));
    let c_edit = c.clone();
    let m_edit = model.clone();
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "date_picker",
        label: props.label.clone(),
        value: Some(extra::format_iso_date(current)),
        enabled,
        actions: Actions {
            edit: Some(Rc::new(move |text| {
                if let Some(parsed) = extra::parse_iso_date(&text) {
                    let next = clamp(parsed);
                    m_edit.set(&c_edit, extra::date_value(next));
                }
            })),
            ..Actions::default()
        },
    });

    let formatted = extra::format_iso_date(current);
    let surface_high = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let hover_bg = on_surface.opacity(state::HOVER);

    let key = format!("{}/{}.date_popover", c.win().id, c.key(id));
    let is_open = enabled && bern_gpui::host_kit::overlay::is_open(&key);

    let c_dec = c.clone();
    let m_dec = model.clone();
    let dec = div()
        .id(c.element_id(&format!("{id}.prev")))
        .size(px(30.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icons::icon("chevron.left", 14.0, on_surface))
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let next = clamp(extra::shift_date(current, -1));
                    m_dec.set(&c_dec, extra::date_value(next));
                })
        });

    let c_inc = c.clone();
    let m_inc = model.clone();
    let inc = div()
        .id(c.element_id(&format!("{id}.next")))
        .size(px(30.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icons::icon("chevron.right", 14.0, on_surface))
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let next = clamp(extra::shift_date(current, 1));
                    m_inc.set(&c_inc, extra::date_value(next));
                })
        });

    let key_toggle = key.clone();
    let readout = div()
        .id(c.element_id(&format!("{id}.calendar")))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .px(px(8.0))
        .h(px(30.0))
        .rounded_full()
        .text_size(px(13.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(on_surface)
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let next = !bern_gpui::host_kit::overlay::is_open(&key_toggle);
                    bern_gpui::host_kit::overlay::set_open(&key_toggle, next);
                })
        })
        .child(bern_gpui::host_kit::overlay::opener_place(&key))
        .child(icons::icon("calendar", 14.0, on_surface_variant))
        .child(formatted);

    let popover_panel = is_open.then(|| {
        let c_commit = c.clone();
        let m_commit = model.clone();
        let picker = Md3DockedDatePickerElement {
            id: c.element_id(&format!("{id}.md3_date")),
            state_key: key.clone(),
            current,
            on_commit: Rc::new(move |ymd| {
                let next = clamp(ymd);
                m_commit.set(&c_commit, extra::date_value(next));
            }),
        };
        bern_gpui::host_kit::overlay::panel(
            c,
            &key,
            div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(picker),
        )
    });

    let controls_row = div()
        .relative()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(2.0))
        .px(px(4.0))
        .py(px(2.0))
        .rounded_full()
        .bg(surface_high)
        .border_1()
        .border_color(outline_variant)
        .when(!enabled, |el| el.opacity(state::DISABLED_CONTENT))
        .child(dec)
        .child(readout)
        .child(inc)
        .children(popover_panel);

    if props.label_hidden {
        return controls_row.into_any_element();
    }
    c.grow()
        .apply(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .w_full()
                .min_w(px(0.0))
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(14.0))
                        .text_color(on_surface)
                        .child(props.label),
                )
                .child(controls_row),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// TimePicker (M3E stepper pill + gpui_kit_material::components::TimePicker popover)
// ---------------------------------------------------------------------------

pub(crate) fn minutes_to_jiff_time(mins: f64) -> Time {
    let total = if mins.is_finite() {
        mins.round().clamp(0.0, 1439.0) as i32
    } else {
        0
    };
    let h = (total / 60).clamp(0, 23) as i8;
    let m = (total % 60).clamp(0, 59) as i8;
    Time::new(h, m, 0, 0).unwrap_or_else(|_| Time::midnight())
}

pub(crate) fn jiff_time_to_minutes(time: Time) -> f64 {
    f64::from(i32::from(time.hour()) * 60 + i32::from(time.minute()))
}

fn default_time_picker_labels() -> TimePickerLabels {
    let s = SharedString::new_static;
    TimePickerLabels {
        select_title: s("Select time"),
        enter_title: s("Enter time"),
        hour: s("Hour"),
        minute: s("Minute"),
        am: s("AM"),
        pm: s("PM"),
        confirm: s("OK"),
        cancel: s("Cancel"),
        switch_to_input: s("Switch to text input"),
        switch_to_dial: s("Switch to clock"),
        number: Rc::new(|n: u32| n.to_string().into()),
        two_digits: Rc::new(|n: u32| format!("{n:02}").into()),
        separator: s(":"),
    }
}

#[derive(gpui::IntoElement)]
struct Md3TimePickerElement {
    id: gpui::ElementId,
    state_key: String,
    current_minutes: f64,
    lo_minutes: f64,
    hi_minutes: f64,
    step_minutes: u32,
    on_commit: Rc<dyn Fn(f64)>,
}

impl RenderOnce for Md3TimePickerElement {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let initial_time = minutes_to_jiff_time(self.current_minutes);
        let earliest = minutes_to_jiff_time(self.lo_minutes);
        let latest = minutes_to_jiff_time(self.hi_minutes);
        let step = self.step_minutes.clamp(1, 30);
        let state = TIME_PICKER_STATES.with(|map| {
            let mut map = map.borrow_mut();
            map.entry(self.state_key.clone())
                .or_insert_with(|| {
                    cx.new(|cx| {
                        TimePickerState::new(default_time_picker_labels(), initial_time, window, cx)
                            .format(TimeFormat::TwentyFourHour, window, cx)
                            .minute_step(step)
                            .limits(earliest, latest, window, cx)
                    })
                })
                .clone()
        });
        // Convergence guard: only mutate TimePickerState when the time actually changed.
        if state.read(cx).time() != initial_time {
            state.update(cx, |s, cx| s.set_time(initial_time, window, cx));
        }

        let on_commit = self.on_commit;
        let close_key = self.state_key.clone();
        let close_key_cancel = self.state_key.clone();
        div()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                TimePicker::new(self.id, &state)
                    .on_confirm(move |time, _, _| {
                        on_commit(jiff_time_to_minutes(time));
                        bern_gpui::host_kit::overlay::set_open(&close_key, false);
                    })
                    .on_cancel(move |_, _| {
                        bern_gpui::host_kit::overlay::set_open(&close_key_cancel, false);
                    }),
            )
    }
}

pub(crate) fn time_picker_md3e(
    c: &Ctx,
    id: &'static str,
    props: TimePickerProps,
    model: Model,
) -> El {
    let enabled = props.enabled && c.enabled();
    let lo = props.min.clamp(0.0, 1439.0);
    let hi = props.max.clamp(lo, 1439.0);
    let step = props.step.round().clamp(1.0, 60.0);
    let current =
        extra::clamp_time_minutes(bern_gpui::value::as_f64(&model.value(c)), lo, hi, step);
    let c_edit = c.clone();
    let m_edit = model.clone();
    let c_num = c.clone();
    let m_num = model.clone();
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "time_picker",
        label: props.label.clone(),
        value: Some(extra::format_time_minutes(current)),
        enabled,
        actions: Actions {
            edit: Some(Rc::new(move |text| {
                if let Some(mins) = extra::parse_time_minutes(&text) {
                    m_edit.set(
                        &c_edit,
                        Value::Float(extra::clamp_time_minutes(mins, lo, hi, step)),
                    );
                }
            })),
            set_number: Some(Rc::new(move |v| {
                if v.is_finite() {
                    m_num.set(
                        &c_num,
                        Value::Float(extra::clamp_time_minutes(v, lo, hi, step)),
                    );
                }
            })),
            ..Actions::default()
        },
    });

    let formatted = extra::format_time_minutes(current);
    let surface_high = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let hover_bg = on_surface.opacity(state::HOVER);

    let key = format!("{}/{}.time_popover", c.win().id, c.key(id));
    let is_open = enabled && bern_gpui::host_kit::overlay::is_open(&key);

    let c_dec = c.clone();
    let m_dec = model.clone();
    let dec = div()
        .id(c.element_id(&format!("{id}.dec")))
        .size(px(30.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icons::icon("minus", 14.0, on_surface))
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    m_dec.set(
                        &c_dec,
                        Value::Float(extra::clamp_time_minutes(current - step, lo, hi, step)),
                    );
                })
        });

    let c_inc = c.clone();
    let m_inc = model.clone();
    let inc = div()
        .id(c.element_id(&format!("{id}.inc")))
        .size(px(30.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icons::icon("plus", 14.0, on_surface))
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    m_inc.set(
                        &c_inc,
                        Value::Float(extra::clamp_time_minutes(current + step, lo, hi, step)),
                    );
                })
        });

    let key_toggle = key.clone();
    let readout = div()
        .id(c.element_id(&format!("{id}.clock")))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .px(px(8.0))
        .h(px(30.0))
        .rounded_full()
        .text_size(px(13.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(on_surface)
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let next = !bern_gpui::host_kit::overlay::is_open(&key_toggle);
                    bern_gpui::host_kit::overlay::set_open(&key_toggle, next);
                })
        })
        .child(bern_gpui::host_kit::overlay::opener_place(&key))
        .child(icons::icon("clock", 14.0, on_surface_variant))
        .child(formatted);

    let popover_panel = is_open.then(|| {
        let c_commit = c.clone();
        let m_commit = model.clone();
        let picker = Md3TimePickerElement {
            id: c.element_id(&format!("{id}.md3_time")),
            state_key: key.clone(),
            current_minutes: current,
            lo_minutes: lo,
            hi_minutes: hi,
            step_minutes: step as u32,
            on_commit: Rc::new(move |mins| {
                m_commit.set(
                    &c_commit,
                    Value::Float(extra::clamp_time_minutes(mins, lo, hi, step)),
                );
            }),
        };
        bern_gpui::host_kit::overlay::panel(
            c,
            &key,
            div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(picker),
        )
    });

    let controls_row = div()
        .relative()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(2.0))
        .px(px(4.0))
        .py(px(2.0))
        .rounded_full()
        .bg(surface_high)
        .border_1()
        .border_color(outline_variant)
        .when(!enabled, |el| el.opacity(state::DISABLED_CONTENT))
        .child(dec)
        .child(readout)
        .child(inc)
        .children(popover_panel);

    if props.label_hidden {
        return controls_row.into_any_element();
    }
    c.grow()
        .apply(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .w_full()
                .min_w(px(0.0))
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(14.0))
                        .text_color(on_surface)
                        .child(props.label),
                )
                .child(controls_row),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// EmptyState
// ---------------------------------------------------------------------------

pub(crate) fn empty_state_md3e(
    title: String,
    message: Option<String>,
    icon: Option<&'static str>,
    actions: Vec<El>,
) -> El {
    let surface_high = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let has_actions = !actions.is_empty();

    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .py(px(36.0))
        .px(px(24.0))
        .gap(px(12.0))
        .when_some(icon, |el, icon_name| {
            el.child(
                div()
                    .size(px(56.0))
                    .rounded_full()
                    .bg(surface_high)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::icon(icon_name, 26.0, on_surface_variant)),
            )
        })
        .child(
            div()
                .text_size(px(16.0))
                .line_height(px(24.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(on_surface)
                .child(title),
        )
        .when_some(message, |el, msg| {
            el.child(
                div()
                    .max_w(px(360.0))
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(on_surface_variant)
                    .child(msg),
            )
        })
        .when(has_actions, |el| {
            el.child(
                div()
                    .pt(px(6.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .children(actions),
            )
        })
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Badge (gpui_kit_material::components::Badge)
// ---------------------------------------------------------------------------

pub(crate) fn badge_color_for_tone(tone: BadgeTone) -> BadgeColor {
    match tone {
        BadgeTone::Error => BadgeColor::Error,
        BadgeTone::Warning => BadgeColor::Warning,
        BadgeTone::Success => BadgeColor::Success,
        BadgeTone::Accent => BadgeColor::Primary,
        BadgeTone::Neutral => BadgeColor::Secondary,
    }
}

pub(crate) fn badge_md3e(
    c: &Ctx,
    content: String,
    tone: &'static str,
    icon: Option<&'static str>,
) -> El {
    let badge_color = badge_color_for_tone(BadgeTone::parse(tone));
    if icon.is_none() {
        let id = c.element_id(&format!("badge.{tone}.{content}"));
        if content.trim().is_empty() {
            return Badge::small(id).color(badge_color).into_any_element();
        }
        return Badge::large(id, content)
            .color(badge_color)
            .into_any_element();
    }
    let (bg_role, fg_role) = badge_color.roles();
    let bg = mat_color(bg_role);
    let fg = mat_color(fg_role);
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .h(px(20.0))
        .px(px(7.0))
        .rounded_full()
        .bg(bg)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .children(icon.map(|ic| icons::icon(ic, 12.0, fg)))
        .child(content)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Avatar (gpui_kit_material::components::Avatar + Bern image support)
// ---------------------------------------------------------------------------

pub(crate) fn avatar_md3e(c: &Ctx, props: AvatarProps) -> El {
    let side = props.size.max(8.0);
    let has_image = props.resource.is_some() || props.url.as_deref().is_some_and(|u| !u.is_empty());

    if !has_image && !props.rounded {
        let id = c.element_id(&format!("avatar.{}", props.label));
        let initials = monogram_initials(&props.label);
        let mut av = Avatar::new(id, props.label).size(side);
        if !initials.is_empty() {
            av = av.monogram(initials);
        }
        return av.into_any_element();
    }

    let radius = if props.rounded {
        (side * 0.24).max(6.0)
    } else {
        side * 0.5
    };
    let bg = mat_color(ColorRole::PRIMARY_CONTAINER);
    let fg = mat_color(ColorRole::ON_PRIMARY_CONTAINER);
    let initials = monogram_initials(&props.label);

    let image_el: Option<El> = if let Some(res) = props.resource {
        Some(
            div()
                .absolute()
                .inset_0()
                .child(bern_gpui::image(
                    c,
                    res,
                    None,
                    Some(side),
                    Some(side),
                    Some(radius),
                    bern_gpui::Fit::Cover,
                    false,
                    None,
                    None,
                    None,
                    false,
                    None,
                    "avatar.image",
                ))
                .into_any_element(),
        )
    } else {
        props.url.filter(|u| !u.is_empty()).map(|url| {
            div()
                .absolute()
                .inset_0()
                .child(bern_gpui::image_url(
                    c,
                    url,
                    Some(side),
                    Some(side),
                    Some(radius),
                    bern_gpui::Fit::Cover,
                    false,
                    None,
                    None,
                    false,
                    None,
                    "avatar.image",
                ))
                .into_any_element()
        })
    };

    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(px(radius))
        .bg(bg)
        .text_color(fg)
        .text_size(px((side * 0.4).max(10.0)))
        .font_weight(FontWeight::MEDIUM)
        .overflow_hidden()
        .when(image_el.is_none(), |el| {
            if initials.is_empty() {
                el.child(icons::icon("person.fill", (side * 0.55).max(12.0), fg))
            } else {
                el.child(initials)
            }
        })
        .children(image_el)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// TreeView
// ---------------------------------------------------------------------------

pub(crate) fn tree_view_md3e(
    c: &Ctx,
    id: &'static str,
    props: TreeViewProps,
    items: Vec<Value>,
    row: &dyn Fn(&Ctx, Value) -> El,
    action: Option<Act>,
) -> El {
    let store_key = c.key(id);
    let key_of = |item: &Value| bern_gpui::value::at(item.clone(), &[props.key_field]);
    let parent_of = |item: &Value| {
        bern_gpui::value::some(bern_gpui::value::at(item.clone(), &[props.parent_field]))
    };

    let selected_val: Option<Value> = match props.selection {
        Some(f) => {
            let v = c.read(f);
            if matches!(v, Value::Unit) {
                None
            } else {
                Some(v)
            }
        }
        None => extra::tree_selection_get(&store_key),
    };
    let expanded_list: Vec<Value> = match props.expanded {
        Some(f) => bern_gpui::value::as_list(c.read(f)),
        None => extra::tree_expanded_get(&store_key),
    };
    let expanded_keys: HashSet<String> = expanded_list
        .iter()
        .map(bern_gpui::value::key_text)
        .collect();

    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (idx, item) in items.iter().enumerate() {
        by_key.insert(bern_gpui::value::key_text(&key_of(item)), idx);
    }
    let mut children_of: HashMap<String, Vec<usize>> = HashMap::new();
    let mut roots: Vec<usize> = Vec::new();
    for (idx, item) in items.iter().enumerate() {
        match parent_of(item) {
            Some(pid) => {
                let pk = bern_gpui::value::key_text(&pid);
                if by_key.contains_key(&pk) {
                    children_of.entry(pk).or_default().push(idx);
                } else {
                    roots.push(idx);
                }
            }
            None => roots.push(idx),
        }
    }

    struct FlatRow {
        idx: usize,
        key: Value,
        key_text: String,
        depth: usize,
        has_children: bool,
        open: bool,
    }
    #[allow(clippy::too_many_arguments)]
    fn walk(
        idx: usize,
        depth: usize,
        items: &[Value],
        key_field: usize,
        children_of: &HashMap<String, Vec<usize>>,
        expanded_keys: &HashSet<String>,
        visited: &mut HashSet<String>,
        out: &mut Vec<FlatRow>,
    ) {
        let key = bern_gpui::value::at(items[idx].clone(), &[key_field]);
        let kt = bern_gpui::value::key_text(&key);
        if !visited.insert(kt.clone()) {
            return;
        }
        let kids = children_of.get(&kt);
        let has_children = kids.is_some_and(|k| !k.is_empty());
        let open = has_children && expanded_keys.contains(&kt);
        out.push(FlatRow {
            idx,
            key,
            key_text: kt.clone(),
            depth,
            has_children,
            open,
        });
        if open && let Some(kids) = kids {
            for &kid in kids {
                walk(
                    kid,
                    depth + 1,
                    items,
                    key_field,
                    children_of,
                    expanded_keys,
                    visited,
                    out,
                );
            }
        }
    }
    let mut flat = Vec::new();
    let mut visited = HashSet::new();
    for root_idx in roots {
        walk(
            root_idx,
            0,
            &items,
            props.key_field,
            &children_of,
            &expanded_keys,
            &mut visited,
            &mut flat,
        );
    }

    let select_key: Rc<dyn Fn(Value)> = {
        let c = c.clone();
        let store_key = store_key.clone();
        let sel_field = props.selection;
        Rc::new(move |k: Value| {
            if let Some(f) = sel_field {
                c.write(f, k);
            } else {
                extra::tree_selection_set(&store_key, k);
                bern_gpui::host_kit::host::redraw();
            }
        })
    };
    let toggle_expand: Rc<dyn Fn(Value)> = {
        let c = c.clone();
        let store_key = store_key.clone();
        let exp_field = props.expanded;
        Rc::new(move |k: Value| {
            let kt = bern_gpui::value::key_text(&k);
            let mut cur = match exp_field {
                Some(f) => bern_gpui::value::as_list(c.read(f)),
                None => extra::tree_expanded_get(&store_key),
            };
            if let Some(pos) = cur.iter().position(|v| bern_gpui::value::key_text(v) == kt) {
                cur.remove(pos);
            } else {
                cur.push(k);
            }
            if let Some(f) = exp_field {
                c.write(f, Value::List(cur));
            } else {
                extra::tree_expanded_set(&store_key, cur);
                bern_gpui::host_kit::host::redraw();
            }
        })
    };

    let key_lookup: Vec<(String, Value)> = items
        .iter()
        .map(|item| {
            let k = key_of(item);
            (bern_gpui::value::key_text(&k), k)
        })
        .collect();
    let cli_select = {
        let lookup = key_lookup.clone();
        let select_key = Rc::clone(&select_key);
        Rc::new(move |text: &str| {
            let wanted = text.trim();
            if let Some((_, k)) = lookup.iter().find(|(kt, _)| kt == wanted) {
                select_key(k.clone());
                true
            } else {
                false
            }
        })
    };
    let cli_edit = {
        let lookup = key_lookup;
        let toggle_expand = Rc::clone(&toggle_expand);
        Rc::new(move |text: String| {
            let wanted = text.trim();
            if let Some((_, k)) = lookup.iter().find(|(kt, _)| kt == wanted) {
                toggle_expand(k.clone());
            }
        })
    };
    let cli_activate = action.as_ref().map(|act| {
        let act = Rc::clone(act);
        let c = c.clone();
        Rc::new(move |_: &mut App| act(&c)) as Press
    });

    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "tree_view",
        label: props.label,
        value: selected_val.as_ref().map(bern_gpui::value::key_text),
        enabled: c.enabled(),
        actions: Actions {
            activate: cli_activate,
            select: Some(cli_select),
            edit: Some(cli_edit),
            ..Actions::default()
        },
    });

    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let selected_bg = mat_color(ColorRole::SECONDARY_CONTAINER);
    let selected_fg = mat_color(ColorRole::ON_SECONDARY_CONTAINER);
    let hover_bg = on_surface.opacity(state::HOVER);

    let selected_text = selected_val.as_ref().map(bern_gpui::value::key_text);
    let mut rows_els: Vec<El> = Vec::with_capacity(flat.len());
    for entry in flat {
        let is_selected = selected_text.as_deref() == Some(entry.key_text.as_str());
        let row_ctx = c.with_key(entry.key_text.clone());
        let content = row(&row_ctx, items[entry.idx].clone());
        let chevron_color = if is_selected {
            selected_fg
        } else {
            on_surface_variant
        };
        let chevron: El = if entry.has_children {
            let k_toggle = entry.key.clone();
            let toggle = Rc::clone(&toggle_expand);
            div()
                .id(c.element_id(&format!("{id}.toggle.{}", entry.key_text)))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(22.0))
                .rounded_full()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .child(icons::icon(
                    if entry.open {
                        "chevron.down"
                    } else {
                        "chevron.right"
                    },
                    14.0,
                    chevron_color,
                ))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    toggle(k_toggle.clone());
                })
                .into_any_element()
        } else {
            div().flex_none().size(px(22.0)).into_any_element()
        };
        let k_sel = entry.key.clone();
        let select = Rc::clone(&select_key);
        let row_act = action.clone();
        let c_act = c.clone();
        let indent = 8.0 + (entry.depth as f32) * 18.0;
        let row_div = div()
            .id(c.element_id(&format!("{id}.row.{}", entry.key_text)))
            .w_full()
            .min_h(px(36.0))
            .pl(px(indent))
            .pr(px(12.0))
            .py(px(4.0))
            .rounded(shape::RADIUS_MEDIUM)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .cursor_pointer()
            .text_color(if is_selected { selected_fg } else { on_surface })
            .when(is_selected, |el| el.bg(selected_bg))
            .when(!is_selected, |el| el.hover(move |s| s.bg(hover_bg)))
            .child(chevron)
            .child(div().flex_1().min_w(px(0.0)).child(content))
            .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                select(k_sel.clone());
                if event.click_count >= 2
                    && let Some(act) = &row_act
                {
                    act(&c_act);
                }
            });
        rows_els.push(row_div.into_any_element());
    }
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(2.0))
        .children(rows_els)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// SplitPane (M3E expressive drag handle)
// ---------------------------------------------------------------------------

pub(crate) fn split_pane_md3e(
    c: &Ctx,
    key: &'static str,
    props: SplitPaneProps,
    first: El,
    second: El,
) -> El {
    let store_key = c.key(props.id.unwrap_or(key));
    let clamp_ratio = |raw: f64, total: f64| -> f64 {
        let mut r = if raw.is_finite() { raw } else { 0.5 };
        let mut lo = 0.05_f64;
        let mut hi = 0.95_f64;
        let min_a = f64::from(props.min_first.max(0.0));
        let min_b = f64::from(props.min_second.max(0.0));
        if total > min_a + min_b && total > 0.0 {
            lo = (min_a / total).clamp(0.05, 0.90);
            hi = (1.0 - min_b / total).clamp(0.05, 0.95).max(lo);
        }
        r = r.clamp(lo, hi);
        r
    };
    let current = match props.ratio {
        Some(f) => clamp_ratio(bern_gpui::value::as_f64(&c.read(f)), 0.0),
        None => clamp_ratio(extra::split_ratio_get(&store_key), 0.0),
    };
    let write_ratio: Rc<dyn Fn(f64)> = {
        let c = c.clone();
        let store_key = store_key.clone();
        let field = props.ratio;
        Rc::new(move |next: f64| {
            if let Some(f) = field {
                c.write(f, Value::Float(next));
            } else {
                extra::split_ratio_set(&store_key, next);
                bern_gpui::host_kit::host::redraw();
            }
        })
    };
    if let Some(id) = props.id {
        let write_cli = Rc::clone(&write_ratio);
        c.list(Control {
            target: c.target(id),
            window: c.win().id.clone(),
            role: "split_pane",
            label: id.to_string(),
            value: Some(format!("{current:.4}")),
            enabled: c.enabled(),
            actions: Actions {
                set_number: Some(Rc::new(move |v| {
                    if v.is_finite() {
                        write_cli(v.clamp(0.05, 0.95));
                    }
                })),
                ..Actions::default()
            },
        });
    }

    let key_measure = store_key.clone();
    let key_down = store_key.clone();
    let key_move = store_key.clone();
    let key_up = store_key.clone();
    let key_up_out = store_key.clone();
    let write_move = Rc::clone(&write_ratio);
    let vertical = props.vertical;
    let min_first = props.min_first;
    let min_second = props.min_second;
    let is_dragging = extra::split_is_dragging(&store_key);

    let ratio_at = move |pos: gpui::Point<Pixels>, b: Bounds<Pixels>| -> f64 {
        let total = if vertical {
            f64::from(b.size.height)
        } else {
            f64::from(b.size.width)
        };
        if total <= 1.0 {
            return current;
        }
        let usable = (total - 10.0).max(1.0);
        let offset = (if vertical {
            f64::from(pos.y - b.origin.y)
        } else {
            f64::from(pos.x - b.origin.x)
        }) - 5.0;
        let min_a = f64::from(min_first.max(0.0));
        let min_b = f64::from(min_second.max(0.0));
        let (lo, hi) = if usable > min_a + min_b {
            let lo = (min_a / usable).clamp(0.05, 0.90);
            let hi = (1.0 - min_b / usable).clamp(0.05, 0.95).max(lo);
            (lo, hi)
        } else {
            (0.05, 0.95)
        };
        (offset / usable).clamp(lo, hi)
    };

    let pill_color = if is_dragging {
        mat_color(ColorRole::PRIMARY)
    } else {
        mat_color(ColorRole::OUTLINE)
    };
    let hover_bg = mat_color(ColorRole::PRIMARY).opacity(state::HOVER);

    let pill = if vertical {
        div().w(px(36.0)).h(px(4.0)).rounded_full().bg(pill_color)
    } else {
        div().w(px(4.0)).h(px(36.0)).rounded_full().bg(pill_color)
    };

    let handle = div()
        .id(c.element_id(&format!("{key}.handle")))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .when(vertical, |el| el.w_full().h(px(10.0)).cursor_row_resize())
        .when(!vertical, |el| el.h_full().w(px(10.0)).cursor_col_resize())
        .hover(move |s| s.bg(hover_bg))
        .child(pill)
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            cx.stop_propagation();
            extra::split_set_dragging(&key_down, true);
        });

    let ratio_a = (current as f32).clamp(0.05, 0.95);
    let ratio_b = 1.0 - ratio_a;

    let mut pane_a = div()
        .flex()
        .flex_col()
        .flex_basis(px(0.0))
        .flex_shrink(1.0)
        .overflow_hidden()
        .when(vertical, |el| {
            el.w_full()
                .min_w(px(0.0))
                .min_h(px(props.min_first.max(0.0)))
        })
        .when(!vertical, |el| {
            el.h_full()
                .min_h(px(0.0))
                .min_w(px(props.min_first.max(0.0)))
        })
        .child(first);
    pane_a.style().flex_grow = Some(ratio_a);

    let mut pane_b = div()
        .flex()
        .flex_col()
        .flex_basis(px(0.0))
        .flex_shrink(1.0)
        .overflow_hidden()
        .when(vertical, |el| {
            el.w_full()
                .min_w(px(0.0))
                .min_h(px(props.min_second.max(0.0)))
        })
        .when(!vertical, |el| {
            el.h_full()
                .min_h(px(0.0))
                .min_w(px(props.min_second.max(0.0)))
        })
        .child(second);
    pane_b.style().flex_grow = Some(ratio_b);

    let element = div()
        .id(c.element_id(key))
        .relative()
        .flex()
        .when(vertical, |el| el.flex_col())
        .when(!vertical, |el| el.flex_row())
        .size_full()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .child(
            canvas(
                move |b, _, _| {
                    extra::split_record_bounds(key_measure.clone(), b);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .child(pane_a)
        .child(handle)
        .child(pane_b)
        .on_mouse_move(move |event: &MouseMoveEvent, _, _| {
            if !extra::split_is_dragging(&key_move) {
                return;
            }
            if event.pressed_button != Some(MouseButton::Left) {
                extra::split_set_dragging(&key_move, false);
                return;
            }
            if let Some(b) = extra::split_bounds(&key_move) {
                write_move(ratio_at(event.position, b));
            }
        })
        .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, _| {
            extra::split_set_dragging(&key_up, false);
        })
        .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, _, _| {
            extra::split_set_dragging(&key_up_out, false);
        });
    c.grow().apply(element).into_any_element()
}

// ---------------------------------------------------------------------------
// Reorderable
// ---------------------------------------------------------------------------

pub(crate) fn reorderable_md3e(
    c: &Ctx,
    id: &'static str,
    props: ReorderableProps,
    items: Vec<Value>,
    row: &dyn Fn(&Ctx, Value) -> Vec<El>,
    on_move: Option<Act>,
) -> El {
    let list_key = c.key(id);
    let count = items.len();
    let commit_move: Rc<dyn Fn(usize, usize)> = {
        let c = c.clone();
        let from = props.from;
        let to = props.to;
        let on_move = on_move.clone();
        Rc::new(move |src: usize, dst: usize| {
            if src >= count || dst >= count || src == dst {
                return;
            }
            c.write(from, Value::Int(src as i64));
            c.write(to, Value::Int(dst as i64));
            if let Some(act) = &on_move {
                act(&c);
            }
        })
    };
    let cli_edit = {
        let commit = Rc::clone(&commit_move);
        Rc::new(move |text: String| {
            let trimmed = text.trim();
            let parts: Vec<&str> = trimmed
                .split([':', ',', '-', '>'])
                .filter(|s| !s.is_empty())
                .collect();
            if parts.len() == 2
                && let (Ok(src), Ok(dst)) = (parts[0].trim().parse(), parts[1].trim().parse())
            {
                commit(src, dst);
            }
        })
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "reorderable",
        label: props.label,
        value: Some(count.to_string()),
        enabled: c.enabled(),
        actions: Actions {
            edit: Some(cli_edit),
            ..Actions::default()
        },
    });

    let active_drag = extra::reorder_active_drag(&list_key);
    let card_bg = mat_color(ColorRole::SURFACE_CONTAINER_LOW);
    let target_bg = mat_color(ColorRole::PRIMARY_CONTAINER);
    let primary = mat_color(ColorRole::PRIMARY);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let hover_bg = on_surface.opacity(state::HOVER);

    let mut rows_els: Vec<El> = Vec::with_capacity(count);
    for (idx, item) in items.into_iter().enumerate() {
        let kt =
            bern_gpui::value::key_text(&bern_gpui::value::at(item.clone(), &[props.key_field]));
        let row_ctx = c.with_key(kt.clone());
        let content = row(&row_ctx, item);
        let actions = props.move_buttons.then(|| {
            let can_up = idx > 0;
            let can_down = idx + 1 < count;
            let commit_up = Rc::clone(&commit_move);
            let commit_down = Rc::clone(&commit_move);
            let up_btn = div()
                .id(c.element_id(&format!("{id}.up.{kt}")))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(28.0))
                .rounded_full()
                .child(icons::icon("chevron.up", 14.0, on_surface_variant))
                .when(can_up, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            commit_up(idx, idx - 1);
                        })
                })
                .when(!can_up, |el| el.opacity(state::DISABLED_CONTENT));
            let down_btn = div()
                .id(c.element_id(&format!("{id}.down.{kt}")))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(28.0))
                .rounded_full()
                .child(icons::icon("chevron.down", 14.0, on_surface_variant))
                .when(can_down, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            commit_down(idx, idx + 1);
                        })
                })
                .when(!can_down, |el| el.opacity(state::DISABLED_CONTENT));
            div()
                .flex()
                .flex_row()
                .gap(px(2.0))
                .child(up_btn)
                .child(down_btn)
        });
        let is_source = active_drag.is_some_and(|(from, _)| from == idx);
        let is_target = active_drag.is_some_and(|(from, over)| from != over && over == idx);
        let drag_down_key = list_key.clone();
        let drag_move_key = list_key.clone();
        let drag_up_key = list_key.clone();
        let commit_drop = Rc::clone(&commit_move);

        rows_els.push(
            div()
                .id(c.element_id(&format!("{id}.row.{kt}")))
                .w_full()
                .min_h(px(44.0))
                .px(px(12.0))
                .py(px(6.0))
                .rounded(shape::RADIUS_MEDIUM)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .bg(if is_target { target_bg } else { card_bg })
                .border_1()
                .border_color(if is_target {
                    primary
                } else {
                    outline_variant.opacity(0.6)
                })
                .when(is_source, |el| el.opacity(0.65).shadow(elevation::level2()))
                .cursor_grab()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    extra::reorder_start_drag(drag_down_key.clone(), idx);
                })
                .on_mouse_move(move |event: &MouseMoveEvent, _, _| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    extra::reorder_update_over(&drag_move_key, idx);
                })
                .on_mouse_up(MouseButton::Left, move |_, _, _| {
                    if let Some((from, to)) = extra::reorder_finish_drag(&drag_up_key) {
                        if from != to {
                            commit_drop(from, to);
                        } else {
                            bern_gpui::host_kit::host::redraw();
                        }
                    }
                })
                .child(icons::icon(
                    "chevron.up.chevron.down",
                    16.0,
                    on_surface_variant,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .flex_1()
                        .min_w(px(0.0))
                        .text_color(on_surface)
                        .children(content),
                )
                .when_some(actions, |el, actions| el.child(actions))
                .into_any_element(),
        );
    }
    let cancel_key = list_key.clone();
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(6.0))
        .on_mouse_up_out(MouseButton::Left, move |_, _, _| {
            extra::reorder_cancel_drag(&cancel_key);
        })
        .children(rows_els)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// BottomSheet (M3E top-28dp sheet + drag pill + scrim + Esc)
// ---------------------------------------------------------------------------

pub(crate) fn bottom_sheet_md3e(
    c: &Ctx,
    props: BottomSheetProps,
    children: Vec<El>,
    dismiss: Option<Act>,
) -> El {
    let window_width = c.win().width.get();
    let window_height = c.win().height.get();
    let top = c.win().title_bar.get();
    let inset = c.win().inset.get();
    let max_h = match props.detents {
        "medium" => (window_height * 0.55).max(200.0),
        _ => (window_height * 0.88).max(260.0),
    };
    let width = 640.0_f32.min(window_width.max(260.0));

    if let Some(on_dismiss) = &dismiss {
        let c_esc = c.clone();
        let on_dismiss = Rc::clone(on_dismiss);
        let esc_press: Press = Rc::new(move |_| on_dismiss(&c_esc));
        bern_gpui::host_kit::controls::register_shortcut(c, Some("escape"), &esc_press);
    }

    let sheet_bg = mat_color(ColorRole::SURFACE_CONTAINER_LOW);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let handle_color = mat_color(ColorRole::ON_SURFACE_VARIANT).opacity(0.4);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let scrim_bg = mat_color(ColorRole::SCRIM).opacity(0.32);

    let sheet = div()
        .id("bern-bottom-sheet")
        .occlude()
        .w(px(width))
        .max_h(px(max_h))
        .rounded_t(px(28.0))
        .bg(sheet_bg)
        .border_t_1()
        .border_l_1()
        .border_r_1()
        .border_color(outline_variant.opacity(0.7))
        .shadow(elevation::level4())
        .text_color(on_surface)
        .flex()
        .flex_col()
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .when(props.drag_indicator, |el| {
            el.child(
                div()
                    .w_full()
                    .py(px(14.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().w(px(32.0)).h(px(4.0)).rounded_full().bg(handle_color)),
            )
        })
        .child(
            div()
                .id("bern-bottom-sheet-body")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .px(px(24.0))
                .pb(px(24.0))
                .when(!props.drag_indicator, |el| el.pt(px(24.0)))
                .gap(px(12.0))
                .overflow_y_scroll()
                .children(children),
        );

    let c_dismiss = c.clone();
    let mut scrim = div()
        .id("bern-bottom-sheet-scrim")
        .occlude()
        .w(px(window_width))
        .h(px(window_height + top))
        .pt(px(top))
        .flex()
        .items_end()
        .justify_center()
        .bg(scrim_bg)
        .child(sheet);
    if let Some(on_dismiss) = dismiss {
        scrim = scrim.on_mouse_down(MouseButton::Left, move |_, _, _| on_dismiss(&c_dismiss));
    }
    deferred(
        anchored()
            .position_mode(AnchoredPositionMode::Window)
            .position(point(px(inset), px(inset)))
            .child(scrim),
    )
    .with_priority(3)
    .into_any_element()
}

// ---------------------------------------------------------------------------
// Refreshable (M3E LoadingIndicator pill)
// ---------------------------------------------------------------------------

pub(crate) fn refreshable_md3e(
    c: &Ctx,
    id: &'static str,
    refreshing: bool,
    child: El,
    on_refresh: Option<Act>,
) -> El {
    let cli_activate = on_refresh.map(|act| {
        let c = c.clone();
        Rc::new(move |_: &mut App| act(&c)) as Press
    });
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "refreshable",
        label: id.to_string(),
        value: Some(if refreshing { "true" } else { "false" }.to_string()),
        enabled: c.enabled(),
        actions: Actions {
            activate: cli_activate,
            ..Actions::default()
        },
    });

    let pill_bg = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    div()
        .flex()
        .flex_col()
        .size_full()
        .min_h(px(0.0))
        .when(refreshing, |el| {
            el.child(
                div()
                    .w_full()
                    .py(px(10.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(40.0))
                            .rounded_full()
                            .bg(pill_bg)
                            .shadow(elevation::level2())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                LoadingIndicator::new(
                                    c.element_id(&format!("{id}.spinner")),
                                    "Refreshing",
                                )
                                .size(28.0),
                            ),
                    ),
            )
        })
        .child(div().flex_1().min_h(px(0.0)).child(child))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_tone_maps_to_expected_material_badge_color() {
        assert_eq!(badge_color_for_tone(BadgeTone::Error), BadgeColor::Error);
        assert_eq!(
            badge_color_for_tone(BadgeTone::Warning),
            BadgeColor::Warning
        );
        assert_eq!(
            badge_color_for_tone(BadgeTone::Success),
            BadgeColor::Success
        );
        assert_eq!(badge_color_for_tone(BadgeTone::Accent), BadgeColor::Primary);
        assert_eq!(
            badge_color_for_tone(BadgeTone::Neutral),
            BadgeColor::Secondary
        );
    }

    #[test]
    fn date_and_time_bridge_roundtrips_cleanly() {
        let d = ymd_to_jiff_date((2026, 2, 28)).expect("valid date");
        assert_eq!(jiff_date_to_ymd(d), (2026, 2, 28));
        // Non-leap Feb 31 clamps cleanly to Feb 28.
        let clamped = ymd_to_jiff_date((2026, 2, 31)).expect("clamped date");
        assert_eq!(jiff_date_to_ymd(clamped), (2026, 2, 28));

        let t = minutes_to_jiff_time(9.0 * 60.0 + 45.0);
        assert_eq!(jiff_time_to_minutes(t), 585.0);
        let clamped_t = minutes_to_jiff_time(2000.0);
        assert_eq!(jiff_time_to_minutes(clamped_t), 1439.0);
        let neg_t = minutes_to_jiff_time(-50.0);
        assert_eq!(jiff_time_to_minutes(neg_t), 0.0);
    }
}
