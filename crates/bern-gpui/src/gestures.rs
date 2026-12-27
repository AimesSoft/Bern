//! Pointer arbitration shared by semantic buttons and value swipes. Window
//! capture listeners keep a recognized drag alive outside its original bounds.

use crate::El;
use crate::ctx::{Act, Ctx, Field, Press};
use crate::protocol::Value;
use crate::session::{Actions, Control};
use gpui::{
    App, ClickEvent, DispatchPhase, Div, ElementId, HitboxBehavior, KeyDownEvent, LongPressEvent,
    MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, RenderOnce,
    ScrollEvent, Stateful, Subscription, Task, TouchEvent, TouchId, TouchPhase, Window, canvas,
    div, prelude::*,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
    time::Duration,
};

pub const DEFAULT_REPEAT_DELAY: f64 = 0.35;
pub const DEFAULT_REPEAT_INTERVAL: f64 = 0.1;

/// Timing configuration for press-and-hold action repeat on buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeatConfig {
    pub delay: Duration,
    pub interval: Duration,
}

impl RepeatConfig {
    pub fn from_secs(delay: f64, interval: f64) -> Self {
        let delay = if delay.is_finite() && delay > 0.0 {
            delay
        } else {
            DEFAULT_REPEAT_DELAY
        };
        let interval = if interval.is_finite() && interval > 0.0 {
            interval
        } else {
            DEFAULT_REPEAT_INTERVAL
        };
        Self {
            delay: Duration::from_secs_f64(delay.max(0.001)),
            interval: Duration::from_secs_f64(interval.max(0.001)),
        }
    }
}

thread_local! {
    static ACTIVE_BUTTON_GESTURES: RefCell<HashMap<String, Weak<RefCell<TapState>>>> =
        RefCell::new(HashMap::new());
}

fn register_button_gesture(key: &str, state: &Rc<RefCell<TapState>>) {
    ACTIVE_BUTTON_GESTURES.with(|map| {
        map.borrow_mut()
            .insert(key.to_string(), Rc::downgrade(state));
    });
}

fn unregister_button_gesture(key: &str, state: &Rc<RefCell<TapState>>) {
    ACTIVE_BUTTON_GESTURES.with(|map| {
        let mut map = map.borrow_mut();
        let remove = map.get(key).is_some_and(|weak| {
            weak.upgrade()
                .is_none_or(|existing| Rc::ptr_eq(&existing, state))
        });
        if remove {
            map.remove(key);
        }
    });
}

/// Returns `true` while an active button gesture for `state_key` has already
/// fired at least one repeat tick and the pointer is still held, so callers can
/// keep [`ButtonGesture`] mounted (with `repeat: None`) until release consumes
/// the suppressed click even if `repeat` dynamically flips to `false`.
pub fn button_gesture_suppressing_release(state_key: &str) -> bool {
    ACTIVE_BUTTON_GESTURES.with(|map| {
        map.borrow()
            .get(state_key)
            .and_then(Weak::upgrade)
            .is_some_and(|state| {
                let tap = state.borrow();
                tap.repeated && (tap.down.is_some() || tap.touch.is_some())
            })
    })
}

/// Immediately cancel any in-flight tap/repeat gesture for `state_key` (for
/// example when a button becomes disabled or turns off `repeat` and stops
/// mounting [`ButtonGesture`]).
pub fn cancel_button_gesture(state_key: &str) {
    let state = ACTIVE_BUTTON_GESTURES.with(|map| {
        let mut map = map.borrow_mut();
        let entry = map.get(state_key).and_then(Weak::upgrade);
        if entry.is_none() {
            map.remove(state_key);
        }
        entry
    });
    if let Some(state) = state {
        let mut tap = state.borrow_mut();
        tap.enabled = false;
        tap.repeat = None;
        tap.cancel();
        tap.touch = None;
    }
}

const SLOP: f64 = 10.0;
const WINDOW_DRAG_THRESHOLD: f64 = 4.0;
type Position = (f64, f64);
fn position(p: gpui::Point<gpui::Pixels>) -> Position {
    (p.x.into(), p.y.into())
}
fn moved(from: Position, to: Position) -> bool {
    (from.0 - to.0).hypot(from.1 - to.1) > SLOP
}
fn moved_window_drag(from: Position, to: Position) -> bool {
    (from.0 - to.0).hypot(from.1 - to.1) >= WINDOW_DRAG_THRESHOLD
}

fn double_click_interval() -> Duration {
    #[cfg(target_os = "macos")]
    {
        // GPUI reports AppKit's click count; use the same system interval.
        let seconds: f64 = unsafe { objc2::msg_send![objc2::class!(NSEvent), doubleClickInterval] };
        Duration::from_secs_f64(seconds.max(0.001))
    }
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDoubleClickTime() -> u32;
        }
        Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    // Matches gpui-pre-linux 0.3.10 (Wayland and X11).
    Duration::from_millis(400)
}

#[derive(Debug, PartialEq, Eq)]
enum TapClick {
    Ignore,
    Main,
    Double,
    Wait,
}

struct TapState {
    down: Option<Position>,
    touch: Option<TouchId>,
    dragged: bool,
    waiting: bool,
    second: bool,
    task: Option<Task<()>>,
    enabled: bool,
    repeat: Option<RepeatConfig>,
    press: Option<Press>,
    repeated: bool,
    repeat_token: u64,
    repeat_task: Option<Task<()>>,
}
impl Default for TapState {
    fn default() -> Self {
        Self {
            down: None,
            touch: None,
            dragged: false,
            waiting: false,
            second: false,
            task: None,
            enabled: true,
            repeat: None,
            press: None,
            repeated: false,
            repeat_token: 0,
            repeat_task: None,
        }
    }
}
impl TapState {
    fn stop_repeat(&mut self) {
        self.repeat_token = self.repeat_token.wrapping_add(1);
        self.repeat_task = None;
    }
    fn cancel(&mut self) {
        self.stop_repeat();
        self.task = None;
        self.waiting = false;
        self.second = false;
        self.down = None;
        self.dragged = true;
    }
    fn down(&mut self, at: Position, count: usize) {
        self.stop_repeat();
        self.repeated = false;
        self.second = self.waiting && count >= 2;
        if self.second {
            self.task = None;
            self.waiting = false;
        }
        self.down = Some(at);
        self.dragged = false;
    }
    fn consume_single_click(&mut self, keyboard: bool) -> bool {
        self.stop_repeat();
        if keyboard {
            self.repeated = false;
            self.down = None;
            return true;
        }
        self.down = None;
        if std::mem::take(&mut self.repeated) {
            return false;
        }
        !self.dragged
    }
    fn click(&mut self, keyboard: bool, count: usize) -> TapClick {
        self.stop_repeat();
        if keyboard {
            self.repeated = false;
            self.cancel();
            return TapClick::Main;
        }
        if std::mem::take(&mut self.repeated) {
            self.down = None;
            return TapClick::Ignore;
        }
        if self.dragged {
            return TapClick::Ignore;
        }
        self.down = None;
        let double = self.second || (self.waiting && count >= 2);
        self.task = None;
        self.waiting = !double;
        self.second = false;
        if double {
            TapClick::Double
        } else {
            TapClick::Wait
        }
    }
    fn touch_down(&mut self, id: TouchId, at: Position) {
        self.stop_repeat();
        self.repeated = false;
        self.touch = Some(id);
        self.down = Some(at);
        self.dragged = false;
        // GPUI synthesizes mouse down/up only after a touch tap ends.
        // Stop the first tap's timer now, not after the second finger lifts.
        self.task = None;
    }
    fn expire(&mut self) -> bool {
        std::mem::take(&mut self.waiting)
    }
    fn motion(&mut self, at: Position) {
        if self.down.is_some_and(|down| moved(down, at)) {
            self.cancel();
        }
    }
}

fn start_repeat(state: &Rc<RefCell<TapState>>, cx: &mut App) {
    let (token, delay) = {
        let mut tap = state.borrow_mut();
        let Some(config) = tap.repeat else {
            return;
        };
        if !tap.enabled || tap.dragged {
            return;
        }
        tap.repeat_token = tap.repeat_token.wrapping_add(1);
        tap.repeated = false;
        tap.repeat_task = None;
        (tap.repeat_token, config.delay)
    };
    let weak = Rc::downgrade(state);
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(delay).await;
        loop {
            let next_interval = cx.update(|cx| {
                let Some(state) = weak.upgrade() else {
                    return None;
                };
                let (press, interval) = {
                    let mut tap = state.borrow_mut();
                    if tap.repeat_token != token || !tap.enabled || tap.dragged {
                        return None;
                    }
                    let Some(config) = tap.repeat else {
                        return None;
                    };
                    let Some(press) = tap.press.clone() else {
                        return None;
                    };
                    tap.repeated = true;
                    tap.task = None;
                    tap.waiting = false;
                    tap.second = false;
                    (press, config.interval)
                };
                press(cx);
                let still_valid = {
                    let tap = state.borrow();
                    tap.repeat_token == token && tap.enabled && !tap.dragged && tap.repeat.is_some()
                };
                still_valid.then_some(interval)
            });
            match next_interval {
                Some(interval) => {
                    cx.background_executor().timer(interval).await;
                }
                None => break,
            }
        }
    });
    let mut tap = state.borrow_mut();
    if tap.repeat_token == token && tap.enabled && !tap.dragged && tap.repeat.is_some() {
        tap.repeat_task = Some(task);
    }
}

fn handle_click_with_state(
    state: &Rc<RefCell<TapState>>,
    event: &ClickEvent,
    press: &Press,
    double: Option<&Press>,
    window: &mut Window,
    cx: &mut App,
) {
    cx.stop_propagation();
    let Some(double) = double else {
        if state.borrow_mut().consume_single_click(event.is_keyboard()) {
            press(cx);
        }
        return;
    };
    let outcome = state
        .borrow_mut()
        .click(event.is_keyboard(), event.click_count());
    match outcome {
        TapClick::Ignore => {}
        TapClick::Main => press(cx),
        TapClick::Double => double(cx),
        TapClick::Wait => {
            let weak = Rc::downgrade(state);
            let press = press.clone();
            let interval = if window.last_input_was_touch() {
                Duration::from_millis(400)
            } else {
                double_click_interval()
            };
            let task = cx.spawn(async move |cx| {
                cx.background_executor().timer(interval).await;
                cx.update(|cx| {
                    let Some(state) = weak.upgrade() else {
                        return;
                    };
                    let run = state.borrow_mut().expire();
                    if run {
                        press(cx);
                    }
                });
            });
            state.borrow_mut().task = Some(task);
        }
    }
}

/// Forward an inner control's `on_click` (for example a Material button whose
/// `BlockMouseExceptScroll` hitbox and focus handle sit inside [`ButtonGesture`])
/// through the shared gesture state so short taps, keyboard activation, double
/// taps, and post-repeat release suppression behave identically.
pub fn dispatch_button_gesture_click(
    state_key: &str,
    event: &ClickEvent,
    press: &Press,
    double: Option<&Press>,
    window: &mut Window,
    cx: &mut App,
) {
    let state =
        ACTIVE_BUTTON_GESTURES.with(|map| map.borrow().get(state_key).and_then(Weak::upgrade));
    if let Some(state) = state {
        handle_click_with_state(&state, event, press, double, window, cx);
    } else {
        cx.stop_propagation();
        press(cx);
    }
}

struct TapMount {
    state_key: String,
    state: Rc<RefCell<TapState>>,
    _activation: Subscription,
}
impl Drop for TapMount {
    fn drop(&mut self) {
        self.state.borrow_mut().cancel();
        unregister_button_gesture(&self.state_key, &self.state);
    }
}

#[derive(IntoElement)]
pub struct ButtonGesture {
    pub key: ElementId,
    pub state_key: String,
    pub element: Stateful<Div>,
    pub press: Press,
    pub double: Option<Press>,
    pub window_drag: bool,
    pub repeat: Option<RepeatConfig>,
    pub attach_click: bool,
}
impl RenderOnce for ButtonGesture {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state_key = self.state_key;
        let mount_key = state_key.clone();
        let entity = window.use_keyed_state(self.key, cx, move |window, cx| {
            let state = Rc::new(RefCell::new(TapState::default()));
            let activation =
                cx.observe_window_activation(window, |mount: &mut TapMount, window, _| {
                    if !window.is_window_active() {
                        let mut tap = mount.state.borrow_mut();
                        tap.cancel();
                        tap.touch = None;
                    }
                });
            TapMount {
                state_key: mount_key,
                state,
                _activation: activation,
            }
        });
        let state = entity.read(cx).state.clone();
        {
            let mut tap = state.borrow_mut();
            tap.enabled = true;
            tap.press = Some(self.press.clone());
            if self.repeat.is_none() {
                tap.stop_repeat();
            }
            tap.repeat = self.repeat;
        }
        register_button_gesture(&state_key, &state);
        let tracking = state.clone();
        let listeners = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                let state = tracking.clone();
                let touch_hitbox = hitbox.clone();
                window.on_mouse_event(move |event: &TouchEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let mut should_start_repeat = false;
                    {
                        let mut tap = state.borrow_mut();
                        if event.phase == TouchPhase::Started {
                            // A parent Swipe may have consumed the previous
                            // contact's move/end before this observer saw it.
                            if touch_hitbox.is_hovered(window) {
                                tap.touch_down(event.id, position(event.position));
                                should_start_repeat = tap.repeat.is_some();
                            }
                        } else if tap.touch == Some(event.id) {
                            match event.phase {
                                TouchPhase::Moved => {
                                    tap.motion(position(event.position));
                                    if !touch_hitbox.is_hovered(window) {
                                        tap.stop_repeat();
                                    }
                                }
                                TouchPhase::Cancelled => {
                                    tap.cancel();
                                    tap.touch = None;
                                }
                                TouchPhase::Ended => {
                                    let was_repeated = tap.repeated;
                                    tap.stop_repeat();
                                    tap.motion(position(event.position));
                                    tap.touch = None;
                                    if was_repeated {
                                        tap.down = None;
                                        window.prevent_default();
                                    }
                                }
                                TouchPhase::Started => {}
                            }
                        }
                    }
                    if should_start_repeat {
                        start_repeat(&state, cx);
                    }
                });
                let state = tracking.clone();
                let lp_hitbox = hitbox.clone();
                window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let tap = state.borrow();
                    let active_repeat = tap.repeat.is_some()
                        && !tap.dragged
                        && lp_hitbox.is_hovered(window)
                        && (tap.touch.is_some() || tap.down.is_some());
                    if active_repeat {
                        cx.stop_propagation();
                        if tap.repeated && event.phase == TouchPhase::Started {
                            window.prevent_default();
                        }
                    }
                });
                let state = tracking.clone();
                let down_hitbox = hitbox.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture
                        && event.button == MouseButton::Left
                        && down_hitbox.is_hovered(window)
                    {
                        let from_touch = window.last_input_was_touch();
                        let should_start_repeat = {
                            let mut tap = state.borrow_mut();
                            if from_touch && tap.repeated {
                                return;
                            }
                            tap.down(position(event.position), event.click_count);
                            !from_touch && tap.repeat.is_some()
                        };
                        if should_start_repeat {
                            start_repeat(&state, cx);
                        }
                    }
                });
                let state = tracking.clone();
                let move_hitbox = hitbox.clone();
                let window_drag = self.window_drag;
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
                    if phase == DispatchPhase::Capture {
                        let mut state = state.borrow_mut();
                        if state.down.is_some() && event.pressed_button != Some(MouseButton::Left) {
                            state.cancel();
                        } else if window_drag
                            && !window.is_fullscreen()
                            && state.touch.is_none()
                            && event.pressed_button == Some(MouseButton::Left)
                            && state.down.is_some_and(|down| {
                                moved_window_drag(down, position(event.position))
                            })
                        {
                            state.cancel();
                            drop(state);
                            #[cfg(target_os = "macos")]
                            crate::native::start_window_drag(window);
                            #[cfg(not(target_os = "macos"))]
                            window.start_window_move();
                        } else {
                            state.motion(position(event.position));
                            if state.down.is_some() && !move_hitbox.is_hovered(window) {
                                state.stop_repeat();
                            }
                        }
                    }
                });
                let state = tracking.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let mut tap = state.borrow_mut();
                        tap.stop_repeat();
                        tap.motion(position(event.position));
                    }
                });
                let state = tracking.clone();
                window.on_mouse_event(move |_: &MouseExitEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        let mut tap = state.borrow_mut();
                        if tap.down.is_some() {
                            tap.stop_repeat();
                        }
                    }
                });
                let state = tracking.clone();
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        let mut tap = state.borrow_mut();
                        if tap.repeat_task.is_some() {
                            if tap.touch.is_some() {
                                tap.cancel();
                            } else {
                                tap.stop_repeat();
                            }
                        }
                    }
                });
                let state = tracking.clone();
                window.on_key_event(move |event: &KeyDownEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture && event.keystroke.key == "escape" {
                        state.borrow_mut().cancel();
                    }
                });
            },
        )
        .absolute()
        .size_full();
        let element = self.element.relative().child(listeners);
        if self.attach_click {
            let press = self.press;
            let double = self.double;
            element.on_click(move |event: &ClickEvent, window, cx| {
                handle_click_with_state(&state, event, &press, double.as_ref(), window, cx);
            })
        } else {
            element
        }
    }
}

/// How a Swipe maps a pointer displacement onto its draft field.
#[derive(Clone, Copy, Debug)]
pub struct SwipeProps {
    pub min: f64,
    pub max: f64,
    pub horizontal: bool,
    pub distance: f64,
    pub track: bool,
    pub continuous: bool,
    pub active: Option<Field>,
}
#[derive(Default, Debug)]
struct SwipeState {
    down: Option<Position>,
    start: f64,
    bounds: Option<(Position, (f64, f64))>,
    last: Option<f64>,
    claimed: bool,
    moved: bool,
    cancelled: bool,
    touch: Option<TouchId>,
}
impl SwipeState {
    fn track_value(at: Position, origin: Position, size: (f64, f64), props: SwipeProps) -> f64 {
        let (width, height) = size;
        let span = if props.horizontal { width } else { height };
        let fraction = if span.is_finite() && span > 0.0 {
            if props.horizontal {
                ((at.0 - origin.0) / span).clamp(0.0, 1.0)
            } else {
                (1.0 - (at.1 - origin.1) / span).clamp(0.0, 1.0)
            }
        } else {
            0.0
        };
        (props.min + fraction * (props.max - props.min)).clamp(props.min, props.max)
    }
    fn begin(&mut self, at: Position, value: f64) {
        self.down = Some(at);
        self.start = value;
        self.bounds = None;
        self.last = None;
        self.claimed = false;
        self.moved = false;
        self.cancelled = false;
        self.touch = None;
    }
    fn begin_track(
        &mut self,
        at: Position,
        origin: Position,
        size: (f64, f64),
        props: SwipeProps,
    ) -> f64 {
        let value = Self::track_value(at, origin, size, props);
        self.down = Some(at);
        self.start = value;
        self.bounds = Some((origin, size));
        self.last = Some(value);
        self.claimed = true;
        self.moved = true;
        self.cancelled = false;
        self.touch = None;
        value
    }
    fn change(&mut self, at: Position, props: SwipeProps) -> Option<f64> {
        let down = self.down?;
        if props.track {
            let (origin, size) = self.bounds?;
            if !self.claimed {
                return None;
            }
            let value = Self::track_value(at, origin, size, props);
            if self.last == Some(value) {
                return None;
            }
            self.last = Some(value);
            return Some(value);
        }
        self.moved |= moved(down, at);
        let (main, cross) = if props.horizontal {
            (at.0 - down.0, at.1 - down.1)
        } else {
            (down.1 - at.1, at.0 - down.0)
        };
        if !self.claimed && main.abs() > SLOP && main.abs() > cross.abs() {
            self.claimed = true;
        }
        self.claimed.then(|| {
            (self.start + main / props.distance * (props.max - props.min))
                .clamp(props.min, props.max)
        })
    }
    fn cancel(&mut self) -> bool {
        self.cancelled |= self.down.is_some();
        self.end()
    }
    fn end(&mut self) -> bool {
        self.down = None;
        self.bounds = None;
        self.last = None;
        std::mem::take(&mut self.claimed)
    }
}
struct SwipeMount {
    state: Rc<RefCell<SwipeState>>,
    active: Rc<dyn Fn(bool)>,
    _activation: Subscription,
}
impl SwipeMount {
    fn cancel(&self) {
        if self.state.borrow_mut().cancel() {
            (self.active)(false);
        }
    }
}
impl Drop for SwipeMount {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// A drag end commits its value once; continuous previews have already run
/// the primary action. Direct edits use the non-continuous path.
fn commit_swipe(
    continuous: bool,
    action: impl FnOnce(),
    commit: impl FnOnce(),
    release: impl FnOnce(),
) {
    if !continuous {
        action();
    }
    commit();
    release();
}

#[derive(Clone)]
struct SwipeBinding {
    c: Ctx,
    field: Field,
    props: SwipeProps,
    action: Option<Act>,
    commit: Option<Act>,
}
impl SwipeBinding {
    fn active(&self, active: bool) {
        if let Some(field) = self.props.active
            && self.c.read(field) != Value::Bool(active)
        {
            self.c.write(field, Value::Bool(active));
        }
    }
    fn preview(&self, value: f64) {
        let old = self.c.read(self.field);
        let value = crate::behaviors::like(&old, value);
        if old != value && self.c.write(self.field, value) && self.props.continuous {
            self.action();
        }
    }
    fn preview_initial(&self, value: f64) {
        let old = self.c.read(self.field);
        let value = crate::behaviors::like(&old, value);
        let _ = self.c.write(self.field, value);
        if self.props.continuous {
            self.action();
        }
    }
    fn action(&self) {
        if let Some(action) = &self.action {
            action(&self.c);
        }
    }
    fn finish(&self) {
        // Keep Watch(!active) from restoring a stale engine value between
        // the final preview and its actions. The recognizer was ended first,
        // so actions that synchronously rebuild cannot commit twice.
        self.commit(self.props.continuous, || self.active(false));
    }
    fn commit(&self, continuous: bool, release: impl FnOnce()) {
        commit_swipe(
            continuous,
            || self.action(),
            || {
                if let Some(commit) = &self.commit {
                    commit(&self.c);
                }
            },
            release,
        );
    }
    fn set_number(&self, value: f64) {
        if value.is_finite() {
            let value = crate::behaviors::like(
                &self.c.read(self.field),
                value.clamp(self.props.min, self.props.max),
            );
            if self.c.write(self.field, value) {
                // Programmatic changes are a complete edit, not a drag preview.
                self.commit(false, || {});
            }
        }
    }
}
#[derive(IntoElement)]
struct Swipe {
    key: ElementId,
    binding: SwipeBinding,
    content: Vec<El>,
}
impl RenderOnce for Swipe {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let grow = self.binding.c.grow();
        let binding = self.binding;
        let initial = binding.clone();
        let entity = window.use_keyed_state(self.key.clone(), cx, move |window, cx| {
            initial.active(false);
            let activation =
                cx.observe_window_activation(window, |mount: &mut SwipeMount, window, _| {
                    if !window.is_window_active() {
                        mount.cancel();
                    }
                });
            SwipeMount {
                state: Rc::new(RefCell::new(SwipeState::default())),
                active: Rc::new(move |active| initial.active(active)),
                _activation: activation,
            }
        });
        let state = entity.read(cx).state.clone();
        if !binding.c.enabled() {
            entity.read(cx).cancel();
        }
        let enabled = binding.c.enabled();
        let listeners = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                if !enabled {
                    return;
                }
                let origin = (f64::from(bounds.origin.x), f64::from(bounds.origin.y));
                let size = (f64::from(bounds.size.width), f64::from(bounds.size.height));
                let touch_state = state.clone();
                let touch_binding = binding.clone();
                let touch_hitbox = hitbox.clone();
                window.on_mouse_event(move |event: &TouchEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    if event.phase == TouchPhase::Started {
                        if touch_state.borrow().touch.is_none() && touch_hitbox.is_hovered(window) {
                            if touch_binding.props.track {
                                let v0 = {
                                    let mut drag = touch_state.borrow_mut();
                                    let value = drag.begin_track(
                                        position(event.position),
                                        origin,
                                        size,
                                        touch_binding.props,
                                    );
                                    drag.touch = Some(event.id);
                                    value
                                };
                                window.prevent_default();
                                cx.stop_propagation();
                                touch_binding.active(true);
                                touch_binding.preview_initial(v0);
                                return;
                            }
                            let mut drag = touch_state.borrow_mut();
                            drag.begin(
                                position(event.position),
                                crate::value::as_f64(&touch_binding.c.read(touch_binding.field)),
                            );
                            drag.touch = Some(event.id);
                        }
                        // Observe the contact; do not claim a tap or a cross-axis scroll.
                        return;
                    }
                    if touch_state.borrow().touch != Some(event.id) {
                        return;
                    }
                    if touch_state.borrow().cancelled {
                        if matches!(event.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                            let mut drag = touch_state.borrow_mut();
                            drag.touch = None;
                            drag.cancelled = false;
                        }
                        window.prevent_default();
                        cx.stop_propagation();
                        return;
                    }
                    if event.phase == TouchPhase::Cancelled {
                        let claimed = touch_state.borrow_mut().cancel();
                        touch_state.borrow_mut().touch = None;
                        touch_state.borrow_mut().cancelled = false;
                        if claimed {
                            touch_binding.active(false);
                        }
                        // Let GPUI send the native scroll cancellation, never a commit.
                        return;
                    }
                    let value = touch_state
                        .borrow_mut()
                        .change(position(event.position), touch_binding.props);
                    let ended = event.phase == TouchPhase::Ended;
                    let completed = if ended {
                        let completed = touch_state.borrow_mut().end();
                        touch_state.borrow_mut().touch = None;
                        completed
                    } else {
                        false
                    };
                    if let Some(value) = value {
                        window.prevent_default();
                        cx.stop_propagation();
                        // Some platforms coalesce all movement into the release.
                        // Lock Watch before the final draft write in that case too.
                        touch_binding.active(true);
                        touch_binding.preview(value);
                    }
                    if completed {
                        touch_binding.finish();
                    }
                });
                let (down, moving, up, escape) =
                    (state.clone(), state.clone(), state.clone(), state.clone());
                let (on_down, on_move, on_up, on_escape) = (
                    binding.clone(),
                    binding.clone(),
                    binding.clone(),
                    binding.clone(),
                );
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    if down.borrow_mut().end() {
                        on_down.active(false);
                    }
                    down.borrow_mut().cancelled = false;
                    if hitbox.is_hovered(window) {
                        if on_down.props.track {
                            let v0 = down.borrow_mut().begin_track(
                                position(event.position),
                                origin,
                                size,
                                on_down.props,
                            );
                            cx.stop_propagation();
                            on_down.active(true);
                            on_down.preview_initial(v0);
                        } else {
                            down.borrow_mut().begin(
                                position(event.position),
                                crate::value::as_f64(&on_down.c.read(on_down.field)),
                            );
                        }
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    if moving.borrow().touch.is_some() {
                        return;
                    }
                    if event.pressed_button != Some(MouseButton::Left) {
                        if moving.borrow_mut().cancel() {
                            on_move.active(false);
                        }
                        return;
                    }
                    let value = moving
                        .borrow_mut()
                        .change(position(event.position), on_move.props);
                    if let Some(value) = value {
                        cx.stop_propagation();
                        on_move.active(true);
                        on_move.preview(value);
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    if up.borrow().down.is_none() && !up.borrow().cancelled {
                        return;
                    }
                    // Escape, lost buttons and deactivation cancel the drag,
                    // not turn its eventual release into a descendant's click.
                    if up.borrow().cancelled {
                        up.borrow_mut().cancelled = false;
                        cx.stop_propagation();
                        return;
                    }
                    let value = up
                        .borrow_mut()
                        .change(position(event.position), on_up.props);
                    let claimed = up.borrow_mut().end();
                    if up.borrow().moved {
                        cx.stop_propagation();
                    }
                    if claimed {
                        cx.stop_propagation();
                        on_up.active(true);
                        if let Some(value) = value {
                            on_up.preview(value);
                        }
                        on_up.finish();
                    }
                });
                window.on_key_event(move |event: &KeyDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture
                        && event.keystroke.key == "escape"
                        && escape.borrow_mut().cancel()
                    {
                        on_escape.active(false);
                        cx.stop_propagation();
                    }
                });
            },
        )
        .absolute()
        .size_full();
        // Register capture before descendants: a claimed swipe consumes the
        // release before a nested Button can synthesize a click.
        let element = div()
            .id(self.key)
            .relative()
            .flex()
            .flex_col()
            .child(listeners)
            .children(self.content);
        grow.apply(element)
    }
}

/// A session-backed, axis-locked drag with an optional end-only action.
#[allow(clippy::too_many_arguments)]
pub fn swipe(
    c: &Ctx,
    id: &'static str,
    label: String,
    field: Field,
    props: SwipeProps,
    action: Option<Act>,
    commit: Option<Act>,
    content: Vec<El>,
) -> El {
    let binding = SwipeBinding {
        c: c.without_recording(),
        field,
        props,
        action,
        commit,
    };
    let set = binding.clone();
    let edit = binding.clone();
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "swipe",
        label,
        value: Some(crate::value::number(crate::value::as_f64(&c.read(field)))),
        enabled: c.enabled(),
        actions: Actions {
            set_number: Some(Rc::new(move |value| set.set_number(value))),
            edit: Some(Rc::new(move |text| {
                if let Ok(value) = text.parse() {
                    edit.set_number(value);
                }
            })),
            ..Actions::default()
        },
    });
    Swipe {
        key: c.element_id(id),
        binding,
        content,
    }
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn props() -> SwipeProps {
        SwipeProps {
            min: 0.0,
            max: 100.0,
            distance: 300.0,
            horizontal: false,
            track: false,
            continuous: false,
            active: None,
        }
    }
    #[test]
    fn tap_waits_but_double_never_fires_main() {
        let mut tap = TapState::default();
        tap.down((0.0, 0.0), 1);
        assert_eq!(tap.click(false, 1), TapClick::Wait);
        tap.down((0.0, 0.0), 2);
        assert!(!tap.expire(), "second down cancels the pending single");
        assert_eq!(tap.click(false, 2), TapClick::Double);
        assert!(!tap.expire());
        tap.down((0.0, 0.0), 3);
        assert_eq!(tap.click(false, 3), TapClick::Wait);
        assert!(tap.expire());
        assert!(!tap.expire());
    }
    #[test]
    fn drag_cancel_and_keyboard_do_not_wait() {
        let mut tap = TapState::default();
        tap.down((0.0, 0.0), 1);
        tap.motion((11.0, 0.0));
        tap.motion((0.0, 0.0));
        assert_eq!(tap.click(false, 1), TapClick::Ignore);
        assert_eq!(tap.click(true, 1), TapClick::Main);
        tap.down((0.0, 0.0), 1);
        assert_eq!(tap.click(false, 1), TapClick::Wait);
        tap.cancel();
        assert!(!tap.expire());
    }
    #[test]
    fn repeat_config_defaults_and_tap_state_suppresses_post_repeat_click() {
        let fallback = RepeatConfig::from_secs(0.0, f64::NAN);
        assert_eq!(
            fallback.delay,
            Duration::from_secs_f64(DEFAULT_REPEAT_DELAY)
        );
        assert_eq!(
            fallback.interval,
            Duration::from_secs_f64(DEFAULT_REPEAT_INTERVAL)
        );
        let custom = RepeatConfig::from_secs(0.4, 0.08);
        assert_eq!(custom.delay, Duration::from_millis(400));
        assert_eq!(custom.interval, Duration::from_millis(80));

        let mut tap = TapState::default();
        tap.down((0.0, 0.0), 1);
        assert!(tap.consume_single_click(false));

        tap.down((0.0, 0.0), 1);
        tap.repeated = true;
        assert!(
            !tap.consume_single_click(false),
            "release after repeat must not fire an extra click"
        );
        assert!(
            tap.consume_single_click(true),
            "keyboard activation always fires once"
        );
        tap.down((0.0, 0.0), 1);
        assert!(tap.consume_single_click(false));
    }
    #[test]
    fn swipe_threshold_dominance_and_axis_signs() {
        let mut drag = SwipeState::default();
        drag.begin((0.0, 0.0), 50.0);
        assert_eq!(drag.change((0.0, -10.0), props()), None);
        assert_eq!(drag.change((20.0, -20.0), props()), None);
        assert_eq!(drag.change((40.0, -20.0), props()), None);
        assert_eq!(drag.change((0.0, -30.0), props()), Some(60.0));
        assert!(drag.claimed);
        assert_eq!(drag.change((900.0, -60.0), props()), Some(70.0));
        assert!(drag.end());
        assert!(!drag.end(), "cancel/end is idempotent");
        let horizontal = SwipeProps {
            horizontal: true,
            ..props()
        };
        drag.begin((0.0, 0.0), 50.0);
        assert_eq!(drag.change((30.0, 0.0), horizontal), Some(60.0));
        assert_eq!(drag.change((-30.0, 0.0), horizontal), Some(40.0));
    }
    #[test]
    fn swipe_locked_origin_clamps_and_cancels_without_commit() {
        let mut drag = SwipeState::default();
        drag.begin((100.0, 100.0), 30.0);
        assert_eq!(drag.change((100.0, -200.0), props()), Some(100.0));
        assert_eq!(drag.change((100.0, 400.0), props()), Some(0.0));
        assert_eq!(drag.change((100.0, 70.0), props()), Some(40.0));
        assert!(drag.end());
        assert_eq!(drag.change((100.0, 0.0), props()), None);
        drag.begin((0.0, 0.0), 70.0);
        assert!(!drag.end(), "an unrecognized touch never commits");
    }
    #[test]
    fn swipe_track_claims_on_press_maps_bounds_and_commits_pure_clicks() {
        let horizontal = SwipeProps {
            horizontal: true,
            track: true,
            ..props()
        };
        let vertical = SwipeProps {
            horizontal: false,
            track: true,
            ..props()
        };
        let mut drag = SwipeState::default();
        let v0 = drag.begin_track((60.0, 20.0), (10.0, 10.0), (200.0, 40.0), horizontal);
        assert!((v0 - 25.0).abs() < 1e-9);
        assert!(drag.claimed);
        // Pure click without movement still ends as claimed.
        assert!(drag.end());
        assert!(!drag.end());

        let v1 = drag.begin_track((60.0, 20.0), (10.0, 10.0), (200.0, 40.0), vertical);
        assert!((v1 - 75.0).abs() < 1e-9);
        assert_eq!(drag.change((60.0, 50.0), vertical), Some(0.0));
        assert_eq!(drag.change((60.0, -40.0), vertical), Some(100.0));
        assert_eq!(drag.change((60.0, -80.0), vertical), None);
        assert!(drag.cancel());
        assert!(!drag.end());
    }
    #[test]
    fn commit_policy_keeps_continuous_end_separate_from_direct_edits() {
        let calls = RefCell::new(Vec::new());
        commit_swipe(
            true,
            || calls.borrow_mut().push("action"),
            || calls.borrow_mut().push("commit"),
            || calls.borrow_mut().push("release"),
        );
        assert_eq!(*calls.borrow(), ["commit", "release"]);
        calls.borrow_mut().clear();
        commit_swipe(
            false,
            || calls.borrow_mut().push("action"),
            || calls.borrow_mut().push("commit"),
            || calls.borrow_mut().push("release"),
        );
        assert_eq!(*calls.borrow(), ["action", "commit", "release"]);
    }
    #[test]
    fn unmount_and_cancel_clear_active_exactly_once() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let observed = events.clone();
        let mount = SwipeMount {
            state: Rc::new(RefCell::new(SwipeState::default())),
            active: Rc::new(move |active| observed.borrow_mut().push(active)),
            _activation: Subscription::new(|| {}),
        };
        mount.state.borrow_mut().begin((0.0, 0.0), 50.0);
        mount.state.borrow_mut().change((0.0, -30.0), props());
        mount.cancel();
        mount.cancel();
        assert_eq!(*events.borrow(), [false]);
        mount.state.borrow_mut().begin((0.0, 0.0), 50.0);
        mount.state.borrow_mut().change((0.0, -30.0), props());
        drop(mount);
        assert_eq!(*events.borrow(), [false, false]);
    }
    #[test]
    fn cancelled_and_cross_axis_drags_cannot_become_nested_clicks() {
        let mut drag = SwipeState::default();
        drag.begin((0.0, 0.0), 50.0);
        assert_eq!(drag.change((40.0, 1.0), props()), None);
        assert!(drag.moved);
        assert!(!drag.end());
        drag.begin((0.0, 0.0), 50.0);
        drag.change((0.0, -30.0), props());
        assert!(drag.cancel());
        assert!(drag.cancelled);
        assert_eq!(drag.change((0.0, 0.0), props()), None);
        drag.begin((0.0, 0.0), 50.0);
        assert!(!drag.cancelled);
        assert!(!drag.moved);
    }
}

#[cfg(all(test, feature = "test-support"))]
mod touch_dispatch_tests {
    use super::*;
    use gpui::{Context, InputEvent, Render, TestAppContext, WindowHandle, point, px};
    use std::cell::Cell;

    struct ButtonHarness {
        main: Rc<Cell<usize>>,
        double: Rc<Cell<usize>>,
    }
    impl Render for ButtonHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let main = self.main.clone();
            let double = self.double.clone();
            ButtonGesture {
                key: "tap-state".into(),
                state_key: "test/tap-state".into(),
                element: div().id("tap-button").w(px(200.)).h(px(100.)),
                press: Rc::new(move |_| main.set(main.get() + 1)),
                double: Some(Rc::new(move |_| double.set(double.get() + 1))),
                window_drag: false,
                repeat: None,
                attach_click: true,
            }
        }
    }
    fn contact(
        window: WindowHandle<ButtonHarness>,
        cx: &mut TestAppContext,
        id: u64,
        phase: TouchPhase,
        x: f32,
    ) {
        // Match the platform callback: do not hold the root entity's update
        // lease while native click listeners update that same entity.
        gpui::AnyWindowHandle::from(window)
            .update(cx, |_, window, cx| {
                window.dispatch_event(
                    TouchEvent {
                        id: TouchId(id),
                        phase,
                        position: point(px(x), px(20.)),
                        predicted_position: None,
                        force: None,
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();
        cx.run_until_parked();
    }
    fn clock(cx: &mut TestAppContext, millis: u64) {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(millis));
        cx.run_until_parked();
    }
    #[gpui::test]
    fn raw_touch_button_waits_and_double_excludes_main(cx: &mut TestAppContext) {
        let main = Rc::new(Cell::new(0));
        let double = Rc::new(Cell::new(0));
        let window = cx.add_window({
            let (main, double) = (main.clone(), double.clone());
            move |_, _| ButtonHarness { main, double }
        });
        contact(window, cx, 1, TouchPhase::Started, 20.);
        contact(window, cx, 1, TouchPhase::Ended, 20.);
        assert_eq!(main.get(), 0);
        clock(cx, 100);
        contact(window, cx, 2, TouchPhase::Started, 20.);
        clock(cx, 100);
        contact(window, cx, 2, TouchPhase::Ended, 20.);
        clock(cx, 500);
        assert_eq!((main.get(), double.get()), (0, 1));
    }
    #[gpui::test]
    fn raw_touch_button_drag_preserves_native_stop_fling_tap(cx: &mut TestAppContext) {
        let main = Rc::new(Cell::new(0));
        let double = Rc::new(Cell::new(0));
        let window = cx.add_window({
            let (main, double) = (main.clone(), double.clone());
            move |_, _| ButtonHarness { main, double }
        });
        contact(window, cx, 1, TouchPhase::Started, 20.);
        contact(window, cx, 1, TouchPhase::Moved, 50.);
        contact(window, cx, 1, TouchPhase::Ended, 20.);
        clock(cx, 500);
        assert_eq!((main.get(), double.get()), (0, 0));
        // This harness contains only a Button, no Swipe recognizer. Its
        // unclaimed pan uses GPUI's normal fling; the next contact stops it.
        contact(window, cx, 2, TouchPhase::Started, 20.);
        contact(window, cx, 2, TouchPhase::Ended, 20.);
        clock(cx, 500);
        assert_eq!((main.get(), double.get()), (0, 0));
        contact(window, cx, 3, TouchPhase::Started, 20.);
        contact(window, cx, 3, TouchPhase::Ended, 20.);
        clock(cx, 500);
        assert_eq!((main.get(), double.get()), (1, 0));
    }
    #[gpui::test]
    fn raw_touch_single_button_fires_only_after_the_interval(cx: &mut TestAppContext) {
        let main = Rc::new(Cell::new(0));
        let double = Rc::new(Cell::new(0));
        let window = cx.add_window({
            let (main, double) = (main.clone(), double.clone());
            move |_, _| ButtonHarness { main, double }
        });
        contact(window, cx, 1, TouchPhase::Started, 20.);
        contact(window, cx, 1, TouchPhase::Ended, 20.);
        assert_eq!(main.get(), 0);
        clock(cx, 399);
        assert_eq!(main.get(), 0);
        clock(cx, 2);
        assert_eq!((main.get(), double.get()), (1, 0));
    }

    struct RepeatHarness {
        enabled: bool,
        repeat: bool,
        count: Rc<Cell<usize>>,
    }
    impl Render for RepeatHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let state_key = "test/repeat-btn#tap".to_string();
            let base = div().id("repeat-btn").w(px(120.)).h(px(40.));
            if !self.enabled {
                cancel_button_gesture(&state_key);
                return base.into_any_element();
            }
            let count = self.count.clone();
            let press: Press = Rc::new(move |_| count.set(count.get() + 1));
            if !self.repeat {
                cancel_button_gesture(&state_key);
                return base
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        press(cx);
                    })
                    .into_any_element();
            }
            ButtonGesture {
                key: "repeat-btn#tap".into(),
                state_key,
                element: base,
                press,
                double: None,
                window_drag: false,
                repeat: Some(RepeatConfig::from_secs(
                    DEFAULT_REPEAT_DELAY,
                    DEFAULT_REPEAT_INTERVAL,
                )),
                attach_click: true,
            }
            .into_any_element()
        }
    }

    #[gpui::test]
    fn mouse_repeat_fires_on_hold_and_suppresses_release_click(cx: &mut TestAppContext) {
        use gpui::Modifiers;

        let count = Rc::new(Cell::new(0));
        let window = cx.add_window({
            let count = count.clone();
            move |_, _| RepeatHarness {
                enabled: true,
                repeat: true,
                count,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        let inside = point(px(40.), px(20.));
        let outside = point(px(200.), px(20.));

        // 1. Short click (< 350ms) fires exactly once on release.
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: inside,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        clock(cx, 120);
        assert_eq!(count.get(), 0);
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: inside,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        clock(cx, 500);
        assert_eq!(count.get(), 1);

        // 2. Hold past delay (350ms) + two intervals (100ms each) = 3 fires;
        //    release must not add a 4th click.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: inside,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        clock(cx, 340);
        assert_eq!(count.get(), 1);
        clock(cx, 20);
        assert_eq!(count.get(), 2);
        clock(cx, 100);
        assert_eq!(count.get(), 3);
        clock(cx, 100);
        assert_eq!(count.get(), 4);
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: inside,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        clock(cx, 300);
        assert_eq!(count.get(), 4);

        // 3. Moving pointer outside button bounds immediately stops repeat.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: inside,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        clock(cx, 360);
        assert_eq!(count.get(), 5);
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseMoveEvent {
                    position: outside,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        clock(cx, 400);
        assert_eq!(count.get(), 5);
    }

    #[gpui::test]
    fn touch_repeat_and_disable_while_held_stop_cleanly(cx: &mut TestAppContext) {
        let count = Rc::new(Cell::new(0));
        let window = cx.add_window({
            let count = count.clone();
            move |_, _| RepeatHarness {
                enabled: true,
                repeat: true,
                count,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        let send_touch = |cx: &mut TestAppContext, id: u64, phase: TouchPhase, x: f32| {
            cx.update_window(handle, |_, window, cx| {
                window.dispatch_event(
                    TouchEvent {
                        id: TouchId(id),
                        phase,
                        position: point(px(x), px(20.)),
                        predicted_position: None,
                        force: None,
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();
            cx.run_until_parked();
        };

        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();

        // Touch hold across both repeat delay (350ms) and GPUI long-press (500ms).
        send_touch(cx, 1, TouchPhase::Started, 40.);
        clock(cx, 360);
        assert_eq!(count.get(), 1);
        clock(cx, 200);
        assert_eq!(count.get(), 3);
        send_touch(cx, 1, TouchPhase::Ended, 40.);
        clock(cx, 300);
        assert_eq!(
            count.get(),
            3,
            "touch release after repeat must not synthesize an extra click"
        );

        // Disabling the button mid-hold cancels the repeat task immediately even
        // though the disabled branch skips mounting ButtonGesture.
        send_touch(cx, 2, TouchPhase::Started, 40.);
        clock(cx, 360);
        assert_eq!(count.get(), 4);
        window
            .update(cx, |view, _, cx| {
                view.enabled = false;
                cx.notify();
            })
            .unwrap();
        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        clock(cx, 500);
        assert_eq!(
            count.get(),
            4,
            "repeat must stop immediately once enabled becomes false"
        );
    }
}
