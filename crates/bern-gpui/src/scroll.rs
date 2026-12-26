//! `ScrollView`: a scrolling container that can open at a point of its
//! content, come to rest on an item (`snap`), follow and set the item it
//! stands at (`position`, at a fraction of the view with `anchor`), and
//! tell when it is scrolled by hand (`browsing`). The items are the rows of
//! the first lists inside it; each notes where it was laid out, the view
//! where it is.

use crate::El;
use crate::ctx::{Ctx, Field};
use crate::protocol::Value;
use gpui::{
    Bounds, DispatchPhase, HitboxBehavior, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point,
    ScrollDelta, ScrollEvent, ScrollHandle, ScrollSource, StatefulInteractiveElement, Styled, div,
    point,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Where scrolling comes to rest (`snap`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snap {
    #[default]
    None,
    Start,
    Center,
}

/// How a `ScrollView` scrolls.
#[derive(Clone, Debug, Default)]
pub struct ScrollProps {
    pub horizontal: bool,
    pub snap: Snap,
    /// The session field holding the key of the item the view stands at.
    pub position: Option<Field>,
    /// The point at this fraction of the content at the same fraction of
    /// the view, when the view opens.
    pub open_at: Option<f32>,
    /// The point at this fraction of the content in the middle of the
    /// view, when the view opens.
    pub open_center: Option<f32>,
    /// The item a changed `position` scrolls to nudges once there
    /// (`arrival: nudge`).
    pub arrival: bool,
    /// The item of `position` stands this fraction of the way along the
    /// view, item and view meeting at the same fraction (`anchor`).
    pub anchor: Option<f32>,
    /// The session field set while the view is scrolled by hand, until it
    /// rests (`browsing`).
    pub browsing: Option<Field>,
    /// The integer session field whose increments/decrements page across
    /// laid-out items in the viewport (`page`).
    pub page: Option<Field>,
    /// Map vertical discrete mouse-wheel turns to horizontal scrolling
    /// (`wheel: cross`).
    pub cross_wheel: bool,
    /// Allow left-button pointer dragging to scroll content like touch
    /// (`drag_scroll: true`).
    pub drag_scroll: bool,
    /// Persist and restore the scroll offset along the scroll axis under this
    /// key within the enclosing window (`restore_key`).
    pub restore_key: Option<String>,
    /// Key of the child item to scroll to when `scroll_key` changes (`scroll_to`).
    pub scroll_to: Option<Value>,
    /// Trigger token whose change after mount scrolls to `scroll_to` (`scroll_key`).
    pub scroll_key: Option<Value>,
    /// Explicitly clip overflowing content to the scroll view's bounds (`clip`).
    pub clip: Option<bool>,
}

impl ScrollProps {
    /// Where along an item and the view they meet.
    fn fraction(&self) -> f32 {
        match self.snap {
            Snap::Center => 0.5,
            _ => self.anchor.unwrap_or(0.0),
        }
    }

    /// Where along an item and the view `scroll_to` aligns them (center by default).
    fn scroll_to_fraction(&self) -> f32 {
        match self.snap {
            Snap::Center => 0.5,
            _ => self.anchor.unwrap_or(0.5),
        }
    }
}

#[derive(Default)]
struct State {
    handle: ScrollHandle,
    viewport: Option<Bounds<Pixels>>,
    /// Keys and where each item was last laid out.
    items: Vec<(Value, Bounds<Pixels>)>,
    /// Last completed frame's items snapshot (survives `items.clear()`).
    last_items: Vec<(Value, Bounds<Pixels>)>,
    /// Scroll handle offset when `last_items` was captured.
    last_offset: Point<Pixels>,
    /// Opened at `open_at` or `open_center`.
    opened: bool,
    /// The item to scroll to once it is laid out.
    pending: Option<Value>,
    /// The position last shown or written, so a change of it is a request.
    shown: Option<Value>,
    /// Last observed `page` integer value.
    last_page: Option<i64>,
    /// Pending page step delta to apply on the next layout pass.
    pending_page_delta: i64,
    /// Content-space target offset of an active page glide (for rapid clicks).
    pending_target_offset: Option<f32>,
    /// Active left-button drag-scroll state.
    drag: Option<DragScroll>,
    /// Counts scrolling, so only the last of a gesture's events snaps.
    scrolled: u64,
    /// Currently scrolled by hand, until `rest` settles it.
    scrolling: bool,
    /// Laid out before: a position set now is scrolled to smoothly.
    ready: bool,
    /// A changed position or page being scrolled to: from where, to where,
    /// how far, and its arrival item if triggered by `position`.
    glide: Option<Glide>,
    /// Items nudge when a changed position has brought the view to them.
    arrival: bool,
    /// How many times the view has arrived at each item, by its key.
    arrivals: HashMap<String, i64>,
    /// Elements following scrolling, by key: where each was laid out, and
    /// the view's offset then.
    followers: HashMap<String, (Bounds<Pixels>, Point<Pixels>)>,
    /// Active non-empty `restore_key` currently bound to this scroll view.
    restore_key: Option<String>,
    /// Whether `restore_key` tracking has been initialized for this state.
    restore_initialized: bool,
    /// Pending target offset (positive pixels along the scroll axis) awaiting layout.
    pending_restore: Option<f32>,
    /// Last offset applied by restoration (positive pixels).
    last_applied_restore: Option<f32>,
    /// `Win::frame_seq` when this scroll view was last rendered (to detect unmount/remount).
    last_seen_frame: u64,
    /// Last observed `scroll_key` token for on-demand `scroll_to`.
    last_scroll_key: Option<Value>,
    /// Pending target item key from a changed `scroll_key`, awaiting layout.
    pending_scroll_to: Option<Value>,
}

/// Active left-button pointer drag-scroll gesture.
#[derive(Clone, Copy, Debug)]
struct DragScroll {
    start_pos: Point<Pixels>,
    start_offset: Point<Pixels>,
    dragging: bool,
    suppress_up: bool,
}

/// Movement threshold before pointer drag claims scrolling.
const DRAG_SCROLL_THRESHOLD: f32 = 5.0;

/// Scrolling smoothly to an item or page target.
struct Glide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    progress: crate::motion::Spring,
    item: Option<Value>,
}

/// The spring a changed position scrolls with (`smooth`).
const GLIDE: crate::Curve = (0.45, 1.0);

thread_local! {
    static SCROLLS: RefCell<HashMap<Rc<str>, State>> = RefCell::new(HashMap::new());
}

/// The key the items of the scroll view `id` note themselves under.
pub fn scroll_key(c: &Ctx, id: &str) -> Rc<str> {
    format!("{}/{}", c.win().id, c.key(id)).into()
}

/// Where the element `key` following scrolling in the view `scroller` is
/// laid out.
pub(crate) fn follow(scroller: &Rc<str>, key: &str, bounds: Bounds<Pixels>) {
    SCROLLS.with(|scrolls| {
        if let Some(state) = scrolls.borrow_mut().get_mut(scroller) {
            let offset = state.handle.offset();
            state.followers.insert(key.to_string(), (bounds, offset));
        }
    });
}

/// How near the middle of its scroll view the element `key` is: 1 at the
/// middle, 0 half the view and half its own length away or more; by where
/// it was last laid out, moved as far as the view has scrolled since.
pub(crate) fn nearness((scroller, horizontal): &(Rc<str>, bool), key: &str) -> Option<f32> {
    SCROLLS.with(|scrolls| {
        let scrolls = scrolls.borrow();
        let state = scrolls.get(scroller)?;
        let view = state.viewport?;
        let (bounds, then) = *state.followers.get(key)?;
        let moved = state.handle.offset() - then;
        let length = |bounds: Bounds<Pixels>| {
            f32::from(if *horizontal {
                bounds.size.width
            } else {
                bounds.size.height
            })
        };
        let middle =
            |bounds: Bounds<Pixels>| along(bounds.origin, *horizontal) + length(bounds) / 2.0;
        let center = middle(bounds) + along(moved, *horizontal);
        let reach = (length(view) + length(bounds)) / 2.0;
        Some(if reach > 0.0 {
            1.0 - ((center - middle(view)).abs() / reach).min(1.0)
        } else {
            1.0
        })
    })
}

/// The elements of one row of a list: inside a scroll view that rests on
/// items or follows one, wrapped to note where they are laid out; and when
/// a changed position has brought the view to the row, nudged.
pub fn scroll_items(c: &Ctx, key: Value, build: impl FnOnce(&Ctx) -> Vec<El>, v: &mut Vec<El>) {
    let Some(list) = c.item_of() else {
        v.extend(build(c));
        return;
    };
    let arrived = SCROLLS.with(|scrolls| {
        let scrolls = scrolls.borrow();
        let state = scrolls.get(&list)?;
        state.arrival.then(|| {
            state
                .arrivals
                .get(&crate::value::key_text(&key))
                .copied()
                .unwrap_or(0)
        })
    });
    let Some(arrived) = arrived else {
        v.push(noted(c, list, key, build(c)));
        return;
    };
    let motion = crate::Motion {
        nudge_key: Some(Value::Int(arrived)),
        ..crate::Motion::NONE
    };
    v.push(crate::motion::moving(
        c,
        "arrival",
        motion,
        false,
        |c, _| noted(c, list, key, build(c)),
    ));
}

fn noted_fills_width(c: &Ctx) -> bool {
    c.grow().width && !c.is_in_row() && !c.scroller().is_some_and(|(_, h)| h)
}

/// `items` in a box that notes where it is laid out, as the item `key` of
/// the view `list`.
fn noted(c: &Ctx, list: Rc<str>, key: Value, items: Vec<El>) -> El {
    let probe = gpui::canvas(
        move |bounds, _, _| {
            SCROLLS.with(|scrolls| {
                if let Some(state) = scrolls.borrow_mut().get_mut(&list) {
                    state.items.push((key.clone(), bounds));
                }
            })
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    let mut box_el = div().relative().flex().flex_col();
    if noted_fills_width(c) {
        box_el = box_el.w_full().min_w(crate::units::px(0.0));
    }
    box_el.children(items).child(probe).into_any_element()
}

fn along(point: Point<Pixels>, horizontal: bool) -> f32 {
    f32::from(if horizontal { point.x } else { point.y })
}

/// The offset that brings `item` to the view, the point `fraction` of the
/// way along each at the same place.
fn offset_for(
    state: &State,
    item: Bounds<Pixels>,
    fraction: f32,
    horizontal: bool,
) -> Point<Pixels> {
    let Some(view) = state.viewport else {
        return state.handle.offset();
    };
    let start = |bounds: Bounds<Pixels>| along(bounds.origin, horizontal);
    let length = |bounds: Bounds<Pixels>| {
        f32::from(if horizontal {
            bounds.size.width
        } else {
            bounds.size.height
        })
    };
    let shift = (start(item) + length(item) * fraction) - (start(view) + length(view) * fraction);
    let offset = state.handle.offset();
    let max = state.handle.max_offset();
    let limit = -along(max, horizontal);
    let moved = (along(offset, horizontal) - shift).clamp(limit.min(0.0), 0.0);
    if horizontal {
        point(gpui::px(moved), offset.y)
    } else {
        point(offset.x, gpui::px(moved))
    }
}

/// The offset that brings `item` (captured at `state.last_offset`) to the view,
/// the point `fraction` of the way along each at the same place.
fn offset_for_live(
    state: &State,
    item: Bounds<Pixels>,
    fraction: f32,
    horizontal: bool,
) -> Point<Pixels> {
    let delta = state.handle.offset() - state.last_offset;
    let shifted = Bounds {
        origin: item.origin + delta,
        size: item.size,
    };
    offset_for(state, shifted, fraction, horizontal)
}

/// The item nearest the point `fraction` of the way along the view.
fn nearest(state: &State, fraction: f32, horizontal: bool) -> Option<(Value, Bounds<Pixels>)> {
    let view = state.viewport?;
    let items = if state.items.is_empty() {
        &state.last_items
    } else {
        &state.items
    };
    let delta = state.handle.offset() - state.last_offset;
    let anchor = |bounds: Bounds<Pixels>, apply_delta: bool| {
        let origin = if apply_delta {
            bounds.origin + delta
        } else {
            bounds.origin
        };
        let start = along(origin, horizontal);
        let length = f32::from(if horizontal {
            bounds.size.width
        } else {
            bounds.size.height
        });
        start + length * fraction
    };
    let at = anchor(view, false);
    items
        .iter()
        .min_by(|a, b| {
            (anchor(a.1, true) - at)
                .abs()
                .total_cmp(&(anchor(b.1, true) - at).abs())
        })
        .cloned()
}

/// Convert laid-out item bounds into content-space `[start, end]` intervals.
fn page_items(
    items: &[(Value, Bounds<Pixels>)],
    viewport: Bounds<Pixels>,
    layout_offset: Point<Pixels>,
    horizontal: bool,
) -> Vec<(Value, f32, f32)> {
    let view_origin = along(viewport.origin, horizontal);
    let scrolled = -along(layout_offset, horizontal);
    items
        .iter()
        .map(|(key, bounds)| {
            let start = along(bounds.origin, horizontal) - view_origin + scrolled;
            let len = f32::from(if horizontal {
                bounds.size.width
            } else {
                bounds.size.height
            });
            (key.clone(), start, start + len)
        })
        .collect()
}

/// Computes `(target_offset, target_key)` for paging `delta` viewports
/// across `items` (given as `(key, start, end)` in content coordinates).
fn compute_page_offset(
    items: &[(Value, f32, f32)],
    viewport: f32,
    current_offset: f32,
    max_offset: f32,
    pending_target: Option<f32>,
    delta: i64,
) -> Option<(f32, Value)> {
    const EPS: f32 = 2.0;
    if delta == 0 || viewport <= 0.0 || items.is_empty() {
        return None;
    }
    let max_offset = max_offset.max(0.0);
    let mut sorted: Vec<&(Value, f32, f32)> = items.iter().collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let n = sorted.len();
    let mut origin = pending_target
        .unwrap_or(current_offset)
        .clamp(0.0, max_offset);
    let mut target_key: Option<Value> = None;
    let steps = delta.unsigned_abs();
    if delta > 0 {
        for _ in 0..steps {
            let Some(idx) = sorted
                .iter()
                .position(|item| item.2 - origin > viewport + EPS)
            else {
                break;
            };
            let chosen = if sorted[idx].1 - origin <= EPS && idx + 1 < n {
                idx + 1
            } else {
                idx
            };
            let next = sorted[chosen].1.clamp(0.0, max_offset);
            target_key = Some(sorted[chosen].0.clone());
            if (next - origin).abs() <= 0.001 {
                origin = next;
                break;
            }
            origin = next;
        }
    } else {
        for _ in 0..steps {
            let cur = sorted
                .iter()
                .position(|item| item.1 - origin >= -EPS)
                .unwrap_or(n);
            if cur == 0 {
                if origin > EPS {
                    origin = 0.0;
                    target_key = Some(sorted[0].0.clone());
                }
                break;
            }
            let anchor_right = cur - 1;
            let mut k = anchor_right;
            for i in 0..=anchor_right {
                let left_edge = if i == 0 { 0.0 } else { sorted[i].1 };
                if sorted[anchor_right].2 - left_edge <= viewport + EPS {
                    k = i;
                    break;
                }
            }
            let next = if k == 0 {
                0.0
            } else {
                sorted[k].1.clamp(0.0, max_offset)
            };
            target_key = Some(sorted[k].0.clone());
            if (next - origin).abs() <= 0.001 {
                origin = next;
                break;
            }
            origin = next;
        }
    }
    target_key.map(|key| (origin, key))
}

/// Record a user-driven scroll interaction and schedule resting settlement.
fn bump_scroll(
    c: &Ctx,
    key: &Rc<str>,
    props: ScrollProps,
    allow_snap: bool,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    if let Some(field) = props.browsing
        && !crate::value::truthy(&c.read(field))
    {
        c.write(field, Value::Bool(true));
    }
    let count = SCROLLS.with(|scrolls| {
        let mut scrolls = scrolls.borrow_mut();
        let state = scrolls.get_mut(key)?;
        state.scrolled += 1;
        state.scrolling = true;
        // Scrolling by hand ends scrolling to a position or page.
        state.pending = None;
        state.pending_scroll_to = None;
        state.glide = None;
        state.pending_target_offset = None;
        state.pending_restore = None;
        state.last_applied_restore = None;
        Some(state.scrolled)
    });
    let Some(count) = count else { return };
    let c = c.clone();
    let key = key.clone();
    let window = window.window_handle();
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(160))
            .await;
        cx.update(|cx| rest(&c, &key, count, props, allow_snap, window, cx));
    })
    .detach();
}

/// `ScrollView`.
pub fn scroll_view(c: &Ctx, id: &'static str, props: ScrollProps, children: Vec<El>) -> El {
    let key = scroll_key(c, id);
    let horizontal = props.horizontal;
    let clip_bounds = props.clip == Some(true);
    let fraction = props.fraction();
    // A position set elsewhere is scrolled to once its item is laid out.
    let position = props.position.map(|field| c.read(field));
    let page_val = props.page.map(|field| match c.read(field) {
        Value::Int(value) => value,
        _ => 0,
    });
    let handle = SCROLLS.with(|scrolls| {
        let mut scrolls = scrolls.borrow_mut();
        let state = scrolls.entry(key.clone()).or_default();
        if !c.listing() {
            if !state.items.is_empty() {
                state.last_items = std::mem::take(&mut state.items);
                state.last_offset = state.handle.offset();
            } else {
                state.items.clear();
            }
            state.arrival = props.arrival;
            if let Some(position) = &position
                && state.shown.as_ref() != Some(position)
            {
                state.pending = Some(position.clone());
                state.shown = Some(position.clone());
                state.scrolling = false;
                state.pending_target_offset = None;
            }
            if let Some(page_val) = page_val {
                match state.last_page {
                    None => {
                        state.last_page = Some(page_val);
                    }
                    Some(prev) if prev != page_val => {
                        state.pending_page_delta = state
                            .pending_page_delta
                            .saturating_add(page_val.saturating_sub(prev));
                        state.last_page = Some(page_val);
                        state.scrolling = false;
                    }
                    _ => {}
                }
            }
            let frame_seq = c.win().frame_seq.get();
            let remounted = state.restore_initialized
                && frame_seq > 0
                && state.last_seen_frame > 0
                && frame_seq > state.last_seen_frame.saturating_add(1);
            state.last_seen_frame = frame_seq;
            {
                let touch_key = key.clone();
                let touch_win = Rc::clone(c.win());
                crate::cache::journal(move || {
                    SCROLLS.with(|scrolls| {
                        if let Some(state) = scrolls.borrow_mut().get_mut(&touch_key) {
                            state.last_seen_frame = touch_win.frame_seq.get();
                        }
                    });
                });
            }
            let next_rk = props
                .restore_key
                .as_deref()
                .filter(|k| !k.is_empty())
                .map(str::to_owned);
            if remounted || !state.restore_initialized || state.restore_key != next_rk {
                if !remounted
                    && state.restore_initialized
                    && state.pending_restore.is_none()
                    && let Some(old_rk) = &state.restore_key
                {
                    let logical = (-along(state.handle.offset(), horizontal)).max(0.0);
                    if logical.is_finite() {
                        c.win()
                            .scroll_offsets
                            .borrow_mut()
                            .insert(old_rk.clone(), logical);
                    }
                }
                let had_key =
                    !remounted && state.restore_initialized && state.restore_key.is_some();
                state.restore_initialized = true;
                state.restore_key = next_rk.clone();
                state.last_applied_restore = None;
                if let Some(rk) = &next_rk {
                    let saved = c.win().scroll_offsets.borrow().get(rk).copied();
                    if let Some(saved) = saved {
                        state.pending_restore = Some(saved.max(0.0));
                        state.opened = true;
                    } else if had_key {
                        state.pending_restore = Some(0.0);
                    } else {
                        state.pending_restore = None;
                    }
                } else {
                    state.pending_restore = None;
                }
            }
            if let Some(scroll_key) = &props.scroll_key {
                if remounted || state.last_scroll_key.is_none() {
                    state.last_scroll_key = Some(scroll_key.clone());
                    state.pending_scroll_to = None;
                } else if state.last_scroll_key.as_ref() != Some(scroll_key) {
                    state.last_scroll_key = Some(scroll_key.clone());
                    state.pending_scroll_to = props.scroll_to.clone();
                    state.scrolling = false;
                    state.pending_target_offset = None;
                    state.glide = None;
                    state.pending_restore = None;
                    state.last_applied_restore = None;
                }
            } else {
                state.last_scroll_key = None;
                state.pending_scroll_to = None;
            }
        }
        state.handle.clone()
    });
    // The content keeps its own length along the axis: in a container that
    // scrolls, nothing shrinks to fit.
    let inner = div().flex().flex_none().children(children);
    let inner = if horizontal {
        inner.flex_row()
    } else {
        inner.flex_col().w_full()
    };
    let content = div()
        .id(c.element_id(id))
        .flex()
        .size_full()
        .min_w(gpui::px(0.0))
        .min_h(gpui::px(0.0))
        .restrict_scroll_to_axis()
        .track_scroll(&handle)
        .child(inner);
    let content = if horizontal {
        content.flex_row().overflow_y_hidden().overflow_x_scroll()
    } else {
        content.flex_col().overflow_x_hidden().overflow_y_scroll()
    };
    let resting = props.snap != Snap::None || props.position.is_some() || props.browsing.is_some();
    let listen_scroll = resting
        || (horizontal && props.cross_wheel)
        || props.page.is_some()
        || props.restore_key.is_some()
        || props.scroll_to.is_some();
    let content = if listen_scroll {
        let c = c.clone();
        let key = key.clone();
        let props_scroll = props.clone();
        content.on_scroll(move |event: &ScrollEvent, window, cx| {
            let mut handled_cross = false;
            if horizontal
                && props_scroll.cross_wheel
                && event.source == ScrollSource::Pointer
                && !event.delta.precise()
                && !event.modifiers.control
                && !event.modifiers.platform
                && !event.modifiers.shift
                && let ScrollDelta::Lines(lines) = event.delta
                && lines.x == 0.0
                && lines.y != 0.0
            {
                let delta_x = f32::from(event.delta.pixel_delta(window.line_height()).y);
                let moved = SCROLLS.with(|scrolls| {
                    let mut scrolls = scrolls.borrow_mut();
                    let state = scrolls.get_mut(&key)?;
                    let max_x = f32::from(state.handle.max_offset().x).max(0.0);
                    if max_x <= 0.0 {
                        return None;
                    }
                    let offset = state.handle.offset();
                    let next_x = (f32::from(offset.x) + delta_x).clamp(-max_x, 0.0);
                    state.handle.set_offset(point(gpui::px(next_x), offset.y));
                    state.pending_restore = None;
                    state.last_applied_restore = None;
                    let saved = state.restore_key.clone().map(|rk| (rk, (-next_x).max(0.0)));
                    Some(saved)
                });
                if let Some(saved) = moved {
                    if let Some((rk, logical)) = saved
                        && logical.is_finite()
                    {
                        c.win().scroll_offsets.borrow_mut().insert(rk, logical);
                    }
                    handled_cross = true;
                    cx.stop_propagation();
                    window.refresh();
                }
            }
            let along_delta = {
                let px_delta = event.delta.pixel_delta(window.line_height());
                f32::from(if horizontal { px_delta.x } else { px_delta.y })
            };
            if !handled_cross && along_delta == 0.0 {
                return;
            }
            // Wheel and trackpad events, momentum included, are the
            // person's; positions set by the view itself send none.
            if resting {
                bump_scroll(&c, &key, props_scroll.clone(), !handled_cross, window, cx);
            } else {
                SCROLLS.with(|scrolls| {
                    if let Some(state) = scrolls.borrow_mut().get_mut(&key) {
                        state.pending = None;
                        state.pending_scroll_to = None;
                        state.glide = None;
                        state.pending_target_offset = None;
                        state.pending_restore = None;
                        state.last_applied_restore = None;
                    }
                });
            }
        })
    } else {
        content
    };
    // Register capture listeners before descendants so a claimed drag-scroll
    // consumes the release before a nested Button can synthesize a click.
    let drag_listeners = props.drag_scroll.then(|| {
        let key = key.clone();
        let c = c.clone();
        let props_drag = props.clone();
        gpui::canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                let key_down = key.clone();
                let hitbox_down = hitbox.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    SCROLLS.with(|scrolls| {
                        let mut scrolls = scrolls.borrow_mut();
                        let Some(state) = scrolls.get_mut(&key_down) else {
                            return;
                        };
                        state.drag = None;
                        if !hitbox_down.is_hovered(window) {
                            return;
                        }
                        if along(state.handle.max_offset(), horizontal) <= 0.0 {
                            return;
                        }
                        state.drag = Some(DragScroll {
                            start_pos: event.position,
                            start_offset: state.handle.offset(),
                            dragging: false,
                            suppress_up: false,
                        });
                    });
                });
                let key_move = key.clone();
                let c_move = c.without_recording();
                let props_move = props_drag.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    enum Action {
                        None,
                        Dragged {
                            started: bool,
                            saved: Option<(String, f32)>,
                        },
                        Cancelled {
                            count: u64,
                        },
                    }
                    let action = SCROLLS.with(|scrolls| {
                        let mut scrolls = scrolls.borrow_mut();
                        let Some(state) = scrolls.get_mut(&key_move) else {
                            return Action::None;
                        };
                        let Some(mut drag) = state.drag else {
                            return Action::None;
                        };
                        if event.pressed_button != Some(MouseButton::Left) {
                            if drag.dragging {
                                drag.dragging = false;
                                drag.suppress_up = true;
                                state.drag = Some(drag);
                                state.scrolled += 1;
                                return Action::Cancelled {
                                    count: state.scrolled,
                                };
                            }
                            state.drag = None;
                            return Action::None;
                        }
                        let dx = f32::from(event.position.x - drag.start_pos.x);
                        let dy = f32::from(event.position.y - drag.start_pos.y);
                        let (main, cross) = if horizontal { (dx, dy) } else { (dy, dx) };
                        let mut started = false;
                        if !drag.dragging {
                            if main.abs() < DRAG_SCROLL_THRESHOLD
                                && cross.abs() < DRAG_SCROLL_THRESHOLD
                            {
                                return Action::None;
                            }
                            if main.abs() >= DRAG_SCROLL_THRESHOLD && main.abs() >= cross.abs() {
                                drag.dragging = true;
                                started = true;
                                state.pending = None;
                                state.pending_scroll_to = None;
                                state.glide = None;
                                state.pending_target_offset = None;
                                state.pending_restore = None;
                                state.last_applied_restore = None;
                                state.scrolling = true;
                                state.scrolled += 1;
                            } else {
                                state.drag = None;
                                return Action::None;
                            }
                        }
                        let max = along(state.handle.max_offset(), horizontal).max(0.0);
                        let target = (along(drag.start_offset, horizontal) + main).clamp(-max, 0.0);
                        let next_offset = if horizontal {
                            point(gpui::px(target), drag.start_offset.y)
                        } else {
                            point(drag.start_offset.x, gpui::px(target))
                        };
                        state.handle.set_offset(next_offset);
                        state.drag = Some(drag);
                        let saved = state.restore_key.clone().map(|rk| (rk, (-target).max(0.0)));
                        Action::Dragged { started, saved }
                    });
                    match action {
                        Action::None => {}
                        Action::Dragged { started, saved } => {
                            if let Some((rk, logical)) = saved
                                && logical.is_finite()
                            {
                                c_move.win().scroll_offsets.borrow_mut().insert(rk, logical);
                            }
                            if started
                                && let Some(field) = props_move.browsing
                                && !crate::value::truthy(&c_move.read(field))
                            {
                                c_move.write(field, Value::Bool(true));
                            }
                            cx.stop_propagation();
                            window.refresh();
                        }
                        Action::Cancelled { count } => {
                            settle_rest(&c_move, &key_move, count, props_move.clone(), true);
                            window.refresh();
                        }
                    }
                });
                let key_up = key.clone();
                let c_up = c.clone();
                let props_up = props_drag.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    let finished = SCROLLS.with(|scrolls| {
                        let mut scrolls = scrolls.borrow_mut();
                        let state = scrolls.get_mut(&key_up)?;
                        let drag = state.drag.take()?;
                        if drag.dragging {
                            state.scrolled += 1;
                            Some((true, state.scrolled))
                        } else if drag.suppress_up {
                            Some((false, 0))
                        } else {
                            None
                        }
                    });
                    if let Some((was_dragging, count)) = finished {
                        window.prevent_default();
                        cx.stop_propagation();
                        if was_dragging {
                            settle_rest(&c_up, &key_up, count, props_up.clone(), true);
                            window.refresh();
                        }
                    }
                });
                let key_esc = key.clone();
                let c_esc = c.clone();
                let props_esc = props_drag.clone();
                window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.keystroke.key != "escape" {
                        return;
                    }
                    let cancelled = SCROLLS.with(|scrolls| {
                        let mut scrolls = scrolls.borrow_mut();
                        let state = scrolls.get_mut(&key_esc)?;
                        let drag = state.drag.as_mut()?;
                        if !drag.dragging {
                            return None;
                        }
                        drag.dragging = false;
                        drag.suppress_up = true;
                        state.scrolled += 1;
                        Some(state.scrolled)
                    });
                    if let Some(count) = cancelled {
                        settle_rest(&c_esc, &key_esc, count, props_esc.clone(), true);
                        cx.stop_propagation();
                        window.refresh();
                    }
                });
            },
        )
        .absolute()
        .size_full()
    });
    // Where the view is, after its items: it opens at its point and goes
    // to a requested item or page.
    let probe = {
        let key = key.clone();
        let c = c.clone();
        gpui::canvas(
            move |bounds, window, _| {
                let mut report: Option<(Field, Value)> = None;
                let mut save_offset: Option<(String, f32)> = None;
                let moved = SCROLLS.with(|scrolls| {
                    let mut scrolls = scrolls.borrow_mut();
                    let state = scrolls.get_mut(&key)?;
                    state.viewport = Some(bounds);
                    state.last_items = state.items.clone();
                    state.last_offset = state.handle.offset();
                    if let Some(target) = state.pending_restore {
                        let view = f32::from(if horizontal {
                            bounds.size.width
                        } else {
                            bounds.size.height
                        });
                        if view > 0.0 {
                            let cur_logical = (-along(state.handle.offset(), horizontal)).max(0.0);
                            if target <= 0.0 {
                                let offset = state.handle.offset();
                                state.handle.set_offset(if horizontal {
                                    point(gpui::px(0.0), offset.y)
                                } else {
                                    point(offset.x, gpui::px(0.0))
                                });
                                state.pending_restore = None;
                                state.last_applied_restore = None;
                                if cur_logical > 0.5 {
                                    return Some(());
                                }
                            } else {
                                let max = along(state.handle.max_offset(), horizontal).max(0.0);
                                if max > 0.0 {
                                    let diverged = state.last_applied_restore.is_some_and(|last| {
                                        (cur_logical - last).abs() > 2.0
                                            && (cur_logical > 1.0 || last > 2.0)
                                    });
                                    if diverged {
                                        state.pending_restore = None;
                                        state.last_applied_restore = None;
                                        if let Some(rk) = &state.restore_key {
                                            save_offset = Some((rk.clone(), cur_logical));
                                        }
                                    } else {
                                        let clamped = target.min(max);
                                        state.last_applied_restore = Some(clamped);
                                        let offset = state.handle.offset();
                                        state.handle.set_offset(if horizontal {
                                            point(gpui::px(-clamped), offset.y)
                                        } else {
                                            point(offset.x, gpui::px(-clamped))
                                        });
                                        if max >= target - 0.5 {
                                            state.pending_restore = None;
                                            state.last_applied_restore = None;
                                        }
                                        if (cur_logical - clamped).abs() > 0.5 {
                                            return Some(());
                                        }
                                    }
                                }
                            }
                        }
                    } else if let Some(rk) = &state.restore_key {
                        let cur_logical = (-along(state.handle.offset(), horizontal)).max(0.0);
                        if cur_logical.is_finite() {
                            save_offset = Some((rk.clone(), cur_logical));
                        }
                    }
                    if !state.opened {
                        let max = along(state.handle.max_offset(), horizontal);
                        let view = f32::from(if horizontal {
                            bounds.size.width
                        } else {
                            bounds.size.height
                        });
                        let fraction_at = |content: f32| {
                            props
                                .open_center
                                .map(|fraction| fraction * content - view / 2.0)
                                .or(props.open_at.map(|fraction| fraction * (content - view)))
                        };
                        state.opened = true;
                        if let Some(target) = fraction_at(max + view) {
                            let moved = -target.clamp(0.0, max.max(0.0));
                            let offset = state.handle.offset();
                            state.handle.set_offset(if horizontal {
                                point(gpui::px(moved), offset.y)
                            } else {
                                point(offset.x, gpui::px(moved))
                            });
                            return Some(());
                        }
                    }
                    let ready = std::mem::replace(&mut state.ready, true);
                    let now = crate::motion::now();
                    let page_delta = std::mem::take(&mut state.pending_page_delta);
                    if page_delta != 0 {
                        let view_extent = f32::from(if horizontal {
                            bounds.size.width
                        } else {
                            bounds.size.height
                        });
                        let content_items =
                            page_items(&state.last_items, bounds, state.last_offset, horizontal);
                        let cur_pos = -along(state.handle.offset(), horizontal);
                        let max_pos = along(state.handle.max_offset(), horizontal).max(0.0);
                        if let Some((target_pos, target_key)) = compute_page_offset(
                            &content_items,
                            view_extent,
                            cur_pos,
                            max_pos,
                            state.pending_target_offset,
                            page_delta,
                        ) {
                            let cur_offset = state.handle.offset();
                            let target_offset = if horizontal {
                                point(gpui::px(-target_pos), cur_offset.y)
                            } else {
                                point(cur_offset.x, gpui::px(-target_pos))
                            };
                            state.pending = None;
                            state.pending_scroll_to = None;
                            if let Some(field) = props.position
                                && state.shown.as_ref() != Some(&target_key)
                            {
                                state.shown = Some(target_key.clone());
                                report = Some((field, target_key));
                            }
                            if ready && !crate::native::reduce_motion() {
                                state.pending_target_offset = Some(target_pos);
                                state.glide = Some(Glide {
                                    from: cur_offset,
                                    to: target_offset,
                                    progress: crate::motion::Spring::toward(0.0, 1.0, now),
                                    item: None,
                                });
                                window.request_animation_frame();
                            } else {
                                state.pending_target_offset = None;
                                state.glide = None;
                                state.handle.set_offset(target_offset);
                            }
                            return Some(());
                        }
                    }
                    if let Some(glide) = &mut state.glide {
                        glide.progress.advance(GLIDE, now);
                        let done = glide.progress.settle(1.0);
                        let p = glide.progress.value;
                        let at = glide.from + (glide.to - glide.from) * p;
                        state.handle.set_offset(at);
                        if done {
                            let arrived = glide.item.clone();
                            state.glide = None;
                            state.pending_target_offset = None;
                            if let Some(arrived) = arrived {
                                let item = crate::value::key_text(&arrived);
                                crate::motion::log(|| format!("arrived {key} at {item}"));
                                *state.arrivals.entry(item).or_insert(0) += 1;
                            }
                        }
                        // The content is built again for the next frame:
                        // on the way, and to nudge the item on arrival.
                        window.request_animation_frame();
                        return Some(());
                    }
                    if props.snap == Snap::None
                        && state.scrolling
                        && state.pending.is_none()
                        && state.pending_scroll_to.is_none()
                        && let Some(field) = props.position
                        && let Some((item, _)) = nearest(state, fraction, horizontal)
                        && state.shown.as_ref() != Some(&item)
                    {
                        state.shown = Some(item.clone());
                        report = Some((field, item));
                    }
                    if let Some(target) = state.pending_scroll_to.clone() {
                        let scroll_to_fraction = props.scroll_to_fraction();
                        if let Some(item) = state
                            .items
                            .iter()
                            .find(|(item, _)| *item == target)
                            .map(|(_, bounds)| *bounds)
                        {
                            state.pending_scroll_to = None;
                            let current_offset = state.handle.offset();
                            let offset = offset_for(state, item, scroll_to_fraction, horizontal);
                            let delta = (along(offset, horizontal)
                                - along(current_offset, horizontal))
                            .abs();
                            if delta < 1.0 || crate::native::reduce_motion() {
                                if delta >= 0.01 {
                                    state.handle.set_offset(offset);
                                }
                                if state.arrival {
                                    *state
                                        .arrivals
                                        .entry(crate::value::key_text(&target))
                                        .or_insert(0) += 1;
                                    window.request_animation_frame();
                                }
                                return (delta >= 0.01 || state.arrival).then_some(());
                            }
                            state.glide = Some(Glide {
                                from: current_offset,
                                to: offset,
                                progress: crate::motion::Spring::toward(0.0, 1.0, now),
                                item: state.arrival.then_some(target),
                            });
                            window.request_animation_frame();
                            return Some(());
                        } else if let Some(near) = crate::layout::lazy_reach(&key, &target) {
                            let offset = offset_for(state, near, scroll_to_fraction, horizontal);
                            let current_offset = state.handle.offset();
                            if (along(offset, horizontal) - along(current_offset, horizontal)).abs()
                                >= 0.5
                            {
                                state.handle.set_offset(offset);
                                window.request_animation_frame();
                                return Some(());
                            }
                            state.pending_scroll_to = None;
                        }
                    }
                    let pending = state.pending.clone()?;
                    let Some(item) = state
                        .items
                        .iter()
                        .find(|(item, _)| *item == pending)
                        .map(|(_, bounds)| *bounds)
                    else {
                        // A row of a grid that builds only the rows near
                        // the view: near where it would be first, then to
                        // where it is once it is built there.
                        let near = crate::layout::lazy_reach(&key, &pending)?;
                        let offset = offset_for(state, near, fraction, horizontal);
                        state.handle.set_offset(offset);
                        window.request_animation_frame();
                        return Some(());
                    };
                    state.pending = None;
                    let offset = offset_for(state, item, fraction, horizontal);
                    // A position changed after the view was laid out is
                    // scrolled to smoothly; the first one at once.
                    if ready && !crate::native::reduce_motion() {
                        state.glide = Some(Glide {
                            from: state.handle.offset(),
                            to: offset,
                            progress: crate::motion::Spring::toward(0.0, 1.0, now),
                            item: Some(pending),
                        });
                        window.request_animation_frame();
                    } else {
                        state.handle.set_offset(offset);
                        if ready {
                            *state
                                .arrivals
                                .entry(crate::value::key_text(&pending))
                                .or_insert(0) += 1;
                            window.request_animation_frame();
                        }
                    }
                    Some(())
                });
                if let Some((rk, logical)) = save_offset
                    && logical.is_finite()
                {
                    c.win().scroll_offsets.borrow_mut().insert(rk, logical);
                }
                if let Some((field, item)) = report
                    && c.read(field) != item
                {
                    c.write(field, item);
                    window.refresh();
                }
                if moved.is_some() {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    };
    let element = div()
        .relative()
        .flex()
        .min_w(gpui::px(0.0))
        .min_h(gpui::px(0.0));
    let element = if clip_bounds {
        element.overflow_hidden()
    } else {
        element
    };
    let element = if let Some(drag_listeners) = drag_listeners {
        element.child(drag_listeners)
    } else {
        element
    };
    let element = element.child(content).child(probe);
    c.faded(c.grow().apply(element)).into_any_element()
}

/// Settles scrolling state, browsing flag, snap offset, and position binding.
/// Returns `true` when the window should refresh.
fn settle_rest(c: &Ctx, key: &Rc<str>, count: u64, props: ScrollProps, allow_snap: bool) -> bool {
    let fraction = props.fraction();
    let last = SCROLLS.with(|scrolls| {
        scrolls
            .borrow()
            .get(key)
            .is_some_and(|state| state.scrolled == count)
    });
    if !last {
        return false;
    }
    let mut changed = false;
    if let Some(field) = props.browsing
        && crate::value::truthy(&c.read(field))
    {
        c.write(field, Value::Bool(false));
        changed = true;
    }
    let mut save_offset: Option<(String, f32)> = None;
    let found = SCROLLS.with(|scrolls| {
        let mut scrolls = scrolls.borrow_mut();
        let state = scrolls.get_mut(key)?;
        state.scrolling = false;
        if props.position.is_none() && props.snap == Snap::None {
            if state.pending_restore.is_none()
                && let Some(rk) = &state.restore_key
            {
                let logical = (-along(state.handle.offset(), props.horizontal)).max(0.0);
                if logical.is_finite() {
                    save_offset = Some((rk.clone(), logical));
                }
            }
            return None;
        }
        let (item, bounds) = nearest(state, fraction, props.horizontal)?;
        if allow_snap && props.snap != Snap::None {
            let offset = offset_for_live(state, bounds, fraction, props.horizontal);
            state.handle.set_offset(offset);
        }
        if state.pending_restore.is_none()
            && let Some(rk) = &state.restore_key
        {
            let logical = (-along(state.handle.offset(), props.horizontal)).max(0.0);
            if logical.is_finite() {
                save_offset = Some((rk.clone(), logical));
            }
        }
        state.shown = Some(item.clone());
        Some(item)
    });
    if let Some((rk, logical)) = save_offset
        && logical.is_finite()
    {
        c.win().scroll_offsets.borrow_mut().insert(rk, logical);
    }
    let Some(item) = found else {
        return changed;
    };
    if let Some(field) = props.position
        && c.read(field) != item
    {
        c.write(field, item);
    }
    true
}

/// After scrolling stops: no longer browsing, come to rest on the nearest
/// item, and note it as the position.
fn rest(
    c: &Ctx,
    key: &Rc<str>,
    count: u64,
    props: ScrollProps,
    allow_snap: bool,
    window: gpui::AnyWindowHandle,
    cx: &mut gpui::App,
) {
    if settle_rest(c, key, count, props, allow_snap) {
        let _ = window.update(cx, |_, window, _| window.refresh());
    }
}

#[cfg(test)]
mod paging_tests {
    use super::*;

    #[test]
    fn page_offset_steps_forward_backward_and_handles_oversized_items() {
        // 6 items: width 200, gap 20, leading margin 16.
        let items = vec![
            (Value::Int(1), 16.0, 216.0),
            (Value::Int(2), 236.0, 436.0),
            (Value::Int(3), 456.0, 656.0),
            (Value::Int(4), 676.0, 876.0),
            (Value::Int(5), 896.0, 1096.0),
            (Value::Int(6), 1116.0, 1316.0),
        ];
        let viewport = 500.0;
        let max_offset = 832.0;

        // Next page from 0 aligns item 3 (first item clipped on the right).
        assert_eq!(
            compute_page_offset(&items, viewport, 0.0, max_offset, None, 1),
            Some((456.0, Value::Int(3)))
        );
        // Rapid double-click while animating toward 456 pages from 456 -> 832.
        assert_eq!(
            compute_page_offset(&items, viewport, 120.0, max_offset, Some(456.0), 1),
            Some((832.0, Value::Int(5)))
        );
        // Multi-step delta = +2 from 0 jumps directly to 832.
        assert_eq!(
            compute_page_offset(&items, viewport, 0.0, max_offset, None, 2),
            Some((832.0, Value::Int(5)))
        );
        // Already showing the end: stays unchanged.
        assert_eq!(
            compute_page_offset(&items, viewport, 832.0, max_offset, None, 1),
            None
        );
        // Prev page from 832 returns to 456 (item 3).
        assert_eq!(
            compute_page_offset(&items, viewport, 832.0, max_offset, None, -1),
            Some((456.0, Value::Int(3)))
        );
        // Prev page from 456 returns to 0 (restoring leading margin) with item 1.
        assert_eq!(
            compute_page_offset(&items, viewport, 456.0, max_offset, None, -1),
            Some((0.0, Value::Int(1)))
        );
        // Slightly past leading margin (cur == 0, origin > eps) scrolls back to 0.
        assert_eq!(
            compute_page_offset(&items, viewport, 16.0, max_offset, None, -1),
            Some((0.0, Value::Int(1)))
        );
        // Already at 0: stays unchanged.
        assert_eq!(
            compute_page_offset(&items, viewport, 0.0, max_offset, None, -1),
            None
        );

        // Oversized item wider than viewport advances to next item.
        let wide = vec![
            (Value::Int(10), 0.0, 700.0),
            (Value::Int(20), 720.0, 1000.0),
        ];
        assert_eq!(
            compute_page_offset(&wide, 500.0, 0.0, 500.0, None, 1),
            Some((500.0, Value::Int(20)))
        );
        assert_eq!(
            compute_page_offset(&wide, 500.0, 500.0, 500.0, None, -1),
            Some((0.0, Value::Int(10)))
        );
    }
}

#[cfg(all(test, feature = "test-support"))]
mod gpui_scroll_tests {
    use super::*;
    use crate::ctx::Win;
    use crate::layout::{Align, Flex, Grow, Layers, column, stack};
    use crate::navigation::{detail, sidebar, split_view};
    use crate::theme;
    use gpui::{
        AppContext, Context, InputEvent, Modifiers, Render, ScrollDelta, ScrollEvent, ScrollSource,
        TestAppContext, TouchPhase, Window, px,
    };
    use std::cell::Cell;

    struct ShellScrollView {
        win: Rc<Win>,
        footer_width: Rc<Cell<f32>>,
    }

    impl Render for ShellScrollView {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let viewport = window.viewport_size();
            self.win.width.set(f32::from(viewport.width));
            self.win.height.set(f32::from(viewport.height));
            let c = Ctx::root(
                theme::of(false, None),
                (None, None),
                Rc::clone(&self.win),
                "main",
                None,
            );
            let rows: Vec<crate::El> = (0..40)
                .map(|_| div().w_full().h(px(60.0)).into_any_element())
                .collect();
            let scroll_ctx = c.grown(Grow {
                flex: true,
                width: true,
                height: false,
                keep: false,
            });
            let scrolled = scroll_view(
                &scroll_ctx,
                "home_scroll",
                ScrollProps::default(),
                vec![column(
                    &c.grown(Grow {
                        flex: false,
                        width: true,
                        height: false,
                        keep: false,
                    }),
                    Flex {
                        gap: 8.0,
                        align: Align::Start,
                        ..Default::default()
                    },
                    rows,
                )],
            );
            let body = stack(
                &c.grown(Grow {
                    flex: true,
                    width: true,
                    height: false,
                    keep: false,
                }),
                Layers::default(),
                vec![scrolled],
            );
            let fw = Rc::clone(&self.footer_width);
            let footer_bar = div()
                .relative()
                .w_full()
                .h(px(64.0))
                .child(
                    gpui::canvas(
                        move |bounds, _, _| {
                            fw.set(f32::from(bounds.size.width));
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .into_any_element();
            let nav_sidebar = sidebar(&c, Some(220.0), Vec::new(), Vec::new(), Vec::new(), None);
            let nav_detail = detail(&c, None, None, vec![body], vec![footer_bar], None);
            div().size_full().child(split_view(
                &c.grown(Grow::ALL),
                None,
                nav_sidebar,
                nav_detail,
            ))
        }
    }

    #[gpui::test]
    fn split_view_detail_stack_scroll_view_scrolls_and_stretches_footer(cx: &mut TestAppContext) {
        let win = Win::new(
            0,
            1,
            "scroll-test".into(),
            Vec::new(),
            (1024.0, 768.0),
            None,
        );
        let footer_width = Rc::new(Cell::new(0.0f32));
        let window = cx.add_window({
            let win = Rc::clone(&win);
            let footer_width = Rc::clone(&footer_width);
            move |_, _| ShellScrollView { win, footer_width }
        });
        cx.update_window(gpui::AnyWindowHandle::from(window), |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();

        let key = scroll_key(
            &Ctx::root(
                theme::of(false, None),
                (None, None),
                Rc::clone(&win),
                "main",
                None,
            ),
            "home_scroll",
        );
        let (max_y, offset_before) = SCROLLS.with(|scrolls| {
            let scrolls = scrolls.borrow();
            let state = scrolls
                .get(&key)
                .expect("scroll state registered for home_scroll");
            (
                f32::from(state.handle.max_offset().y),
                f32::from(state.handle.offset().y),
            )
        });
        assert!(
            footer_width.get() > 500.0,
            "detail footer must stretch across detail width, got {}",
            footer_width.get()
        );
        assert!(
            max_y > 1000.0,
            "ScrollView inside Detail > Stack must overflow vertically, got max_offset.y={max_y}"
        );
        assert_eq!(offset_before, 0.0);

        // Dispatch a real scroll wheel event over the detail content area.
        gpui::AnyWindowHandle::from(window)
            .update(cx, |_, window, cx| {
                window.dispatch_event(
                    ScrollEvent {
                        position: point(px(500.0), px(300.0)),
                        delta: ScrollDelta::Pixels(point(px(0.0), px(-180.0))),
                        modifiers: Modifiers::default(),
                        touch_phase: TouchPhase::Moved,
                        source: ScrollSource::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
                window.draw(cx).clear(cx);
            })
            .unwrap();

        let offset_after = SCROLLS.with(|scrolls| {
            f32::from(
                scrolls
                    .borrow()
                    .get(&key)
                    .expect("scroll state present")
                    .handle
                    .offset()
                    .y,
            )
        });
        assert!(
            offset_after < -50.0,
            "ScrollView must move on wheel event, got offset.y={offset_after} (max_y={max_y})"
        );
    }

    #[test]
    fn noted_wrapper_fills_width_only_for_vertical_full_width_rows() {
        let win = Win::new(0, 1, "noted-test".into(), Vec::new(), (1024.0, 768.0), None);
        let base = Ctx::root(theme::of(false, None), (None, None), win, "main", None);
        let vertical_key: Rc<str> = "test/vertical".into();
        let horizontal_key: Rc<str> = "test/horizontal".into();
        let full_width = crate::Grow {
            flex: false,
            width: true,
            height: false,
            keep: false,
        };

        let vertical_full = base
            .within_scroll(vertical_key.clone(), false)
            .grown(full_width);
        assert!(noted_fills_width(&vertical_full));

        let vertical_auto = base
            .within_scroll(vertical_key.clone(), false)
            .grown(crate::Grow::NONE);
        assert!(!noted_fills_width(&vertical_auto));

        let vertical_in_row = base
            .within_scroll(vertical_key, false)
            .grown(full_width)
            .in_row();
        assert!(!noted_fills_width(&vertical_in_row));

        let horizontal_full = base.within_scroll(horizontal_key, true).grown(full_width);
        assert!(!noted_fills_width(&horizontal_full));
    }

    #[gpui::test]
    fn nested_under_bars_stack_does_not_double_lift_above_window_top(cx: &mut TestAppContext) {
        struct NestedUnderBarsView {
            win: Rc<Win>,
            inner_top: Rc<Cell<f32>>,
        }

        impl Render for NestedUnderBarsView {
            fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
                let viewport = window.viewport_size();
                let top = 28.0_f32;
                self.win.width.set(f32::from(viewport.width));
                self.win.height.set(f32::from(viewport.height) - top);
                self.win.title_bar.set(top);
                let c = Ctx::root(
                    theme::of(false, None),
                    (None, None),
                    Rc::clone(&self.win),
                    "main",
                    None,
                );
                let inner_top = Rc::clone(&self.inner_top);
                let probe = gpui::canvas(
                    move |bounds, _, _| inner_top.set(f32::from(bounds.origin.y)),
                    |_, _, _, _| {},
                )
                .size_full()
                .into_any_element();
                let inner_ctx = c.under_bars().grown(Grow::ALL);
                let inner = stack(
                    &inner_ctx,
                    Layers {
                        under_bars: true,
                        ..Default::default()
                    },
                    vec![probe],
                );
                let outer = stack(
                    &c.grown(Grow::ALL),
                    Layers {
                        under_bars: true,
                        ..Default::default()
                    },
                    vec![inner],
                );
                div().size_full().flex().flex_col().pt(px(top)).child(outer)
            }
        }

        let win = Win::new(
            0,
            1,
            "under-bars-test".into(),
            Vec::new(),
            (800.0, 600.0),
            None,
        );
        let inner_top = Rc::new(Cell::new(-999.0_f32));
        let window = cx.add_window({
            let win = Rc::clone(&win);
            let inner_top = Rc::clone(&inner_top);
            move |_, _| NestedUnderBarsView { win, inner_top }
        });
        cx.update_window(gpui::AnyWindowHandle::from(window), |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(
            inner_top.get().abs() < 1.0,
            "nested Stack(under_bars: true) must sit at y=0, got y={}",
            inner_top.get()
        );
    }
}
