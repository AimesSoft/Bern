//! Material 3 Expressive visual behavior controls: `slider`, `toast`,
//! `color_picker`, and `shortcut_input`.
//!
//! Non-visual behaviors (`timer`, `watch`, `shortcut`, `focus_on_appear`,
//! `focus_region`, `window_drag_area`, `pinch`, `screen_brightness`) remain
//! untouched in `crate::behaviors`.

use crate::El;
use crate::behaviors::{ColorPickerProps, ShortcutInputProps, SliderProps};
use crate::ctx::{Ctx, Model};
use crate::md3e::icons as md3_icons;
use crate::protocol::Value;
use crate::session::{Actions, Control};
use crate::units::px;
use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Bounds, DispatchPhase, ElementId, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, StatefulInteractiveElement, Styled, Subscription, Task,
    Window, canvas, div,
};
use gpui_base::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{
    MaterialSlider, SliderAppearance, SliderColor, SliderSize, Snackbar,
};
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::shape::{RADIUS_MEDIUM, RADIUS_SMALL};
use gpui_kit_material::tokens::typography::{TypeRole, rem};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

// MARK: - Slider

#[derive(Default)]
struct SliderHooks {
    preview: Option<Rc<dyn Fn(f64)>>,
    commit: Option<Rc<dyn Fn(f64)>>,
}

struct Md3SliderHolder {
    state: Entity<SliderState>,
    hooks: Rc<RefCell<SliderHooks>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    dragging: Rc<Cell<bool>>,
    _sub: Subscription,
}

#[derive(IntoElement)]
struct Md3SliderElement {
    key: ElementId,
    label: String,
    props: SliderProps,
    value: f64,
    enabled: bool,
    preview: Rc<dyn Fn(f64)>,
    commit: Rc<dyn Fn(f64)>,
    hover: Option<Rc<dyn Fn(Option<f64>)>>,
}

/// Resolve Bern's optional `step` to `gpui-base`'s `SliderState` step value.
/// `gpui-base` defaults `SliderState::new()` to `step = 1.0`, which snaps
/// normalized `[0.0, 1.0]` continuous tracks to endpoints; passing `0.0`
/// selects continuous mode while keeping keyboard/a11y stepping at 1% of range.
fn resolved_slider_step(step: Option<f64>) -> f32 {
    step.filter(|s| s.is_finite() && *s > 0.0)
        .map(|s| s as f32)
        .unwrap_or(0.0)
}

impl RenderOnce for Md3SliderElement {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let min = self.props.min as f32;
        let max = if self.props.max > self.props.min {
            self.props.max as f32
        } else {
            min + 1.0
        };
        let step = resolved_slider_step(self.props.step);
        let initial_val = (self.value as f32).clamp(min, max);

        let holder =
            window.use_keyed_state(self.key.clone(), cx, |window, cx| {
                let hooks = Rc::new(RefCell::new(SliderHooks::default()));
                let dragging = Rc::new(Cell::new(false));
                let state = cx.new(|_| {
                    SliderState::new()
                        .min(min)
                        .max(max)
                        .step(step)
                        .default_value(initial_val)
                });
                let hooks_sub = Rc::clone(&hooks);
                let dragging_sub = Rc::clone(&dragging);
                let sub =
                    cx.subscribe_in(&state, window, move |_, _, event: &SliderEvent, _, _| {
                        match event {
                            SliderEvent::Change(SliderValue::Single(v)) => {
                                dragging_sub.set(true);
                                if let Some(preview) = hooks_sub.borrow().preview.clone() {
                                    preview(f64::from(*v));
                                }
                            }
                            SliderEvent::Release(SliderValue::Single(v)) => {
                                dragging_sub.set(false);
                                if let Some(commit) = hooks_sub.borrow().commit.clone() {
                                    commit(f64::from(*v));
                                }
                            }
                            _ => {}
                        }
                    });
                Md3SliderHolder {
                    state,
                    hooks,
                    bounds: Rc::new(Cell::new(Bounds::default())),
                    dragging,
                    _sub: sub,
                }
            });

        let (state, bounds, dragging) = {
            let h = holder.read(cx);
            *h.hooks.borrow_mut() = SliderHooks {
                preview: Some(self.preview),
                commit: Some(self.commit),
            };
            (
                h.state.clone(),
                Rc::clone(&h.bounds),
                Rc::clone(&h.dragging),
            )
        };

        // Keep SliderState bounds & value synchronized with Bern state/drafts.
        let (cur_min, cur_max, cur_val) = {
            let s = state.read(cx);
            (s.min_value(), s.max_value(), s.value().start())
        };
        if (cur_min - min).abs() > 1e-4 || (cur_max - max).abs() > 1e-4 {
            state.update(cx, |s, cx| {
                if min >= cur_max {
                    s.set_max(max, window, cx);
                    s.set_min(min, window, cx);
                } else {
                    s.set_min(min, window, cx);
                    s.set_max(max, window, cx);
                }
            });
        }
        if (state.read(cx).step_value() - step).abs() > 1e-4 {
            state.update(cx, |s, cx| s.set_step(step, window, cx));
        }
        let eps = ((max - min).abs() * 1e-4).max(1e-4);
        if !dragging.get() && (cur_val - initial_val).abs() > eps {
            state.update(cx, |s, cx| s.set_value(initial_val, window, cx));
        }

        let slider_color = match self.props.tint {
            Some("status.error") | Some("status.error.surface") => SliderColor::Error,
            Some("secondary") => SliderColor::Secondary,
            Some("tertiary") => SliderColor::Tertiary,
            _ => SliderColor::Primary,
        };
        let discrete = self.props.step.is_some_and(|st| {
            let count = (self.props.max - self.props.min) / st;
            st > 0.0 && count.is_finite() && (2.0..=16.0).contains(&count)
        });

        let mut slider = MaterialSlider::new(&state, self.label)
            .id(self.key.clone())
            .appearance(SliderAppearance::Expressive)
            .size(SliderSize::XSmall)
            .color(slider_color)
            .stops(discrete)
            .value_indicator(false)
            .disabled(!self.enabled);
        if self.props.vertical {
            slider = slider.vertical();
        }

        let measured = Rc::clone(&bounds);
        let vertical = self.props.vertical;
        // GPUI's drag system can swallow element-level `on_mouse_up` /
        // `on_mouse_up_out` on drag completion or outside-window release; while
        // a drag is active, mirror the release into `SliderState::handle_release`
        // (which is idempotent) so `dragging` never locks up and controlled
        // non-continuous sliders always commit on release.
        let release_guard = (self.enabled && dragging.get()).then(|| {
            let state_up = state.clone();
            let dragging_up = Rc::clone(&dragging);
            let state_move = state.clone();
            let dragging_move = Rc::clone(&dragging);
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let state_up = state_up.clone();
                    let dragging_up = Rc::clone(&dragging_up);
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture
                            && event.button == MouseButton::Left
                            && dragging_up.get()
                        {
                            state_up.update(cx, |s, cx| s.handle_release(cx));
                        }
                    });
                    let state_move = state_move.clone();
                    let dragging_move = Rc::clone(&dragging_move);
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture
                            && !event.dragging()
                            && dragging_move.get()
                        {
                            state_move.update(cx, |s, cx| s.handle_release(cx));
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });
        let mut wrap = div()
            .id(ElementId::Name(format!("{:?}.hover_wrap", self.key).into()))
            .relative()
            .flex_1()
            .flex()
            .when(self.enabled, |el| {
                el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .when(vertical, |el| el.justify_center().h_full().min_h(px(96.0)))
            .when(!vertical, |el| el.items_center().min_w(px(0.0)))
            .child(
                canvas(move |b, _, _| measured.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(release_guard)
            .child(
                div()
                    .when(vertical, |d| d.h_full())
                    .when(!vertical, |d| d.w_full())
                    .child(slider),
            );

        if let Some(hover) = self.hover {
            let moving = Rc::clone(&hover);
            let left = hover;
            let measured = Rc::clone(&bounds);
            wrap = wrap
                .on_mouse_move(move |event: &MouseMoveEvent, _, _| {
                    let b = measured.get();
                    let fraction = if vertical {
                        let h = f64::from(b.size.height).max(1.0);
                        1.0 - f64::from(event.position.y - b.origin.y) / h
                    } else {
                        let w = f64::from(b.size.width).max(1.0);
                        f64::from(event.position.x - b.origin.x) / w
                    };
                    moving(Some(fraction.clamp(0.0, 1.0)));
                })
                .on_hover(move |inside, _, _| {
                    if !*inside {
                        left(None);
                    }
                });
        }
        wrap
    }
}

pub(crate) fn slider(
    c: &Ctx,
    id: &'static str,
    label: String,
    model: Model,
    props: SliderProps,
) -> El {
    let enabled = c.enabled();
    let value = crate::value::as_f64(&model.value(c));
    let int = match &model {
        Model::Field(field, _) => matches!(c.read(*field), Value::Int(_)),
        Model::Controlled(Value::Int(_), _) => true,
        _ => false,
    };
    let set: Rc<dyn Fn(f64)> = {
        let c = c.clone();
        let model = model.clone();
        Rc::new(move |value| {
            let val = if int {
                Value::Int(value.round() as i64)
            } else {
                Value::Float(value)
            };
            model.set(&c, val);
        })
    };
    let preview: Rc<dyn Fn(f64)> = match &model {
        Model::Field(field, _) => {
            let c = c.clone();
            let field = *field;
            let commit_while = props.continuous;
            let set = Rc::clone(&set);
            Rc::new(move |value| {
                if commit_while {
                    set(value);
                } else {
                    let val = if int {
                        Value::Int(value.round() as i64)
                    } else {
                        Value::Float(value)
                    };
                    c.write(field, val);
                }
            })
        }
        Model::Controlled(..) if props.continuous => Rc::clone(&set),
        Model::Controlled(..) => Rc::new(|_| {}),
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "slider",
        label: label.clone(),
        value: Some(crate::value::number(value)),
        enabled,
        actions: Actions {
            set_number: Some(Rc::clone(&set)),
            edit: Some({
                let set = Rc::clone(&set);
                Rc::new(move |text: String| {
                    if let Ok(value) = text.trim().parse::<f64>() {
                        set(value);
                    }
                })
            }),
            ..Actions::default()
        },
    });

    let hover = props.hover.map(|field| {
        let c = c.clone();
        Rc::new(move |fraction: Option<f64>| {
            let value = match fraction {
                Some(fraction) => Value::some(Value::Float(fraction)),
                None => Value::none(),
            };
            if c.read(field) != value {
                c.write(field, value);
            }
        }) as Rc<dyn Fn(Option<f64>)>
    });

    let icon_color = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let track = Md3SliderElement {
        key: c.element_id(id),
        label: label.clone(),
        props,
        value,
        enabled,
        preview,
        commit: set,
        hover,
    };

    let label_scale = TypeRole::BodyMedium.scale();
    if props.vertical {
        let col = c
            .grow()
            .apply(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(rem(8.0))
                    .h_full(),
            )
            .children((!props.label_hidden).then(|| {
                div()
                    .text_size(TypeRole::LabelMedium.scale().font_size)
                    .text_color(mat_color(ColorRole::ON_SURFACE))
                    .child(label)
            }))
            .children(
                props
                    .max_icon
                    .map(|icon| md3_icons::render_icon(icon, 18.0, icon_color)),
            )
            .child(track)
            .children(
                props
                    .min_icon
                    .map(|icon| md3_icons::render_icon(icon, 18.0, icon_color)),
            );
        return col.into_any_element();
    }

    let row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(8.0))
        .w_full()
        .children(
            props
                .min_icon
                .map(|icon| md3_icons::render_icon(icon, 18.0, icon_color)),
        )
        .child(track)
        .children(
            props
                .max_icon
                .map(|icon| md3_icons::render_icon(icon, 18.0, icon_color)),
        );

    let element = if props.label_hidden {
        row
    } else {
        div()
            .flex()
            .flex_col()
            .gap(rem(6.0))
            .w_full()
            .child(
                div()
                    .text_size(label_scale.font_size)
                    .line_height(label_scale.line_height)
                    .text_color(mat_color(ColorRole::ON_SURFACE))
                    .child(label),
            )
            .child(row)
    };
    c.grow().apply(element.min_w(px(0.0))).into_any_element()
}

// MARK: - Toast (Snackbar)

struct ShownToast {
    key: String,
    since: std::time::Instant,
    dismissed: bool,
    hide: Option<Task<()>>,
}

#[derive(IntoElement)]
struct Md3Toast {
    key: ElementId,
    shown_key: String,
    content: String,
    duration: Duration,
}

impl RenderOnce for Md3Toast {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.key.clone(), cx, |_, _| ShownToast {
            key: String::new(),
            since: std::time::Instant::now(),
            dismissed: false,
            hide: None,
        });
        let duration = self.duration;
        if state.read(cx).key != self.shown_key {
            let hide = cx.spawn(async move |cx| {
                cx.background_executor().timer(duration).await;
                cx.update(|_| crate::host::redraw());
            });
            state.update(cx, |shown, _| {
                shown.key = self.shown_key.clone();
                shown.since = std::time::Instant::now();
                shown.dismissed = false;
                shown.hide = Some(hide);
            });
        }
        let open = {
            let s = state.read(cx);
            !s.dismissed && s.since.elapsed() < duration
        };
        let dismiss_state = state.clone();
        let viewport = window.viewport_size();
        let snackbar = Snackbar::new(self.key, self.content)
            .open(open)
            .on_dismiss(move |_, cx| {
                dismiss_state.update(cx, |shown, _| shown.dismissed = true);
                crate::host::redraw();
            });
        div().absolute().child(
            gpui::deferred(
                gpui::anchored()
                    .anchor(gpui::Anchor::BottomCenter)
                    .position(gpui::point(
                        viewport.width / 2.0,
                        viewport.height - px(24.0),
                    ))
                    .child(snackbar),
            )
            .with_priority(3),
        )
    }
}

pub(crate) fn toast(
    c: &Ctx,
    content: String,
    _icon: Option<&'static str>,
    key: Option<String>,
    duration: Option<f64>,
) -> El {
    Md3Toast {
        key: ElementId::Name(format!("{}.toast", c.key("toast")).into()),
        shown_key: key.unwrap_or_else(|| content.clone()),
        content,
        duration: Duration::from_secs_f64(duration.unwrap_or(3.0).max(0.1)),
    }
    .into_any_element()
}

// MARK: - ColorPicker

pub(crate) fn color_picker(
    c: &Ctx,
    id: &'static str,
    label: String,
    model: Model,
    props: ColorPickerProps,
) -> El {
    let enabled = c.enabled();
    let current = match model.value(c) {
        Value::Int(n) => n.clamp(0, 0xff_ffff) as u32,
        other => (crate::value::as_f64(&other).round() as i64).clamp(0, 0xff_ffff) as u32,
    };
    let int = match &model {
        Model::Field(field, _) => matches!(c.read(*field), Value::Int(_)),
        Model::Controlled(Value::Int(_), _) => true,
        _ => false,
    };
    let set_rgb: Rc<dyn Fn(u32)> = {
        let c = c.clone();
        let model = model.clone();
        Rc::new(move |rgb: u32| {
            let rgb = rgb & 0xff_ffff;
            let value = if int {
                Value::Int(i64::from(rgb))
            } else {
                Value::Float(f64::from(rgb))
            };
            model.set(&c, value);
        })
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "color_picker",
        label: label.clone(),
        value: Some(current.to_string()),
        enabled,
        actions: Actions {
            set_number: Some({
                let set_rgb = Rc::clone(&set_rgb);
                Rc::new(move |number: f64| {
                    if number.is_finite() {
                        set_rgb((number.round() as i64).clamp(0, 0xff_ffff) as u32);
                    }
                })
            }),
            edit: Some({
                let set_rgb = Rc::clone(&set_rgb);
                Rc::new(move |text: String| {
                    let trimmed = text.trim();
                    let parsed = if let Some(hex) = trimmed.strip_prefix('#') {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        trimmed
                            .parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                            .map(|v| (v.round() as i64).clamp(0, 0xff_ffff) as u32)
                    };
                    if let Some(rgb) = parsed {
                        set_rgb(rgb);
                    }
                })
            }),
            ..Actions::default()
        },
    });

    let target = c.key(id);
    let open = crate::overlay::is_open(&target);
    let swatch_w = props.width.unwrap_or(44.0);
    let swatch_h = props.height.unwrap_or(28.0);
    let swatch_corner = props.corner.unwrap_or(swatch_h / 2.0);
    let swatch = div()
        .id(c.element_id(id))
        .w(px(swatch_w))
        .h(px(swatch_h))
        .rounded(px(swatch_corner))
        .bg(gpui::rgb(current))
        .border(px(1.5))
        .border_color(if open {
            mat_color(ColorRole::PRIMARY)
        } else {
            mat_color(ColorRole::OUTLINE)
        })
        .when(!enabled, |el| el.opacity(0.38))
        .when(enabled, |el| {
            let toggle = target.clone();
            el.cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    crate::overlay::set_open(&toggle, !crate::overlay::is_open(&toggle));
                })
        });

    let button_wrap = div()
        .relative()
        .flex_none()
        .child(swatch)
        .child(crate::overlay::opener_place(&target))
        .when(open, |element| {
            let swatches: [u32; 8] = [
                0xFFFFFF, 0xFFE066, 0xFF6B8B, 0x7ED6DF, 0xA3CB38, 0xD980FA, 0xFFA502, 0x70A1FF,
            ];
            let r = f64::from((current >> 16) & 0xff);
            let g = f64::from((current >> 8) & 0xff);
            let b = f64::from(current & 0xff);
            let channel = |name: &'static str, val: f64, shift: u32| {
                let set_rgb = Rc::clone(&set_rgb);
                let update: Rc<dyn Fn(f64)> = Rc::new(move |next: f64| {
                    let byte = (next.round() as i64).clamp(0, 255) as u32;
                    let mask = !(0xffu32 << shift);
                    set_rgb((current & mask) | (byte << shift));
                });
                let slider_el = Md3SliderElement {
                    key: ElementId::Name(format!("{target}.{name}").into()),
                    label: name.to_string(),
                    props: SliderProps {
                        tint: None,
                        min: 0.0,
                        max: 255.0,
                        step: Some(1.0),
                        continuous: true,
                        label_hidden: true,
                        min_icon: None,
                        max_icon: None,
                        hover: None,
                        vertical: false,
                    },
                    value: val,
                    enabled,
                    preview: Rc::clone(&update),
                    commit: update,
                    hover: None,
                };
                let caption = TypeRole::LabelMedium.scale();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(8.0))
                    .child(
                        div()
                            .w(px(40.0))
                            .text_size(caption.font_size)
                            .line_height(caption.line_height)
                            .font_weight(FontWeight(f32::from(caption.font_weight)))
                            .text_color(mat_color(ColorRole::ON_SURFACE_VARIANT))
                            .child(format!("{name} {}", val.round() as u32)),
                    )
                    .child(slider_el)
            };
            let body = div()
                .flex()
                .flex_col()
                .gap(rem(10.0))
                .w(px(264.0))
                .p(rem(14.0))
                .rounded(RADIUS_MEDIUM)
                .bg(mat_color(ColorRole::SURFACE_CONTAINER_HIGH))
                .child(div().flex().flex_row().gap(rem(6.0)).children(
                    swatches.into_iter().enumerate().map(|(index, swatch_rgb)| {
                        let set_rgb = Rc::clone(&set_rgb);
                        let selected = swatch_rgb == current;
                        div()
                            .id(ElementId::Name(format!("{target}.swatch.{index}").into()))
                            .size(px(24.0))
                            .rounded_full()
                            .bg(gpui::rgb(swatch_rgb))
                            .border(px(if selected { 2.0 } else { 1.0 }))
                            .border_color(if selected {
                                mat_color(ColorRole::PRIMARY)
                            } else {
                                mat_color(ColorRole::OUTLINE_VARIANT)
                            })
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                set_rgb(swatch_rgb);
                            })
                    }),
                ))
                .child(channel("R", r, 16))
                .child(channel("G", g, 8))
                .child(channel("B", b, 0));
            element.child(crate::overlay::panel(c, &target, body))
        });

    if props.label_hidden {
        return button_wrap.into_any_element();
    }
    let scale = TypeRole::BodyMedium.scale();
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(rem(12.0))
        .w_full()
        .child(
            div()
                .text_size(scale.font_size)
                .line_height(scale.line_height)
                .text_color(mat_color(ColorRole::ON_SURFACE))
                .child(label),
        )
        .child(button_wrap)
        .into_any_element()
}

// MARK: - ShortcutInput

#[derive(IntoElement)]
struct Md3Recorder {
    key: ElementId,
    current: String,
    props: ShortcutInputProps,
    choose: Rc<dyn Fn(String)>,
}

impl RenderOnce for Md3Recorder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus: Entity<FocusHandle> =
            window.use_keyed_state(self.key.clone(), cx, |_, cx| cx.focus_handle());
        let focus = focus.read(cx).clone();
        let recording = focus.is_focused(window);
        let shown = if recording {
            self.props.prompt.clone()
        } else if self.current.is_empty() {
            self.props.empty.clone()
        } else {
            self.current.clone()
        };
        let label_scale = TypeRole::LabelLarge.scale();
        let bg = if recording {
            mat_color(ColorRole::PRIMARY_CONTAINER)
        } else {
            mat_color(ColorRole::SURFACE_CONTAINER_HIGH)
        };
        let fg = if !self.props.enabled {
            mat_color(ColorRole::ON_SURFACE).opacity(0.38)
        } else if recording {
            mat_color(ColorRole::ON_PRIMARY_CONTAINER)
        } else if self.current.is_empty() {
            mat_color(ColorRole::ON_SURFACE_VARIANT)
        } else {
            mat_color(ColorRole::ON_SURFACE)
        };
        let border = if recording {
            mat_color(ColorRole::PRIMARY)
        } else {
            mat_color(ColorRole::OUTLINE_VARIANT)
        };

        let choose = self.choose;
        let element = div()
            .id(self.key)
            .track_focus(&focus)
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .min_w(px(96.0))
            .h(rem(32.0))
            .px(rem(12.0))
            .rounded(RADIUS_SMALL)
            .bg(bg)
            .border(px(if recording { 2.0 } else { 1.0 }))
            .border_color(border)
            .text_size(label_scale.font_size)
            .line_height(label_scale.line_height)
            .font_weight(FontWeight(f32::from(label_scale.font_weight)))
            .text_color(fg)
            .child(shown);

        if !self.props.enabled {
            return element;
        }
        let clicked = focus.clone();
        element
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| window.focus(&clicked, cx))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                cx.stop_propagation();
                match event.keystroke.key.as_str() {
                    "escape" => window.blur(cx),
                    "backspace" | "delete" if !event.keystroke.modifiers.modified() => {
                        choose(String::new());
                        window.blur(cx);
                    }
                    _ => {
                        if let Some(keys) = crate::behaviors::written(event) {
                            choose(keys);
                            window.blur(cx);
                        }
                    }
                }
            })
    }
}

pub(crate) fn shortcut_input(
    c: &Ctx,
    id: &'static str,
    current: String,
    props: ShortcutInputProps,
    choose: crate::ctx::Commit,
) -> El {
    let enabled = props.enabled && c.enabled();
    let chosen: Rc<dyn Fn(String)> = {
        let c = c.clone();
        Rc::new(move |keys| choose(&c, Value::Text(keys)))
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "shortcut_input",
        label: props.label.clone(),
        value: Some(current.clone()),
        enabled,
        actions: Actions {
            edit: Some(Rc::clone(&chosen)),
            ..Actions::default()
        },
    });
    let label = props.label.clone();
    let label_hidden = props.label_hidden;
    let recorder = Md3Recorder {
        key: c.element_id(id),
        current,
        props: ShortcutInputProps { enabled, ..props },
        choose: chosen,
    };
    if label_hidden {
        return recorder.into_any_element();
    }
    let scale = TypeRole::BodyMedium.scale();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(12.0))
        .w_full()
        .child(
            div()
                .flex_1()
                .text_size(scale.font_size)
                .line_height(scale.line_height)
                .text_color(mat_color(ColorRole::ON_SURFACE))
                .child(label),
        )
        .child(recorder)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::resolved_slider_step;

    #[test]
    fn continuous_slider_uses_zero_step_not_base_default() {
        assert_eq!(resolved_slider_step(None), 0.0);
        assert_eq!(resolved_slider_step(Some(0.0)), 0.0);
        assert_eq!(resolved_slider_step(Some(-1.0)), 0.0);
        assert_eq!(resolved_slider_step(Some(f64::NAN)), 0.0);
        assert_eq!(resolved_slider_step(Some(f64::INFINITY)), 0.0);
        assert!((resolved_slider_step(Some(0.05)) - 0.05).abs() < 1e-6);
    }
}
