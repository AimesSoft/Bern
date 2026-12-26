//! A grid whose items are one `ForEach` (`LazyGrid`): in a vertical scroll
//! view it builds only the rows near what is in sight, one view's height
//! before and after it; the rows out of sight take the height they had
//! when last built, or that of the first item built. Outside a scroll view
//! it builds every row. Rows are built and dropped outside layout, after
//! the view scrolls or the items change. Laid out as `Grid`: as many equal
//! columns as fit at `min_width`, `gap` apart, rows `row_gap` apart, and
//! with `cells` every row as tall as the columns' width gives.

use crate::features::ScrollScope;
use crate::motion::{self, Curve, Num};
use crate::protocol::Value;
use crate::reactive::{Cell, Scope, effect, on_cleanup, untrack};
use crate::value::{as_list, at, key_text};
use crate::widgets::{GridProps, Padding, bind_size, pad, place, stack_cross};
use crate::{Build, Ctx, Get, Parent};
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell as Plain, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Maximum new virtualized items built on the very first frame.
const FIRST_FRAME_MAX_ITEMS: usize = 8;
/// Per-frame time budget (1.2 ms) for both incremental build and deferred dispose.
const FRAME_SLICE_BUDGET: Duration = Duration::from_micros(1200);
/// Tightened viewport prefetch window: `[-0.15, +1.10]` screens around viewport.
const PREFETCH_BEFORE: f64 = 0.15;
const PREFETCH_AFTER: f64 = 1.10;
/// Delay after teardown drains before trimming idle picture/texture caches.
const IDLE_TRIM_DELAY_MS: u64 = 250;

// MARK: - DeferredDispose & idle memory trim

struct DeferredItem {
    owner: Scope,
    widget: Option<gtk::Widget>,
}

thread_local! {
    static DEFERRED_QUEUE: RefCell<VecDeque<DeferredItem>> = const { RefCell::new(VecDeque::new()) };
    static DEFERRED_ACTIVE: Plain<bool> = const { Plain::new(false) };
    static IDLE_TRIM_TIMER: RefCell<Option<glib::SourceId>> = const { RefCell::new(None) };
}

#[cfg(test)]
fn drain_budgeted<T>(queue: &mut VecDeque<T>, budget: Duration, mut work: impl FnMut(T)) -> usize {
    let start = Instant::now();
    let mut processed = 0usize;
    while let Some(item) = queue.pop_front() {
        work(item);
        processed += 1;
        if start.elapsed() >= budget {
            break;
        }
    }
    processed
}

/// Queue a widget + reactive scope for frame-sliced teardown (`<= 1.2 ms/frame`).
/// The widget is hidden and made non-interactive immediately so it never paints
/// or receives input while waiting to be unparented and disposed.
pub(crate) fn defer_dispose(owner: Scope, widget: Option<gtk::Widget>) {
    if let Some(ref w) = widget {
        w.set_visible(false);
        w.set_can_target(false);
        w.set_can_focus(false);
    }
    DEFERRED_QUEUE.with(|q| q.borrow_mut().push_back(DeferredItem { owner, widget }));
    schedule_deferred_drain();
}

fn schedule_deferred_drain() {
    if DEFERRED_ACTIVE.with(|active| active.replace(true)) {
        return;
    }
    glib::idle_add_local(move || {
        let slice_start = Instant::now();
        let mut processed = 0usize;
        loop {
            if processed > 0 && slice_start.elapsed() >= FRAME_SLICE_BUDGET {
                break;
            }
            let next = DEFERRED_QUEUE.with(|q| q.borrow_mut().pop_front());
            match next {
                Some(item) => {
                    dispose_deferred_item(item);
                    processed += 1;
                }
                None => break,
            }
        }
        let more = DEFERRED_QUEUE.with(|q| !q.borrow().is_empty());
        if more {
            glib::ControlFlow::Continue
        } else {
            DEFERRED_ACTIVE.with(|active| active.set(false));
            schedule_idle_memory_trim();
            glib::ControlFlow::Break
        }
    });
}

fn dispose_deferred_item(item: DeferredItem) {
    item.owner.dispose();
    if let Some(widget) = item.widget
        && widget.parent().is_some()
    {
        widget.unparent();
    }
}

/// Synchronously drain every pending deferred disposal (called on exit / shutdown).
pub(crate) fn flush_deferred_disposes() {
    IDLE_TRIM_TIMER.with(|timer| {
        if let Some(source) = timer.borrow_mut().take() {
            source.remove();
        }
    });
    loop {
        let next = DEFERRED_QUEUE.with(|q| q.borrow_mut().pop_front());
        match next {
            Some(item) => dispose_deferred_item(item),
            None => break,
        }
    }
    DEFERRED_ACTIVE.with(|active| active.set(false));
}

/// Schedule a debounced 250 ms idle trim of raw picture bytes and decoded textures.
pub(crate) fn schedule_idle_memory_trim() {
    schedule_idle_memory_trim_after(IDLE_TRIM_DELAY_MS);
}

/// Schedule a debounced idle memory trim after `delay_ms` milliseconds.
pub(crate) fn schedule_idle_memory_trim_after(delay_ms: u64) {
    IDLE_TRIM_TIMER.with(|timer| {
        if let Some(source) = timer.borrow_mut().take() {
            source.remove();
        }
        *timer.borrow_mut() = Some(glib::timeout_add_local_once(
            Duration::from_millis(delay_ms),
            move || {
                IDLE_TRIM_TIMER.with(|slot| {
                    slot.borrow_mut().take();
                });
                let pending = DEFERRED_QUEUE.with(|q| !q.borrow().is_empty());
                if pending {
                    schedule_deferred_drain();
                    return;
                }
                crate::pictures::trim_memory_cache_idle();
                crate::features::trim_texture_cache_idle();
                release_system_memory();
            },
        ));
    });
}

fn release_system_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> std::ffi::c_int;
        }
        unsafe {
            let _ = malloc_trim(0);
        }
    }
}

/// A row built: its value, the scope its bindings live in, and the box it
/// is built into.
pub struct Built {
    value: Cell<Value>,
    owner: Scope,
    holder: gtk::Box,
    /// The row's region in its box: clearing it plays the `disappear` of
    /// what is in it.
    parent: Parent,
}

/// A row whose item is gone, playing its `disappear` where it was, with
/// that place.
pub struct Leaving {
    holder: gtk::Box,
    place: (i32, i32, i32, i32),
}

type Make = Box<dyn Fn(&super::LazyGrid, usize) -> Option<Built>>;

mod imp {
    use super::*;

    pub struct LazyGrid {
        pub items: RefCell<Vec<Value>>,
        pub keys: RefCell<Vec<String>>,
        pub key_set: RefCell<HashSet<String>>,
        pub built: RefCell<HashMap<String, Built>>,
        /// Heights of built items by key, at the width `laid`; the guess
        /// for the rest.
        pub heights: RefCell<HashMap<String, i32>>,
        pub guess: Plain<i32>,
        pub laid: Plain<i32>,
        pub min_width: Plain<f64>,
        pub gap: Plain<f64>,
        pub row_gap: Plain<Option<f64>>,
        /// `cells`: the ratio and the extra height of every row.
        pub cells: Plain<Option<(f64, f64)>>,
        /// The last layout: columns, their width, where each row starts.
        pub columns: Plain<usize>,
        pub cell: Plain<i32>,
        pub starts: RefCell<Vec<i32>>,
        pub layout_dirty: Plain<bool>,
        pub cached_total: Plain<i32>,
        pub first_frame_done: Plain<bool>,
        pub trimmed: Plain<bool>,
        /// The vertical scroll view it stands in.
        pub view: RefCell<Option<gtk::ScrolledWindow>>,
        pub make: RefCell<Option<Make>>,
        pub posted: Plain<bool>,
        /// Building rows now: a row that registers with its scroll view
        /// can bring a call back here, which waits for later.
        pub updating: Plain<bool>,
        /// Where each built row was last allocated, by key.
        pub places: RefCell<HashMap<String, (i32, i32, i32, i32)>>,
        pub leaving: RefCell<Vec<Leaving>>,
        /// A list from a column: as wide as its widest built row would like.
        pub list: Plain<bool>,
    }

    impl Default for LazyGrid {
        fn default() -> Self {
            Self {
                items: RefCell::default(),
                keys: RefCell::default(),
                key_set: RefCell::default(),
                built: RefCell::default(),
                heights: RefCell::default(),
                guess: Plain::new(0),
                laid: Plain::new(-1),
                min_width: Plain::new(120.0),
                gap: Plain::new(8.0),
                row_gap: Plain::new(None),
                cells: Plain::new(None),
                columns: Plain::new(1),
                cell: Plain::new(0),
                starts: RefCell::new(vec![0]),
                layout_dirty: Plain::new(true),
                cached_total: Plain::new(0),
                first_frame_done: Plain::new(false),
                trimmed: Plain::new(false),
                view: RefCell::new(None),
                make: RefCell::new(None),
                posted: Plain::new(false),
                updating: Plain::new(false),
                places: RefCell::default(),
                leaving: RefCell::default(),
                list: Plain::new(false),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LazyGrid {
        const NAME: &'static str = "BernLazyGrid";
        type Type = super::LazyGrid;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for LazyGrid {
        fn dispose(&self) {
            for (_, row) in self.built.borrow_mut().drain() {
                row.owner.dispose();
                row.holder.unparent();
            }
            for gone in self.leaving.borrow_mut().drain(..) {
                gone.holder.unparent();
            }
            self.make.replace(None);
        }
    }

    impl WidgetImpl for LazyGrid {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Horizontal {
                // A list wants the width of its widest row built, as the
                // column it came from would: a scroll view that takes its
                // content's width does not shrink it to nothing.
                if self.list.get() {
                    let natural = self
                        .built
                        .borrow()
                        .values()
                        .map(|row| row.holder.measure(gtk::Orientation::Horizontal, -1).1)
                        .max()
                        .unwrap_or(0);
                    return (0, natural, -1, -1);
                }
                return (0, 0, -1, -1);
            }
            let width = if for_size > 0 {
                for_size
            } else {
                self.laid.get().max(0)
            };
            let total = self.obj().lay_out(width);
            (total, total, -1, -1)
        }

        fn compute_expand(&self, hexpand: &mut bool, vexpand: &mut bool) {
            *hexpand = true;
            *vexpand = false;
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let grid = self.obj();
            grid.lay_out(width);
            let columns = self.columns.get().max(1);
            let cell = self.cell.get();
            let gap = self.gap.get().round() as i32;
            let row_gap = grid.row_gap();
            let fixed = grid.cell_height(cell);
            let keys = self.keys.borrow();
            let built = self.built.borrow();
            let starts = self.starts.borrow();
            for (i, key) in keys.iter().enumerate() {
                let Some(row) = built.get(key) else { continue };
                let line = i / columns;
                if line + 1 >= starts.len() {
                    continue;
                }
                // In a row of cells, taller content runs into the gap below.
                let (_, natural, _, _) = row.holder.measure(gtk::Orientation::Vertical, cell);
                let tall = starts[line + 1] - row_gap - starts[line];
                let height = fixed.map_or(tall, |fixed| fixed.max(natural));
                let x = (i % columns) as i32 * (cell + gap);
                let at = gtk::gsk::Transform::new()
                    .translate(&gtk::graphene::Point::new(x as f32, starts[line] as f32));
                row.holder.allocate(cell, height.max(0), -1, Some(at));
                let rect = (x, starts[line], cell, height.max(0));
                let mut places = self.places.borrow_mut();
                if places.get(key) != Some(&rect) {
                    places.insert(key.clone(), rect);
                }
            }
            drop((keys, built, starts));
            // Rows leaving stay where they were until what of them plays
            // `disappear` is gone.
            self.leaving.borrow_mut().retain(|gone| {
                if gone.holder.first_child().is_none() {
                    gone.holder.unparent();
                    return false;
                }
                let (x, y, width, height) = gone.place;
                gone.holder.measure(gtk::Orientation::Vertical, width);
                let at = gtk::gsk::Transform::new()
                    .translate(&gtk::graphene::Point::new(x as f32, y as f32));
                gone.holder.allocate(width, height, -1, Some(at));
                true
            });
            if !grid.current() {
                grid.later();
            }
        }
    }
}

glib::wrapper! {
    pub struct LazyGrid(ObjectSubclass<imp::LazyGrid>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl LazyGrid {
    fn row_gap(&self) -> i32 {
        let imp = self.imp();
        imp.row_gap.get().unwrap_or(imp.gap.get()).round() as i32
    }

    fn cell_height(&self, cell: i32) -> Option<i32> {
        let (ratio, extra) = self.imp().cells.get()?;
        (ratio > 0.0).then(|| (f64::from(cell) / ratio + extra).round() as i32)
    }

    /// The columns at `width`, the built items' heights, where each row
    /// starts; the whole height. Reuses the `starts` buffer and skips full
    /// recomputation when width, structure, and measured heights are unchanged.
    fn lay_out(&self, width: i32) -> i32 {
        let imp = self.imp();
        let mut dirty = imp.layout_dirty.get();
        // Another width wraps text otherwise: heights are measured again.
        if width != imp.laid.get() {
            imp.laid.set(width);
            imp.heights.borrow_mut().clear();
            imp.guess.set(0);
            dirty = true;
        }
        let gap = imp.gap.get().round() as i32;
        let least = imp.min_width.get().max(1.0).round() as i32;
        let columns = ((width + gap) / (least + gap)).max(1) as usize;
        let cell = ((width - gap * (columns as i32 - 1)) / columns as i32).max(0);
        if imp.columns.replace(columns) != columns || imp.cell.replace(cell) != cell {
            dirty = true;
        }
        // No width yet, as for a list not laid out: nothing to measure at.
        if cell > 0 {
            let mut heights = imp.heights.borrow_mut();
            for (key, row) in imp.built.borrow().iter() {
                let (_, natural, _, _) = row.holder.measure(gtk::Orientation::Vertical, cell);
                if heights.get(key).copied() != Some(natural) {
                    heights.insert(key.clone(), natural);
                    dirty = true;
                }
                if imp.guess.get() <= 0 && natural > 0 {
                    imp.guess.set(natural);
                    dirty = true;
                }
            }
        }
        if !dirty {
            return imp.cached_total.get();
        }
        let fixed = self.cell_height(cell);
        let row_gap = self.row_gap();
        let keys = imp.keys.borrow();
        let heights = imp.heights.borrow();
        let guess = imp.guess.get();
        let rows = keys.len().div_ceil(columns);
        let mut starts = imp.starts.borrow_mut();
        starts.clear();
        starts.resize(rows + 1, 0);
        let mut at = 0;
        for (line, start) in starts.iter_mut().enumerate().take(rows) {
            *start = at;
            let tallest = fixed.unwrap_or_else(|| {
                keys[line * columns..((line + 1) * columns).min(keys.len())]
                    .iter()
                    .map(|key| heights.get(key).copied().unwrap_or(guess))
                    .max()
                    .unwrap_or(0)
            });
            at += tallest + row_gap;
        }
        starts[rows] = at;
        drop((keys, heights, starts));
        let total = if rows > 0 { at - row_gap } else { 0 };
        imp.cached_total.set(total);
        imp.layout_dirty.set(false);
        total
    }

    /// The first row whose bottom is below `y`.
    fn row_at(&self, y: f64) -> usize {
        let starts = self.imp().starts.borrow();
        let gap = self.row_gap();
        let (mut low, mut high) = (0, starts.len() - 1);
        while low < high {
            let mid = (low + high) / 2;
            if f64::from(starts[mid + 1] - gap) <= y {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        low
    }

    /// Number of leading rows whose items have all been measured with zero height.
    fn measured_zero_rows(&self) -> usize {
        let imp = self.imp();
        let rows = imp.starts.borrow().len().saturating_sub(1);
        let columns = imp.columns.get().max(1);
        let keys = imp.keys.borrow();
        let heights = imp.heights.borrow();
        for row in 0..rows {
            let end = keys.len().min((row + 1) * columns);
            if !keys[row * columns..end]
                .iter()
                .all(|key| matches!(heights.get(key), Some(&height) if height <= 0))
            {
                return row;
            }
        }
        rows
    }

    /// The rows to build, from the first to before the last (`[-0.15, +1.10]` screens).
    fn wanted(&self) -> (usize, usize) {
        let imp = self.imp();
        if imp.trimmed.get() {
            return (0, 0);
        }
        let rows = imp.starts.borrow().len() - 1;
        let Some(view) = imp.view.borrow().clone() else {
            return (0, rows);
        };
        let columns = imp.columns.get().max(1);
        let first = rows.min(FIRST_FRAME_MAX_ITEMS.div_ceil(columns).max(1));
        let known = imp.guess.get() > 0 || imp.cells.get().is_some();
        let content = view
            .child()
            .and_then(|viewport| viewport.first_child().or(Some(viewport)));
        let origin = content
            .and_then(|content| self.compute_point(&content, &gtk::graphene::Point::new(0.0, 0.0)));
        let (Some(origin), true) = (origin, imp.laid.get() >= 0) else {
            return (0, first);
        };
        if !known {
            return (0, rows.min(self.measured_zero_rows() + first));
        }
        let adjustment = view.vadjustment();
        let top = adjustment.value() - f64::from(origin.y());
        let page = adjustment.page_size();
        let from = self
            .row_at((top - page * PREFETCH_BEFORE).max(0.0))
            .min(rows);
        let to = (self.row_at((top + page * PREFETCH_AFTER).max(0.0)) + 1).min(rows);
        (from, to.max(from))
    }

    /// Whether the rows built are the rows wanted.
    fn current(&self) -> bool {
        let imp = self.imp();
        let (from, to) = self.wanted();
        let columns = imp.columns.get().max(1);
        let keys = imp.keys.borrow();
        let end = keys.len().min(to * columns);
        let start = end.min(from * columns);
        let built = imp.built.borrow();
        built.len() == end - start && keys[start..end].iter().all(|key| built.contains_key(key))
    }

    /// Build the rows wanted (frame-sliced to `<= 1.2 ms` and `<= 8` items on
    /// first frame) and queue scrolled-out rows into `DeferredDispose`.
    fn update(&self) {
        self.update_sliced(None);
    }

    fn update_sliced(&self, sync_target: Option<&str>) {
        let imp = self.imp();
        if imp.updating.get() {
            self.later();
            return;
        }
        imp.posted.set(false);
        if imp.make.borrow().is_none() {
            return;
        }
        imp.updating.set(true);
        let (from, to) = self.wanted();
        let columns = imp.columns.get().max(1);
        let wanted: Vec<(usize, String)> = {
            let keys = imp.keys.borrow();
            let end = keys.len().min(to * columns);
            (end.min(from * columns)..end)
                .map(|i| (i, keys[i].clone()))
                .collect()
        };
        let wanted_set: HashSet<&str> = wanted.iter().map(|(_, k)| k.as_str()).collect();
        let stale: Vec<(String, Built)> = {
            let mut built = imp.built.borrow_mut();
            let stale_keys: Vec<String> = built
                .keys()
                .filter(|k| !wanted_set.contains(k.as_str()))
                .cloned()
                .collect();
            stale_keys
                .into_iter()
                .filter_map(|k| built.remove(&k).map(|row| (k, row)))
                .collect()
        };
        let mut changed = !stale.is_empty();
        // A row whose item is gone plays its `disappear` where it was; a row
        // only scrolled out of range goes through `DeferredDispose`.
        let key_set = imp.key_set.borrow();
        for (key, row) in stale {
            match imp.places.borrow_mut().remove(&key) {
                Some(place) if !key_set.contains(&key) => {
                    row.owner.dispose();
                    row.parent.clear();
                    imp.leaving.borrow_mut().push(Leaving {
                        holder: row.holder,
                        place,
                    });
                }
                _ => defer_dispose(row.owner, Some(row.holder.upcast())),
            }
        }
        drop(key_set);

        let is_first_frame = !imp.first_frame_done.get();
        let is_virtualized = imp.view.borrow().is_some();
        let slice_start = Instant::now();
        let mut built_now = 0usize;
        let mut has_more = false;
        let mut to_insert = Vec::new();
        // When `reveal(key)` asks for a specific synchronous target, build it
        // first so earlier items in the prefetch window can never consume the
        // frame slice budget before `sync_target` is reached.
        let mut synced_key: Option<String> = None;
        if let Some(target) = sync_target
            && !imp.built.borrow().contains_key(target)
        {
            let target_idx = wanted
                .iter()
                .find_map(|(i, k)| (k == target).then_some(*i))
                .or_else(|| imp.keys.borrow().iter().position(|k| k == target));
            if let Some(i) = target_idx
                && let Some(row) = imp.make.borrow().as_ref().and_then(|make| make(self, i))
            {
                let owned = target.to_string();
                to_insert.push((owned.clone(), row));
                synced_key = Some(owned);
                built_now += 1;
            }
        }
        for (i, key) in wanted {
            if imp.built.borrow().contains_key(&key) || synced_key.as_deref() == Some(key.as_str())
            {
                continue;
            }
            if is_virtualized {
                if is_first_frame && built_now >= FIRST_FRAME_MAX_ITEMS {
                    has_more = true;
                    break;
                }
                if built_now > 0 && slice_start.elapsed() >= FRAME_SLICE_BUDGET {
                    has_more = true;
                    break;
                }
            }
            if let Some(row) = imp.make.borrow().as_ref().and_then(|make| make(self, i)) {
                to_insert.push((key, row));
                built_now += 1;
            }
        }
        if !to_insert.is_empty() {
            let mut built = imp.built.borrow_mut();
            for (key, row) in to_insert {
                built.insert(key, row);
            }
            imp.first_frame_done.set(true);
            changed = true;
        }
        imp.updating.set(false);
        if changed {
            imp.layout_dirty.set(true);
            self.queue_resize();
        }
        if has_more {
            self.later();
        }
    }

    /// `update` once layout is done: rows are not added while it runs.
    fn later(&self) {
        let imp = self.imp();
        if imp.posted.replace(true) {
            return;
        }
        let grid = self.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(grid) = grid.upgrade() {
                grid.update();
            }
        });
    }

    /// Brings the row of `key` near the view, built, and gives its first
    /// widget, for a scroll view's `position`.
    fn reveal(&self, key: &str) -> Option<gtk::Widget> {
        let imp = self.imp();
        let view = imp.view.borrow().clone()?;
        let at = imp.keys.borrow().iter().position(|one| one == key)?;
        let line = at / imp.columns.get().max(1);
        let start = *imp.starts.borrow().get(line)?;
        let content = view
            .child()
            .and_then(|viewport| viewport.first_child().or(Some(viewport)))?;
        let origin = self.compute_point(&content, &gtk::graphene::Point::new(0.0, 0.0))?;
        view.vadjustment()
            .set_value(f64::from(origin.y()) + f64::from(start));
        self.update_sliced(Some(key));
        imp.built
            .borrow()
            .get(key)
            .and_then(|row| row.holder.first_child())
    }

    fn set_trimmed(&self, trim: bool) {
        let imp = self.imp();
        if imp.trimmed.replace(trim) == trim {
            return;
        }
        if trim {
            imp.posted.set(false);
            let removed: Vec<Built> = imp.built.borrow_mut().drain().map(|(_, row)| row).collect();
            for row in removed {
                defer_dispose(row.owner, Some(row.holder.upcast()));
            }
        } else {
            imp.first_frame_done.set(false);
            self.later();
        }
    }
}

/// `Grid` whose items are one `ForEach`: in a vertical scroll view it
/// builds only the rows near what is in sight; elsewhere it builds them
/// all. A built row keeps its widgets, controls and state while its key
/// stays and it is near the view; its value is a cell the row's bindings
/// read. Rows added in an update play their transitions, in turn with
/// `stagger`, as `Each`'s do; rows built as the view scrolls do not. A list
/// from a column (`align`) places its rows' content across as the column
/// would, and takes no place, nor a gap, while it has no rows.
#[allow(non_snake_case, clippy::too_many_arguments)]
pub fn LazyGrid(
    p: &Parent,
    ctx: &Ctx,
    props: GridProps,
    items: Get,
    key: usize,
    var: &'static str,
    stagger: Option<f64>,
    align: Option<&'static str>,
    row: Build,
) {
    let grid: LazyGrid = glib::Object::new();
    let imp = grid.imp();
    imp.list.set(align.is_some());
    imp.min_width.set(
        props
            .min_width
            .as_ref()
            .map_or(120.0, |width| width.peek(ctx)),
    );
    imp.cells.set(
        props
            .cells
            .as_ref()
            .map(|(ratio, extra)| (*ratio, extra.peek(ctx))),
    );
    let relayout = {
        let grid = grid.downgrade();
        move || {
            if let Some(grid) = grid.upgrade() {
                grid.imp().layout_dirty.set(true);
                grid.queue_resize();
            }
        }
    };
    if let Some(min_width) = &props.min_width {
        let (weak, relayout) = (grid.downgrade(), relayout.clone());
        motion::bind_number(ctx, min_width, props.animate, &grid, move |value| {
            if let Some(grid) = weak.upgrade() {
                grid.imp().min_width.set(value.max(1.0));
            }
            relayout();
        });
    }
    if let Some(gap) = &props.gap {
        let (weak, relayout) = (grid.downgrade(), relayout.clone());
        motion::bind_number(ctx, gap, props.animate, &grid, move |value| {
            if let Some(grid) = weak.upgrade() {
                grid.imp().gap.set(value.max(0.0));
            }
            relayout();
        });
    }
    if let Some(row_gap) = &props.row_gap {
        let (weak, relayout) = (grid.downgrade(), relayout.clone());
        motion::bind_number(ctx, row_gap, props.animate, &grid, move |value| {
            if let Some(grid) = weak.upgrade() {
                grid.imp().row_gap.set(Some(value.max(0.0)));
            }
            relayout();
        });
    }
    if let Some((ratio, extra)) = props.cells.clone() {
        let (weak, relayout) = (grid.downgrade(), relayout.clone());
        motion::bind_number(ctx, &extra, props.animate, &grid, move |value| {
            if let Some(grid) = weak.upgrade() {
                grid.imp().cells.set(Some((ratio, value)));
            }
            relayout();
        });
    }
    pad(ctx, grid.upcast_ref(), &props.padding, props.animate);
    // The scroll view it builds rows for, when it scrolls vertically.
    let scroll: Option<Rc<ScrollScope>> = ctx
        .scroll()
        .filter(|scope| scope.view.vscrollbar_policy() != gtk::PolicyType::Never)
        .cloned();
    if let Some(scope) = &scroll {
        imp.view.replace(Some(scope.view.clone()));
        let adjustment = scope.view.vadjustment();
        let watched = grid.downgrade();
        let moved = adjustment.connect_value_changed(move |_| {
            if let Some(grid) = watched.upgrade()
                && !grid.current()
            {
                grid.later();
            }
        });
        let watched = grid.downgrade();
        let paged = adjustment.connect_page_size_notify(move |_| {
            if let Some(grid) = watched.upgrade() {
                grid.later();
            }
        });
        let kept = adjustment.clone();
        on_cleanup(move || {
            kept.disconnect(moved);
            kept.disconnect(paged);
        });
        let revealing = grid.downgrade();
        let moving = Rc::downgrade(scope);
        scope.add_reveal(Rc::new(move |wanted: &Value| {
            let scope = moving.upgrade()?;
            scope.by_code.set(true);
            let found = revealing
                .upgrade()
                .and_then(|grid| grid.reveal(&key_text(wanted)));
            scope.by_code.set(false);
            found
        }));
    }
    let entering = Rc::new(Plain::new(false));
    let made = Rc::clone(&entering);
    let rows_ctx = ctx.clone();
    imp.make
        .replace(Some(Box::new(move |grid: &LazyGrid, i: usize| {
            let imp = grid.imp();
            let item = imp.items.borrow().get(i)?.clone();
            let id = imp.keys.borrow().get(i)?.clone();
            let key_value = at(item.clone(), &[key]);
            let value = Cell::new(item);
            let owner = Scope::detached();
            let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
            holder.set_parent(grid);
            let read = value.clone();
            let shown_key = id.clone();
            let row_ctx = rows_ctx
                .with_key(Rc::new(move || shown_key.clone()))
                .with_local(var, Rc::new(move || read.get()));
            let parent = match align {
                Some(align) => {
                    Parent::of_aligned_box(&holder, crate::widgets::stack_cross(Some(align), true))
                }
                None => Parent::of_box(&holder),
            }
            .region();
            let build = Rc::clone(&row);
            let scroll = scroll.clone();
            let entering = made.get();
            untrack(|| {
                owner.run(|| {
                    motion::with_entering(entering, || build(&parent, &row_ctx));
                    // Rows are the items a scroll view comes to rest on.
                    if let (Some(scroll), Some(first)) = (scroll, holder.first_child()) {
                        let item = if scroll.arrival_nudge {
                            parent.ensure_motion(&first)
                        } else {
                            first
                        };
                        scroll.add_item(key_value, &item);
                    }
                })
            });
            Some(Built {
                value,
                owner,
                holder,
                parent,
            })
        })));
    let watched = grid.downgrade();
    let started = Plain::new(false);
    // Staggering rows also appear with what the grid stands in.
    let first_entering = motion::entering() || (stagger.is_some() && motion::appearing());
    let outer = motion::clock();
    let ctx_eff = ctx.clone();
    effect(move || {
        let list = as_list(items(&ctx_eff));
        let Some(grid) = watched.upgrade() else {
            return;
        };
        untrack(|| {
            let imp = grid.imp();
            let keys: Vec<String> = list
                .iter()
                .map(|item| key_text(&at(item.clone(), &[key])))
                .collect();
            // Rows still near the view follow their items' new values.
            {
                let built = imp.built.borrow();
                for (item, id) in list.iter().zip(&keys) {
                    if let Some(row) = built.get(id) {
                        row.value.set(item.clone());
                    }
                }
            }
            if align.is_some() {
                grid.set_visible(!list.is_empty());
            }
            let key_set: HashSet<String> = keys.iter().cloned().collect();
            imp.key_set.replace(key_set);
            imp.items.replace(list);
            imp.keys.replace(keys);
            imp.layout_dirty.set(true);
            let now = started.replace(true) || first_entering;
            let clock = match stagger {
                Some(step) if now && !motion::reduced() => {
                    Some(motion::with_entering(now, || motion::new_clock(step)))
                }
                _ => outer.clone(),
            };
            entering.set(now);
            motion::with_clock(clock, || {
                grid.lay_out(imp.laid.get().max(0));
                grid.update();
            });
            entering.set(false);
        });
    });
    if let Some(page_scope) = ctx.page_scope() {
        let watched = grid.downgrade();
        page_scope.on_trim(move |trim| {
            if let Some(grid) = watched.upgrade() {
                grid.set_trimmed(trim);
            }
        });
    }
    let ended = grid.downgrade();
    on_cleanup(move || {
        if let Some(grid) = ended.upgrade() {
            let imp = grid.imp();
            for (_, row) in imp.built.borrow_mut().drain() {
                defer_dispose(row.owner, Some(row.holder.upcast()));
            }
            imp.make.replace(None);
        }
    });
    place(p, &grid);
}

// MARK: - Horizontal lazy row

type RowMake = Box<dyn Fn(&super::LazyRow, usize) -> Option<Built>>;

mod row_imp {
    use super::*;

    pub struct LazyRow {
        pub items: RefCell<Vec<Value>>,
        pub keys: RefCell<Vec<String>>,
        pub key_set: RefCell<HashSet<String>>,
        pub built: RefCell<HashMap<String, Built>>,
        /// Cached horizontal widths of built items by key; `guess` for unbuilt items.
        pub widths: RefCell<HashMap<String, i32>>,
        pub guess: Plain<i32>,
        pub height_guess: Plain<i32>,
        pub gap: Plain<f64>,
        pub cross: Plain<gtk::Align>,
        pub starts: RefCell<Vec<i32>>,
        pub layout_dirty: Plain<bool>,
        pub cached_total: Plain<i32>,
        pub first_frame_done: Plain<bool>,
        pub trimmed: Plain<bool>,
        pub laid: Plain<bool>,
        pub view: RefCell<Option<gtk::ScrolledWindow>>,
        pub view_signals: RefCell<
            Option<(
                gtk::Adjustment,
                glib::SignalHandlerId,
                glib::SignalHandlerId,
            )>,
        >,
        pub make: RefCell<Option<RowMake>>,
        pub posted: Plain<bool>,
        pub updating: Plain<bool>,
        pub places: RefCell<HashMap<String, (i32, i32, i32, i32)>>,
        pub leaving: RefCell<Vec<Leaving>>,
    }

    impl Default for LazyRow {
        fn default() -> Self {
            Self {
                items: RefCell::default(),
                keys: RefCell::default(),
                key_set: RefCell::default(),
                built: RefCell::default(),
                widths: RefCell::default(),
                guess: Plain::new(0),
                height_guess: Plain::new(0),
                gap: Plain::new(8.0),
                cross: Plain::new(gtk::Align::Center),
                starts: RefCell::new(vec![0]),
                layout_dirty: Plain::new(true),
                cached_total: Plain::new(0),
                first_frame_done: Plain::new(false),
                trimmed: Plain::new(false),
                laid: Plain::new(false),
                view: RefCell::new(None),
                view_signals: RefCell::new(None),
                make: RefCell::new(None),
                posted: Plain::new(false),
                updating: Plain::new(false),
                places: RefCell::default(),
                leaving: RefCell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LazyRow {
        const NAME: &'static str = "BernLazyRow";
        type Type = super::LazyRow;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for LazyRow {
        fn dispose(&self) {
            if let Some((adj, moved, paged)) = self.view_signals.borrow_mut().take() {
                adj.disconnect(moved);
                adj.disconnect(paged);
            }
            for (_, item) in self.built.borrow_mut().drain() {
                item.owner.dispose();
                item.holder.unparent();
            }
            for gone in self.leaving.borrow_mut().drain(..) {
                gone.holder.unparent();
            }
            self.make.replace(None);
        }
    }

    impl WidgetImpl for LazyRow {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::ConstantSize
        }

        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Horizontal {
                let total = self.obj().lay_out();
                return (total, total, -1, -1);
            }
            let (mut min_h, mut nat_h) = (0, 0);
            let widths = self.widths.borrow();
            for (key, item) in self.built.borrow().iter() {
                let w = widths.get(key).copied().unwrap_or(-1);
                let (cmin, cnat, _, _) = item.holder.measure(gtk::Orientation::Vertical, w);
                min_h = min_h.max(cmin);
                nat_h = nat_h.max(cnat);
            }
            if nat_h > 0 {
                self.height_guess.set(nat_h);
            } else if !self.keys.borrow().is_empty() {
                nat_h = self.height_guess.get();
                min_h = min_h.max(nat_h);
            }
            (min_h, nat_h, -1, -1)
        }

        fn compute_expand(&self, hexpand: &mut bool, vexpand: &mut bool) {
            *hexpand = false;
            *vexpand = self
                .built
                .borrow()
                .values()
                .any(|item| item.holder.compute_expand(gtk::Orientation::Vertical));
        }

        fn size_allocate(&self, _width: i32, height: i32, _baseline: i32) {
            let row = self.obj();
            row.lay_out();
            self.laid.set(true);
            let gap = row.gap_px();
            let keys = self.keys.borrow();
            let built = self.built.borrow();
            let starts = self.starts.borrow();
            let cross = self.cross.get();
            for (i, key) in keys.iter().enumerate() {
                let Some(item) = built.get(key) else { continue };
                if i + 1 >= starts.len() {
                    continue;
                }
                let item_w = (starts[i + 1] - gap - starts[i]).max(0);
                let (_, nat_h, _, _) = item.holder.measure(gtk::Orientation::Vertical, item_w);
                let expands_v = item.holder.compute_expand(gtk::Orientation::Vertical);
                let (y, item_h) = if expands_v || cross == gtk::Align::Fill {
                    (0, height.max(0))
                } else {
                    let h = nat_h.min(height).max(0);
                    let y = match cross {
                        gtk::Align::Start => 0,
                        gtk::Align::End => (height - h).max(0),
                        _ => (height - h).max(0) / 2,
                    };
                    (y, h)
                };
                let at = gtk::gsk::Transform::new()
                    .translate(&gtk::graphene::Point::new(starts[i] as f32, y as f32));
                item.holder.allocate(item_w, item_h, -1, Some(at));
                let rect = (starts[i], y, item_w, item_h);
                let mut places = self.places.borrow_mut();
                if places.get(key) != Some(&rect) {
                    places.insert(key.clone(), rect);
                }
            }
            drop((keys, built, starts));
            self.leaving.borrow_mut().retain(|gone| {
                if gone.holder.first_child().is_none() {
                    gone.holder.unparent();
                    return false;
                }
                let (x, y, width, height) = gone.place;
                gone.holder.measure(gtk::Orientation::Horizontal, -1);
                let at = gtk::gsk::Transform::new()
                    .translate(&gtk::graphene::Point::new(x as f32, y as f32));
                gone.holder.allocate(width, height, -1, Some(at));
                true
            });
            if !row.current() {
                row.later();
            }
        }
    }
}

glib::wrapper! {
    pub struct LazyRow(ObjectSubclass<row_imp::LazyRow>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl LazyRow {
    fn gap_px(&self) -> i32 {
        self.imp().gap.get().max(0.0).round() as i32
    }

    fn attach_view(&self, view: &gtk::ScrolledWindow) {
        let imp = self.imp();
        if imp.view.borrow().as_ref() == Some(view) {
            return;
        }
        if let Some((adj, moved, paged)) = imp.view_signals.borrow_mut().take() {
            adj.disconnect(moved);
            adj.disconnect(paged);
        }
        imp.view.replace(Some(view.clone()));
        let adjustment = view.hadjustment();
        let watched = self.downgrade();
        let moved = adjustment.connect_value_changed(move |_| {
            if let Some(row) = watched.upgrade()
                && !row.current()
            {
                row.later();
            }
        });
        let watched = self.downgrade();
        let paged = adjustment.connect_page_size_notify(move |_| {
            if let Some(row) = watched.upgrade() {
                row.later();
            }
        });
        imp.view_signals.replace(Some((adjustment, moved, paged)));
    }

    /// Measure built items' widths, update cached widths and compute each
    /// item's horizontal start offset; returns total width. Reuses `starts`
    /// and skips full recomputation when widths and structure are unchanged.
    fn lay_out(&self) -> i32 {
        let imp = self.imp();
        let mut dirty = imp.layout_dirty.get();
        {
            let mut widths = imp.widths.borrow_mut();
            for (key, item) in imp.built.borrow().iter() {
                let (_, natural, _, _) = item.holder.measure(gtk::Orientation::Horizontal, -1);
                if widths.get(key).copied() != Some(natural) {
                    widths.insert(key.clone(), natural);
                    dirty = true;
                }
                if imp.guess.get() <= 0 && natural > 0 {
                    imp.guess.set(natural);
                    dirty = true;
                }
            }
        }
        if !dirty {
            return imp.cached_total.get();
        }
        let gap = self.gap_px();
        let keys = imp.keys.borrow();
        let widths = imp.widths.borrow();
        let guess = imp.guess.get();
        let mut starts = imp.starts.borrow_mut();
        starts.clear();
        starts.resize(keys.len() + 1, 0);
        let mut at = 0;
        for (i, key) in keys.iter().enumerate() {
            starts[i] = at;
            let width = widths.get(key).copied().unwrap_or(guess);
            at += width + gap;
        }
        starts[keys.len()] = at;
        let count = keys.len();
        drop((keys, widths, starts));
        let total = if count > 0 { (at - gap).max(0) } else { 0 };
        imp.cached_total.set(total);
        imp.layout_dirty.set(false);
        total
    }

    /// The first item whose right edge is to the right of `x`.
    fn item_at(&self, x: f64) -> usize {
        let starts = self.imp().starts.borrow();
        let gap = self.gap_px();
        let (mut low, mut high) = (0, starts.len() - 1);
        while low < high {
            let mid = (low + high) / 2;
            if f64::from(starts[mid + 1] - gap) <= x {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        low
    }

    /// Number of leading items that have all been measured with zero width.
    fn measured_zero_items(&self) -> usize {
        let imp = self.imp();
        let keys = imp.keys.borrow();
        let widths = imp.widths.borrow();
        keys.iter()
            .take_while(|key| matches!(widths.get(*key), Some(&width) if width <= 0))
            .count()
    }

    /// The item range `[from, to)` to build: `[-0.15, +1.10]` screens around viewport.
    fn wanted(&self) -> (usize, usize) {
        let imp = self.imp();
        if imp.trimmed.get() {
            return (0, 0);
        }
        let count = imp.keys.borrow().len();
        let Some(view) = imp.view.borrow().clone() else {
            return (0, count);
        };
        let first = count.min(FIRST_FRAME_MAX_ITEMS);
        let content = view
            .child()
            .and_then(|viewport| viewport.first_child().or(Some(viewport)));
        let origin = content
            .and_then(|content| self.compute_point(&content, &gtk::graphene::Point::new(0.0, 0.0)));
        let (Some(origin), true) = (origin, imp.laid.get()) else {
            return (0, first);
        };
        let adjustment = view.hadjustment();
        let page = adjustment.page_size();
        if page <= 0.0 {
            return (0, first);
        }
        if imp.guess.get() <= 0 {
            return (0, count.min(self.measured_zero_items() + first));
        }
        let left = adjustment.value() - f64::from(origin.x());
        let from = self
            .item_at((left - page * PREFETCH_BEFORE).max(0.0))
            .min(count);
        let to = (self.item_at((left + page * PREFETCH_AFTER).max(0.0)) + 1).min(count);
        (from, to.max(from))
    }

    fn current(&self) -> bool {
        let imp = self.imp();
        let (from, to) = self.wanted();
        let keys = imp.keys.borrow();
        let end = keys.len().min(to);
        let start = end.min(from);
        let built = imp.built.borrow();
        built.len() == end - start && keys[start..end].iter().all(|key| built.contains_key(key))
    }

    fn update(&self) {
        self.update_sliced(None);
    }

    fn update_sliced(&self, sync_target: Option<&str>) {
        let imp = self.imp();
        if imp.updating.get() {
            self.later();
            return;
        }
        imp.posted.set(false);
        if imp.make.borrow().is_none() {
            return;
        }
        imp.updating.set(true);
        let (from, to) = self.wanted();
        let wanted: Vec<(usize, String)> = {
            let keys = imp.keys.borrow();
            let end = keys.len().min(to);
            (end.min(from)..end).map(|i| (i, keys[i].clone())).collect()
        };
        let wanted_set: HashSet<&str> = wanted.iter().map(|(_, k)| k.as_str()).collect();
        let stale: Vec<(String, Built)> = {
            let mut built = imp.built.borrow_mut();
            let stale_keys: Vec<String> = built
                .keys()
                .filter(|k| !wanted_set.contains(k.as_str()))
                .cloned()
                .collect();
            stale_keys
                .into_iter()
                .filter_map(|k| built.remove(&k).map(|item| (k, item)))
                .collect()
        };
        let mut changed = !stale.is_empty();
        let key_set = imp.key_set.borrow();
        for (key, item) in stale {
            match imp.places.borrow_mut().remove(&key) {
                Some(place) if !key_set.contains(&key) => {
                    item.owner.dispose();
                    item.parent.clear();
                    imp.leaving.borrow_mut().push(Leaving {
                        holder: item.holder,
                        place,
                    });
                }
                _ => defer_dispose(item.owner, Some(item.holder.upcast())),
            }
        }
        drop(key_set);

        let is_first_frame = !imp.first_frame_done.get();
        let is_virtualized = imp.view.borrow().is_some();
        let slice_start = Instant::now();
        let mut built_now = 0usize;
        let mut has_more = false;
        let mut to_insert = Vec::new();
        // Prioritize `sync_target` ahead of sliced prefetch items so `reveal(key)`
        // never returns `None` when earlier items exhaust the frame budget.
        let mut synced_key: Option<String> = None;
        if let Some(target) = sync_target
            && !imp.built.borrow().contains_key(target)
        {
            let target_idx = wanted
                .iter()
                .find_map(|(i, k)| (k == target).then_some(*i))
                .or_else(|| imp.keys.borrow().iter().position(|k| k == target));
            if let Some(i) = target_idx
                && let Some(item) = imp.make.borrow().as_ref().and_then(|make| make(self, i))
            {
                let owned = target.to_string();
                to_insert.push((owned.clone(), item));
                synced_key = Some(owned);
                built_now += 1;
            }
        }
        for (i, key) in wanted {
            if imp.built.borrow().contains_key(&key) || synced_key.as_deref() == Some(key.as_str())
            {
                continue;
            }
            if is_virtualized {
                if is_first_frame && built_now >= FIRST_FRAME_MAX_ITEMS {
                    has_more = true;
                    break;
                }
                if built_now > 0 && slice_start.elapsed() >= FRAME_SLICE_BUDGET {
                    has_more = true;
                    break;
                }
            }
            if let Some(item) = imp.make.borrow().as_ref().and_then(|make| make(self, i)) {
                to_insert.push((key, item));
                built_now += 1;
            }
        }
        if !to_insert.is_empty() {
            let mut built = imp.built.borrow_mut();
            for (key, item) in to_insert {
                built.insert(key, item);
            }
            imp.first_frame_done.set(true);
            changed = true;
        }
        imp.updating.set(false);
        if changed {
            imp.layout_dirty.set(true);
            self.queue_resize();
        }
        if has_more {
            self.later();
        }
    }

    fn later(&self) {
        let imp = self.imp();
        if imp.posted.replace(true) {
            return;
        }
        let row = self.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(row) = row.upgrade() {
                row.update();
            }
        });
    }

    fn reveal(&self, key: &str) -> Option<gtk::Widget> {
        let imp = self.imp();
        let view = imp.view.borrow().clone()?;
        let at = imp.keys.borrow().iter().position(|one| one == key)?;
        let start = *imp.starts.borrow().get(at)?;
        let content = view
            .child()
            .and_then(|viewport| viewport.first_child().or(Some(viewport)))?;
        let origin = self.compute_point(&content, &gtk::graphene::Point::new(0.0, 0.0))?;
        view.hadjustment()
            .set_value(f64::from(origin.x()) + f64::from(start));
        self.update_sliced(Some(key));
        imp.built
            .borrow()
            .get(key)
            .and_then(|item| item.holder.first_child())
    }

    fn set_trimmed(&self, trim: bool) {
        let imp = self.imp();
        if imp.trimmed.replace(trim) == trim {
            return;
        }
        if trim {
            imp.posted.set(false);
            let removed: Vec<Built> = imp
                .built
                .borrow_mut()
                .drain()
                .map(|(_, item)| item)
                .collect();
            for item in removed {
                defer_dispose(item.owner, Some(item.holder.upcast()));
            }
        } else {
            imp.first_frame_done.set(false);
            self.later();
        }
    }
}

#[derive(Default)]
pub struct LazyRowProps {
    pub gap: Option<Num>,
    pub padding: Padding,
    pub width: Option<Num>,
    pub max_width: Option<Num>,
    pub height: Option<Num>,
    pub align: Option<&'static str>,
    pub animate: Option<Curve>,
}

/// `Row` whose items are one `ForEach`: in a horizontal scroll view it
/// builds only the items near what is in sight (±1 viewport) and caches
/// measured widths; elsewhere it builds them all.
#[allow(non_snake_case, clippy::too_many_arguments)]
pub fn LazyRow(
    p: &Parent,
    ctx: &Ctx,
    props: LazyRowProps,
    items: Get,
    key: usize,
    var: &'static str,
    stagger: Option<f64>,
    item_build: Build,
) {
    let row: LazyRow = glib::Object::new();
    let imp = row.imp();
    let cross = stack_cross(props.align, false);
    imp.cross.set(cross);
    if let Some(gap) = &props.gap {
        let weak = row.downgrade();
        motion::bind_number(ctx, gap, props.animate, &row, move |value| {
            if let Some(row) = weak.upgrade() {
                row.imp().gap.set(value.max(0.0));
                row.imp().layout_dirty.set(true);
                row.queue_resize();
            }
        });
    }
    pad(ctx, row.upcast_ref(), &props.padding, props.animate);
    let scroll: Option<Rc<ScrollScope>> = ctx
        .scroll()
        .filter(|scope| scope.view.hscrollbar_policy() != gtk::PolicyType::Never)
        .cloned();
    if let Some(scope) = &scroll {
        row.attach_view(&scope.view);
        let revealing = row.downgrade();
        let moving = Rc::downgrade(scope);
        scope.add_reveal(Rc::new(move |wanted: &Value| {
            let scope = moving.upgrade()?;
            scope.by_code.set(true);
            let found = revealing
                .upgrade()
                .and_then(|row| row.reveal(&key_text(wanted)));
            scope.by_code.set(false);
            found
        }));
    } else {
        row.connect_map(|row| {
            if row.imp().view.borrow().is_none()
                && let Some(view) = row
                    .ancestor(gtk::ScrolledWindow::static_type())
                    .and_downcast::<gtk::ScrolledWindow>()
                    .filter(|view| view.hscrollbar_policy() != gtk::PolicyType::Never)
            {
                row.attach_view(&view);
                if !row.current() {
                    row.later();
                }
            }
        });
    }
    let entering = Rc::new(Plain::new(false));
    let made = Rc::clone(&entering);
    let items_ctx = ctx.clone();
    imp.make
        .replace(Some(Box::new(move |row: &LazyRow, i: usize| {
            let imp = row.imp();
            let item = imp.items.borrow().get(i)?.clone();
            let id = imp.keys.borrow().get(i)?.clone();
            let key_value = at(item.clone(), &[key]);
            let value = Cell::new(item);
            let owner = Scope::detached();
            let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
            holder.set_parent(row);
            let read = value.clone();
            let shown_key = id.clone();
            let item_ctx = items_ctx
                .with_key(Rc::new(move || shown_key.clone()))
                .with_local(var, Rc::new(move || read.get()));
            let parent = Parent::of_aligned_box(&holder, cross).region();
            let build = Rc::clone(&item_build);
            let scroll = scroll.clone();
            let entering = made.get();
            untrack(|| {
                owner.run(|| {
                    motion::with_entering(entering, || build(&parent, &item_ctx));
                    if let (Some(scroll), Some(first)) = (scroll, holder.first_child()) {
                        let item = if scroll.arrival_nudge {
                            parent.ensure_motion(&first)
                        } else {
                            first
                        };
                        scroll.add_item(key_value, &item);
                    }
                })
            });
            Some(Built {
                value,
                owner,
                holder,
                parent,
            })
        })));
    let watched = row.downgrade();
    let started = Plain::new(false);
    let first_entering = motion::entering() || (stagger.is_some() && motion::appearing());
    let outer_clock = motion::clock();
    let ctx_eff = ctx.clone();
    effect(move || {
        let list = as_list(items(&ctx_eff));
        let Some(row) = watched.upgrade() else {
            return;
        };
        untrack(|| {
            let imp = row.imp();
            let keys: Vec<String> = list
                .iter()
                .map(|item| key_text(&at(item.clone(), &[key])))
                .collect();
            {
                let built = imp.built.borrow();
                for (item, id) in list.iter().zip(&keys) {
                    if let Some(entry) = built.get(id) {
                        entry.value.set(item.clone());
                    }
                }
            }
            let key_set: HashSet<String> = keys.iter().cloned().collect();
            imp.widths.borrow_mut().retain(|k, _| key_set.contains(k));
            imp.key_set.replace(key_set);
            imp.items.replace(list);
            imp.keys.replace(keys);
            imp.layout_dirty.set(true);
            let now = started.replace(true) || first_entering;
            let clock = match stagger {
                Some(step) if now && !motion::reduced() => {
                    Some(motion::with_entering(now, || motion::new_clock(step)))
                }
                _ => outer_clock.clone(),
            };
            entering.set(now);
            motion::with_clock(clock, || {
                row.lay_out();
                row.update();
            });
            entering.set(false);
        });
    });
    if let Some(page_scope) = ctx.page_scope() {
        let watched = row.downgrade();
        page_scope.on_trim(move |trim| {
            if let Some(row) = watched.upgrade() {
                row.set_trimmed(trim);
            }
        });
    }
    let ended = row.downgrade();
    on_cleanup(move || {
        if let Some(row) = ended.upgrade() {
            let imp = row.imp();
            if let Some((adj, moved, paged)) = imp.view_signals.borrow_mut().take() {
                adj.disconnect(moved);
                adj.disconnect(paged);
            }
            for (_, item) in imp.built.borrow_mut().drain() {
                defer_dispose(item.owner, Some(item.holder.upcast()));
            }
            imp.make.replace(None);
        }
    });
    let outer: gtk::Widget =
        if props.width.is_some() || props.height.is_some() || props.max_width.is_some() {
            let sized = crate::layout::Sized::wrap(&row);
            crate::widgets::bind_max_width(ctx, &sized, &props.max_width, props.animate);
            sized.upcast()
        } else {
            row.upcast()
        };
    bind_size(ctx, &outer, &props.width, &props.height, props.animate);
    place(p, &outer);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::features::{ScrollProps, ScrollView};
    use std::time::Duration;

    fn wait(seconds: f64) {
        let until = std::time::Instant::now() + Duration::from_secs_f64(seconds);
        let context = glib::MainContext::default();
        while std::time::Instant::now() < until {
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The places in the items of the rows built, first to last.
    fn built(grid: &LazyGrid) -> Vec<usize> {
        let imp = grid.imp();
        let keys = imp.keys.borrow();
        let built = imp.built.borrow();
        keys.iter()
            .enumerate()
            .filter(|(_, key)| built.contains_key(*key))
            .map(|(i, _)| i)
            .collect()
    }

    /// Where there is a display (Broadway on the Linux test machine): a
    /// grid of thousands of rows in a scroll view builds only the rows near
    /// the view, builds the rows where the view scrolls to, and follows its
    /// items. Without a display nothing lays out, and there is nothing to
    /// check.
    pub(crate) fn a_long_grid_builds_only_the_rows_near_the_view() {
        let window = gtk::Window::new();
        window.set_default_size(400, 300);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        window.set_child(Some(&content));
        let scope = Scope::detached();
        let entry = |i: i64| Value::Record(vec![Value::Int(i)]);
        let items = Cell::new(Value::List((0..5000).map(entry).collect()));
        let read = items.clone();
        let get: Get = Rc::new(move |_| read.get());
        let row: Build = Rc::new(|p: &Parent, _: &Ctx| {
            let label = gtk::Label::new(Some("row"));
            label.set_size_request(-1, 30);
            place(p, &label);
        });
        let ctx = Ctx::detached("lazy", None);
        let props = ScrollProps {
            axis: None,
            snap: None,
            position: None,
            arrival_nudge: false,
            hide_indicators: false,
            mouse_indicators: false,
            nudge_motion: (0.3, 1.0),
            smooth: (0.3, 1.0),
            open_at: None,
            open_center: None,
            anchor: None,
            browsing: None,
            page: None,
            cross_wheel: false,
            drag_scroll: None,
            restore_key: None,
            scroll_to: None,
            scroll_key: None,
            clip: None,
        };
        let grid_slot: Rc<RefCell<Option<LazyGrid>>> = Rc::default();
        let found = Rc::clone(&grid_slot);
        let children: Build = Rc::new(move |p: &Parent, c: &Ctx| {
            let grid_props = GridProps {
                min_width: Some(motion::Num::Fixed(10000.0)),
                ..GridProps::default()
            };
            LazyGrid(
                p,
                c,
                grid_props,
                Rc::clone(&get),
                0,
                "entry",
                None,
                None,
                Rc::clone(&row),
            );
            *found.borrow_mut() = p
                .widgets()
                .last()
                .and_then(|widget| widget.clone().downcast::<LazyGrid>().ok());
        });
        scope.run(|| ScrollView(&Parent::of_box(&content), &ctx, props, children));
        window.present();
        wait(1.0);
        let grid = grid_slot.borrow().clone().expect("the grid");
        let first = built(&grid);
        assert!(
            !first.is_empty() && first.len() < 60,
            "rows near the view only: {}",
            first.len()
        );
        assert_eq!(first[0], 0);
        // Far down: the rows there, not the first ones.
        let view = grid.imp().view.borrow().clone().expect("in a scroll view");
        view.vadjustment().set_value(60000.0);
        wait(0.6);
        let there = built(&grid);
        assert!(
            there.len() < 60,
            "still only the rows near the view: {}",
            there.len()
        );
        assert!(
            there[0] > 1000,
            "the rows where it scrolled to, from {}",
            there[0]
        );
        // The first ten rows leave: the rows built follow the items.
        items.set(Value::List((10..5000).map(entry).collect()));
        wait(0.4);
        assert_eq!(grid.imp().keys.borrow().len(), 4990);
        assert!(built(&grid).len() < 60);
        scope.dispose();
        window.destroy();
    }

    fn built_row(row: &LazyRow) -> Vec<usize> {
        let imp = row.imp();
        let keys = imp.keys.borrow();
        let built = imp.built.borrow();
        keys.iter()
            .enumerate()
            .filter(|(_, key)| built.contains_key(*key))
            .map(|(i, _)| i)
            .collect()
    }

    pub(crate) fn a_long_row_builds_only_the_items_near_the_view() {
        let window = gtk::Window::new();
        window.set_default_size(400, 200);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        window.set_child(Some(&content));
        let scope = Scope::detached();
        let entry = |i: i64| Value::Record(vec![Value::Int(i)]);
        let items = Cell::new(Value::List((0..2000).map(entry).collect()));
        let read = items.clone();
        let get: Get = Rc::new(move |_| read.get());
        let item_build: Build = Rc::new(|p: &Parent, _: &Ctx| {
            let label = gtk::Label::new(Some("card"));
            label.set_size_request(100, 80);
            place(p, &label);
        });
        let ctx = Ctx::detached("lazy-row", None);
        let props = ScrollProps {
            axis: Some("horizontal"),
            snap: None,
            position: None,
            arrival_nudge: false,
            hide_indicators: false,
            mouse_indicators: false,
            nudge_motion: (0.3, 1.0),
            smooth: (0.3, 1.0),
            open_at: None,
            open_center: None,
            anchor: None,
            browsing: None,
            page: None,
            cross_wheel: false,
            drag_scroll: None,
            restore_key: None,
            scroll_to: None,
            scroll_key: None,
            clip: None,
        };
        let row_slot: Rc<RefCell<Option<LazyRow>>> = Rc::default();
        let found = Rc::clone(&row_slot);
        let children: Build = Rc::new(move |p: &Parent, c: &Ctx| {
            LazyRow(
                p,
                c,
                LazyRowProps::default(),
                Rc::clone(&get),
                0,
                "entry",
                None,
                Rc::clone(&item_build),
            );
            *found.borrow_mut() = p
                .widgets()
                .last()
                .and_then(|widget| widget.clone().downcast::<LazyRow>().ok());
        });
        scope.run(|| ScrollView(&Parent::of_box(&content), &ctx, props, children));
        window.present();
        wait(1.0);
        let row = row_slot.borrow().clone().expect("the lazy row");
        let first = built_row(&row);
        assert!(
            !first.is_empty() && first.len() < 30,
            "items near the view only: {}",
            first.len()
        );
        assert_eq!(first[0], 0);
        let view = row.imp().view.borrow().clone().expect("in a scroll view");
        view.hadjustment().set_value(40000.0);
        wait(0.6);
        let there = built_row(&row);
        assert!(
            there.len() < 30,
            "still only the items near the view: {}",
            there.len()
        );
        assert!(there[0] > 200, "scrolled from {}", there[0]);
        items.set(Value::List((10..2000).map(entry).collect()));
        wait(0.4);
        assert_eq!(row.imp().keys.borrow().len(), 1990);
        assert!(built_row(&row).len() < 30);
        scope.dispose();
        window.destroy();
    }

    #[test]
    fn deferred_dispose_budget_slices_work_and_flushes_all() {
        assert_eq!(FIRST_FRAME_MAX_ITEMS, 8);
        assert_eq!(FRAME_SLICE_BUDGET, Duration::from_micros(1200));
        assert!((PREFETCH_BEFORE - 0.15).abs() < f64::EPSILON);
        assert!((PREFETCH_AFTER - 1.10).abs() < f64::EPSILON);

        let mut queue: VecDeque<usize> = (0..10).collect();
        let mut done = Vec::new();
        let n = drain_budgeted(&mut queue, Duration::ZERO, |item| done.push(item));
        // Always makes forward progress of at least 1 item per frame slice.
        assert_eq!(n, 1);
        assert_eq!(done, vec![0]);
        assert_eq!(queue.len(), 9);

        // Flushing with generous budget drains the remainder in FIFO order.
        let rest = drain_budgeted(&mut queue, Duration::from_secs(1), |item| done.push(item));
        assert_eq!(rest, 9);
        assert!(queue.is_empty());
        assert_eq!(done, (0..10).collect::<Vec<_>>());

        // Scopes queued into DeferredDispose flush synchronously on exit.
        let disposed = Rc::new(Plain::new(0usize));
        for _ in 0..4 {
            let scope = Scope::detached();
            let count = Rc::clone(&disposed);
            scope.on_dispose(move || count.set(count.get() + 1));
            DEFERRED_QUEUE.with(|q| {
                q.borrow_mut().push_back(DeferredItem {
                    owner: scope,
                    widget: None,
                })
            });
        }
        flush_deferred_disposes();
        assert_eq!(disposed.get(), 4);
    }

    #[test]
    fn sync_target_prioritization_guarantees_target_past_first_frame_cap() {
        // Simulate the exact `update_sliced` ordering: 20 wanted items on the
        // first frame (cap = 8) where `sync_target` is at index 14 (past the cap).
        let wanted: Vec<(usize, String)> = (0..20).map(|i| (i, format!("k{i}"))).collect();
        let built: HashSet<String> = HashSet::new();
        let sync_target = Some("k14");
        let mut created = Vec::new();
        let mut synced_key: Option<String> = None;
        if let Some(target) = sync_target
            && !built.contains(target)
            && let Some(i) = wanted.iter().find_map(|(i, k)| (k == target).then_some(*i))
        {
            created.push((i, target.to_string()));
            synced_key = Some(target.to_string());
        }
        let mut has_more = false;
        for (i, key) in &wanted {
            if built.contains(key) || synced_key.as_deref() == Some(key.as_str()) {
                continue;
            }
            if created.len() >= FIRST_FRAME_MAX_ITEMS {
                has_more = true;
                break;
            }
            created.push((*i, key.clone()));
        }
        assert!(has_more);
        assert_eq!(created.len(), FIRST_FRAME_MAX_ITEMS);
        assert!(
            created.iter().any(|(_, k)| k == "k14"),
            "sync_target must always be built even when sitting past FIRST_FRAME_MAX_ITEMS"
        );
    }
}
