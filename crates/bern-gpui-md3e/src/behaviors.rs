//! Material 3 Expressive visual behavior controls: `slider`, `toast`,
//! `color_picker`, and `shortcut_input`.
//!
//! Non-visual behaviors (`timer`, `watch`, `shortcut`, `focus_on_appear`,
//! `focus_region`, `window_drag_area`, `pinch`, `screen_brightness`) remain
//! untouched in `bern_gpui::behaviors`.

use crate::icons as md3_icons;
use bern_gpui::El;
use bern_gpui::host_kit::px;
use bern_gpui::host_kit::{Actions, Control};
use bern_gpui::host_kit::{Ctx, Model};
use bern_gpui::protocol::Value;
use bern_gpui::{ColorPickerProps, ShortcutInputProps, SliderProps};
use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Bounds, DispatchPhase, ElementId, Entity, FocusHandle, FontWeight,
    HitboxBehavior, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, RenderOnce, StatefulInteractiveElement, Styled,
    Subscription, Task, TouchDragEvent, TouchPhase, Window, canvas, div,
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
use std::time::{Duration, Instant};

// MARK: - Slider

/// Window during which a controlled slider keeps its just-committed thumb
/// position while waiting for the async engine snapshot to catch up, avoiding
/// a one-frame snap-back flicker on release.
const SLIDER_AWAITING_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Clone, Copy)]
struct SliderAwaiting {
    from_external: f32,
    target: f32,
    armed_at: Instant,
}

#[derive(Default)]
struct SliderHooks {
    enabled: bool,
    preview: Option<Rc<dyn Fn(f64)>>,
    commit: Option<Rc<dyn Fn(f64)>>,
}

struct Md3SliderHolder {
    state: Entity<SliderState>,
    hooks: Rc<RefCell<SliderHooks>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    mouse_dragging: Rc<Cell<bool>>,
    touch_dragging: Rc<Cell<bool>>,
    key_step_pending: Rc<Cell<bool>>,
    cancelled_by_disable: Rc<Cell<bool>>,
    last_external: Rc<Cell<f32>>,
    /// Snapshot hold while waiting for the async engine state to catch up to a
    /// just-committed value.
    awaiting: Rc<Cell<Option<SliderAwaiting>>>,
    awaiting_task: Rc<RefCell<Option<Task<()>>>>,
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
    /// Coalesce pointer-drag preview callbacks for engine-controlled
    /// continuous sliders so high-rate pointer input does not flood the
    /// command pipeline. The thumb still moves at full input rate and
    /// release always commits the final value.
    throttle_preview: bool,
}

/// Minimum interval between preview commands during a continuous drag.
const CONTINUOUS_PREVIEW_INTERVAL: Duration = Duration::from_millis(4);

fn should_emit_continuous_preview(
    throttle_preview: bool,
    dragging: bool,
    last_preview_at: Option<Instant>,
    now: Instant,
) -> bool {
    !throttle_preview
        || !dragging
        || last_preview_at
            .is_none_or(|last| now.saturating_duration_since(last) >= CONTINUOUS_PREVIEW_INTERVAL)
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

#[cfg(test)]
thread_local! {
    static LAST_RENDERED_SLIDER_VALUE: Cell<f32> = const { Cell::new(f32::NAN) };
}

fn arm_slider_awaiting(
    target: f32,
    eps: f32,
    last_external: &Rc<Cell<f32>>,
    awaiting: &Rc<Cell<Option<SliderAwaiting>>>,
    awaiting_task: &Rc<RefCell<Option<Task<()>>>>,
    window: &Window,
    cx: &mut App,
) {
    let from_external = last_external.get();
    if (target - from_external).abs() <= eps {
        awaiting.set(None);
        awaiting_task.borrow_mut().take();
        return;
    }
    awaiting.set(Some(SliderAwaiting {
        from_external,
        target,
        armed_at: Instant::now(),
    }));
    let win_handle = window.window_handle();
    let awaiting_check = Rc::clone(awaiting);
    let task = cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(SLIDER_AWAITING_TIMEOUT)
            .await;
        if awaiting_check.get().is_some() {
            let _ = cx.update_window(win_handle, |_, window, _| window.refresh());
        }
    });
    *awaiting_task.borrow_mut() = Some(task);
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
        let eps = ((max - min).abs() * 1e-4).max(1e-4);

        let holder = window.use_keyed_state(self.key.clone(), cx, |window, cx| {
            let hooks = Rc::new(RefCell::new(SliderHooks::default()));
            let mouse_dragging = Rc::new(Cell::new(false));
            let touch_dragging = Rc::new(Cell::new(false));
            let key_step_pending = Rc::new(Cell::new(false));
            let cancelled_by_disable = Rc::new(Cell::new(false));
            let last_external = Rc::new(Cell::new(initial_val));
            let awaiting: Rc<Cell<Option<SliderAwaiting>>> = Rc::new(Cell::new(None));
            let awaiting_task: Rc<RefCell<Option<Task<()>>>> = Rc::new(RefCell::new(None));
            let state = cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(step)
                    .default_value(initial_val)
            });
            let hooks_sub = Rc::clone(&hooks);
            let mouse_drag_sub = Rc::clone(&mouse_dragging);
            let touch_drag_sub = Rc::clone(&touch_dragging);
            let key_step_sub = Rc::clone(&key_step_pending);
            let cancel_sub = Rc::clone(&cancelled_by_disable);
            let last_ext_sub = Rc::clone(&last_external);
            let awaiting_sub = Rc::clone(&awaiting);
            let awaiting_task_sub = Rc::clone(&awaiting_task);
            let throttle_preview = self.throttle_preview;
            let last_preview_at: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
            let sub = cx.subscribe_in(
                &state,
                window,
                move |_, emitter, event: &SliderEvent, window, cx| match event {
                    SliderEvent::Change(SliderValue::Single(v)) => {
                        let (enabled, preview, commit) = {
                            let h = hooks_sub.borrow();
                            (h.enabled, h.preview.clone(), h.commit.clone())
                        };
                        if !enabled {
                            key_step_sub.set(false);
                            return;
                        }
                        if mouse_drag_sub.get() || touch_drag_sub.get() {
                            awaiting_sub.set(None);
                            awaiting_task_sub.borrow_mut().take();
                        }
                        if let Some(preview) = preview {
                            let dragging = mouse_drag_sub.get() || touch_drag_sub.get();
                            let now = Instant::now();
                            if should_emit_continuous_preview(
                                throttle_preview,
                                dragging,
                                last_preview_at.get(),
                                now,
                            ) {
                                last_preview_at.set(Some(now));
                                preview(f64::from(*v));
                            }
                        }
                        // Modified keyboard stepping (`Shift`/`Fn` + arrow) is
                        // handled by `MaterialSlider::on_key_down`, which emits
                        // `Change` without a matching `Release`. Unmodified
                        // navigation keys go through `gpui_base::Slider` and
                        // emit `Change` followed by `Release`.
                        if key_step_sub.replace(false) {
                            let range_eps = {
                                let s = emitter.read(cx);
                                ((s.max_value() - s.min_value()).abs() * 1e-4).max(1e-4)
                            };
                            arm_slider_awaiting(
                                *v,
                                range_eps,
                                &last_ext_sub,
                                &awaiting_sub,
                                &awaiting_task_sub,
                                window,
                                cx,
                            );
                            if let Some(commit) = commit {
                                commit(f64::from(*v));
                            }
                        }
                    }
                    SliderEvent::Release(SliderValue::Single(v)) => {
                        mouse_drag_sub.set(false);
                        touch_drag_sub.set(false);
                        key_step_sub.set(false);
                        last_preview_at.set(None);
                        let (enabled, commit) = {
                            let h = hooks_sub.borrow();
                            (h.enabled, h.commit.clone())
                        };
                        if !enabled || cancel_sub.replace(false) {
                            return;
                        }
                        let range_eps = {
                            let s = emitter.read(cx);
                            ((s.max_value() - s.min_value()).abs() * 1e-4).max(1e-4)
                        };
                        arm_slider_awaiting(
                            *v,
                            range_eps,
                            &last_ext_sub,
                            &awaiting_sub,
                            &awaiting_task_sub,
                            window,
                            cx,
                        );
                        if let Some(commit) = commit {
                            commit(f64::from(*v));
                        }
                    }
                    _ => {}
                },
            );
            Md3SliderHolder {
                state,
                hooks,
                bounds: Rc::new(Cell::new(Bounds::default())),
                mouse_dragging,
                touch_dragging,
                key_step_pending,
                cancelled_by_disable,
                last_external,
                awaiting,
                awaiting_task,
                _sub: sub,
            }
        });

        let (
            state,
            bounds,
            mouse_dragging,
            touch_dragging,
            key_step_pending,
            cancelled_by_disable,
            last_external,
            awaiting,
            awaiting_task,
        ) = {
            let h = holder.read(cx);
            *h.hooks.borrow_mut() = SliderHooks {
                enabled: self.enabled,
                preview: Some(self.preview),
                commit: Some(self.commit),
            };
            (
                h.state.clone(),
                Rc::clone(&h.bounds),
                Rc::clone(&h.mouse_dragging),
                Rc::clone(&h.touch_dragging),
                Rc::clone(&h.key_step_pending),
                Rc::clone(&h.cancelled_by_disable),
                Rc::clone(&h.last_external),
                Rc::clone(&h.awaiting),
                Rc::clone(&h.awaiting_task),
            )
        };

        // If disabled mid-drag, abort any active pointer/touch/awaiting state
        // and clear `SliderState`'s internal dragging flag while `hooks.enabled`
        // is `false` so external updates resume cleanly and re-enabling cannot
        // fire a ghost commit.
        if !self.enabled {
            let was_dragging = mouse_dragging.replace(false) | touch_dragging.replace(false);
            key_step_pending.set(false);
            awaiting.set(None);
            awaiting_task.borrow_mut().take();
            if was_dragging {
                cancelled_by_disable.set(true);
                state.update(cx, |s, cx| s.handle_release(cx));
                let cancel_clear = Rc::clone(&cancelled_by_disable);
                window.defer(cx, move |_, _| cancel_clear.set(false));
            }
        }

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
        let arrive_tol = ((max - min).abs() * 0.005).max(eps);
        let prop_changed = (initial_val - last_external.get()).abs() > eps;
        if prop_changed {
            last_external.set(initial_val);
        }
        if !mouse_dragging.get() && !touch_dragging.get() {
            let should_sync = if let Some(hold) = awaiting.get() {
                let moved_from_start = (initial_val - hold.from_external).abs() > eps;
                let arrived = moved_from_start && (initial_val - hold.target).abs() <= arrive_tol;
                let timed_out = hold.armed_at.elapsed() >= SLIDER_AWAITING_TIMEOUT;
                let engine_moved =
                    prop_changed && hold.armed_at.elapsed() >= Duration::from_millis(80);
                if arrived || timed_out || engine_moved {
                    awaiting.set(None);
                    awaiting_task.borrow_mut().take();
                    true
                } else {
                    false
                }
            } else {
                true
            };
            if should_sync && (cur_val - initial_val).abs() > eps {
                state.update(cx, |s, cx| s.set_value(initial_val, window, cx));
            }
        }
        #[cfg(test)]
        LAST_RENDERED_SLIDER_VALUE.with(|cell| cell.set(state.read(cx).value().start()));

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
        // Finish an active mouse press/drag synchronously: emit `Release` on
        // `SliderState` (idempotent), clear `mouse_dragging`, and ensure the
        // `awaiting` hold is armed so any same-frame render triggered by
        // `MouseUp` does not snap the thumb back before the async engine commit
        // lands.
        let finish_mouse_drag = {
            let state = state.clone();
            let mouse_dragging = Rc::clone(&mouse_dragging);
            let last_external = Rc::clone(&last_external);
            let awaiting = Rc::clone(&awaiting);
            let awaiting_task = Rc::clone(&awaiting_task);
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if !mouse_dragging.replace(false) {
                    return;
                }
                state.update(cx, |s, cx| s.handle_release(cx));
                if awaiting.get().is_none() {
                    let released_val = state.read(cx).value().start();
                    arm_slider_awaiting(
                        released_val,
                        eps,
                        &last_external,
                        &awaiting,
                        &awaiting_task,
                        window,
                        cx,
                    );
                }
            })
        };
        // GPUI's drag system can swallow element-level `on_mouse_up` /
        // `on_mouse_up_out` on drag completion or outside-window release; while
        // a mouse drag is active, listen at window capture level so
        // `mouse_dragging` never locks up and controlled non-continuous sliders
        // always commit cleanly.
        let release_guard = (self.enabled && mouse_dragging.get()).then(|| {
            let finish_up = Rc::clone(&finish_mouse_drag);
            let finish_move = Rc::clone(&finish_mouse_drag);
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let finish_up = Rc::clone(&finish_up);
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            finish_up(window, cx);
                        }
                    });
                    let finish_move = Rc::clone(&finish_move);
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && !event.dragging() {
                            finish_move(window, cx);
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });
        let touch_guard = self.enabled.then(|| {
            let state = state.clone();
            let touch_dragging = Rc::clone(&touch_dragging);
            let cancel_touch = Rc::clone(&cancelled_by_disable);
            let last_external = Rc::clone(&last_external);
            let awaiting = Rc::clone(&awaiting);
            let awaiting_task = Rc::clone(&awaiting_task);
            canvas(
                |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let state = state.clone();
                    let touch_dragging = Rc::clone(&touch_dragging);
                    let cancel_touch = Rc::clone(&cancel_touch);
                    let last_external = Rc::clone(&last_external);
                    let awaiting = Rc::clone(&awaiting);
                    let awaiting_task = Rc::clone(&awaiting_task);
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        match event.phase {
                            TouchPhase::Started => {
                                if !window.default_prevented() && hitbox.is_hovered(window) {
                                    cancel_touch.set(false);
                                    touch_dragging.set(true);
                                    awaiting.set(None);
                                    awaiting_task.borrow_mut().take();
                                    window.refresh();
                                }
                            }
                            TouchPhase::Ended | TouchPhase::Cancelled => {
                                if touch_dragging.replace(false) {
                                    state.update(cx, |s, cx| s.handle_release(cx));
                                    if awaiting.get().is_none() {
                                        let released_val = state.read(cx).value().start();
                                        arm_slider_awaiting(
                                            released_val,
                                            eps,
                                            &last_external,
                                            &awaiting,
                                            &awaiting_task,
                                            window,
                                            cx,
                                        );
                                    }
                                }
                            }
                            TouchPhase::Moved => {}
                        }
                    });
                },
            )
            .absolute()
            .size_full()
        });
        let dragging_down = Rc::clone(&mouse_dragging);
        let cancel_down = Rc::clone(&cancelled_by_disable);
        let cancel_key = cancelled_by_disable;
        let key_step_down = Rc::clone(&key_step_pending);
        let key_step_key = key_step_pending;
        let awaiting_down = Rc::clone(&awaiting);
        let awaiting_task_down = Rc::clone(&awaiting_task);
        let finish_up_in = Rc::clone(&finish_mouse_drag);
        let finish_up_out = Rc::clone(&finish_mouse_drag);
        let mut wrap = div()
            .id(ElementId::Name(format!("{:?}.hover_wrap", self.key).into()))
            .relative()
            .flex_1()
            .flex()
            .when(self.enabled, |el| {
                // Mark `mouse_dragging = true` synchronously in capture phase
                // BEFORE `SliderTrack`/`SliderThumb` mutate `SliderState`,
                // because GPUI delivers `cx.subscribe_in` effects
                // asynchronously after render and would otherwise overwrite
                // the dragged thumb back to the stale external value on every
                // pointer frame.
                el.capture_any_mouse_down(move |event, window, _| {
                    if event.button == MouseButton::Left {
                        cancel_down.set(false);
                        key_step_down.set(false);
                        dragging_down.set(true);
                        awaiting_down.set(None);
                        awaiting_task_down.borrow_mut().take();
                        window.refresh();
                    }
                })
                .capture_key_down(move |event: &KeyDownEvent, window, cx| {
                    let m = event.keystroke.modifiers;
                    if !m.platform
                        && !m.control
                        && !m.alt
                        && matches!(
                            event.keystroke.key.as_str(),
                            "left"
                                | "right"
                                | "up"
                                | "down"
                                | "home"
                                | "end"
                                | "pageup"
                                | "pagedown"
                        )
                    {
                        cancel_key.set(false);
                        // Unmodified keys are handled by `gpui_base::Slider`
                        // (which emits `Change` + `Release`). Only modified
                        // keys (`Shift`/`Fn`) fall through to `MaterialSlider`,
                        // which emits `Change` without `Release`.
                        if m.modified() {
                            key_step_key.set(true);
                            let clear = Rc::clone(&key_step_key);
                            // Defer twice so the cleanup runs strictly after any
                            // `SliderEvent::Change` emitted during bubble phase,
                            // while still clearing boundary no-op presses before
                            // the next user event arrives.
                            window.defer(cx, move |window, cx| {
                                window.defer(cx, move |_, _| clear.set(false));
                            });
                        }
                    }
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                    finish_up_in(window, cx);
                })
                .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                    finish_up_out(window, cx);
                })
            })
            .when(vertical, |el| el.justify_center().h_full().min_h(px(96.0)))
            .when(!vertical, |el| el.items_center().min_w(px(0.0)))
            .child(
                canvas(move |b, _, _| measured.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(touch_guard)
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
    let value = bern_gpui::value::as_f64(&model.value(c));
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
        value: Some(bern_gpui::value::number(value)),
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
    let throttle_preview = matches!(&model, Model::Controlled(..)) && props.continuous;
    let track = Md3SliderElement {
        key: c.element_id(id),
        label: label.clone(),
        props,
        value,
        enabled,
        preview,
        commit: set,
        hover,
        throttle_preview,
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
                cx.update(|_| bern_gpui::host_kit::host::redraw());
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
                bern_gpui::host_kit::host::redraw();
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
        other => (bern_gpui::value::as_f64(&other).round() as i64).clamp(0, 0xff_ffff) as u32,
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
    let open = bern_gpui::host_kit::overlay::is_open(&target);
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
                    bern_gpui::host_kit::overlay::set_open(
                        &toggle,
                        !bern_gpui::host_kit::overlay::is_open(&toggle),
                    );
                })
        });

    let button_wrap = div()
        .relative()
        .flex_none()
        .child(swatch)
        .child(bern_gpui::host_kit::overlay::opener_place(&target))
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
                    throttle_preview: false,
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
            element.child(bern_gpui::host_kit::overlay::panel(c, &target, body))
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
                        if let Some(keys) = bern_gpui::host_kit::behaviors::written(event) {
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
    choose: bern_gpui::host_kit::Commit,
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
    use bern_gpui::SliderProps;
    use bern_gpui::host_kit::{Ctx, Model, Win};
    use bern_gpui::protocol::Value;
    use gpui::{
        AppContext, Context, InputEvent, IntoElement, KeyDownEvent, Keystroke, Modifiers,
        MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, Styled,
        TestAppContext, Window, div, point, px,
    };
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    struct SliderHarness {
        ctx: Ctx,
        external: Rc<Cell<f64>>,
        enabled: Rc<Cell<bool>>,
        commits: Rc<RefCell<Vec<f64>>>,
        step: Option<f64>,
    }

    impl Render for SliderHarness {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            crate::theme::sync_window_theme(false, Some((0x3B, 0x6A, 0xA8)), window, cx);
            let commits = Rc::clone(&self.commits);
            let val = self.external.get();
            let base = self.ctx.grown(bern_gpui::Grow {
                flex: false,
                width: true,
                height: false,
                keep: false,
            });
            let c = base.with_enabled(self.enabled.get());
            let s = super::slider(
                &c,
                "progress",
                "Progress".into(),
                Model::Controlled(
                    Value::Float(val),
                    Rc::new(move |_, v| {
                        commits.borrow_mut().push(bern_gpui::value::as_f64(&v));
                    }),
                ),
                SliderProps {
                    tint: None,
                    min: 0.0,
                    max: 1.0,
                    step: self.step,
                    continuous: false,
                    label_hidden: true,
                    min_icon: None,
                    max_icon: None,
                    hover: None,
                    vertical: false,
                },
            );
            div()
                .w(px(400.0))
                .h(px(60.0))
                .flex()
                .items_center()
                .child(s)
        }
    }

    struct MountedSlider {
        handle: gpui::AnyWindowHandle,
        external: Rc<Cell<f64>>,
        enabled: Rc<Cell<bool>>,
        commits: Rc<RefCell<Vec<f64>>>,
    }

    fn mount_slider_harness(
        cx: &mut TestAppContext,
        initial: f64,
        step: Option<f64>,
    ) -> MountedSlider {
        cx.update(|cx| {
            crate::init(Some((0x3B, 0x6A, 0xA8)), cx);
        });
        let win = Win::new(
            0,
            1,
            Rc::from("md3e-slider-test"),
            Vec::new(),
            (600.0, 200.0),
            None,
        );
        let root_ctx = Ctx::root(
            bern_gpui::host_kit::theme::of(false, Some((0x3B, 0x6A, 0xA8))),
            (Some((0x3B, 0x6A, 0xA8)), Some((0x3B, 0x6A, 0xA8))),
            win,
            "main",
            None,
        );
        let external = Rc::new(Cell::new(initial));
        let enabled = Rc::new(Cell::new(true));
        let commits = Rc::new(RefCell::new(Vec::<f64>::new()));
        let window = cx.add_window({
            let external = Rc::clone(&external);
            let enabled = Rc::clone(&enabled);
            let commits = Rc::clone(&commits);
            move |_, _| SliderHarness {
                ctx: root_ctx,
                external,
                enabled,
                commits,
                step,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        MountedSlider {
            handle,
            external,
            enabled,
            commits,
        }
    }

    #[test]
    fn continuous_slider_uses_zero_step_not_base_default() {
        assert_eq!(resolved_slider_step(None), 0.0);
        assert_eq!(resolved_slider_step(Some(0.0)), 0.0);
        assert_eq!(resolved_slider_step(Some(-1.0)), 0.0);
        assert_eq!(resolved_slider_step(Some(f64::NAN)), 0.0);
        assert_eq!(resolved_slider_step(Some(f64::INFINITY)), 0.0);
        assert!((resolved_slider_step(Some(0.05)) - 0.05).abs() < 1e-6);
    }

    #[gpui::test]
    fn controlled_slider_drag_on_track_and_thumb_commits_smoothly(cx: &mut TestAppContext) {
        let MountedSlider {
            handle,
            external,
            commits,
            ..
        } = mount_slider_harness(cx, 0.25, None);

        // 1. Drag starting on track at x=200 (0.50) -> x=300 (0.75) -> release.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: point(px(200.0), px(30.0)),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(250.0), px(30.0)),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(300.0), px(30.0)),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: point(px(300.0), px(30.0)),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();

        let track_commits = commits.borrow().clone();
        assert_eq!(
            track_commits.len(),
            1,
            "expected 1 commit on track drag release, got {track_commits:?}"
        );
        assert!(
            (track_commits[0] - 0.75).abs() < 0.05,
            "expected track drag commit near 0.75, got {}",
            track_commits[0]
        );

        // 2. Re-render immediately while external prop is still stale (0.25):
        // awaiting window must keep the thumb at ~0.75 without snapping back.
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let after_release_val = super::LAST_RENDERED_SLIDER_VALUE.with(Cell::get);
        assert!(
            (after_release_val - 0.75).abs() < 0.05,
            "slider must not snap back to stale 0.25 before engine reply, got {after_release_val}"
        );

        // 3. Engine reply arrives (0.752 quantized), then advances to 0.80:
        // awaiting clears and external sync resumes.
        external.set(0.752);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            external.set(0.80);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let synced_val = super::LAST_RENDERED_SLIDER_VALUE.with(Cell::get);
        assert!(
            (synced_val - 0.80).abs() < 0.01,
            "slider must resume syncing external updates after arrival, got {synced_val}"
        );

        // 4. Drag starting directly on the thumb (~0.80 => x=320) to x=160 (~0.40).
        commits.borrow_mut().clear();
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: point(px(320.0), px(30.0)),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(240.0), px(30.0)),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(160.0), px(30.0)),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: point(px(160.0), px(30.0)),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();

        let thumb_commits = commits.borrow().clone();
        assert_eq!(
            thumb_commits.len(),
            1,
            "expected 1 commit on thumb drag release, got {thumb_commits:?}"
        );
        assert!(
            (thumb_commits[0] - 0.40).abs() < 0.05,
            "expected thumb drag commit near 0.40, got {}",
            thumb_commits[0]
        );
    }

    #[gpui::test]
    fn controlled_slider_fine_nudge_holds_without_snapback(cx: &mut TestAppContext) {
        let MountedSlider {
            handle,
            external,
            commits,
            ..
        } = mount_slider_harness(cx, 0.500, None);

        // Drag the thumb past GPUI's drag-start threshold and settle ~1px from
        // the start (~0.0025, inside the 0.5% arrival tolerance).
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: point(px(200.0), px(30.0)),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(220.0), px(30.0)),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(201.0), px(30.0)),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: point(px(201.0), px(30.0)),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();

        let committed = {
            let list = commits.borrow();
            assert_eq!(list.len(), 1, "expected 1 fine-nudge commit, got {list:?}");
            list[0]
        };
        assert!(
            (committed - 0.500).abs() > 0.0005 && (committed - 0.500).abs() < 0.005,
            "expected fine nudge within 0.5% tolerance, got {committed}"
        );

        // While external prop is still unchanged at 0.500, awaiting must not
        // misclassify stale 0.500 as arrived and snap back.
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let held = f64::from(super::LAST_RENDERED_SLIDER_VALUE.with(Cell::get));
        assert!(
            (held - committed).abs() < 1e-4,
            "fine nudge must hold at {committed} while external is still 0.500, got {held}"
        );

        // Once the engine actually reports the new position and advances,
        // awaiting clears and external sync resumes.
        external.set(committed);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            external.set(0.60);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let synced = super::LAST_RENDERED_SLIDER_VALUE.with(Cell::get);
        assert!(
            (synced - 0.60).abs() < 0.01,
            "slider must resume syncing after fine-nudge arrival, got {synced}"
        );
    }

    #[gpui::test]
    fn controlled_slider_keyboard_steps_commit_once_without_boundary_residue(
        cx: &mut TestAppContext,
    ) {
        let MountedSlider {
            handle,
            external,
            commits,
            ..
        } = mount_slider_harness(cx, 0.50, None);
        cx.update_window(handle, |_, window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();

        // 1. Unmodified `right` arrow (gpui_base::Slider -> Change + Release)
        // must commit exactly once.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                KeyDownEvent {
                    keystroke: Keystroke::parse("right").unwrap(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        let first = commits.borrow().clone();
        assert_eq!(
            first.len(),
            1,
            "unmodified arrow key must commit once, got {first:?}"
        );
        assert!(
            (first[0] - 0.51).abs() < 0.005,
            "expected step to ~0.51, got {}",
            first[0]
        );

        // 2. `shift-right` (MaterialSlider -> Change only) must also commit once.
        commits.borrow_mut().clear();
        external.set(first[0]);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                KeyDownEvent {
                    keystroke: Keystroke::parse("shift-right").unwrap(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        let second = commits.borrow().clone();
        assert_eq!(
            second.len(),
            1,
            "shift-arrow key must commit once, got {second:?}"
        );
        assert!(
            (second[0] - 0.52).abs() < 0.005,
            "expected step to ~0.52, got {}",
            second[0]
        );

        // 3. Pressing `shift-right` at max boundary (1.0) emits no event and
        // must not leave stale `key_step_pending` that double-commits later.
        commits.borrow_mut().clear();
        external.set(1.0);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        // Wait for awaiting to settle by jumping straight to 1.0 after arrival:
        // first arrive at second[0], then move to 1.0.
        external.set(second[0]);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            external.set(1.0);
            window.draw(cx).clear(cx);
            window.dispatch_event(
                KeyDownEvent {
                    keystroke: Keystroke::parse("shift-right").unwrap(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        assert!(
            commits.borrow().is_empty(),
            "boundary shift-right must not commit, got {:?}",
            commits.borrow()
        );

        // Next unmodified `left` from 1.0 must still commit exactly once.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                KeyDownEvent {
                    keystroke: Keystroke::parse("left").unwrap(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        let after_boundary = commits.borrow().clone();
        assert_eq!(
            after_boundary.len(),
            1,
            "arrow after boundary shift-right must commit once, got {after_boundary:?}"
        );
    }

    #[gpui::test]
    fn controlled_slider_disable_mid_drag_clears_state_and_avoids_ghost_commit(
        cx: &mut TestAppContext,
    ) {
        let MountedSlider {
            handle,
            external,
            enabled,
            commits,
        } = mount_slider_harness(cx, 0.25, None);

        // Start a drag on the track and move to ~0.75 without releasing.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: point(px(200.0), px(30.0)),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(300.0), px(30.0)),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(commits.borrow().is_empty());

        // Disable the slider mid-drag and update external value to 0.10.
        enabled.set(false);
        external.set(0.10);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(
            commits.borrow().is_empty(),
            "disabling mid-drag must not commit, got {:?}",
            commits.borrow()
        );
        let synced_while_disabled = super::LAST_RENDERED_SLIDER_VALUE.with(Cell::get);
        assert!(
            (synced_while_disabled - 0.10).abs() < 0.01,
            "external updates must sync while disabled, got {synced_while_disabled}"
        );

        // Re-enable and move the mouse with no button pressed: no ghost commit.
        enabled.set(true);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(120.0), px(30.0)),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(
            commits.borrow().is_empty(),
            "re-enabling after mid-drag disable must not fire a ghost commit, got {:?}",
            commits.borrow()
        );
    }

    #[test]
    fn continuous_slider_preview_throttle_respects_interval_and_non_drag_events() {
        use std::time::{Duration, Instant};

        let start = Instant::now();
        assert!(super::should_emit_continuous_preview(
            true, true, None, start
        ));
        assert!(!super::should_emit_continuous_preview(
            true,
            true,
            Some(start),
            start + Duration::from_millis(2),
        ));
        assert!(super::should_emit_continuous_preview(
            true,
            true,
            Some(start),
            start + Duration::from_millis(4),
        ));
        assert!(super::should_emit_continuous_preview(
            true,
            false,
            Some(start),
            start + Duration::from_millis(1),
        ));
        assert!(super::should_emit_continuous_preview(
            false,
            true,
            Some(start),
            start + Duration::from_millis(1),
        ));
    }
}
