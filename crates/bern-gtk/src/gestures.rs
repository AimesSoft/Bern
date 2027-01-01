//! GTK event adapters. Native buttons still own keyboard, accessibility,
//! focus and pressed visuals; pointer arbitration only changes their actions.
use crate::features::GestureProps;
use crate::gesture_state::{Drag, Tap, Taps, finish_swipe};
use crate::protocol::Value;
use crate::reactive::{effect, on_cleanup, untrack};
use crate::value::truthy;
use crate::widgets::Bound;
use crate::{Ctx, Get};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

type Run = Option<Rc<dyn Fn()>>;
type DragUpdate = Rc<dyn Fn(&gtk::GestureDrag, f64, f64)>;

pub(crate) const DEFAULT_REPEAT_DELAY: f64 = 0.35;
pub(crate) const DEFAULT_REPEAT_INTERVAL: f64 = 0.10;

pub(crate) struct RepeatConfig {
    pub read_reactive: Rc<dyn Fn() -> bool>,
    pub read_now: Rc<dyn Fn() -> bool>,
    pub delay: Duration,
    pub interval: Duration,
}

pub(crate) fn repeat_config(
    ctx: &Ctx,
    repeat: &Option<Get>,
    delay: Option<f64>,
    interval: Option<f64>,
) -> Option<RepeatConfig> {
    let get = repeat.as_ref()?;
    let at_reactive = ctx.clone();
    let get_reactive = Rc::clone(get);
    let read_reactive = Rc::new(move || truthy(&get_reactive(&at_reactive)));
    let at_now = ctx.clone();
    let get_now = Rc::clone(get);
    let read_now = Rc::new(move || untrack(|| truthy(&get_now(&at_now))));
    let delay_secs = delay
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(DEFAULT_REPEAT_DELAY);
    let interval_secs = interval
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(DEFAULT_REPEAT_INTERVAL);
    Some(RepeatConfig {
        read_reactive,
        read_now,
        delay: Duration::from_secs_f64(delay_secs).max(Duration::from_millis(1)),
        interval: Duration::from_secs_f64(interval_secs).max(Duration::from_millis(1)),
    })
}

fn pointer_in_button(button: &gtk::Button, x: f64, y: f64) -> bool {
    let Some(native) = button.native() else {
        return false;
    };
    let (left, top) = native.surface_transform();
    let root: gtk::Widget = native.upcast();
    let Some(point) = root.compute_point(
        button,
        &gtk::graphene::Point::new((x - left) as f32, (y - top) as f32),
    ) else {
        return false;
    };
    let (lx, ly) = (f64::from(point.x()), f64::from(point.y()));
    let (w, h) = (f64::from(button.width()), f64::from(button.height()));
    lx >= 0.0 && ly >= 0.0 && lx <= w && ly <= h
}

fn run(action: &Run) {
    if let Some(action) = action {
        action();
    }
}

fn stop_timer(timer: &RefCell<Option<glib::SourceId>>) {
    if let Some(timer) = timer.borrow_mut().take() {
        timer.remove();
    }
}

/// Cancels the native press without changing the button's keyboard activation.
pub(crate) fn deny_button(button: &gtk::Button) {
    let controllers = button.observe_controllers();
    for i in 0..controllers.n_items() {
        if let Some(gesture) = controllers
            .item(i)
            .and_then(|c| c.downcast::<gtk::Gesture>().ok())
        {
            gesture.reset();
        }
    }
}

pub(crate) fn button_clicks(
    win: &Rc<crate::windows::Win>,
    button: &gtk::Button,
    single: Run,
    double: Run,
    window_drag: Option<Rc<dyn Fn() -> bool>>,
    repeat: Option<RepeatConfig>,
) {
    let start_window_drag = |win_ref: &std::rc::Weak<crate::windows::Win>,
                             event: &gtk::gdk::Event,
                             x: f64,
                             y: f64|
     -> bool {
        let Some(win) = win_ref.upgrade() else {
            return false;
        };
        if win.window.is_fullscreen() {
            return false;
        }
        let Some(surface) = win.window.surface() else {
            return false;
        };
        let Ok(toplevel) = surface.downcast::<gtk::gdk::Toplevel>() else {
            return false;
        };
        let Some(device) = event.device() else {
            return false;
        };
        toplevel.begin_move(&device, gtk::gdk::BUTTON_PRIMARY as i32, x, y, event.time());
        crate::windows::schedule_x11_edge_snap_after_drag(&win);
        true
    };
    let Some(double) = double else {
        if let Some(repeat) = repeat {
            let win_ref = Rc::downgrade(win);
            let live = Rc::new(Cell::new(true));
            let pressing = Rc::new(Cell::new(false));
            let repeated = Rc::new(Cell::new(false));
            let denying = Rc::new(Cell::new(false));
            let press_gen = Rc::new(Cell::new(0u64));
            let origin = Rc::new(Cell::new(None::<(f64, f64)>));
            let is_touch = Rc::new(Cell::new(false));
            let sequence = Rc::new(RefCell::new(None::<gtk::gdk::EventSequence>));
            let timer = Rc::new(RefCell::new(None::<glib::SourceId>));
            let stop: Rc<dyn Fn()> = {
                let (pressing, repeated, press_gen, origin, is_touch, sequence, timer) = (
                    Rc::clone(&pressing),
                    Rc::clone(&repeated),
                    Rc::clone(&press_gen),
                    Rc::clone(&origin),
                    Rc::clone(&is_touch),
                    Rc::clone(&sequence),
                    Rc::clone(&timer),
                );
                Rc::new(move || {
                    let generation = press_gen.get().wrapping_add(1);
                    press_gen.set(generation);
                    pressing.set(false);
                    origin.set(None);
                    is_touch.set(false);
                    sequence.borrow_mut().take();
                    stop_timer(&timer);
                    if repeated.get() {
                        let repeated_reset = Rc::clone(&repeated);
                        let press_gen_reset = Rc::clone(&press_gen);
                        glib::idle_add_local_once(move || {
                            if press_gen_reset.get() == generation {
                                repeated_reset.set(false);
                            }
                        });
                    }
                })
            };
            {
                let read = Rc::clone(&repeat.read_reactive);
                let stop = Rc::clone(&stop);
                effect(move || {
                    if !read() {
                        stop();
                    }
                });
            }
            let events = gtk::EventControllerLegacy::new();
            events.set_propagation_phase(gtk::PropagationPhase::Capture);
            {
                let (
                    win_ref,
                    live,
                    pressing,
                    repeated,
                    denying,
                    press_gen,
                    origin,
                    is_touch,
                    sequence,
                    timer,
                    stop,
                    single,
                    read_now,
                ) = (
                    win_ref.clone(),
                    Rc::clone(&live),
                    Rc::clone(&pressing),
                    Rc::clone(&repeated),
                    Rc::clone(&denying),
                    Rc::clone(&press_gen),
                    Rc::clone(&origin),
                    Rc::clone(&is_touch),
                    Rc::clone(&sequence),
                    Rc::clone(&timer),
                    Rc::clone(&stop),
                    single.clone(),
                    Rc::clone(&repeat.read_now),
                );
                let delay = repeat.delay;
                let interval = repeat.interval;
                let weak = button.downgrade();
                events.connect_event(move |_, event| {
                    use gtk::gdk::EventType;
                    let Some(button) = weak.upgrade() else {
                        return glib::Propagation::Proceed;
                    };
                    let kind = event.event_type();
                    let touch = matches!(
                        kind,
                        EventType::TouchBegin
                            | EventType::TouchUpdate
                            | EventType::TouchEnd
                            | EventType::TouchCancel
                    );
                    if !touch && event.is_pointer_emulated() {
                        return glib::Propagation::Proceed;
                    }
                    let id = touch.then(|| event.event_sequence());
                    let primary = touch
                        || event
                            .downcast_ref::<gtk::gdk::ButtonEvent>()
                            .is_some_and(|e| e.button() == gtk::gdk::BUTTON_PRIMARY);
                    let (x, y) = event.position().unwrap_or_default();
                    match kind {
                        EventType::ButtonPress | EventType::TouchBegin => {
                            if !primary || pressing.get() {
                                if pressing.get() {
                                    stop();
                                }
                                return glib::Propagation::Proceed;
                            }
                            repeated.set(false);
                            stop();
                            if !live.get()
                                || !button.is_mapped()
                                || !button.is_sensitive()
                                || !read_now()
                            {
                                return glib::Propagation::Proceed;
                            }
                            let generation = press_gen.get().wrapping_add(1);
                            press_gen.set(generation);
                            pressing.set(true);
                            origin.set(Some((x, y)));
                            is_touch.set(touch);
                            *sequence.borrow_mut() = id;
                            let weak_delay = button.downgrade();
                            let win_delay = win_ref.clone();
                            let live_delay = Rc::clone(&live);
                            let pressing_delay = Rc::clone(&pressing);
                            let repeated_delay = Rc::clone(&repeated);
                            let denying_delay = Rc::clone(&denying);
                            let press_gen_delay = Rc::clone(&press_gen);
                            let timer_delay = Rc::clone(&timer);
                            let single_delay = single.clone();
                            let read_delay = Rc::clone(&read_now);
                            let source = glib::timeout_add_local_once(delay, move || {
                                timer_delay.borrow_mut().take();
                                let active = || {
                                    live_delay.get()
                                        && pressing_delay.get()
                                        && press_gen_delay.get() == generation
                                        && win_delay.upgrade().is_some_and(|w| w.window.is_active())
                                        && weak_delay
                                            .upgrade()
                                            .is_some_and(|b| b.is_mapped() && b.is_sensitive())
                                        && read_delay()
                                };
                                if !active() {
                                    pressing_delay.set(false);
                                    return;
                                }
                                let Some(button) = weak_delay.upgrade() else {
                                    pressing_delay.set(false);
                                    return;
                                };
                                repeated_delay.set(true);
                                denying_delay.set(true);
                                deny_button(&button);
                                denying_delay.set(false);
                                run(&single_delay);
                                if !active() {
                                    pressing_delay.set(false);
                                    return;
                                }
                                let weak_tick = weak_delay.clone();
                                let win_tick = win_delay.clone();
                                let live_tick = Rc::clone(&live_delay);
                                let pressing_tick = Rc::clone(&pressing_delay);
                                let press_gen_tick = Rc::clone(&press_gen_delay);
                                let timer_tick = Rc::clone(&timer_delay);
                                let single_tick = single_delay.clone();
                                let read_tick = Rc::clone(&read_delay);
                                let repeat_source = glib::timeout_add_local(interval, move || {
                                    let saved_id = timer_tick.borrow_mut().take();
                                    let still_valid = || {
                                        live_tick.get()
                                            && pressing_tick.get()
                                            && press_gen_tick.get() == generation
                                            && win_tick
                                                .upgrade()
                                                .is_some_and(|w| w.window.is_active())
                                            && weak_tick
                                                .upgrade()
                                                .is_some_and(|b| b.is_mapped() && b.is_sensitive())
                                            && read_tick()
                                    };
                                    if !still_valid() {
                                        pressing_tick.set(false);
                                        return glib::ControlFlow::Break;
                                    }
                                    run(&single_tick);
                                    if !still_valid() {
                                        pressing_tick.set(false);
                                        return glib::ControlFlow::Break;
                                    }
                                    if press_gen_tick.get() == generation
                                        && timer_tick.borrow().is_none()
                                    {
                                        if let Some(id) = saved_id {
                                            *timer_tick.borrow_mut() = Some(id);
                                        }
                                        glib::ControlFlow::Continue
                                    } else {
                                        glib::ControlFlow::Break
                                    }
                                });
                                *timer_delay.borrow_mut() = Some(repeat_source);
                            });
                            *timer.borrow_mut() = Some(source);
                        }
                        EventType::MotionNotify | EventType::TouchUpdate
                            if pressing.get()
                                && is_touch.get() == touch
                                && *sequence.borrow() == id =>
                        {
                            if !touch
                                && !event
                                    .modifier_state()
                                    .contains(gtk::gdk::ModifierType::BUTTON1_MASK)
                            {
                                stop();
                                return glib::Propagation::Proceed;
                            }
                            let threshold =
                                button.settings().gtk_dnd_drag_threshold().max(1) as f64;
                            let moved_too_far = origin
                                .get()
                                .is_some_and(|(ox, oy)| (x - ox).hypot(y - oy) > threshold);
                            if moved_too_far
                                || !pointer_in_button(&button, x, y)
                                || !button.is_sensitive()
                                || !read_now()
                            {
                                stop();
                            }
                        }
                        EventType::ButtonRelease | EventType::TouchEnd
                            if primary
                                && pressing.get()
                                && is_touch.get() == touch
                                && *sequence.borrow() == id =>
                        {
                            let was_repeated = repeated.get();
                            stop();
                            if was_repeated {
                                let generation = press_gen.get();
                                let repeated_reset = Rc::clone(&repeated);
                                let press_gen_reset = Rc::clone(&press_gen);
                                glib::idle_add_local_once(move || {
                                    if press_gen_reset.get() == generation {
                                        repeated_reset.set(false);
                                    }
                                });
                            }
                        }
                        EventType::TouchCancel
                            if pressing.get() && is_touch.get() && *sequence.borrow() == id =>
                        {
                            stop();
                            repeated.set(false);
                        }
                        EventType::GrabBroken | EventType::KeyPress => {
                            stop();
                            repeated.set(false);
                        }
                        _ => {}
                    }
                    glib::Propagation::Proceed
                });
            }
            button.add_controller(events);
            let controllers = button.observe_controllers();
            for i in 0..controllers.n_items() {
                if let Some(gesture) = controllers
                    .item(i)
                    .and_then(|c| c.downcast::<gtk::GestureClick>().ok())
                {
                    let stop = Rc::clone(&stop);
                    let denying = Rc::clone(&denying);
                    gesture.connect_cancel(move |_, _| {
                        if !denying.get() {
                            stop();
                        }
                    });
                }
            }
            {
                let stop = Rc::clone(&stop);
                let repeated = Rc::clone(&repeated);
                button.connect_activate(move |_| {
                    stop();
                    repeated.set(false);
                });
            }
            {
                let stop = Rc::clone(&stop);
                let repeated = Rc::clone(&repeated);
                button.connect_sensitive_notify(move |b| {
                    if !b.is_sensitive() {
                        stop();
                        repeated.set(false);
                    }
                });
            }
            {
                let stop = Rc::clone(&stop);
                let repeated = Rc::clone(&repeated);
                button.connect_unmap(move |_| {
                    stop();
                    repeated.set(false);
                });
            }
            let active_handler = {
                let stop = Rc::clone(&stop);
                let window = win.window.clone();
                let id = window.connect_is_active_notify(move |window| {
                    if !window.is_active() {
                        stop();
                    }
                });
                (window.downgrade(), RefCell::new(Some(id)))
            };
            {
                let live = Rc::clone(&live);
                let repeated = Rc::clone(&repeated);
                button.connect_clicked(move |_| {
                    if !live.get() || repeated.replace(false) {
                        return;
                    }
                    run(&single);
                });
            }
            on_cleanup(move || {
                live.set(false);
                stop();
                repeated.set(false);
                if let (Some(window), Some(id)) = (
                    active_handler.0.upgrade(),
                    active_handler.1.borrow_mut().take(),
                ) {
                    window.disconnect(id);
                }
            });
            return;
        }
        if let Some(window_drag) = window_drag {
            let win_ref = Rc::downgrade(win);
            let drag_origin = Rc::new(Cell::new(None::<(f64, f64)>));
            let dragged = Rc::new(Cell::new(false));
            let dragged_gen = Rc::new(Cell::new(0u64));
            let events = gtk::EventControllerLegacy::new();
            events.set_propagation_phase(gtk::PropagationPhase::Capture);
            {
                let drag_origin = Rc::clone(&drag_origin);
                let dragged = Rc::clone(&dragged);
                let dragged_gen = Rc::clone(&dragged_gen);
                let weak = button.downgrade();
                events.connect_event(move |_, event| {
                    use gtk::gdk::EventType;
                    let Some(button) = weak.upgrade() else {
                        return glib::Propagation::Proceed;
                    };
                    let (x, y) = event.position().unwrap_or_default();
                    match event.event_type() {
                        EventType::ButtonPress
                            if !event.is_pointer_emulated()
                                && event
                                    .downcast_ref::<gtk::gdk::ButtonEvent>()
                                    .is_some_and(|e| e.button() == gtk::gdk::BUTTON_PRIMARY) =>
                        {
                            dragged_gen.set(dragged_gen.get().wrapping_add(1));
                            dragged.set(false);
                            if win_ref.upgrade().is_some_and(|w| !w.window.is_fullscreen())
                                && window_drag()
                            {
                                drag_origin.set(Some((x, y)));
                            } else {
                                drag_origin.set(None);
                            }
                        }
                        EventType::MotionNotify => {
                            if !event
                                .modifier_state()
                                .contains(gtk::gdk::ModifierType::BUTTON1_MASK)
                            {
                                drag_origin.set(None);
                                return glib::Propagation::Proceed;
                            }
                            if let Some((ox, oy)) = drag_origin.get()
                                && (x - ox).hypot(y - oy) >= 4.0
                            {
                                drag_origin.set(None);
                                if window_drag() && start_window_drag(&win_ref, event, x, y) {
                                    dragged.set(true);
                                    let generation = dragged_gen.get().wrapping_add(1);
                                    dragged_gen.set(generation);
                                    let dragged_reset = Rc::clone(&dragged);
                                    let dragged_gen_reset = Rc::clone(&dragged_gen);
                                    glib::idle_add_local_once(move || {
                                        if dragged_gen_reset.get() == generation {
                                            dragged_reset.set(false);
                                        }
                                    });
                                    deny_button(&button);
                                    return glib::Propagation::Stop;
                                }
                            }
                        }
                        EventType::ButtonRelease => {
                            drag_origin.set(None);
                        }
                        EventType::GrabBroken | EventType::KeyPress => {
                            drag_origin.set(None);
                            dragged_gen.set(dragged_gen.get().wrapping_add(1));
                            dragged.set(false);
                        }
                        _ => {}
                    }
                    glib::Propagation::Proceed
                });
            }
            button.add_controller(events);
            {
                let drag_origin = Rc::clone(&drag_origin);
                let dragged = Rc::clone(&dragged);
                let dragged_gen = Rc::clone(&dragged_gen);
                button.connect_unmap(move |_| {
                    drag_origin.set(None);
                    dragged_gen.set(dragged_gen.get().wrapping_add(1));
                    dragged.set(false);
                });
            }
            if let Some(single) = single {
                button.connect_clicked(move |_| {
                    if dragged.replace(false) {
                        return;
                    }
                    single();
                });
            }
            return;
        }
        if let Some(single) = single {
            button.connect_clicked(move |_| single());
        }
        return;
    };
    let taps = Rc::new(RefCell::new(Taps::default()));
    let pointer = Rc::new(Cell::new(false));
    let contact = Rc::new(Cell::new(false));
    let sequence = Rc::new(RefCell::new(None::<gtk::gdk::EventSequence>));
    let timer = Rc::new(RefCell::new(None));
    let live = Rc::new(Cell::new(true));
    let drag_origin = Rc::new(Cell::new(None::<(f64, f64)>));
    let win_ref = Rc::downgrade(win);
    let cancel: Rc<dyn Fn()> = {
        let (taps, timer, pointer, contact, drag_origin) = (
            taps.clone(),
            timer.clone(),
            pointer.clone(),
            contact.clone(),
            drag_origin.clone(),
        );
        Rc::new(move || {
            taps.borrow_mut().cancel();
            pointer.set(false);
            contact.set(false);
            drag_origin.set(None);
            stop_timer(&timer);
        })
    };
    // A capture-phase observer does not compete with GTK's own click gesture.
    // It is installed after the native controller (GTK visits newest first),
    // so it sees the pointer before GtkButton emits clicked.
    let events = gtk::EventControllerLegacy::new();
    events.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (taps, pointer, contact, sequence, timer, single, cancel, drag_origin) = (
            taps.clone(),
            pointer.clone(),
            contact.clone(),
            sequence.clone(),
            timer.clone(),
            single.clone(),
            cancel.clone(),
            drag_origin.clone(),
        );
        let weak = button.downgrade();
        events.connect_event(move |_, event| {
            use gtk::gdk::EventType;
            let Some(button) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let kind = event.event_type();
            let touch = matches!(
                kind,
                EventType::TouchBegin
                    | EventType::TouchUpdate
                    | EventType::TouchEnd
                    | EventType::TouchCancel
            );
            let id = touch.then(|| event.event_sequence());
            let primary = touch
                || event
                    .downcast_ref::<gtk::gdk::ButtonEvent>()
                    .is_some_and(|e| e.button() == 1);
            let (x, y) = event.position().unwrap_or_default();
            match kind {
                EventType::ButtonPress | EventType::TouchBegin if primary && !contact.get() => {
                    pointer.set(true);
                    contact.set(true);
                    *sequence.borrow_mut() = id;
                    stop_timer(&timer);
                    if !touch
                        && !event.is_pointer_emulated()
                        && let Some(drag) = &window_drag
                        && win_ref.upgrade().is_some_and(|w| !w.window.is_fullscreen())
                        && drag()
                    {
                        drag_origin.set(Some((x, y)));
                    } else {
                        drag_origin.set(None);
                    }
                    let settings = button.settings();
                    let flush = taps.borrow_mut().press(
                        glib::monotonic_time() as u64 / 1000,
                        x,
                        y,
                        settings.gtk_double_click_time().max(1) as u64,
                        settings.gtk_double_click_distance().max(1) as f64,
                    );
                    if flush {
                        run(&single);
                    }
                }
                EventType::MotionNotify | EventType::TouchUpdate
                    if pointer.get() && *sequence.borrow() == id =>
                {
                    if !touch
                        && !event
                            .modifier_state()
                            .contains(gtk::gdk::ModifierType::BUTTON1_MASK)
                    {
                        drag_origin.set(None);
                    } else if !touch
                        && let Some((ox, oy)) = drag_origin.get()
                        && (x - ox).hypot(y - oy) >= 4.0
                    {
                        drag_origin.set(None);
                        if window_drag.as_ref().is_some_and(|drag| drag())
                            && start_window_drag(&win_ref, event, x, y)
                        {
                            cancel();
                            deny_button(&button);
                            return glib::Propagation::Stop;
                        }
                    }
                    let moved = taps.borrow_mut().moved(
                        x,
                        y,
                        button.settings().gtk_dnd_drag_threshold().max(1) as f64,
                    );
                    if moved {
                        stop_timer(&timer);
                        deny_button(&button);
                    }
                }
                EventType::ButtonRelease | EventType::TouchEnd
                    if primary && *sequence.borrow() == id =>
                {
                    contact.set(false);
                    drag_origin.set(None);
                    let (pointer, taps) = (pointer.clone(), taps.clone());
                    let generation = taps.borrow().generation;
                    // Clear after the native release handler has emitted clicked.
                    glib::idle_add_local_once(move || {
                        if taps.borrow().generation == generation {
                            pointer.set(false);
                        }
                    });
                }
                EventType::TouchCancel if *sequence.borrow() == id => {
                    cancel();
                    pointer.set(false);
                }
                EventType::KeyPress => {
                    cancel();
                    pointer.set(false);
                }
                _ => {}
            }
            glib::Propagation::Proceed
        });
    }
    button.add_controller(events);
    // Another gesture (notably an enclosing Swipe/scroll view) can revoke
    // the press. Neither the pending single nor the second tap may survive it.
    let controllers = button.observe_controllers();
    for i in 0..controllers.n_items() {
        if let Some(gesture) = controllers
            .item(i)
            .and_then(|c| c.downcast::<gtk::GestureClick>().ok())
        {
            let cancel = cancel.clone();
            gesture.connect_cancel(move |_, _| cancel());
        }
    }
    {
        let (pointer, cancel) = (pointer.clone(), cancel.clone());
        button.connect_activate(move |_| {
            pointer.set(false);
            cancel();
        });
    }
    {
        let (taps, timer, live, pointer) =
            (taps.clone(), timer.clone(), live.clone(), pointer.clone());
        button.connect_clicked(move |button| {
            if !live.get() {
                return;
            }
            if !pointer.replace(false) {
                taps.borrow_mut().cancel();
                stop_timer(&timer);
                run(&single);
                return;
            }
            let outcome = taps.borrow_mut().click();
            match outcome {
                Tap::Double => double(),
                Tap::Pending => {
                    let generation = taps.borrow().generation;
                    let (taps, single, timer_done, live) =
                        (taps.clone(), single.clone(), timer.clone(), live.clone());
                    let weak = button.downgrade();
                    let interval = button.settings().gtk_double_click_time().max(1) as u64;
                    *timer.borrow_mut() = Some(glib::timeout_add_local_once(
                        Duration::from_millis(interval),
                        move || {
                            timer_done.borrow_mut().take();
                            let outcome = taps.borrow_mut().expire(generation);
                            if outcome == Tap::Single
                                && live.get()
                                && weak
                                    .upgrade()
                                    .is_some_and(|b| b.is_mapped() && b.is_sensitive())
                            {
                                run(&single);
                            }
                        },
                    ));
                }
                _ => {}
            }
        });
    }
    {
        let cancel = cancel.clone();
        let pointer = pointer.clone();
        button.connect_unmap(move |_| {
            cancel();
            pointer.set(false);
        });
    }
    on_cleanup(move || {
        live.set(false);
        cancel();
    });
}

pub(crate) fn swipe(area: &gtk::Box, ctx: &Ctx, props: &GestureProps, action: Run, commit: Run) {
    let bound = Bound::new(ctx, props.field);
    let active = props.active.map(|field| Bound::new(ctx, field));
    let set_active: Rc<dyn Fn(bool)> = Rc::new(move |value| {
        if let Some(active) = &active {
            active.set(Value::Bool(value));
        }
    });
    set_active(false);
    let state = Rc::new(RefCell::new(Drag::default()));
    let live = Rc::new(Cell::new(true));
    let gesture = gtk::GestureDrag::new();
    gesture.set_button(1);
    gesture.set_propagation_phase(gtk::PropagationPhase::Capture);
    let cancel: Rc<dyn Fn()> = {
        let (state, set_active) = (state.clone(), set_active.clone());
        Rc::new(move || {
            state.borrow_mut().cancel();
            set_active(false);
        })
    };
    fn deny_ancestors(area: &gtk::Box) {
        // Claiming cancels descendant buttons. For a Swipe *inside*
        // a Button also revoke the ancestor's native press.
        let mut parent = area.parent();
        while let Some(widget) = parent {
            if let Some(button) = widget.downcast_ref::<gtk::Button>() {
                deny_button(button);
            }
            parent = widget.parent();
        }
    }
    {
        let (state, bound, set_active, live, cancel) = (
            state.clone(),
            bound.clone(),
            set_active.clone(),
            live.clone(),
            cancel.clone(),
        );
        let (track, vertical, min, max, continuous) = (
            props.track,
            props.vertical,
            props.min,
            props.max,
            props.continuous,
        );
        let weak = area.downgrade();
        let action = action.clone();
        gesture.connect_drag_begin(move |gesture, start_x, start_y| {
            if !live.get() {
                return;
            }
            if track {
                let Some(area) = weak.upgrade() else {
                    return;
                };
                if !gesture.set_state(gtk::EventSequenceState::Claimed) {
                    cancel();
                    return;
                }
                deny_ancestors(&area);
                let size = (area.width() as f64, area.height() as f64);
                let rtl = area.direction() == gtk::TextDirection::Rtl;
                let value = state.borrow_mut().begin_track(
                    (start_x, start_y),
                    size,
                    vertical,
                    rtl,
                    min,
                    max,
                );
                set_active(true);
                if !live.get() {
                    return;
                }
                bound.set(Value::Float(value));
                if continuous && live.get() {
                    run(&action);
                }
                return;
            }
            state
                .borrow_mut()
                .begin(crate::value::as_f64(&bound.peek()));
            set_active(false);
        });
    }
    let update: DragUpdate = {
        let (state, live, set_active, cancel) = (
            state.clone(),
            live.clone(),
            set_active.clone(),
            cancel.clone(),
        );
        let (track, vertical, reach, min, max, continuous) = (
            props.track,
            props.vertical,
            props.distance.unwrap_or(300.0),
            props.min,
            props.max,
            props.continuous,
        );
        let weak = area.downgrade();
        let action = action.clone();
        Rc::new(move |gesture, x, y| {
            if !live.get() {
                return;
            }
            let Some(area) = weak.upgrade() else {
                return;
            };
            if track {
                let size = (area.width() as f64, area.height() as f64);
                let rtl = area.direction() == gtk::TextDirection::Rtl;
                let value = state
                    .borrow_mut()
                    .update_track((x, y), size, vertical, rtl, min, max);
                if let Some(value) = value {
                    if !live.get() {
                        return;
                    }
                    bound.set(Value::Float(value));
                    if continuous && live.get() {
                        run(&action);
                    }
                }
                return;
            }
            let was_moving = state.borrow().moving;
            let value = state.borrow_mut().update(
                (x, y),
                vertical,
                area.settings().gtk_dnd_drag_threshold().max(1) as f64,
                reach,
                min,
                max,
            );
            let moving = state.borrow().moving;
            if moving && !was_moving {
                if !gesture.set_state(gtk::EventSequenceState::Claimed) {
                    cancel();
                    return;
                }
                deny_ancestors(&area);
                set_active(true);
            }
            if let Some(value) = value {
                if !live.get() {
                    return;
                }
                bound.set(Value::Float(value));
                if continuous && live.get() {
                    run(&action);
                }
            }
        })
    };
    {
        let update = update.clone();
        gesture.connect_drag_update(move |gesture, x, y| update(gesture, x, y));
    }
    {
        let (state, live, set_active) = (state.clone(), live.clone(), set_active.clone());
        let continuous = props.continuous;
        gesture.connect_drag_end(move |gesture, x, y| {
            finish_swipe(
                continuous,
                || {
                    update(gesture, x, y);
                    state.borrow_mut().end() && live.get()
                },
                || run(&action),
                || run(&commit),
                || {
                    state.borrow_mut().cancel();
                    set_active(false);
                },
            );
        });
    }
    {
        let cancel = cancel.clone();
        gesture.connect_cancel(move |_, _| cancel());
    }
    {
        let cancel = cancel.clone();
        gesture.connect_sequence_state_changed(move |_, _, state| {
            if state == gtk::EventSequenceState::Denied {
                cancel();
            }
        });
    }
    area.add_controller(gesture);
    {
        let cancel = cancel.clone();
        area.connect_unmap(move |_| cancel());
    }
    on_cleanup(move || {
        live.set(false);
        cancel();
    });
}
