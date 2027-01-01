//! Conditional and repeated content, and the containers that navigate:
//! the sidebar split view, push navigation, tabs and adaptive layouts.

use crate::controls::{self, Actions};
use crate::ctx::{Field, Page, PageScope};
use crate::host::host;
use crate::protocol::Value;
use crate::reactive::{Cell, Scope, batch, effect, on_cleanup, untrack};
use crate::text::tr;
use crate::value::{as_list, at, key_text, payload, some, tag};
use crate::widgets::SearchProps;
use crate::{Act, Branch, Build, Ctx, Get, Parent, Str, icons, motion, windows};
use adw::prelude::*;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::time::Duration;

/// Bounded LRU page keep-alive limits for `Tabs` and top-level `SplitView` detail `Match`.
const TABS_KEEP_ALIVE_LIMIT: usize = 3;
const MATCH_KEEP_ALIVE_LIMIT: usize = 2;
/// Delay before trimming hidden kept-alive pages' image textures and virtualized list rows.
const HIDDEN_PAGE_TRIM_DELAY_MS: u64 = 180;

/// Bounded LRU tracker for kept-alive page keys.
struct KeepAliveLru<K> {
    limit: usize,
    order: VecDeque<K>,
}

impl<K: PartialEq> KeepAliveLru<K> {
    fn new(limit: usize) -> Self {
        Self {
            limit: limit.max(1),
            order: VecDeque::new(),
        }
    }

    fn touch(&mut self, key: K) -> Option<K> {
        if let Some(pos) = self.order.iter().position(|k| *k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key);
        if self.order.len() > self.limit {
            self.order.pop_front()
        } else {
            None
        }
    }

    fn remove(&mut self, key: &K) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.order.len()
    }
}

fn clear_focus_within(win: &crate::windows::Win, container: &impl IsA<gtk::Widget>) {
    if let Some(focus) = gtk::prelude::RootExt::focus(&win.window)
        && focus.is_ancestor(container.as_ref())
    {
        gtk::prelude::RootExt::set_focus(&win.window, None::<&gtk::Widget>);
    }
}

/// An editing region consumes the first outside pointer gesture at the window
/// capture phase, before a button or slider can act on it.
#[allow(non_snake_case)]
pub fn FocusRegion(p: &Parent, ctx: &Ctx, children: Build) {
    let region = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    children(&Parent::of_box(&region), ctx);
    p.add(&region);
    let window = ctx.win().window.clone();
    let controller = gtk::EventControllerLegacy::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak_region = region.downgrade();
    let weak_window = window.downgrade();
    let held = std::cell::Cell::new(false);
    controller.connect_event(move |_, event| {
        use gtk::gdk::EventType;
        use gtk::glib::Propagation;
        let kind = event.event_type();
        if held.get() {
            match kind {
                EventType::ButtonRelease | EventType::TouchEnd | EventType::TouchCancel => {
                    held.set(false);
                    return Propagation::Stop;
                }
                EventType::MotionNotify | EventType::TouchUpdate => return Propagation::Stop,
                _ => {}
            }
        }
        if !matches!(kind, EventType::ButtonPress | EventType::TouchBegin) {
            return Propagation::Proceed;
        }
        held.set(false);
        let (Some(region), Some(window)) = (weak_region.upgrade(), weak_window.upgrade()) else {
            return Propagation::Proceed;
        };
        if !region.is_mapped() || event.surface() != window.surface() {
            return Propagation::Proceed;
        }
        let Some(focus) = gtk::prelude::RootExt::focus(&window) else {
            return Propagation::Proceed;
        };
        if !focus.is_ancestor(&region)
            || !(focus.is::<gtk::Editable>() || focus.is::<gtk::TextView>())
        {
            return Propagation::Proceed;
        }
        let (Some((x, y)), Some(bounds)) = (event.position(), region.compute_bounds(&window))
        else {
            return Propagation::Proceed;
        };
        let (dx, dy) = window.surface_transform();
        if bounds.contains_point(&gtk::graphene::Point::new((x + dx) as f32, (y + dy) as f32)) {
            return Propagation::Proceed;
        }
        held.set(true);
        gtk::prelude::RootExt::set_focus(&window, None::<&gtk::Widget>);
        Propagation::Stop
    });
    window.add_controller(controller.clone());
    on_cleanup(move || window.remove_controller(&controller));
}

/// Marks a region within a borderless or custom-titlebar window that drags
/// the window on primary button press without blocking interactive controls.
#[allow(non_snake_case)]
pub fn WindowDragArea(p: &Parent, ctx: &Ctx, children: Build) {
    let area = gtk::Box::new(gtk::Orientation::Vertical, 0);
    children(&Parent::of_box(&area), ctx);
    p.add(&area);
    let win = Rc::downgrade(ctx.win());
    let area_ref = area.downgrade();
    let drag_click = gtk::GestureClick::new();
    drag_click.set_button(gtk::gdk::BUTTON_PRIMARY);
    drag_click.connect_pressed(move |gesture, _, x, y| {
        let (Some(win), Some(area)) = (win.upgrade(), area_ref.upgrade()) else {
            return;
        };
        if let Some(picked) = area.pick(x, y, gtk::PickFlags::DEFAULT)
            && windows::is_interactive_widget(&picked)
        {
            return;
        }
        let (wx, wy) = area
            .compute_point(&win.window, &gtk::graphene::Point::new(x as f32, y as f32))
            .map(|point| (f64::from(point.x()), f64::from(point.y())))
            .unwrap_or((x, y));
        let def = win.def();
        if def.borderless
            && windows::resize_edge(
                def.resizable,
                true,
                wx,
                wy,
                f64::from(win.window.width()),
                f64::from(win.window.height()),
            )
            .is_some()
        {
            return;
        }
        let Some(surface) = win.window.surface() else {
            return;
        };
        let Ok(toplevel) = surface.downcast::<gtk::gdk::Toplevel>() else {
            return;
        };
        if let Some(device) = gesture.device() {
            toplevel.begin_move(
                &device,
                gesture.current_button() as i32,
                wx,
                wy,
                gesture.current_event_time(),
            );
            windows::schedule_x11_edge_snap_after_drag(&win);
        }
    });
    area.add_controller(drag_click);
}

/// Content that a builder replaces: the current scope and region.
pub(crate) struct Slot {
    region: Parent,
    owner: RefCell<Option<Scope>>,
    /// Whether it showed content before: what comes later appears in an
    /// update.
    filled: std::cell::Cell<bool>,
    /// The stagger clock of the container it stands in.
    clock: Option<Rc<motion::Clock>>,
}

impl Slot {
    pub(crate) fn new(region: Parent) -> Rc<Self> {
        let slot = Rc::new(Self {
            region,
            owner: RefCell::new(None),
            filled: std::cell::Cell::new(false),
            clock: motion::clock(),
        });
        let ended = Rc::clone(&slot);
        on_cleanup(move || ended.end());
        slot
    }

    pub(crate) fn end(&self) {
        let owner = self.owner.borrow_mut().take();
        if let Some(owner) = owner {
            owner.dispose();
        }
    }

    /// Replace the content with what `build` makes, outside any effect.
    /// `structural` content (of `if`, `match` and `ForEach`) appears with
    /// its transitions after the first time.
    pub(crate) fn fill(&self, structural: bool, build: impl FnOnce(&Parent)) {
        let entering = structural && (self.filled.replace(true) || motion::entering());
        untrack(|| {
            self.end();
            self.region.clear();
            let owner = Scope::detached();
            motion::with_entering(entering, || {
                motion::with_clock(self.clock.clone(), || owner.run(|| build(&self.region)))
            });
            *self.owner.borrow_mut() = Some(owner);
        });
    }

    fn clear(&self) {
        untrack(|| {
            self.end();
            self.region.clear();
        });
    }

    fn clear_deferred(&self) {
        untrack(|| {
            let owner = self.owner.borrow_mut().take();
            self.region.clear();
            if let Some(owner) = owner {
                crate::lazy::defer_dispose(owner, None);
            }
        });
    }
}

/// Conditional content: `branch` picks an arm, or none. Only a change of
/// arm rebuilds; the arm's own bindings update in place.
#[allow(non_snake_case)]
pub fn When(p: &Parent, ctx: &Ctx, branch: Branch, arms: Vec<Build>) {
    when(p, ctx, branch, arms, false);
}

/// A presentation that does not leave its layout/focusable widgets behind
/// for an exit transition. The owner of `view` lives in the calling scope.
pub fn present_when(p: &Parent, ctx: &Ctx, condition: Get, view: Build) {
    let branch = Rc::new(move |c: &Ctx| crate::value::truthy(&condition(c)).then_some(0));
    when(p, ctx, branch, vec![view], true);
}

pub(crate) fn when(p: &Parent, ctx: &Ctx, branch: Branch, arms: Vec<Build>, immediate: bool) {
    let slot = Slot::new(if immediate {
        p.presentation_region()
    } else {
        p.region()
    });
    let current: Rc<std::cell::Cell<Option<Option<usize>>>> = Rc::new(std::cell::Cell::new(None));
    let ctx = ctx.clone();
    effect(move || {
        let next = branch(&ctx);
        if current.get() == Some(next) {
            return;
        }
        current.set(Some(next));
        match next.and_then(|index| arms.get(index)) {
            Some(arm) => {
                let arm = Rc::clone(arm);
                slot.fill(true, |region| arm(region, &ctx));
            }
            None => {
                slot.filled.set(true);
                slot.clear();
            }
        }
    });
}

/// `if let Some(var) = value { then } else { otherwise }`.
#[allow(non_snake_case)]
pub fn IfLet(
    p: &Parent,
    ctx: &Ctx,
    var: &'static str,
    value: Get,
    then: Build,
    otherwise: Option<Build>,
) {
    let read = Rc::clone(&value);
    let at = ctx.clone();
    let inner = ctx.with_local(var, Rc::new(move || some(read(&at)).unwrap_or(Value::Unit)));
    let mut arms = vec![build_in(then, inner)];
    if let Some(otherwise) = otherwise {
        arms.push(otherwise);
    }
    let has_else = arms.len() > 1;
    When(
        p,
        ctx,
        Rc::new(move |ctx| match value(ctx) {
            Value::Optional(Some(_)) => Some(0),
            _ if has_else => Some(1),
            _ => None,
        }),
        arms,
    );
}

/// An arm builder that runs in a fixed context.
fn build_in(build: Build, ctx: Ctx) -> Build {
    Rc::new(move |p, _| build(p, &ctx))
}

/// One arm of a `match`: the variant (`None` for `_`), the names its
/// payload fields bind, and its content.
pub struct MatchArm {
    pub variant: Option<u32>,
    pub bindings: Vec<(&'static str, usize)>,
    pub build: Build,
}

#[allow(non_snake_case)]
pub fn Match(p: &Parent, ctx: &Ctx, value: Get, arms: Vec<MatchArm>) {
    let variants: Vec<Option<u32>> = arms.iter().map(|arm| arm.variant).collect();
    let builders: Vec<Build> = arms
        .into_iter()
        .map(|arm| {
            let bindings = arm.bindings;
            let build = arm.build;
            let value = Rc::clone(&value);
            Rc::new(move |p: &Parent, arm_ctx: &Ctx| {
                let mut inner = arm_ctx.clone();
                for &(name, field) in &bindings {
                    let read = Rc::clone(&value);
                    let at = arm_ctx.clone();
                    inner = inner.with_local(name, Rc::new(move || payload(read(&at), field)));
                }
                build(p, &inner);
            }) as Build
        })
        .collect();
    When(
        p,
        ctx,
        Rc::new(move |ctx| {
            let tag = tag(&value(ctx));
            variants
                .iter()
                .position(|variant| variant.is_some() && *variant == tag)
                .or_else(|| variants.iter().position(Option::is_none))
        }),
        builders,
    );
}

/// Kept-alive `Match` for top-level non-transition `SplitView` detail routing:
/// keeps up to `MATCH_KEEP_ALIVE_LIMIT` (2) recently visited arms mounted in a
/// native `gtk::Stack`, isolating focus, shortcuts, timers, `Svg`, `Marquee`,
/// `Video`, and `WebPage` immediately on hide and trimming hidden textures and
/// virtualized list rows after 180 ms.
#[allow(non_snake_case)]
pub fn KeepAliveMatch(p: &Parent, ctx: &Ctx, value: Get, arms: Vec<MatchArm>) {
    struct KeptArm {
        holder: gtk::Box,
        owner: Scope,
        page_scope: Rc<PageScope>,
        arm_value: Cell<Value>,
        trim_timer: Rc<RefCell<Option<glib::SourceId>>>,
    }

    impl KeptArm {
        fn cancel_trim(&self) {
            if let Some(source) = self.trim_timer.borrow_mut().take() {
                source.remove();
            }
        }
    }

    type KeepAliveArmBuild = Rc<dyn Fn(&Parent, &Ctx, Cell<Value>)>;

    let variants: Vec<Option<u32>> = arms.iter().map(|arm| arm.variant).collect();
    let builders: Vec<KeepAliveArmBuild> = arms
        .into_iter()
        .map(|arm| {
            let bindings = arm.bindings;
            let build = arm.build;
            Rc::new(move |p: &Parent, arm_ctx: &Ctx, arm_value: Cell<Value>| {
                let mut inner = arm_ctx.clone();
                for &(name, field) in &bindings {
                    let slot = arm_value.clone();
                    inner = inner.with_local(name, Rc::new(move || payload(slot.get(), field)));
                }
                build(p, &inner);
            }) as KeepAliveArmBuild
        })
        .collect();

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::None);
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_hhomogeneous(false);
    stack.set_vhomogeneous(false);

    let cached: Rc<RefCell<HashMap<usize, KeptArm>>> = Rc::new(RefCell::new(HashMap::new()));
    let lru: Rc<RefCell<KeepAliveLru<usize>>> =
        Rc::new(RefCell::new(KeepAliveLru::new(MATCH_KEEP_ALIVE_LIMIT)));
    let current: Rc<std::cell::Cell<Option<usize>>> = Rc::new(std::cell::Cell::new(None));

    {
        let cached = Rc::clone(&cached);
        let stack = stack.clone();
        on_cleanup(move || {
            for (_, arm) in cached.borrow_mut().drain() {
                arm.cancel_trim();
                arm.page_scope.set_shown(false);
                stack.remove(&arm.holder);
                crate::lazy::defer_dispose(arm.owner, None);
            }
        });
    }

    let at = ctx.clone();
    let shown_stack = stack.clone();
    effect(move || {
        let current_val = value(&at);
        let tag = tag(&current_val);
        let next = variants
            .iter()
            .position(|variant| variant.is_some() && *variant == tag)
            .or_else(|| variants.iter().position(Option::is_none));
        if current.get() == next && (next.is_none() || cached.borrow().contains_key(&next.unwrap()))
        {
            if let Some(idx) = next
                && let Some(arm) = cached.borrow().get(&idx)
            {
                let slot = arm.arm_value.clone();
                untrack(|| slot.set(current_val));
            }
            return;
        }
        let prev = current.replace(next);
        untrack(|| {
            batch(|| {
                if let Some(prev_idx) = prev
                    && Some(prev_idx) != next
                    && let Some(prev_arm) = cached.borrow().get(&prev_idx)
                {
                    prev_arm.cancel_trim();
                    prev_arm.page_scope.set_shown(false);
                    clear_focus_within(at.win(), &prev_arm.holder);
                    prev_arm.holder.set_can_focus(false);
                    prev_arm.holder.set_can_target(false);
                    let scope_trim = Rc::clone(&prev_arm.page_scope);
                    let timer_slot = Rc::clone(&prev_arm.trim_timer);
                    *prev_arm.trim_timer.borrow_mut() = Some(glib::timeout_add_local_once(
                        Duration::from_millis(HIDDEN_PAGE_TRIM_DELAY_MS),
                        move || {
                            timer_slot.borrow_mut().take();
                            if !scope_trim.shown.peek() {
                                scope_trim.trim();
                                crate::lazy::schedule_idle_memory_trim();
                            }
                        },
                    ));
                }

                let Some(idx) = next else {
                    shown_stack.set_visible(false);
                    return;
                };
                if let Some(evicted_idx) = lru.borrow_mut().touch(idx)
                    && evicted_idx != idx
                    && let Some(evicted) = cached.borrow_mut().remove(&evicted_idx)
                {
                    evicted.cancel_trim();
                    evicted.page_scope.set_shown(false);
                    shown_stack.remove(&evicted.holder);
                    crate::lazy::defer_dispose(evicted.owner, None);
                }

                let name = format!("m{idx}");
                let already_mounted = cached.borrow().contains_key(&idx);
                if already_mounted {
                    if let Some(arm) = cached.borrow().get(&idx) {
                        arm.cancel_trim();
                        arm.arm_value.set(current_val);
                        arm.holder.set_can_focus(true);
                        arm.holder.set_can_target(true);
                        arm.page_scope.set_shown(true);
                        arm.page_scope.restore();
                    }
                    shown_stack.set_visible(true);
                    shown_stack.set_visible_child_name(&name);
                } else if let Some(builder) = builders.get(idx) {
                    let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
                    holder.set_hexpand(true);
                    holder.set_vexpand(true);
                    shown_stack.add_named(&holder, Some(&name));
                    let page_scope = PageScope::new(true);
                    let arm_value = Cell::new(current_val);
                    let owner = Scope::detached();
                    let arm_ctx = at.with_page_scope(Rc::clone(&page_scope));
                    owner.run(|| builder(&Parent::of_box(&holder), &arm_ctx, arm_value.clone()));
                    cached.borrow_mut().insert(
                        idx,
                        KeptArm {
                            holder,
                            owner,
                            page_scope,
                            arm_value,
                            trim_timer: Rc::new(RefCell::new(None)),
                        },
                    );
                    shown_stack.set_visible(true);
                    shown_stack.set_visible_child_name(&name);
                }
            });
        });
    });
    p.add(&stack);
}

/// A preview list's rows: each one's height, the gap between them, and the
/// height of the line counting the rows left out.
pub struct PreviewListProps {
    pub item_height: f64,
    pub gap: f64,
    pub more_height: f64,
}

/// A height-bounded preview. The overlay's measuring child has no intrinsic
/// height, so the rows cannot enlarge their own viewport.
#[allow(non_snake_case)]
pub fn PreviewList(
    p: &Parent,
    ctx: &Ctx,
    items: Get,
    key: usize,
    var: &'static str,
    props: PreviewListProps,
    row: Build,
) {
    let PreviewListProps {
        item_height,
        gap,
        more_height,
    } = props;
    let gap = gap.max(0.0);
    let more_height = more_height.max(0.0);
    let viewport = gtk::Overlay::new();
    viewport.set_hexpand(true);
    viewport.set_vexpand(true);
    let measure = gtk::DrawingArea::new();
    measure.set_hexpand(true);
    measure.set_vexpand(true);
    viewport.set_child(Some(&measure));
    let column = gtk::Box::new(gtk::Orientation::Vertical, gap.round() as i32);
    column.set_halign(gtk::Align::Center);
    column.set_valign(gtk::Align::Start);
    viewport.add_overlay(&column);
    viewport.set_measure_overlay(&column, false);
    viewport.set_clip_overlay(&column, true);
    let rows = gtk::Box::new(gtk::Orientation::Vertical, gap.round() as i32);
    column.append(&rows);
    // The count stands in a capsule, as on the other targets; its text is
    // dimmed, not the capsule.
    let badge = gtk::Label::new(None);
    badge.add_css_class("caption");
    badge.add_css_class("dim-label");
    badge.set_hexpand(true);
    let more = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    more.add_css_class("bern-preview-more");
    more.set_halign(gtk::Align::Center);
    more.set_height_request(more_height.round() as i32);
    more.append(&badge);
    column.append(&more);
    let height = Cell::new(0.0_f64);
    let measured = height.clone();
    measure.connect_resize(move |_, _, h| measured.set(f64::from(h)));
    let badge_items = items.clone();
    let badge_height = height.clone();
    let shown: Get = Rc::new(move |ctx| {
        let mut list = as_list(items(ctx));
        let total = list.len();
        let h = height.get();
        let count = if total == 0 || h <= 0.0 || item_height <= 0.0 {
            0
        } else if total as f64 * item_height + total.saturating_sub(1) as f64 * gap <= h {
            total
        } else {
            (((h - more_height).max(0.0) / (item_height + gap)).floor() as usize).min(total)
        };
        list.truncate(count);
        Value::List(list)
    });
    // The badge uses the same geometry without constructing omitted rows.
    Each(
        &Parent::of_box(&rows),
        ctx,
        shown.clone(),
        key,
        var,
        None,
        row,
    );
    let at = ctx.clone();
    effect(move || {
        let count = as_list(shown(&at)).len();
        let remaining = as_list(badge_items(&at)).len().saturating_sub(count);
        rows.set_visible(count > 0);
        badge.set_text(&format!("+{remaining}"));
        more.set_visible(remaining > 0 && badge_height.get() >= more_height);
    });
    p.add(&viewport);
}

struct Row {
    key: String,
    value: Cell<Value>,
    owner: Scope,
    region: Parent,
}

/// Rows that enter in turns are built this long before their turn comes,
/// so their pictures and text are ready when they start to appear.
const BUILT_AHEAD: f64 = 1.0 / 60.0;

/// A row that enters in turns, waiting to be built near its turn.
struct Waiting {
    due: std::time::Instant,
    /// When the turns began, its turn among them, and their step.
    began: std::time::Instant,
    turn: u32,
    step: f64,
    owner: Scope,
    fill: Box<dyn FnOnce(Option<Rc<motion::Clock>>)>,
}

/// The rows a list builds late, one a frame: rows built between two frames
/// would all be laid out in the next one.
#[derive(Default)]
struct Late {
    rows: RefCell<std::collections::VecDeque<Waiting>>,
    /// The row widget whose frame clock builds them, while it does.
    ticking: RefCell<Option<glib::WeakRef<gtk::Widget>>>,
}

impl Late {
    /// Build the waiting rows on `widget`'s frame clock, unless a live one
    /// already does; without one, build them all now.
    fn start(self: &Rc<Self>, widget: Option<gtk::Widget>) {
        if self.rows.borrow().is_empty() {
            return;
        }
        let live = self
            .ticking
            .borrow()
            .as_ref()
            .and_then(|weak| weak.upgrade())
            .is_some();
        if live {
            return;
        }
        let Some(widget) = widget else {
            while let Some(waiting) = self.next(None) {
                Self::build(waiting);
            }
            return;
        };
        *self.ticking.borrow_mut() = Some(widget.downgrade());
        let late = Rc::clone(self);
        widget.add_tick_callback(move |_, _| {
            if let Some(waiting) = late.next(Some(std::time::Instant::now())) {
                Self::build(waiting);
            }
            if late.rows.borrow().is_empty() {
                late.ticking.borrow_mut().take();
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// The first row still waiting, once it is due at `now` (any time
    /// without one); rows that left are dropped.
    fn next(&self, now: Option<std::time::Instant>) -> Option<Waiting> {
        let mut rows = self.rows.borrow_mut();
        while rows
            .front()
            .is_some_and(|waiting| waiting.owner.is_disposed())
        {
            rows.pop_front();
        }
        match (rows.front(), now) {
            (Some(waiting), Some(now)) if waiting.due > now => None,
            _ => rows.pop_front(),
        }
    }

    fn build(waiting: Waiting) {
        let late = waiting.began.elapsed().as_secs_f64();
        let clock = motion::late_clock(waiting.step, waiting.turn, late);
        let fill = waiting.fill;
        untrack(|| waiting.owner.run(|| fill(Some(clock))));
    }
}

/// Keyed rows: a row keeps its widgets, controls and state while its key
/// stays; its value is a cell the row's bindings read. Rows added after the
/// first ones appear with their transitions; with `stagger` they take
/// turns, and each but the first is built just before its turn, one a
/// frame, instead of with the others: a page of rows that enter one by one
/// would otherwise be built and laid out in one frame, which stalls it.
/// Each row's place is kept from the start, so they arrive in order.
#[allow(non_snake_case)]
pub fn Each(
    p: &Parent,
    ctx: &Ctx,
    items: Get,
    key: usize,
    var: &'static str,
    stagger: Option<f64>,
    row: Build,
) {
    let region = p.region();
    let rows: Rc<RefCell<Vec<Row>>> = Rc::new(RefCell::new(Vec::new()));
    let ended = Rc::clone(&rows);
    let late = Rc::new(Late::default());
    let abandoned = Rc::clone(&late);
    on_cleanup(move || {
        abandoned.rows.borrow_mut().clear();
        for row in ended.borrow_mut().drain(..) {
            row.owner.dispose();
        }
    });
    let ctx = ctx.clone();
    let outer = motion::clock();
    let started = std::cell::Cell::new(false);
    // Staggering rows also appear with what the list stands in.
    let first_entering = motion::entering() || (stagger.is_some() && motion::appearing());
    effect(move || {
        let list = as_list(items(&ctx));
        let entering = started.replace(true) || first_entering;
        let clock = match stagger {
            Some(step) if !motion::reduced() => {
                Some(motion::with_entering(entering, || motion::new_clock(step)))
            }
            _ => outer.clone(),
        };
        // Rows entering in turns, after the first, wait for theirs.
        let turns = match (&clock, stagger) {
            (Some(clock), Some(_)) if entering && !motion::reduced() => Some(Rc::clone(clock)),
            _ => None,
        };
        let began = std::time::Instant::now();
        let mut built_now = false;
        let mut waiting: u32 = 0;
        untrack(|| {
            let previous: Vec<Row> = rows.borrow_mut().drain(..).collect();
            let order_before: Vec<String> = previous.iter().map(|row| row.key.clone()).collect();
            let mut old: HashMap<String, Row> = previous
                .into_iter()
                .map(|row| (row.key.clone(), row))
                .collect();
            let mut next = Vec::new();
            for item in list {
                let key_value = at(item.clone(), &[key]);
                let id = key_text(&key_value);
                if let Some(existing) = old.remove(&id) {
                    existing.value.set(item);
                    next.push(existing);
                    continue;
                }
                let value = Cell::new(item);
                let owner = Scope::detached();
                let child = region.region();
                let read = value.clone();
                let shown_key = id.clone();
                let row_ctx = ctx
                    .with_key(Rc::new(move || shown_key.clone()))
                    .with_local(var, Rc::new(move || read.get()));
                let build = Rc::clone(&row);
                let scroll = ctx.scroll().cloned();
                let fill = {
                    let child = child.clone();
                    move |clock: Option<Rc<motion::Clock>>| {
                        motion::with_entering(entering, || {
                            motion::with_clock(clock, || build(&child, &row_ctx))
                        });
                        // Rows are the items a scroll view comes to rest on.
                        if let (Some(scroll), Some(first)) = (scroll, child.widgets().first()) {
                            let item = if scroll.arrival_nudge {
                                child.ensure_motion(first)
                            } else {
                                first.clone()
                            };
                            scroll.add_item(key_value, &item);
                        }
                    }
                };
                match &turns {
                    Some(turns) if built_now => {
                        // Its turn, had it been built with the first row,
                        // and when to build it: just before that.
                        let step = turns.step();
                        let turn = turns.next_turn() + waiting;
                        waiting += 1;
                        let due = (f64::from(turn) * step - BUILT_AHEAD).max(0.0);
                        late.rows.borrow_mut().push_back(Waiting {
                            due: began + std::time::Duration::from_secs_f64(due),
                            began,
                            turn,
                            step,
                            owner: owner.clone(),
                            fill: Box::new(fill),
                        });
                    }
                    _ => {
                        built_now = true;
                        owner.run(|| fill(clock.clone()));
                    }
                }
                next.push(Row {
                    key: id,
                    value,
                    owner,
                    region: child,
                });
            }
            for (_, stale) in old {
                stale.owner.dispose();
                region.remove_region(&stale.region);
            }
            // New rows were added at the end; reorder only when the kept
            // rows changed order.
            let kept: Vec<&String> = order_before
                .iter()
                .filter(|key| next.iter().any(|row| &row.key == *key))
                .collect();
            let in_order = next.iter().take(kept.len()).map(|row| &row.key).eq(kept);
            if !in_order {
                let order: Vec<Parent> = next.iter().map(|row| row.region.clone()).collect();
                region.reorder(&order);
            }
            let shown = next
                .iter()
                .find_map(|row| row.region.widgets().first().cloned());
            *rows.borrow_mut() = next;
            late.start(shown);
        });
    });
}

/// A list of rows; inside a form section the rows join the section.
#[allow(non_snake_case)]
pub fn List(p: &Parent, ctx: &Ctx, children: Build) {
    if p.is_list() {
        children(p, ctx);
        return;
    }
    let list = crate::widgets::boxed_list();
    // Its rows span the width it is given, in a column of any alignment.
    list.set_hexpand(true);
    children(&Parent::of_list(&list), ctx);
    p.add(&list);
}

/// The name of an enum variant value of `enum_name`, for `ui.select`.
fn variant_name(enum_name: &str, value: &Value) -> &'static str {
    let Some(variant) = tag(value) else {
        return "";
    };
    let def: &'static crate::AppDef = host().def;
    def.types
        .enum_def(enum_name)
        .and_then(|def| def.variants.get(variant as usize))
        .map(|variant| variant.name.as_str())
        .unwrap_or("")
}

/// A sidebar item while it is mounted.
pub(crate) struct Entry {
    value: Value,
    name: &'static str,
    label: Rc<dyn Fn() -> String>,
    row: gtk::ListBoxRow,
}

#[derive(Clone)]
enum SplitHost {
    Navigation(adw::NavigationSplitView),
    Overlay(adw::OverlaySplitView),
}

const SIDEBAR_MIN_WIDTH: f64 = 180.0;
const SIDEBAR_MAX_WIDTH: f64 = 480.0;
const SIDEBAR_MIN_CONTENT_WIDTH: f64 = 280.0;

fn clamp_sidebar_width(width: f64) -> f64 {
    width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH).round()
}

fn sidebar_width_store_path(bundle_id: &str) -> std::path::PathBuf {
    let safe_id: String = bundle_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let folder = if safe_id.is_empty() {
        "app".to_string()
    } else {
        safe_id
    };
    windows::state_base_dir()
        .join("bern")
        .join(folder)
        .join("sidebar-widths.json")
}

fn load_persisted_sidebar_width_from(path: &std::path::Path, key: &str) -> Option<f64> {
    let text = std::fs::read_to_string(path).ok()?;
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).ok()?;
    let entry = map.get(key)?;
    let width = entry
        .as_f64()
        .or_else(|| entry.get("width").and_then(|v| v.as_f64()))?;
    if !width.is_finite() || width <= 0.0 {
        return None;
    }
    Some(clamp_sidebar_width(width))
}

fn save_persisted_sidebar_width_to(path: &std::path::Path, key: &str, width: f64) {
    if key.is_empty() || !width.is_finite() || width <= 0.0 {
        return;
    }
    let clamped = clamp_sidebar_width(width);
    let mut map: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    map.insert(key.to_string(), serde_json::Value::from(clamped));
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(serialized) = serde_json::to_string_pretty(&serde_json::Value::Object(map)) {
        let _ = std::fs::write(path, serialized);
    }
}

fn load_persisted_sidebar_width(bundle_id: &str, key: &str) -> Option<f64> {
    let path = sidebar_width_store_path(bundle_id);
    load_persisted_sidebar_width_from(&path, key)
}

fn save_persisted_sidebar_width(bundle_id: &str, key: &str, width: f64) {
    let path = sidebar_width_store_path(bundle_id);
    save_persisted_sidebar_width_to(&path, key, width);
}

impl SplitHost {
    fn is_sidebar_shown(&self) -> bool {
        match self {
            SplitHost::Navigation(split) => !split.is_collapsed(),
            SplitHost::Overlay(overlay) => !overlay.is_collapsed() && overlay.shows_sidebar(),
        }
    }

    /// Apply a user-dragged or persisted sidebar width in pixels while keeping
    /// `min_sidebar_width` at `SIDEBAR_MIN_WIDTH` so narrow windows can still
    /// shrink smoothly past the collapse breakpoint without propping open the
    /// window's minimum width.
    fn apply_dragged_width(&self, width: f64) {
        let clamped = clamp_sidebar_width(width);
        match self {
            SplitHost::Navigation(split) => {
                split.set_sidebar_width_unit(adw::LengthUnit::Px);
                split.set_min_sidebar_width(SIDEBAR_MIN_WIDTH);
                split.set_max_sidebar_width(clamped);
                split.set_sidebar_width_fraction(0.65);
            }
            SplitHost::Overlay(overlay) => {
                overlay.set_sidebar_width_unit(adw::LengthUnit::Px);
                overlay.set_min_sidebar_width(SIDEBAR_MIN_WIDTH);
                overlay.set_max_sidebar_width(clamped);
                overlay.set_sidebar_width_fraction(0.65);
            }
        }
    }
}

/// The items a sidebar shows now, as they mount and leave with `if`,
/// `match` and `ForEach`.
pub struct Registry {
    entries: RefCell<Vec<Rc<Entry>>>,
    version: crate::reactive::Version,
    selection: Field,
    ctx: Ctx,
    showing_detail: RefCell<Option<SplitHost>>,
}

impl Registry {
    fn add(self: &Rc<Self>, entry: Rc<Entry>) {
        self.entries.borrow_mut().push(Rc::clone(&entry));
        self.version.bump();
        let registry = Rc::downgrade(self);
        on_cleanup(move || {
            if let Some(registry) = registry.upgrade() {
                registry
                    .entries
                    .borrow_mut()
                    .retain(|kept| !Rc::ptr_eq(kept, &entry));
                registry.version.bump();
            }
        });
    }

    fn choose(&self, value: Value) {
        self.ctx.write(self.selection, value);
        match self.showing_detail.borrow().as_ref() {
            Some(SplitHost::Navigation(split)) => split.set_show_content(true),
            Some(SplitHost::Overlay(overlay)) if overlay.is_collapsed() => {
                overlay.set_show_sidebar(false);
            }
            _ => {}
        }
    }

    /// Mounted items in the order they show.
    fn ordered(&self) -> Vec<Rc<Entry>> {
        let mut entries = self.entries.borrow().clone();
        entries.sort_by_key(|entry| entry.row.index());
        entries
    }

    fn selected(&self, value: &Value) -> Option<Rc<Entry>> {
        self.entries
            .borrow()
            .iter()
            .find(|entry| entry.value == *value)
            .cloned()
    }
}

pub struct SidebarItemProps {
    pub value: Get,
    /// The enum of the selection, for the names `ui.select` takes.
    pub enum_name: &'static str,
    pub label: Option<Str>,
    pub icon: Option<&'static str>,
    pub style: Option<&'static crate::style::StyleDef>,
    /// A count at the trailing end, hidden while it is zero.
    pub badge: Option<crate::motion::Num>,
}

/// One sidebar destination; it is part of the selection while mounted.
#[allow(non_snake_case)]
pub fn SidebarItem(p: &Parent, ctx: &Ctx, props: SidebarItemProps) {
    let Some(registry) = ctx.sidebar().cloned() else {
        return;
    };
    let value = untrack(|| (props.value)(ctx));
    let label: Rc<dyn Fn() -> String> = match props.label {
        Some(label) => {
            let at = ctx.clone();
            Rc::new(move || label(&at))
        }
        None => Rc::new(String::new),
    };
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    if let Some(icon) = props.icon {
        content.append(&icons::image(icon));
    }
    let text = gtk::Label::new(None);
    text.add_css_class("bern-sidebar-label");
    text.set_xalign(0.0);
    text.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let shown = text.clone();
    let read = Rc::clone(&label);
    effect(move || shown.set_label(&read()));
    text.set_hexpand(true);
    content.append(&text);
    if let Some(badge) = &props.badge {
        let count = gtk::Label::new(None);
        count.add_css_class("bern-badge");
        count.add_css_class("numeric");
        count.set_valign(gtk::Align::Center);
        let shown = count.clone();
        crate::motion::bind_number(ctx, badge, None, &count, move |value| {
            let value = value.round().max(0.0) as i64;
            shown.set_visible(value > 0);
            shown.set_label(&value.to_string());
        });
        content.append(&count);
    }
    let row = gtk::ListBoxRow::new();
    match props.style {
        Some(style) => {
            content.add_css_class("bern-sidebar-content");
            let motion = crate::motion::MotionBox::wrap(&content);
            row.add_css_class("bern-styled-row");
            row.set_child(Some(&motion));
            crate::style::apply(style, row.upcast_ref(), content.upcast_ref(), &motion);
        }
        None => row.set_child(Some(&content)),
    }
    p.add(&row);
    registry.add(Rc::new(Entry {
        name: variant_name(props.enum_name, &value),
        value,
        label,
        row,
    }));
}

/// A titled group of sidebar items.
#[allow(non_snake_case)]
pub fn SidebarSection(p: &Parent, ctx: &Ctx, title: Option<Str>, children: Build) {
    if let Some(title) = title {
        let heading = gtk::Label::new(None);
        heading.set_xalign(0.0);
        heading.add_css_class("caption-heading");
        heading.add_css_class("dim-label");
        heading.set_margin_top(12);
        heading.set_margin_bottom(6);
        heading.set_margin_start(6);
        let at = ctx.clone();
        let shown = heading.clone();
        effect(move || shown.set_label(&title(&at)));
        let row = gtk::ListBoxRow::new();
        row.set_activatable(false);
        row.set_selectable(false);
        row.set_child(Some(&heading));
        p.add(&row);
    }
    children(p, ctx);
}

/// Where a selection goes when no mounted item holds it: to the fallback
/// while that is mounted, else to the first item. `None` while an item
/// holds it or none is mounted.
fn settled(
    current: &Value,
    mounted: &[Value],
    fallback: impl FnOnce() -> Option<Value>,
) -> Option<Value> {
    if mounted.is_empty() || mounted.contains(current) {
        return None;
    }
    let back = fallback().filter(|fallback| mounted.contains(fallback));
    Some(back.unwrap_or_else(|| mounted[0].clone()))
}

pub struct SplitSpec {
    pub id: Option<&'static str>,
    pub selection: Field,
    /// The item chosen when the selected one leaves.
    pub fallback: Option<Get>,
    pub search: Option<(SearchProps, Option<Act>)>,
    /// Content pinned above the sidebar's list.
    pub header: Option<Build>,
    /// Content at the foot of the sidebar, below the list.
    pub footer: Option<Build>,
    pub detail_footer: Option<Build>,
    /// The sidebar's width, fixed.
    pub width: Option<f64>,
    /// While false, the detail's title bar leaves out the destination's
    /// name, for pages that show their own.
    pub titled: Option<Get>,
    pub sidebar_style: Option<&'static crate::style::StyleDef>,
    pub detail_style: Option<&'static crate::style::StyleDef>,
    /// `Sidebar(collapsed:)`: session flag binding whether the sidebar is collapsed.
    pub collapsed: Option<Field>,
    /// `Sidebar(persist_width:)`: persist the user-dragged sidebar width.
    pub persist_width: bool,
    /// Stable sidebar identifier combined with window id when `persist_width` is true.
    pub persist_key: Option<String>,
}

/// The sidebar and detail split of GNOME applications: a navigation
/// sidebar with optional search and footer, and a detail page whose header
/// shows the selected destination, the detail's tools and back. Items may
/// come and go; when the selected one leaves, the selection moves to the
/// fallback or the first item left.
#[allow(non_snake_case)]
pub fn SplitView(p: &Parent, ctx: &Ctx, spec: SplitSpec, sidebar: Build, detail: Build) {
    let unified_menu_slot = ctx.page().and_then(|outer| {
        outer.hide_header(ctx.shown_cells());
        outer.accepts_menu_slot().then(|| {
            let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            slot.set_visible(false);
            outer.push_menu_slot(ctx.shown_cells(), slot.clone());
            slot
        })
    });
    let host_split = match spec.collapsed {
        Some(_) => {
            let overlay = adw::OverlaySplitView::new();
            overlay.set_vexpand(true);
            overlay.set_hexpand(true);
            SplitHost::Overlay(overlay)
        }
        None => {
            let split = adw::NavigationSplitView::new();
            split.set_vexpand(true);
            split.set_hexpand(true);
            SplitHost::Navigation(split)
        }
    };
    let selection = spec.selection;

    // Sidebar
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    list.set_selection_mode(gtk::SelectionMode::Single);
    let host_for_registry = match &host_split {
        SplitHost::Navigation(split) => SplitHost::Navigation(split.clone()),
        SplitHost::Overlay(overlay) => SplitHost::Overlay(overlay.clone()),
    };
    let registry = Rc::new(Registry {
        entries: RefCell::new(Vec::new()),
        version: crate::reactive::Version::new(),
        selection,
        ctx: ctx.clone(),
        showing_detail: RefCell::new(Some(host_for_registry)),
    });
    sidebar(
        &Parent::of_list(&list),
        &ctx.with_sidebar(Rc::clone(&registry)),
    );
    let updating = Rc::new(std::cell::Cell::new(false));
    {
        let registry = Rc::clone(&registry);
        let guard = Rc::clone(&updating);
        let shown = list.clone();
        let at = ctx.clone();
        effect(move || {
            registry.version.track();
            let value = at.read(selection);
            let row = registry.selected(&value).map(|entry| entry.row.clone());
            if shown.selected_row() != row {
                guard.set(true);
                shown.select_row(row.as_ref());
                guard.set(false);
            }
        });
    }
    // A selection without a mounted item moves on, once the update that
    // removed it has mounted whatever replaces it.
    {
        let registry = Rc::clone(&registry);
        let at = ctx.clone();
        let fallback = spec.fallback.clone();
        effect(move || {
            registry.version.track();
            at.read(selection);
            let registry = Rc::clone(&registry);
            let at = at.clone();
            let fallback = fallback.clone();
            glib::idle_add_local_once(move || {
                let mounted: Vec<Value> = registry
                    .ordered()
                    .iter()
                    .map(|entry| entry.value.clone())
                    .collect();
                let next = settled(&at.peek(selection), &mounted, || {
                    fallback.map(|fallback| untrack(|| fallback(&at)))
                });
                if let Some(next) = next {
                    at.write(selection, next);
                }
            });
        });
    }
    {
        let registry = Rc::clone(&registry);
        list.connect_row_selected(move |_, row| {
            if updating.get() {
                return;
            }
            let Some(row) = row else { return };
            let chosen = registry
                .entries
                .borrow()
                .iter()
                .find(|entry| &entry.row == row)
                .map(|entry| entry.value.clone());
            if let Some(value) = chosen {
                registry.choose(value);
            }
        });
    }
    match &host_split {
        SplitHost::Navigation(split) => {
            let activated = split.clone();
            list.connect_row_activated(move |_, _| activated.set_show_content(true));
        }
        SplitHost::Overlay(overlay) => {
            let activated = overlay.clone();
            list.connect_row_activated(move |_, _| {
                if activated.is_collapsed() {
                    activated.set_show_sidebar(false);
                }
            });
        }
    }

    let sidebar_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    if let Some((search, submit)) = spec.search {
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        holder.set_margin_top(6);
        holder.set_margin_bottom(6);
        holder.set_margin_start(12);
        holder.set_margin_end(12);
        crate::widgets::Search(&Parent::of_box(&holder), ctx, search, submit, None);
        sidebar_box.append(&holder);
    }
    if let Some(header) = spec.header {
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 8);
        holder.add_css_class("bern-sidebar-header");
        holder.set_margin_top(6);
        holder.set_margin_bottom(6);
        holder.set_margin_start(12);
        holder.set_margin_end(12);
        header(&Parent::of_box(&holder), ctx);
        sidebar_box.append(&holder);
    }
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&list));
    sidebar_box.append(&scrolled);
    if let Some(footer) = spec.footer {
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 8);
        holder.add_css_class("bern-sidebar-footer");
        holder.set_margin_top(6);
        holder.set_margin_bottom(12);
        holder.set_margin_start(12);
        holder.set_margin_end(12);
        footer(&Parent::of_box(&holder), ctx);
        sidebar_box.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        sidebar_box.append(&holder);
    }
    let sidebar_view = adw::ToolbarView::new();
    let sidebar_header = adw::HeaderBar::new();
    let app_title = adw::WindowTitle::new("", "");
    sidebar_header.set_title_widget(Some(&app_title));
    sidebar_view.add_top_bar(&sidebar_header);
    sidebar_view.set_content(Some(&sidebar_box));
    if let Some(style) = spec.sidebar_style {
        crate::style::pane_surface(style, &sidebar_view);
    }
    ctx.win().chrome_view(&sidebar_view);
    let name_key = host().def.name;
    match &host_split {
        SplitHost::Navigation(split) => {
            let sidebar_page = adw::NavigationPage::new(&sidebar_view, "");
            let titled = sidebar_page.clone();
            effect(move || {
                let name = tr(name_key);
                app_title.set_title(&name);
                titled.set_title(&name);
            });
            split.set_sidebar(Some(&sidebar_page));
            if let Some(width) = spec.width {
                split.set_sidebar_width_unit(adw::LengthUnit::Px);
                split.set_min_sidebar_width(width);
                split.set_max_sidebar_width(width);
            }
        }
        SplitHost::Overlay(overlay) => {
            effect(move || {
                let name = tr(name_key);
                app_title.set_title(&name);
            });
            overlay.set_sidebar(Some(&sidebar_view));
            if let Some(width) = spec.width {
                overlay.set_sidebar_width_unit(adw::LengthUnit::Px);
                overlay.set_min_sidebar_width(width);
                overlay.set_max_sidebar_width(width);
            }
        }
    }

    // Detail
    let selected_label: Rc<dyn Fn() -> String> = {
        let registry = Rc::clone(&registry);
        let at = ctx.clone();
        Rc::new(move || {
            registry.version.track();
            let value = at.read(selection);
            registry
                .selected(&value)
                .map(|entry| (entry.label)())
                .unwrap_or_default()
        })
    };
    let page = Page::new();
    let titled: Rc<dyn Fn() -> bool> = match spec.titled.clone() {
        Some(titled) => {
            let at = ctx.clone();
            Rc::new(move || crate::value::truthy(&titled(&at)))
        }
        None => Rc::new(|| true),
    };
    let header_label: Rc<dyn Fn() -> String> = {
        let label = Rc::clone(&selected_label);
        let titled = Rc::clone(&titled);
        Rc::new(move || if titled() { label() } else { String::new() })
    };
    let header =
        windows::header_with_leading(&page, Some(header_label), unified_menu_slot.as_ref());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);
    let detail_view = adw::ToolbarView::new();
    detail_view.add_top_bar(&header);
    if let Some(detail_footer) = spec.detail_footer {
        let detail_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        detail_box.set_vexpand(true);
        detail_box.append(&content);
        let footer_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        footer_box.add_css_class("bern-detail-footer");
        footer_box.set_vexpand(false);
        detail_footer(&Parent::of_box(&footer_box), ctx);
        detail_box.append(&footer_box);
        detail_view.set_content(Some(&detail_box));
    } else {
        detail_view.set_content(Some(&content));
    }
    if let Some(style) = spec.detail_style {
        crate::style::pane_surface(style, &detail_view);
    }
    ctx.win().chrome_view(&detail_view);
    let root_widget: gtk::Widget = match &host_split {
        SplitHost::Navigation(split) => {
            let detail_page = adw::NavigationPage::new(&detail_view, "");
            let titled = detail_page.clone();
            let shown_page = Rc::clone(&page);
            let fallback = Rc::clone(&selected_label);
            effect(move || {
                shown_page.version.track();
                titled.set_title(&shown_page.title().unwrap_or_else(|| fallback()));
            });
            split.set_content(Some(&detail_page));
            // Narrow windows show one pane at a time.
            let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
                adw::BreakpointConditionLengthType::MaxWidth,
                400.0,
                adw::LengthUnit::Sp,
            ));
            breakpoint.add_setter(split, "collapsed", Some(&true.to_value()));
            ctx.win().window.add_breakpoint(breakpoint);
            split.clone().upcast()
        }
        SplitHost::Overlay(overlay) => {
            let toggle = gtk::ToggleButton::new();
            toggle.set_icon_name("sidebar-show-symbolic");
            toggle.add_css_class("flat");
            toggle.update_property(&[gtk::accessible::Property::Label("Sidebar")]);
            overlay
                .bind_property("show-sidebar", &toggle, "active")
                .sync_create()
                .bidirectional()
                .build();
            header.pack_start(&toggle);
            overlay.set_content(Some(&detail_view));
            let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
                adw::BreakpointConditionLengthType::MaxWidth,
                400.0,
                adw::LengthUnit::Sp,
            ));
            breakpoint.add_setter(overlay, "collapsed", Some(&true.to_value()));
            ctx.win().window.add_breakpoint(breakpoint);
            if let Some(collapsed_field) = spec.collapsed {
                let updating_pane = Rc::new(std::cell::Cell::new(false));
                let initial_open = !crate::value::truthy(&untrack(|| ctx.read(collapsed_field)));
                overlay.set_show_sidebar(initial_open);
                {
                    let overlay = overlay.clone();
                    let guard = Rc::clone(&updating_pane);
                    let at = ctx.clone();
                    effect(move || {
                        let want_open = !crate::value::truthy(&at.read(collapsed_field));
                        if !overlay.is_collapsed() && overlay.shows_sidebar() != want_open {
                            guard.set(true);
                            overlay.set_show_sidebar(want_open);
                            guard.set(false);
                        }
                    });
                }
                {
                    let guard = Rc::clone(&updating_pane);
                    let at = ctx.clone();
                    overlay.connect_show_sidebar_notify(move |ov| {
                        if guard.get() || ov.is_collapsed() {
                            return;
                        }
                        let want_collapsed = !ov.shows_sidebar();
                        if crate::value::truthy(&at.peek(collapsed_field)) != want_collapsed {
                            guard.set(true);
                            at.write(collapsed_field, Value::Bool(want_collapsed));
                            guard.set(false);
                        }
                    });
                }
                {
                    let guard = Rc::clone(&updating_pane);
                    let at = ctx.clone();
                    overlay.connect_collapsed_notify(move |ov| {
                        if !ov.is_collapsed() {
                            let want_open = !crate::value::truthy(&at.peek(collapsed_field));
                            if ov.shows_sidebar() != want_open {
                                guard.set(true);
                                ov.set_show_sidebar(want_open);
                                guard.set(false);
                            }
                        }
                    });
                }
            }
            overlay.clone().upcast()
        }
    };
    detail(&Parent::of_box(&content), &ctx.with_page(page));

    if let Some(id) = spec.id {
        let names = Rc::clone(&registry);
        let current = Rc::clone(&registry);
        let read = ctx.clone();
        controls::register(
            ctx,
            id,
            "sidebar",
            Some(selected_label),
            None,
            Actions {
                select: Some(Rc::new(move |name: &str| {
                    let found = names
                        .entries
                        .borrow()
                        .iter()
                        .find(|entry| entry.name == name)
                        .map(|entry| entry.value.clone());
                    match found {
                        Some(value) => {
                            names.choose(value);
                            true
                        }
                        None => false,
                    }
                })),
                value: Some(Rc::new(move || {
                    let value = read.peek(selection);
                    current.selected(&value).map(|entry| entry.name.to_string())
                })),
                ..Actions::default()
            },
        );
    }
    let persist_key = if spec.persist_width && spec.width.is_none() {
        let sid = spec.persist_key.as_deref().or(spec.id).unwrap_or("sidebar");
        Some(format!("{}.{}", ctx.win().def().id, sid))
    } else {
        None
    };
    let initial_persisted_width = persist_key
        .as_deref()
        .and_then(|key| load_persisted_sidebar_width(host().def.bundle_id, key));
    if let Some(saved) = initial_persisted_width {
        host_split.apply_dragged_width(saved);
    }

    p.add(&if spec.width.is_some() {
        root_widget
    } else {
        // Wrap the native libadwaita split view in a native `gtk::Overlay` with
        // an invisible 8px edge drag strip (isomorphic to WinUI 3's `PaneSizer`)
        // positioned via `get-child-position` so users can drag to resize the
        // sidebar without replacing the native split container or polling ticks.
        const HANDLE_W: i32 = 8;

        let container = gtk::Overlay::new();
        container.set_vexpand(true);
        container.set_hexpand(true);
        container.set_child(Some(&root_widget));

        let handle = gtk::Box::new(gtk::Orientation::Vertical, 0);
        handle.set_focusable(false);
        handle.set_cursor_from_name(Some("col-resize"));
        handle.set_visible(host_split.is_sidebar_shown());
        container.add_overlay(&handle);
        container.set_measure_overlay(&handle, false);
        container.set_clip_overlay(&handle, true);

        let dragging = Rc::new(std::cell::Cell::new(false));
        let last_applied = Rc::new(std::cell::Cell::new(initial_persisted_width));
        let last_persisted = Rc::new(std::cell::Cell::new(initial_persisted_width));
        let persist_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        {
            let timer = Rc::clone(&persist_timer);
            on_cleanup(move || {
                if let Some(source) = timer.borrow_mut().take() {
                    source.remove();
                }
            });
        }

        {
            let host = host_split.clone();
            let weak_handle = handle.downgrade();
            let weak_split = root_widget.downgrade();
            let weak_sidebar = sidebar_view.downgrade();
            container.connect_get_child_position(move |overlay, child| {
                let handle = weak_handle.upgrade()?;
                if child != handle.upcast_ref::<gtk::Widget>() {
                    return None;
                }
                let (Some(split), Some(sb)) = (weak_split.upgrade(), weak_sidebar.upgrade()) else {
                    return Some(gtk::gdk::Rectangle::new(0, 0, 0, 0));
                };
                let sb_w = sb.width();
                let split_w = split.width().max(overlay.width());
                let h = split.height().max(overlay.height());
                if !host.is_sidebar_shown() || sb_w <= 0 || split_w <= 0 || h <= 0 {
                    return Some(gtk::gdk::Rectangle::new(0, 0, 0, 0));
                }
                let max_x = (split_w - HANDLE_W).max(0);
                let raw_x = if split.direction() == gtk::TextDirection::Rtl {
                    split_w - sb_w - HANDLE_W / 2
                } else {
                    sb_w - HANDLE_W / 2
                };
                let x = raw_x.clamp(0, max_x);
                Some(gtk::gdk::Rectangle::new(x, 0, HANDLE_W, h))
            });
        }

        let sync_handle: Rc<dyn Fn()> = {
            let host = host_split.clone();
            let weak_handle = handle.downgrade();
            let weak_container = container.downgrade();
            Rc::new(move || {
                let (Some(handle), Some(container)) =
                    (weak_handle.upgrade(), weak_container.upgrade())
                else {
                    return;
                };
                let visible = host.is_sidebar_shown();
                if handle.is_visible() != visible {
                    handle.set_visible(visible);
                }
                container.queue_allocate();
            })
        };

        match &host_split {
            SplitHost::Navigation(split) => {
                let sync = Rc::clone(&sync_handle);
                split.connect_collapsed_notify(move |_| sync());
            }
            SplitHost::Overlay(overlay) => {
                let sync_c = Rc::clone(&sync_handle);
                overlay.connect_collapsed_notify(move |_| sync_c());
                let sync_s = Rc::clone(&sync_handle);
                overlay.connect_show_sidebar_notify(move |_| sync_s());
            }
        }

        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        let drag_start_w = Rc::new(std::cell::Cell::new(0.0f64));
        let drag_start_local = Rc::new(std::cell::Cell::new((0.0f64, 0.0f64)));
        let drag_start_split_x = Rc::new(std::cell::Cell::new(0.0f64));
        {
            let host = host_split.clone();
            let weak_handle = handle.downgrade();
            let weak_split = root_widget.downgrade();
            let weak_sidebar = sidebar_view.downgrade();
            let dragging = Rc::clone(&dragging);
            let drag_start_w = Rc::clone(&drag_start_w);
            let drag_start_local = Rc::clone(&drag_start_local);
            let drag_start_split_x = Rc::clone(&drag_start_split_x);
            let last_applied = Rc::clone(&last_applied);
            drag.connect_drag_begin(move |_, sx, sy| {
                if !host.is_sidebar_shown() {
                    return;
                }
                let (Some(handle), Some(split), Some(sb)) = (
                    weak_handle.upgrade(),
                    weak_split.upgrade(),
                    weak_sidebar.upgrade(),
                ) else {
                    return;
                };
                let current_w = sb.width() as f64;
                let base_w = if current_w > 0.0 {
                    current_w
                } else {
                    last_applied.get().unwrap_or(SIDEBAR_MIN_WIDTH)
                };
                let Some(origin) =
                    handle.compute_point(&split, &gtk::graphene::Point::new(sx as f32, sy as f32))
                else {
                    return;
                };
                drag_start_w.set(base_w);
                drag_start_local.set((sx, sy));
                drag_start_split_x.set(origin.x() as f64);
                dragging.set(true);
            });
        }
        {
            let host = host_split.clone();
            let weak_handle = handle.downgrade();
            let weak_split = root_widget.downgrade();
            let weak_container = container.downgrade();
            let dragging = Rc::clone(&dragging);
            let drag_start_w = Rc::clone(&drag_start_w);
            let drag_start_local = Rc::clone(&drag_start_local);
            let drag_start_split_x = Rc::clone(&drag_start_split_x);
            let last_applied = Rc::clone(&last_applied);
            drag.connect_drag_update(move |_, ox, oy| {
                if !dragging.get() || !host.is_sidebar_shown() {
                    return;
                }
                let (Some(handle), Some(split)) = (weak_handle.upgrade(), weak_split.upgrade())
                else {
                    return;
                };
                let (sx, sy) = drag_start_local.get();
                let Some(current) = handle.compute_point(
                    &split,
                    &gtk::graphene::Point::new((sx + ox) as f32, (sy + oy) as f32),
                ) else {
                    return;
                };
                let sign = if split.direction() == gtk::TextDirection::Rtl {
                    -1.0
                } else {
                    1.0
                };
                let split_w = split.width() as f64;
                let max_allowed = if split_w > 0.0 {
                    (split_w - SIDEBAR_MIN_CONTENT_WIDTH)
                        .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
                } else {
                    SIDEBAR_MAX_WIDTH
                };
                let delta = (current.x() as f64 - drag_start_split_x.get()) * sign;
                let new_w = (drag_start_w.get() + delta)
                    .clamp(SIDEBAR_MIN_WIDTH, max_allowed)
                    .round();
                if last_applied
                    .get()
                    .is_some_and(|prev| (prev - new_w).abs() < 1.0)
                {
                    return;
                }
                last_applied.set(Some(new_w));
                host.apply_dragged_width(new_w);
                if let Some(container) = weak_container.upgrade() {
                    container.queue_allocate();
                }
            });
        }
        {
            let dragging = Rc::clone(&dragging);
            let sync = Rc::clone(&sync_handle);
            let last_applied = Rc::clone(&last_applied);
            let last_persisted = Rc::clone(&last_persisted);
            let persist_timer = Rc::clone(&persist_timer);
            let persist_key = persist_key.clone();
            drag.connect_drag_end(move |_, _, _| {
                if !dragging.replace(false) {
                    return;
                }
                sync();
                let (Some(key), Some(width)) = (persist_key.as_ref(), last_applied.get()) else {
                    return;
                };
                if last_persisted
                    .get()
                    .is_some_and(|prev| (prev - width).abs() < 1.0)
                {
                    return;
                }
                last_persisted.set(Some(width));
                if let Some(source) = persist_timer.borrow_mut().take() {
                    source.remove();
                }
                let key = key.clone();
                let timer_slot = Rc::clone(&persist_timer);
                *persist_timer.borrow_mut() = Some(glib::timeout_add_local_once(
                    std::time::Duration::from_millis(250),
                    move || {
                        timer_slot.borrow_mut().take();
                        save_persisted_sidebar_width(host().def.bundle_id, &key, width);
                    },
                ));
            });
        }
        {
            let dragging = Rc::clone(&dragging);
            let sync = Rc::clone(&sync_handle);
            drag.connect_cancel(move |_, _| {
                if dragging.replace(false) {
                    sync();
                }
            });
        }
        handle.add_controller(drag);
        container.upcast()
    });
}

/// Push navigation over a typed route path. The root content stays
/// mounted under pushed destinations, so its subscriptions, players and
/// scroll position survive going back; the top route's destination is
/// built on top, and the page header offers back.
#[allow(non_snake_case)]
pub fn Navigation(
    p: &Parent,
    ctx: &Ctx,
    id: Option<&'static str>,
    path: Field,
    content: Build,
    var: &'static str,
    destination: Build,
) {
    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    // The pages take the room they are given both ways, as on the other
    // targets.
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_hhomogeneous(false);
    stack.set_vhomogeneous(false);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let top = gtk::Box::new(gtk::Orientation::Vertical, 0);
    stack.add_named(&root, Some("root"));
    stack.add_named(&top, Some("top"));
    let inner = ctx.with_nav(path);
    // The root's tools show only while the root is.
    let root_shown = Cell::new(true);
    content(
        &Parent::of_box(&root),
        &inner.with_shown(root_shown.clone()),
    );

    let back: Rc<dyn Fn() -> bool> = {
        let at = ctx.clone();
        Rc::new(move || {
            let mut routes = as_list(at.peek(path));
            if routes.pop().is_none() {
                return false;
            }
            at.write(path, Value::List(routes));
            true
        })
    };
    let keys = gtk::ShortcutController::new();
    let escape = Rc::clone(&back);
    keys.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("Escape|<Alt>Left"),
        Some(gtk::CallbackAction::new(move |_, _| {
            if escape() {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        })),
    ));
    top.add_controller(keys);

    let slot = Slot::new(Parent::of_box(&top));
    let page = ctx.page().cloned();
    let at = ctx.clone();
    let shown_stack = stack.clone();
    let pop = Rc::clone(&back);
    effect(move || {
        let routes = as_list(at.read(path));
        root_shown.set(routes.is_empty());
        let Some(route) = routes.last().cloned() else {
            shown_stack.set_visible_child_name("root");
            slot.clear();
            return;
        };
        let page = page.clone();
        let pop = Rc::clone(&pop);
        let destination = Rc::clone(&destination);
        let inner = inner.with_local(var, Rc::new(move || route.clone()));
        slot.fill(false, |region| {
            if let Some(page) = &page {
                page.push_back(
                    inner.shown_cells(),
                    Rc::new(move || {
                        pop();
                    }),
                );
            }
            destination(region, &inner);
        });
        shown_stack.set_visible_child_name("top");
    });
    if let Some(id) = id {
        let read = ctx.clone();
        controls::register(
            ctx,
            id,
            "navigation",
            Some(Rc::new(String::new)),
            None,
            Actions {
                back: Some(back),
                value: Some(Rc::new(move || {
                    Some(as_list(read.peek(path)).len().to_string())
                })),
                ..Actions::default()
            },
        );
    }
    p.add(&stack);
}

/// A row that pushes its route on the enclosing navigation.
#[allow(non_snake_case)]
pub fn NavLink(p: &Parent, ctx: &Ctx, id: &'static str, route: Get, label: Str, children: Build) {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    content.set_hexpand(true);
    children(&Parent::of_aligned_box(&content, gtk::Align::Center), ctx);
    let activate: Rc<dyn Fn()> = {
        let at = ctx.clone();
        Rc::new(move || {
            let Some(path) = at.nav() else { return };
            let mut routes = as_list(at.peek(path));
            routes.push(route(&at));
            at.write(path, Value::List(routes));
        })
    };
    let chevron = gtk::Image::from_icon_name("go-next-symbolic");
    if p.is_list() {
        let inside = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        inside.append(&content);
        inside.append(&chevron);
        inside.set_margin_top(14);
        inside.set_margin_bottom(14);
        inside.set_margin_start(12);
        inside.set_margin_end(12);
        let row = gtk::ListBoxRow::new();
        row.set_activatable(true);
        row.set_child(Some(&inside));
        crate::widgets::on_activate(&row, Rc::clone(&activate));
        p.add(&row);
    } else {
        let inside = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        inside.append(&content);
        inside.append(&chevron);
        let button = gtk::Button::new();
        button.add_css_class("flat");
        button.set_child(Some(&inside));
        let run = Rc::clone(&activate);
        button.connect_clicked(move |_| run());
        p.add(&button);
    }
    if ctx.nav().is_some() {
        let at = ctx.clone();
        controls::register(
            ctx,
            id,
            "link",
            Some(Rc::new(move || label(&at))),
            None,
            Actions {
                activate: Some(activate),
                ..Actions::default()
            },
        );
    }
}

/// A tab while it is mounted.
pub(crate) struct TabEntry {
    value: Value,
    name: &'static str,
    label: Rc<dyn Fn() -> String>,
    icon: Option<&'static str>,
    slot: Rc<Slot>,
    build: Build,
    ctx: Ctx,
    page: String,
    /// The page's content in the stack.
    holder: gtk::Box,
    /// Lifecycle scope isolating hidden kept-alive tab content and trimming surfaces.
    page_scope: Rc<PageScope>,
    mounted: std::cell::Cell<bool>,
    trim_timer: Rc<RefCell<Option<glib::SourceId>>>,
    /// The stack's page, which carries the title and icon; a new one each
    /// time the page comes back.
    titled: Rc<RefCell<adw::ViewStackPage>>,
    /// The tab's place among those declared.
    marker: gtk::Widget,
}

impl TabEntry {
    fn cancel_trim(&self) {
        if let Some(source) = self.trim_timer.borrow_mut().take() {
            source.remove();
        }
    }
}

/// The stack's new page order from `places`, the declared place of each
/// page in the stack's order: the pages in declared order, by their
/// index in the stack, and how many lead it in place. The stack only
/// appends, so the pages after the longest run of the declared order it
/// already shows from the start leave and come back.
fn arranged(places: &[usize]) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by_key(|&page| places[page]);
    let mut kept = 0;
    for page in 0..places.len() {
        if order.get(kept) == Some(&page) {
            kept += 1;
        }
    }
    (order, kept)
}

/// The tabs a tab view shows now, in the order of the stack's pages,
/// which the switcher shows: the order they are declared in, also when a
/// condition or a list mounts one before others.
pub struct TabRegistry {
    stack: adw::ViewStack,
    /// Where the tabs are declared: each marks its place there.
    declared: Parent,
    entries: RefCell<Vec<Rc<TabEntry>>>,
    version: crate::reactive::Version,
    next: std::cell::Cell<u32>,
    /// The names of the pages whose tabs show only their icon.
    icon_only: RefCell<std::collections::HashSet<String>>,
    /// The view switchers of the pages: the header's and the bottom bar's.
    switchers: RefCell<Vec<adw::ViewSwitcher>>,
    /// Bounded LRU of mounted kept-alive tab page names (limit = 3).
    lru: RefCell<KeepAliveLru<String>>,
    updating: std::cell::Cell<bool>,
    arranging: std::cell::Cell<bool>,
}

impl TabRegistry {
    fn selected(&self, value: &Value) -> Option<Rc<TabEntry>> {
        self.entries
            .borrow()
            .iter()
            .find(|entry| entry.value == *value)
            .cloned()
    }

    /// Change the stack's pages, or the page it shows, without the stack's
    /// own pick counting as a choice: it shows the first page added to it,
    /// and none once the page shown leaves. The selection decides, through
    /// `settled`.
    fn quietly<T>(&self, change: impl FnOnce() -> T) -> T {
        let was = self.updating.replace(true);
        let result = change();
        self.updating.set(was);
        result
    }

    /// Put the stack's pages in the order the tabs are declared, keeping
    /// each page's title and icon and the page shown. Whether the order
    /// changed.
    fn arrange(&self) -> bool {
        let entries = self.entries.borrow().clone();
        let declared = self.declared.widgets();
        let places: Vec<usize> = entries
            .iter()
            .map(|entry| {
                declared
                    .iter()
                    .position(|marker| *marker == entry.marker)
                    .unwrap_or(usize::MAX)
            })
            .collect();
        let (order, kept) = arranged(&places);
        if kept == order.len() {
            return false;
        }
        let order: Vec<Rc<TabEntry>> = order
            .into_iter()
            .map(|page| Rc::clone(&entries[page]))
            .collect();
        let shown = self.stack.visible_child_name();
        self.quietly(|| {
            for entry in &order[kept..] {
                self.stack.remove(&entry.holder);
            }
            for entry in &order[kept..] {
                let title = untrack(|| (entry.label)());
                let page = self
                    .stack
                    .add_titled(&entry.holder, Some(&entry.page), &title);
                if let Some(icon) = entry.icon {
                    page.set_icon_name(Some(icons::name(icon)));
                }
                *entry.titled.borrow_mut() = page;
            }
            if let Some(shown) = shown {
                self.stack.set_visible_child_name(&shown);
            }
        });
        *self.entries.borrow_mut() = order;
        true
    }

    /// Arrange the pages once the update that moved a tab's place, such
    /// as a list reordering its rows, is over: before the selection
    /// settles, which counts from the first tab, and before the next frame.
    fn arrange_later(self: &Rc<Self>) {
        if self.arranging.replace(true) {
            return;
        }
        let registry = Rc::downgrade(self);
        glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
            if let Some(registry) = registry.upgrade() {
                registry.arranging.set(false);
                if registry.arrange() {
                    registry.version.bump();
                }
            }
            glib::ControlFlow::Break
        });
    }

    /// Shows the tabs with `display: icon` as their icon alone in every
    /// switcher: the title is hidden and names the button, as its tooltip
    /// and accessible label. A switcher makes its buttons anew, one per
    /// page in the pages' order, whenever a page comes or goes, and keeps
    /// them when a title changes.
    fn decorate(&self) {
        let icon_only = self.icon_only.borrow();
        if icon_only.is_empty() {
            return;
        }
        let pages = self.stack.pages();
        for switcher in self.switchers.borrow().iter() {
            let mut button = switcher.first_child();
            for position in 0..pages.n_items() {
                let Some(current) = button else {
                    break;
                };
                button = current.next_sibling();
                let Some(page) = pages.item(position).and_downcast::<adw::ViewStackPage>() else {
                    continue;
                };
                if !page
                    .name()
                    .is_some_and(|name| icon_only.contains(name.as_str()))
                {
                    continue;
                }
                let title = page.title().unwrap_or_default();
                hide_labels(&current, &title);
                crate::widgets::set_tooltip_text_gated(&current, Some(&title));
                current.update_property(&[gtk::accessible::Property::Label(&title)]);
            }
        }
    }
}

/// Hides the labels below `widget` that show `title`: a switcher button's
/// wide and narrow titles, not its badge.
fn hide_labels(widget: &gtk::Widget, title: &str) {
    let mut child = widget.first_child();
    while let Some(current) = child {
        match current.downcast_ref::<gtk::Label>() {
            Some(label) if label.label() == title => label.set_visible(false),
            Some(_) => {}
            None => hide_labels(&current, title),
        }
        child = current.next_sibling();
    }
}

/// The view switcher inside `widget`, as a switcher bar holds one.
fn inner_switcher(widget: &gtk::Widget) -> Option<adw::ViewSwitcher> {
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(switcher) = current.downcast_ref::<adw::ViewSwitcher>() {
            return Some(switcher.clone());
        }
        if let Some(found) = inner_switcher(&current) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

pub struct TabProps {
    pub value: Get,
    /// The enum of the selection, for the names `ui.select` takes.
    pub enum_name: &'static str,
    pub label: Str,
    pub icon: Option<&'static str>,
    /// `display: icon`: the tab shows only its icon, the label naming it.
    pub icon_only: bool,
}

/// One tab; it is part of the tab view while mounted, at the place it is
/// declared. Its content is built while it is selected.
#[allow(non_snake_case)]
pub fn Tab(p: &Parent, ctx: &Ctx, props: TabProps, build: Build) {
    let Some(registry) = ctx.tabs().cloned() else {
        return;
    };
    let value = untrack(|| (props.value)(ctx));
    // The tab's place among the others, in the regions of conditions and
    // lists; the page follows it when a list reorders its rows.
    let marker = gtk::Box::new(gtk::Orientation::Vertical, 0);
    marker.set_visible(false);
    p.add(&marker);
    {
        let registry = Rc::downgrade(&registry);
        marker.connect_parent_notify(move |_| {
            if let Some(registry) = registry.upgrade() {
                registry.arrange_later();
            }
        });
    }
    let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let index = registry.next.get();
    registry.next.set(index + 1);
    let name = format!("t{index}");
    // Known before the page is added, which makes the switchers' buttons.
    let icon_only = props.icon_only && props.icon.is_some();
    if icon_only {
        registry.icon_only.borrow_mut().insert(name.clone());
    }
    let page = registry.quietly(|| registry.stack.add_titled(&holder, Some(&name), ""));
    if let Some(icon) = props.icon {
        page.set_icon_name(Some(icons::name(icon)));
    }
    let titled = Rc::new(RefCell::new(page));
    let label: Rc<dyn Fn() -> String> = {
        let at = ctx.clone();
        let label = Rc::clone(&props.label);
        Rc::new(move || label(&at))
    };
    {
        let label = Rc::clone(&label);
        let titled = Rc::clone(&titled);
        let named = Rc::downgrade(&registry);
        effect(move || {
            titled.borrow().set_title(Some(&label()));
            if icon_only && let Some(registry) = named.upgrade() {
                registry.decorate();
            }
        });
    }
    let entry = Rc::new(TabEntry {
        name: variant_name(props.enum_name, &value),
        value,
        label,
        icon: props.icon,
        slot: Slot::new(Parent::of_box(&holder)),
        build,
        ctx: ctx.clone(),
        page: name,
        holder,
        page_scope: PageScope::new(false),
        mounted: std::cell::Cell::new(false),
        trim_timer: Rc::new(RefCell::new(None)),
        titled,
        marker: marker.upcast(),
    });
    registry.entries.borrow_mut().push(Rc::clone(&entry));
    registry.arrange();
    registry.version.bump();
    let weak = Rc::downgrade(&registry);
    on_cleanup(move || {
        entry.cancel_trim();
        entry.page_scope.set_shown(false);
        if let Some(registry) = weak.upgrade() {
            registry
                .entries
                .borrow_mut()
                .retain(|kept| !Rc::ptr_eq(kept, &entry));
            registry.lru.borrow_mut().remove(&entry.page);
            registry.icon_only.borrow_mut().remove(&entry.page);
            registry.quietly(|| registry.stack.remove(&entry.holder));
            registry.version.bump();
        }
    });
}

/// `TabAccessory`: a bar kept under the pages while `shown` holds.
pub struct TabAccessory {
    pub shown: Option<Get>,
    pub build: Build,
}

/// Tabs as a view stack with a view switcher in the page header, as
/// GNOME preference windows show them. Tabs may come and go; when the
/// selected one leaves, the selection moves to `fallback` or the first tab
/// left. Only the selected tab is built.
#[allow(non_snake_case)]
pub fn Tabs(
    p: &Parent,
    ctx: &Ctx,
    id: Option<&'static str>,
    selection: Field,
    fallback: Option<Get>,
    tabs: Build,
    accessory: Option<TabAccessory>,
) {
    let stack = adw::ViewStack::new();
    // The pages take the room they are given both ways, as on the other
    // targets.
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    // The tabs mark their places in a box that is never shown.
    let declared = Parent::of_box(&gtk::Box::new(gtk::Orientation::Vertical, 0));
    let registry = Rc::new(TabRegistry {
        stack: stack.clone(),
        declared: declared.clone(),
        entries: RefCell::new(Vec::new()),
        version: crate::reactive::Version::new(),
        next: std::cell::Cell::new(0),
        icon_only: RefCell::new(std::collections::HashSet::new()),
        switchers: RefCell::new(Vec::new()),
        lru: RefCell::new(KeepAliveLru::new(TABS_KEEP_ALIVE_LIMIT)),
        updating: std::cell::Cell::new(false),
        arranging: std::cell::Cell::new(false),
    });
    tabs(&declared, &ctx.with_tabs(Rc::clone(&registry)));
    let switcher = adw::ViewSwitcher::new();
    switcher.set_stack(Some(&stack));
    switcher.set_policy(adw::ViewSwitcherPolicy::Wide);
    match ctx.page() {
        Some(page) => page.push_title_widget(ctx.shown_cells(), switcher.clone().upcast()),
        None => {
            let bar = gtk::Box::new(gtk::Orientation::Vertical, 0);
            bar.set_hexpand(true);
            switcher.set_halign(gtk::Align::Center);
            bar.append(&switcher);
            p.add(&bar);
        }
    }
    // A compact window switches tabs from a bar under the pages, as
    // GNOME's adaptive applications do; wider ones from the header.
    let switcher_bar = adw::ViewSwitcherBar::new();
    switcher_bar.set_hexpand(true);
    switcher_bar.set_stack(Some(&stack));
    // Tabs with `display: icon` show their icon alone in both switchers,
    // also after pages come and go, which makes their buttons anew; this
    // handler runs after theirs.
    registry.switchers.borrow_mut().push(switcher.clone());
    registry
        .switchers
        .borrow_mut()
        .extend(inner_switcher(switcher_bar.upcast_ref()));
    registry.decorate();
    {
        let weak = Rc::downgrade(&registry);
        stack.pages().connect_items_changed(move |_, _, _, _| {
            if let Some(registry) = weak.upgrade() {
                registry.decorate();
            }
        });
    }
    {
        let at = ctx.clone();
        let (header, bottom) = (switcher.clone(), switcher_bar.clone());
        effect(move || {
            let compact = crate::value::truthy(&at.window("compact"));
            header.set_visible(!compact);
            bottom.set_reveal(compact);
        });
    }
    let shown: Rc<RefCell<Option<Rc<TabEntry>>>> = Rc::new(RefCell::new(None));
    {
        let registry = Rc::clone(&registry);
        let at = ctx.clone();
        effect(move || {
            registry.version.track();
            let value = at.read(selection);
            let Some(entry) = registry.selected(&value) else {
                return;
            };
            let previous = shown.borrow().clone();
            if previous
                .as_ref()
                .is_some_and(|previous| Rc::ptr_eq(previous, &entry))
            {
                return;
            }
            untrack(|| {
                batch(|| {
                    if let Some(previous) = previous {
                        previous.cancel_trim();
                        previous.page_scope.set_shown(false);
                        clear_focus_within(at.win(), &previous.holder);
                        previous.holder.set_can_focus(false);
                        previous.holder.set_can_target(false);
                        let scope_trim = Rc::clone(&previous.page_scope);
                        let timer_slot = Rc::clone(&previous.trim_timer);
                        *previous.trim_timer.borrow_mut() = Some(glib::timeout_add_local_once(
                            Duration::from_millis(HIDDEN_PAGE_TRIM_DELAY_MS),
                            move || {
                                timer_slot.borrow_mut().take();
                                if !scope_trim.shown.peek() {
                                    scope_trim.trim();
                                    crate::lazy::schedule_idle_memory_trim();
                                }
                            },
                        ));
                    }
                    if let Some(evicted_name) = registry.lru.borrow_mut().touch(entry.page.clone())
                        && evicted_name != entry.page
                    {
                        let evicted = registry
                            .entries
                            .borrow()
                            .iter()
                            .find(|candidate| candidate.page == evicted_name)
                            .cloned();
                        if let Some(evicted) = evicted {
                            evicted.cancel_trim();
                            evicted.page_scope.set_shown(false);
                            evicted.mounted.set(false);
                            evicted.slot.clear_deferred();
                        }
                    }
                    *shown.borrow_mut() = Some(Rc::clone(&entry));
                    entry.cancel_trim();
                    entry.holder.set_can_focus(true);
                    entry.holder.set_can_target(true);
                    entry.page_scope.set_shown(true);
                    if !entry.mounted.replace(true) {
                        let build = Rc::clone(&entry.build);
                        let inner = entry.ctx.with_page_scope(Rc::clone(&entry.page_scope));
                        entry.slot.fill(false, |region| build(region, &inner));
                    } else {
                        entry.page_scope.restore();
                    }
                    registry.quietly(|| registry.stack.set_visible_child_name(&entry.page));
                });
            });
        });
    }
    // A selection without a mounted tab moves on, once the update that
    // removed it has mounted whatever replaces it.
    {
        let registry = Rc::clone(&registry);
        let at = ctx.clone();
        effect(move || {
            registry.version.track();
            at.read(selection);
            let registry = Rc::clone(&registry);
            let at = at.clone();
            let fallback = fallback.clone();
            glib::idle_add_local_once(move || {
                let mounted: Vec<Value> = registry
                    .entries
                    .borrow()
                    .iter()
                    .map(|entry| entry.value.clone())
                    .collect();
                let next = settled(&at.peek(selection), &mounted, || {
                    fallback.map(|fallback| untrack(|| fallback(&at)))
                });
                if let Some(next) = next {
                    at.write(selection, next);
                }
            });
        });
    }
    {
        let registry = Rc::clone(&registry);
        let at = ctx.clone();
        stack.connect_visible_child_name_notify(move |stack| {
            if registry.updating.get() {
                return;
            }
            let Some(name) = stack.visible_child_name() else {
                return;
            };
            let chosen = registry
                .entries
                .borrow()
                .iter()
                .find(|entry| entry.page == name.as_str())
                .map(|entry| entry.value.clone());
            if let Some(value) = chosen {
                at.write(selection, value);
            }
        });
    }
    if let Some(id) = id {
        let names = Rc::clone(&registry);
        let values = Rc::clone(&registry);
        let labels = Rc::clone(&registry);
        let at = ctx.clone();
        let read = ctx.clone();
        let label_at = ctx.clone();
        controls::register(
            ctx,
            id,
            "tabs",
            Some(Rc::new(move || {
                labels.version.track();
                labels
                    .selected(&label_at.read(selection))
                    .map(|entry| (entry.label)())
                    .unwrap_or_default()
            })),
            None,
            Actions {
                select: Some(Rc::new(move |name: &str| {
                    let found = names
                        .entries
                        .borrow()
                        .iter()
                        .find(|entry| entry.name == name)
                        .map(|entry| entry.value.clone());
                    match found {
                        Some(value) => {
                            at.write(selection, value);
                            true
                        }
                        None => false,
                    }
                })),
                value: Some(Rc::new(move || {
                    values
                        .selected(&read.peek(selection))
                        .map(|entry| entry.name.to_string())
                })),
                ..Actions::default()
            },
        );
    }
    p.add(&stack);
    // The accessory slides up from under the pages, on a card as
    // Adwaita sets a raised bar.
    if let Some(accessory) = accessory {
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        bar.add_css_class("card");
        bar.set_margin_start(12);
        bar.set_margin_end(12);
        bar.set_margin_top(6);
        bar.set_margin_bottom(6);
        bar.set_size_request(-1, 48);
        let revealer = gtk::Revealer::new();
        revealer.set_hexpand(true);
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideUp);
        revealer.set_child(Some(&bar));
        (accessory.build)(&Parent::of_box(&bar), ctx);
        match accessory.shown {
            Some(shown) => {
                let at = ctx.clone();
                let shown_in = revealer.clone();
                effect(move || shown_in.set_reveal_child(crate::value::truthy(&shown(&at))));
            }
            None => revealer.set_reveal_child(true),
        }
        p.add(&revealer);
    }
    p.add(&switcher_bar);
}

/// The layout size of an available width, by the breakpoints of
/// `[layouts]`.
pub(crate) fn size_of(width: f64) -> &'static str {
    let def = host().def;
    let compact = def.compact_below.unwrap_or(0.0);
    if width < compact {
        "compact"
    } else if def.medium_below.is_some_and(|below| width < below) {
        "medium"
    } else if def.expanded_below.is_none_or(|below| width < below) {
        "expanded"
    } else {
        "large"
    }
}

const SIZES: [&str; 4] = ["compact", "medium", "expanded", "large"];

/// Chooses one layout by the width available to it and the breakpoints
/// from `[layouts]`; a size without a layout of its own shows the next
/// larger declared one, else the next smaller. Engine state and drafts
/// live outside the widget tree, so switching keeps them; controls with the
/// same id in several layouts are the same control.
#[allow(non_snake_case)]
pub fn Adaptive(p: &Parent, ctx: &Ctx, id: Option<&'static str>, layouts: [Option<Build>; 4]) {
    // The layout is chosen by the width the container offers, which the
    // layout shown does not widen. Until that is measured the window's
    // width stands in: the room is no wider, so a layout built as a narrow
    // window opens, or inserted into it later, is right from its first
    // build.
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let size = Cell::new(size_of(ctx.win().width.get()));
    let measured = size.clone();
    // A hidden layout has no width to judge by; it keeps its size.
    let holder = crate::layout::Offered::new(&content, move |width| {
        measured.set(size_of(f64::from(width)));
    });
    let slot = Slot::new(Parent::of_box(&content));
    let at = ctx.clone();
    let read = size.clone();
    let shown_size = Rc::new(std::cell::Cell::new(None::<usize>));
    effect(move || {
        let current = SIZES
            .iter()
            .position(|size| *size == read.get())
            .unwrap_or(2);
        let larger = (current..SIZES.len()).find(|index| layouts[*index].is_some());
        let smaller = (0..current).rev().find(|index| layouts[*index].is_some());
        let chosen = larger.or(smaller);
        if shown_size.get() == chosen && chosen.is_some() {
            return;
        }
        shown_size.set(chosen);
        match chosen.and_then(|index| layouts[index].clone()) {
            Some(build) => slot.fill(false, |region| build(region, &at)),
            None => slot.clear(),
        }
    });
    if let Some(id) = id {
        let value = size.clone();
        controls::register(
            ctx,
            id,
            "adaptive",
            Some(Rc::new(String::new)),
            None,
            Actions {
                value: Some(Rc::new(move || Some(value.peek().to_string()))),
                ..Actions::default()
            },
        );
    }
    if p.is_list() {
        p.add(&crate::widgets::plain_row(&holder));
    } else {
        p.add(&holder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::tests::{app, start, unit_enum};

    #[test]
    fn widths_choose_a_layout_size_by_the_breakpoints() {
        let mut def = app();
        def.compact_below = Some(600.0);
        def.medium_below = Some(840.0);
        def.expanded_below = Some(1200.0);
        start(def);
        for (width, size) in [
            (0.0, "compact"),
            (599.0, "compact"),
            (600.0, "medium"),
            (839.5, "medium"),
            (840.0, "expanded"),
            (1199.0, "expanded"),
            (1200.0, "large"),
            (4000.0, "large"),
        ] {
            assert_eq!(size_of(width), size, "{width}");
        }
    }

    #[test]
    fn sizes_the_application_does_not_have_are_skipped() {
        let mut def = app();
        def.compact_below = Some(600.0);
        start(def);
        assert_eq!(size_of(599.0), "compact");
        assert_eq!(size_of(600.0), "expanded");
        assert_eq!(size_of(10_000.0), "expanded");
    }

    /// When the selected item leaves, sidebars and tabs go to the fallback
    /// while it is mounted, else to the first item, as on the other
    /// targets.
    #[test]
    fn a_selection_without_its_item_moves_to_the_fallback_or_the_first() {
        let [a, b, c, d] = [0, 1, 2, 3].map(Value::unit_variant);
        let mounted = [a.clone(), c.clone(), d.clone()];
        let unused = || -> Option<Value> { panic!("the fallback is not read") };
        assert_eq!(settled(&c, &mounted, unused), None);
        assert_eq!(settled(&b, &[], unused), None);
        assert_eq!(settled(&b, &mounted, || Some(d.clone())), Some(d.clone()));
        assert_eq!(settled(&b, &mounted, || None), Some(a.clone()));
        // A fallback that is not mounted either is passed over.
        assert_eq!(settled(&d, &mounted[..2], || Some(b.clone())), Some(a));
    }

    /// Tabs show in the order they are declared, as on the other targets,
    /// also when a condition mounts one after the others; only the pages
    /// after it come back.
    #[test]
    fn tab_pages_follow_the_declared_order() {
        // Declared in order: nothing moves.
        assert_eq!(arranged(&[0, 1, 2, 3]), (vec![0, 1, 2, 3], 4));
        assert_eq!(arranged(&[]), (vec![], 0));
        // The second tab came back last: the two after it come back.
        assert_eq!(arranged(&[0, 2, 3, 1]), (vec![0, 3, 1, 2], 2));
        // The first did: all the others.
        assert_eq!(arranged(&[1, 2, 3, 0]), (vec![3, 0, 1, 2], 1));
        // A list moved its last row first: the rest follow it.
        assert_eq!(arranged(&[4, 6, 8, 2]), (vec![3, 0, 1, 2], 1));
        // It swapped the first two rows: the one now second and those
        // after it come back.
        assert_eq!(arranged(&[1, 0, 2]), (vec![1, 0, 2], 1));
        // A tab without a declared place stays last.
        assert_eq!(arranged(&[usize::MAX, 0, 1]), (vec![1, 2, 0], 2));
    }

    /// Rows built late come in order once due; those whose list left are
    /// dropped, and without a time all come at once.
    #[test]
    fn late_rows_come_in_order_once_due() {
        let began = std::time::Instant::now();
        let late = Late::default();
        let owners: Vec<Scope> = (0..3).map(|_| Scope::detached()).collect();
        for (turn, owner) in owners.iter().enumerate() {
            late.rows.borrow_mut().push_back(Waiting {
                due: began + std::time::Duration::from_millis(30 * turn as u64 + 30),
                began,
                turn: turn as u32 + 1,
                step: 0.03,
                owner: owner.clone(),
                fill: Box::new(|_| {}),
            });
        }
        let at = |ms| Some(began + std::time::Duration::from_millis(ms));
        assert!(late.next(at(10)).is_none());
        assert_eq!(late.next(at(31)).map(|row| row.turn), Some(1));
        assert!(late.next(at(31)).is_none());
        owners[1].dispose();
        assert!(late.next(at(70)).is_none());
        assert_eq!(late.next(None).map(|row| row.turn), Some(3));
        assert!(late.rows.borrow().is_empty());
    }

    #[test]
    fn enum_values_are_selected_by_variant_name() {
        let mut def = app();
        def.types.enums = vec![unit_enum("Section", &["Inbox", "Archive"])];
        start(def);
        assert_eq!(variant_name("Section", &Value::unit_variant(1)), "Archive");
        assert_eq!(variant_name("Section", &Value::unit_variant(5)), "");
        assert_eq!(variant_name("Other", &Value::unit_variant(0)), "");
        assert_eq!(variant_name("Section", &Value::Int(1)), "");
    }

    #[test]
    fn sidebar_width_store_roundtrips_and_clamps() {
        let dir = std::env::temp_dir().join(format!(
            "bern-gtk-sidebar-width-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sidebar-widths.json");

        assert_eq!(load_persisted_sidebar_width_from(&path, "main.nav"), None);

        save_persisted_sidebar_width_to(&path, "main.nav", 275.4);
        assert_eq!(
            load_persisted_sidebar_width_from(&path, "main.nav"),
            Some(275.0)
        );

        // Values outside [180, 480] clamp cleanly and distinct keys coexist.
        save_persisted_sidebar_width_to(&path, "main.narrow", 90.0);
        save_persisted_sidebar_width_to(&path, "main.wide", 720.0);
        assert_eq!(
            load_persisted_sidebar_width_from(&path, "main.narrow"),
            Some(SIDEBAR_MIN_WIDTH)
        );
        assert_eq!(
            load_persisted_sidebar_width_from(&path, "main.wide"),
            Some(SIDEBAR_MAX_WIDTH)
        );
        assert_eq!(
            load_persisted_sidebar_width_from(&path, "main.nav"),
            Some(275.0)
        );

        // Non-positive or non-finite values are ignored.
        save_persisted_sidebar_width_to(&path, "main.nav", f64::NAN);
        save_persisted_sidebar_width_to(&path, "main.nav", -50.0);
        assert_eq!(
            load_persisted_sidebar_width_from(&path, "main.nav"),
            Some(275.0)
        );

        let store = sidebar_width_store_path("dev.example.App");
        assert_eq!(
            store.file_name().and_then(|n| n.to_str()),
            Some("sidebar-widths.json")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keep_alive_lru_enforces_tabs_and_match_bounds() {
        assert_eq!(TABS_KEEP_ALIVE_LIMIT, 3);
        assert_eq!(MATCH_KEEP_ALIVE_LIMIT, 2);
        assert_eq!(HIDDEN_PAGE_TRIM_DELAY_MS, 180);

        // Tabs LRU (limit 3): visiting 4th tab evicts least recently used.
        let mut tabs = KeepAliveLru::new(TABS_KEEP_ALIVE_LIMIT);
        assert_eq!(tabs.touch("t0"), None);
        assert_eq!(tabs.touch("t1"), None);
        assert_eq!(tabs.touch("t2"), None);
        assert_eq!(tabs.touch("t0"), None); // promote t0
        assert_eq!(tabs.touch("t3"), Some("t1"));
        assert_eq!(tabs.len(), 3);
        tabs.remove(&"t2");
        assert_eq!(tabs.len(), 2);

        // Match LRU (limit 2): visiting 3rd arm evicts oldest arm.
        let mut arms = KeepAliveLru::new(MATCH_KEEP_ALIVE_LIMIT);
        assert_eq!(arms.touch(0usize), None);
        assert_eq!(arms.touch(1usize), None);
        assert_eq!(arms.touch(0usize), None); // promote arm 0
        assert_eq!(arms.touch(2usize), Some(1usize));
        assert_eq!(arms.len(), 2);
    }
}
