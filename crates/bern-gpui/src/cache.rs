//! Dependency-tracked prepaint/paint cache for static generated UI subtrees.
//!
//! By default, every window refresh (`Window::refresh`, native hover/active
//! style changes, entity `notify` such as text inputs, window resizes, and
//! thread-local UI redraws) invalidates cached components so interactive state
//! never goes stale. A cached subtree is reused only on frames whose
//! invalidations came strictly from tracked sources (engine or session draft
//! updates), and only when its structural signature and every recorded
//! dependency still match.
//!
//! Decisions run synchronously inside [`cached_component`] so per-frame
//! registration side effects (keyboard shortcuts, modal flags, file openers,
//! toolbar/idle flags) are recorded during cache misses and replayed in the
//! same order during cache hits before the window's `begin`/`end` pass closes.
//! Subtrees that touch mark-and-sweep or animated subsystems (`Query`,
//! `Media`, `WebPage`, `Motion`, `Skeleton`) call [`taint`] and stay uncached.

use crate::ctx::{Ctx, Field};
use crate::gpui::{self, ElementId, IntoElement, Render, StyleRefinement, Styled as _, Window};
use crate::protocol::Value;
use crate::{El, Len};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DepKey {
    Engine {
        field: usize,
        path: Vec<usize>,
    },
    Session {
        session: usize,
        field: usize,
        path: Vec<usize>,
    },
    Window {
        field: String,
    },
    Player {
        player: String,
        field: String,
    },
}

#[derive(Clone)]
pub(crate) struct Dep {
    key: DepKey,
    revision: u64,
    hash: u64,
}

type JournalFn = Rc<dyn Fn()>;
type CacheKey = (Rc<str>, Rc<str>);

#[derive(Default)]
struct BuildFrame {
    deps: Vec<Dep>,
    journal: Vec<JournalFn>,
    tainted: bool,
}

thread_local! {
    /// Active build frames for synchronous cached-subtree builds. Nested
    /// `cached_component` calls run inline and merge their dependencies,
    /// journaled registrations, and taint bit into the enclosing frame.
    static BUILD_STACK: RefCell<Vec<BuildFrame>> = const { RefCell::new(Vec::new()) };
    /// Suppresses journaling while executing a late fallback render inside
    /// GPUI's layout phase (after the window's `begin`/`end` pass has already
    /// received the replayed registrations).
    static SUPPRESS_JOURNAL: RefCell<usize> = const { RefCell::new(0) };
    /// Cached subtree entries indexed by `(window_id, ctx.key(name))`.
    static CACHE_ENTRIES: RefCell<HashMap<CacheKey, Weak<RefCell<Entry>>>> =
        RefCell::new(HashMap::new());
    /// Cache keys already visited during the current window frame. A duplicate
    /// key within the same frame falls back to an uncached inline build.
    static USED_THIS_FRAME: RefCell<HashSet<CacheKey>> = RefCell::new(HashSet::new());
}

struct Entry {
    ctx: Ctx,
    build: fn(&Ctx) -> Option<El>,
    deps: Vec<Dep>,
    journal: Vec<JournalFn>,
    signature: u64,
    pending: Option<Option<El>>,
}

/// Clear per-frame duplicate-key tracking when a window starts rendering.
pub(crate) fn begin_frame(window_id: &Rc<str>) {
    USED_THIS_FRAME.with(|used| {
        used.borrow_mut().retain(|(win, _)| win != window_id);
    });
    CACHE_ENTRIES.with(|entries| {
        entries
            .borrow_mut()
            .retain(|_, weak| weak.strong_count() > 0);
    });
}

/// Record a per-frame registration side effect so cache hits can replay it
/// synchronously during the same `begin`/`end` frame window.
pub(crate) fn journal(effect: impl Fn() + 'static) {
    if is_journal_suppressed() {
        return;
    }
    BUILD_STACK.with(|stack| {
        if let Some(frame) = stack.borrow_mut().last_mut() {
            frame.journal.push(Rc::new(effect));
        }
    });
}

/// True while replaying journaled registrations or executing a late fallback
/// render inside GPUI's layout phase.
pub(crate) fn is_journal_suppressed() -> bool {
    SUPPRESS_JOURNAL.with(|depth| *depth.borrow() > 0)
}

/// Mark the current cached-subtree build as uncacheable (for example when it
/// touches a mark-and-sweep or animated subsystem such as `Query`, `Media`,
/// `WebPage`, `Motion`, or `Skeleton`).
pub(crate) fn taint() {
    BUILD_STACK.with(|stack| {
        if let Some(frame) = stack.borrow_mut().last_mut() {
            frame.tainted = true;
        }
    });
}

fn replay_journal(effects: &[JournalFn]) {
    SUPPRESS_JOURNAL.with(|depth| *depth.borrow_mut() += 1);
    for effect in effects {
        effect();
    }
    SUPPRESS_JOURNAL.with(|depth| *depth.borrow_mut() -= 1);
}

fn hash_tag(tag: u8, hasher: &mut DefaultHasher) {
    tag.hash(hasher);
}

/// Hash a protocol value structurally so dependency checks do not need to
/// clone it on every frame.
pub(crate) fn hash_value(value: &Value) -> u64 {
    let mut hasher = DefaultHasher::new();
    hash_value_into(value, &mut hasher);
    hasher.finish()
}

fn hash_value_into(value: &Value, hasher: &mut DefaultHasher) {
    match value {
        Value::Unit => hash_tag(0, hasher),
        Value::Bool(value) => {
            hash_tag(1, hasher);
            value.hash(hasher);
        }
        Value::Int(value) => {
            hash_tag(2, hasher);
            value.hash(hasher);
        }
        Value::Float(value) => {
            hash_tag(3, hasher);
            // Normalize zero so -0.0 and 0.0 compare equal like Value::eq.
            let bits = if *value == 0.0 {
                0.0_f64.to_bits()
            } else {
                value.to_bits()
            };
            bits.hash(hasher);
        }
        Value::Text(value) => {
            hash_tag(4, hasher);
            value.hash(hasher);
        }
        Value::Enum { variant, fields } => {
            hash_tag(5, hasher);
            variant.hash(hasher);
            fields.len().hash(hasher);
            for field in fields {
                hash_value_into(field, hasher);
            }
        }
        Value::Optional(value) => {
            hash_tag(6, hasher);
            match value {
                None => 0u8.hash(hasher),
                Some(value) => {
                    1u8.hash(hasher);
                    hash_value_into(value, hasher);
                }
            }
        }
        Value::Record(fields) => {
            hash_tag(7, hasher);
            fields.len().hash(hasher);
            for field in fields {
                hash_value_into(field, hasher);
            }
        }
        Value::List(items) => {
            hash_tag(8, hasher);
            items.len().hash(hasher);
            for item in items {
                hash_value_into(item, hasher);
            }
        }
    }
}

fn value_at_path<'a>(mut value: &'a Value, path: &[usize]) -> Option<&'a Value> {
    for index in path {
        value = match value {
            Value::Record(fields) => fields.get(*index)?,
            _ => return None,
        };
    }
    Some(value)
}

/// Hash the value at `path` inside `value`; a missing path hashes as `Unit`.
pub(crate) fn hash_at_path(value: &Value, path: &[usize]) -> u64 {
    match value_at_path(value, path) {
        Some(value) => hash_value(value),
        None => hash_value(&Value::Unit),
    }
}

fn record(key: DepKey, revision: u64, hash: u64) {
    if is_journal_suppressed() {
        return;
    }
    BUILD_STACK.with(|stack| {
        let mut stack = stack.borrow_mut();
        if let Some(frame) = stack.last_mut() {
            frame.deps.push(Dep {
                key,
                revision,
                hash,
            });
        } else {
            debug_assert!(
                false,
                "state read through a recording Ctx occurred outside cached build scope (for example inside a RenderOnce or canvas closure)"
            );
        }
    });
}

pub(crate) fn record_engine_value(field: usize, path: &[usize], value: &Value) {
    record(
        DepKey::Engine {
            field,
            path: path.to_vec(),
        },
        crate::host::engine_revision(field),
        hash_value(value),
    );
}

pub(crate) fn record_session_value(
    win: &crate::ctx::Win,
    session: usize,
    field: usize,
    path: &[usize],
    value: &Value,
) {
    record(
        DepKey::Session {
            session,
            field,
            path: path.to_vec(),
        },
        win.draft_revision(Field { session, field }),
        hash_value(value),
    );
}

pub(crate) fn record_window(field: &str, value: &Value) {
    record(
        DepKey::Window {
            field: field.to_string(),
        },
        0,
        hash_value(value),
    );
}

pub(crate) fn record_player_value(player: &str, field: &str, value: &Value) {
    record(
        DepKey::Player {
            player: player.to_string(),
            field: field.to_string(),
        },
        0,
        hash_value(value),
    );
}

fn collecting_dependencies() -> bool {
    BUILD_STACK.with(|stack| !stack.borrow().is_empty())
}

fn collect_build<T>(f: impl FnOnce() -> T) -> (T, BuildFrame) {
    BUILD_STACK.with(|stack| stack.borrow_mut().push(BuildFrame::default()));
    let result = f();
    let mut frame = BUILD_STACK
        .with(|stack| stack.borrow_mut().pop())
        .unwrap_or_default();
    frame.deps.sort_by(|a, b| a.key.cmp(&b.key));
    frame.deps.dedup_by(|a, b| a.key == b.key);
    (result, frame)
}

fn deps_match(deps: &[Dep], current: &Ctx) -> bool {
    for dep in deps {
        let matched = match &dep.key {
            DepKey::Engine { field, path } => {
                // Fast path: if the engine field has not been written since
                // this dependency was recorded, skip rehashing it.
                if crate::host::engine_revision(*field) == dep.revision {
                    true
                } else {
                    crate::host::state_at_hash(*field, path) == dep.hash
                }
            }
            DepKey::Session {
                session,
                field,
                path,
            } => {
                let target = Field {
                    session: *session,
                    field: *field,
                };
                if current.win().draft_revision(target) == dep.revision {
                    true
                } else {
                    current.win().read_hash_at(target, path) == dep.hash
                }
            }
            DepKey::Window { field } => hash_value(&current.window(field)) == dep.hash,
            DepKey::Player { player, field } => {
                hash_value(&crate::media::player_field_for_window(
                    &current.win().id,
                    player,
                    field,
                )) == dep.hash
            }
        };
        if !matched {
            return false;
        }
    }
    true
}

/// Layout flags of a cached component root (`Stack`), guaranteed by the
/// backend generator for components marked `#[component(cached)]`.
#[derive(Clone, Copy, Debug)]
pub struct CachedLayout {
    pub width: Len,
    pub height: Len,
}

fn cached_style(c: &Ctx, layout: CachedLayout) -> StyleRefinement {
    use crate::units::px;
    let mut style = StyleRefinement::default();
    style = c.grow().apply(style);
    if let Len::Fixed(width) = layout.width {
        style = style.w(px(width)).flex_none();
    }
    if let Len::Fixed(height) = layout.height {
        style = style.h(px(height));
    }
    style
}

struct CachedSubtreeView {
    entry: Option<Rc<RefCell<Entry>>>,
}

impl Render for CachedSubtreeView {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let Some(entry_rc) = self.entry.as_ref().map(Rc::clone) else {
            return gpui::div().into_any_element();
        };
        let pending = entry_rc.borrow_mut().pending.take();
        if let Some(el) = pending {
            return el.unwrap_or_else(|| gpui::div().into_any_element());
        }
        // Late fallback: GPUI asked this view to re-render during layout
        // (for example because bounds or opacity changed). Rebuild with
        // journaling suppressed so registrations are not duplicated after the
        // window's `begin`/`end` pass.
        let (ctx, build) = {
            let entry = entry_rc.borrow();
            (entry.ctx.clone(), entry.build)
        };
        SUPPRESS_JOURNAL.with(|depth| *depth.borrow_mut() += 1);
        let built = build(&ctx);
        SUPPRESS_JOURNAL.with(|depth| *depth.borrow_mut() -= 1);
        built.unwrap_or_else(|| gpui::div().into_any_element())
    }
}

#[derive(gpui::IntoElement)]
struct CachedSubtreeHost {
    ctx: Ctx,
    key: Rc<str>,
    layout: CachedLayout,
    entry: Rc<RefCell<Entry>>,
    rebuilt: bool,
}

impl gpui::RenderOnce for CachedSubtreeHost {
    fn render(self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let style = cached_style(&self.ctx, self.layout);
        let view_key = format!("{}#deps-cache", self.key);
        let entry_for_init = Rc::clone(&self.entry);
        let entity = window.use_keyed_state(ElementId::Name(view_key.into()), cx, |_, _| {
            CachedSubtreeView {
                entry: Some(entry_for_init),
            }
        });
        let entry_for_update = Rc::clone(&self.entry);
        entity.update(cx, |view, _| {
            view.entry = Some(entry_for_update);
        });
        if self.rebuilt {
            window.invalidate_cached_view_now(entity.entity_id());
        }
        entity.cached(style)
    }
}

/// Build a dependency-tracked cached component subtree.
///
/// Cache decisions happen synchronously here so per-frame registration side
/// effects run inside the window's `begin`/`end` pass. On cache hits the
/// journaled registrations are replayed and GPUI reuses the cached view's
/// prepaint/paint ranges. On untracked frames (plain `Window::refresh`,
/// native hover/active changes, entity notifications, UI redraws) or when any
/// dependency/signature changes, the subtree rebuilds.
///
/// Control/accessibility listing (`c.listing()`) always builds directly.
/// Nested cached components build inline so their dependencies, journaled
/// registrations, and taint bit merge into the enclosing cached subtree.
pub fn cached_component(
    c: &Ctx,
    name: &'static str,
    layout: CachedLayout,
    build: fn(&Ctx) -> Option<El>,
) -> Option<El> {
    if c.listing() || collecting_dependencies() || is_journal_suppressed() {
        return build(c);
    }

    let key_str: Rc<str> = c.key(name).into();
    let cache_key = (Rc::clone(&c.win().id), Rc::clone(&key_str));

    let duplicate_in_frame =
        USED_THIS_FRAME.with(|used| !used.borrow_mut().insert(cache_key.clone()));
    if duplicate_in_frame {
        return build(c);
    }

    let signature = c.cache_signature();
    let existing =
        CACHE_ENTRIES.with(|entries| entries.borrow().get(&cache_key).and_then(Weak::upgrade));

    if c.win().frame_all_tracked.get()
        && let Some(entry_rc) = &existing
    {
        let hit = {
            let entry = entry_rc.borrow();
            entry.signature == signature && deps_match(&entry.deps, c)
        };
        if hit {
            let journal = entry_rc.borrow().journal.clone();
            replay_journal(&journal);
            return Some(
                CachedSubtreeHost {
                    ctx: c.clone(),
                    key: key_str,
                    layout,
                    entry: Rc::clone(entry_rc),
                    rebuilt: false,
                }
                .into_any_element(),
            );
        }
    }

    // Cache miss: build synchronously inside the window's begin/end window.
    // The token turns off as soon as `build` returns so closures that capture
    // a cloned `Ctx` (event handlers, async tasks, `Drop`, external kits) never
    // trigger the out-of-scope recording debug_assert later.
    let token = Rc::new(std::cell::Cell::new(true));
    let recording_ctx = c.with_recording(Rc::clone(&token));
    let (built, frame) = collect_build(|| build(&recording_ctx));
    token.set(false);

    if frame.tainted {
        CACHE_ENTRIES.with(|entries| {
            entries.borrow_mut().remove(&cache_key);
        });
        return built;
    }

    let entry_rc = if let Some(existing) = existing {
        let mut entry = existing.borrow_mut();
        entry.ctx = c.clone();
        entry.build = build;
        entry.deps = frame.deps;
        entry.journal = frame.journal;
        entry.signature = signature;
        entry.pending = Some(built);
        drop(entry);
        existing
    } else {
        let entry = Rc::new(RefCell::new(Entry {
            ctx: c.clone(),
            build,
            deps: frame.deps,
            journal: frame.journal,
            signature,
            pending: Some(built),
        }));
        CACHE_ENTRIES.with(|entries| {
            entries
                .borrow_mut()
                .insert(cache_key, Rc::downgrade(&entry));
        });
        entry
    };

    Some(
        CachedSubtreeHost {
            ctx: c.clone(),
            key: key_str,
            layout,
            entry: entry_rc,
            rebuilt: true,
        }
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_hashes_differ_for_nested_changes() {
        let a = Value::Record(vec![Value::Int(1), Value::Text("a".into())]);
        let b = Value::Record(vec![Value::Int(1), Value::Text("b".into())]);
        assert_eq!(hash_value(&a), hash_value(&a.clone()));
        assert_ne!(hash_value(&a), hash_value(&b));
        assert_ne!(hash_at_path(&a, &[1]), hash_at_path(&b, &[1]));
        assert_eq!(hash_at_path(&a, &[9]), hash_value(&Value::Unit));
        assert_eq!(
            hash_value(&Value::Float(-0.0)),
            hash_value(&Value::Float(0.0))
        );
    }
}

#[cfg(all(test, feature = "test-support"))]
mod gpui_tests {
    use super::*;
    use crate::ctx::{Field, Win};
    use crate::gpui::{
        AnyWindowHandle, AppContext as _, Context, ParentElement as _, Render, TestAppContext,
        Window, px,
    };
    use std::cell::Cell;
    use std::rc::Rc;

    thread_local! {
        static BUILD_CALLS: Cell<usize> = const { Cell::new(0) };
        static INNER_PAINT_CALLS: Cell<usize> = const { Cell::new(0) };
        static OUTER_PAINT_CALLS: Cell<usize> = const { Cell::new(0) };
        static SHORTCUT_HITS: Cell<usize> = const { Cell::new(0) };
        static TAINTED_BUILD_CALLS: Cell<usize> = const { Cell::new(0) };
        static LOCAL_BUILD_CALLS: Cell<usize> = const { Cell::new(0) };
        static PLAYER_BUILD_CALLS: Cell<usize> = const { Cell::new(0) };
        static OUTER_BUILD_CALLS: Cell<usize> = const { Cell::new(0) };
        static INNER_BUILD_CALLS: Cell<usize> = const { Cell::new(0) };
    }

    fn test_layout() -> CachedLayout {
        CachedLayout {
            width: Len::Fixed(200.0),
            height: Len::Fixed(100.0),
        }
    }

    fn tracked_build(c: &Ctx) -> Option<El> {
        BUILD_CALLS.with(|n| n.set(n.get() + 1));
        let _ = c.engine_at(0, &[0]);
        let _ = c.session_at(0, 0, &[0]);
        let _ = c.window("hovered");
        let _ = c.theme_is_dark();
        let _ = crate::text::tr("greeting");
        let _ = crate::units::scale();
        let inner = gpui::canvas(
            |_, _, _| {},
            |_, _, _, _| INNER_PAINT_CALLS.with(|n| n.set(n.get() + 1)),
        )
        .size_full();
        Some(gpui::div().size_full().child(inner).into_any_element())
    }

    fn shortcut_build(c: &Ctx) -> Option<El> {
        BUILD_CALLS.with(|n| n.set(n.get() + 1));
        let _ = c.engine_at(0, &[0]);
        let press: crate::ctx::Press = Rc::new(|_| {
            SHORTCUT_HITS.with(|n| n.set(n.get() + 1));
        });
        crate::controls::register_shortcut(c, Some("cmd-k"), &press);
        Some(gpui::div().size_full().into_any_element())
    }

    fn tainted_build(c: &Ctx) -> Option<El> {
        TAINTED_BUILD_CALLS.with(|n| n.set(n.get() + 1));
        let _ = c.engine_at(0, &[0]);
        taint();
        Some(gpui::div().size_full().into_any_element())
    }

    struct CacheHarness {
        win: Rc<Win>,
        dark: Rc<Cell<bool>>,
        build: fn(&Ctx) -> Option<El>,
        key: &'static str,
        clear_shortcuts_each_frame: bool,
    }

    impl Render for CacheHarness {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            self.win
                .frame_all_tracked
                .set(window.invalidations_all_tracked());
            begin_frame(&self.win.id);
            if self.clear_shortcuts_each_frame {
                crate::controls::clear_shortcuts();
            }
            let viewport = window.viewport_size();
            self.win.width.set(f32::from(viewport.width));
            self.win.height.set(f32::from(viewport.height));
            let c = Ctx::root(
                crate::theme::of(self.dark.get(), None),
                (None, None),
                Rc::clone(&self.win),
                "main",
                None,
            );
            let cached = cached_component(&c, self.key, test_layout(), self.build)
                .unwrap_or_else(|| gpui::div().into_any_element());
            let outer = gpui::canvas(
                |_, _, _| {},
                |_, _, _, _| OUTER_PAINT_CALLS.with(|n| n.set(n.get() + 1)),
            )
            .size(px(50.0));
            gpui::div().size_full().flex().child(outer).child(cached)
        }
    }

    /// Drive a frame through a tracked notification (matching `Event::State`
    /// and `Event::SessionChanged`).
    fn draw_tracked(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            let root = window.root::<CacheHarness>().flatten().unwrap();
            root.update(cx, |_, cx| cx.notify_tracked());
            window.draw(cx).clear(cx);
        })
        .unwrap();
    }

    /// Drive a frame through a plain untracked refresh (matching native
    /// hover/active styles, `window.refresh()`, or `host::redraw()`).
    fn draw_refresh(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
    }

    /// Drive a frame through a plain entity `notify` (matching `InputState`
    /// or other non-tracked view updates).
    fn draw_untracked_notify(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            let root = window.root::<CacheHarness>().flatten().unwrap();
            root.update(cx, |_, cx| cx.notify());
            window.draw(cx).clear(cx);
        })
        .unwrap();
    }

    fn counts() -> (usize, usize, usize) {
        (
            BUILD_CALLS.with(Cell::get),
            INNER_PAINT_CALLS.with(Cell::get),
            OUTER_PAINT_CALLS.with(Cell::get),
        )
    }

    #[gpui::test]
    fn tracked_frames_reuse_cache_and_untracked_frames_rebuild(cx: &mut TestAppContext) {
        crate::host::install_test_host(vec![Value::Record(vec![Value::Int(1)])]);
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");
        let win = Win::new(
            0,
            1,
            Rc::from("cache-test"),
            vec![Some(vec![Value::Record(vec![Value::Int(1)])])],
            (800.0, 600.0),
            None,
        );
        let dark = Rc::new(Cell::new(false));
        BUILD_CALLS.with(|n| n.set(0));
        INNER_PAINT_CALLS.with(|n| n.set(0));
        OUTER_PAINT_CALLS.with(|n| n.set(0));
        let window = cx.add_window({
            let win = Rc::clone(&win);
            let dark = Rc::clone(&dark);
            move |_, _| CacheHarness {
                win,
                dark,
                build: tracked_build,
                key: "test_panel",
                clear_shortcuts_each_frame: false,
            }
        });
        let handle = AnyWindowHandle::from(window);

        macro_rules! check_frame {
            ($expected_build:expr, $expected_inner:expr, $prev_outer:expr, $what:literal) => {{
                let (build, inner_paint, outer_paint) = counts();
                assert_eq!(
                    build, $expected_build,
                    "{}: cached subtree built the wrong number of times",
                    $what
                );
                assert_eq!(
                    inner_paint, $expected_inner,
                    "{}: cached content painted the wrong number of times",
                    $what
                );
                assert!(
                    outer_paint > $prev_outer,
                    "{}: root content did not repaint",
                    $what
                );
                outer_paint
            }};
        }

        let base = counts();
        assert!(base.0 >= 1, "initial mount should build the cached subtree");
        assert_eq!(
            base.1, base.0,
            "each build should paint its inner canvas once"
        );
        let mut expected_build = base.0;
        let mut expected_inner = base.1;
        let mut outer = base.2;

        // Tracked-only frame with unchanged dependencies -> HIT.
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "tracked unchanged 1");
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "tracked unchanged 2");

        // Engine dependency change on tracked frame -> MISS (rebuild once).
        crate::host::test_set_engine(0, Value::Record(vec![Value::Int(2)]));
        expected_build += 1;
        expected_inner += 1;
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "engine change");
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "engine settled");

        // Session draft change on tracked frame -> MISS.
        win.set(
            Field {
                session: 0,
                field: 0,
            },
            Value::Record(vec![Value::Int(3)]),
        );
        expected_build += 1;
        expected_inner += 1;
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "session change");
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "session settled");

        // Plain refresh (native hover/active/drag, thread-local UI redraw) -> MISS.
        expected_build += 1;
        expected_inner += 1;
        draw_refresh(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "untracked refresh");

        // Plain entity notify (e.g. InputState) -> MISS.
        expected_build += 1;
        expected_inner += 1;
        draw_untracked_notify(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "untracked notify");

        // Theme change on tracked frame -> MISS.
        dark.set(true);
        expected_build += 1;
        expected_inner += 1;
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "theme change");

        // Language change on tracked frame -> MISS.
        assert!(crate::text::set_language("ja"));
        expected_build += 1;
        expected_inner += 1;
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "language change");

        // Unit scale change on tracked frame -> MISS (2.0), then returning to
        // default scale (1.0) -> MISS once, then settled -> HIT.
        expected_build += 1;
        expected_inner += 1;
        crate::units::scaled(2.0, || draw_tracked(handle, cx));
        outer = check_frame!(expected_build, expected_inner, outer, "scale change");

        expected_build += 1;
        expected_inner += 1;
        draw_tracked(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "scale restored");

        // Settled tracked frame -> HIT again.
        draw_tracked(handle, cx);
        let _ = check_frame!(expected_build, expected_inner, outer, "settled tracked");
    }

    #[gpui::test]
    fn cached_hit_replays_registered_shortcuts(cx: &mut TestAppContext) {
        crate::host::install_test_host(vec![Value::Record(vec![Value::Int(1)])]);
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");
        BUILD_CALLS.with(|n| n.set(0));
        SHORTCUT_HITS.with(|n| n.set(0));
        let win = Win::new(
            0,
            2,
            Rc::from("shortcut-cache-test"),
            vec![Some(vec![Value::Record(vec![Value::Int(1)])])],
            (800.0, 600.0),
            None,
        );
        let handle = AnyWindowHandle::from(cx.add_window({
            let win = Rc::clone(&win);
            move |_, _| CacheHarness {
                win,
                dark: Rc::new(Cell::new(false)),
                build: shortcut_build,
                key: "shortcut_panel",
                clear_shortcuts_each_frame: true,
            }
        }));
        let base_builds = BUILD_CALLS.with(Cell::get);
        assert!(base_builds >= 1);

        // Next frame is tracked and unchanged: cache HIT must NOT rebuild,
        // yet the shortcut cleared at frame start must still be registered.
        draw_tracked(handle, cx);
        assert_eq!(BUILD_CALLS.with(Cell::get), base_builds);
        cx.update(|cx| {
            assert!(
                crate::controls::run_shortcut("cmd-k", cx),
                "replayed shortcut should remain active on a cache hit"
            );
        });
        assert_eq!(SHORTCUT_HITS.with(Cell::get), 1);
    }

    #[gpui::test]
    fn tainted_subtree_bypasses_cache(cx: &mut TestAppContext) {
        crate::host::install_test_host(vec![Value::Record(vec![Value::Int(1)])]);
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");
        TAINTED_BUILD_CALLS.with(|n| n.set(0));
        let win = Win::new(
            0,
            3,
            Rc::from("tainted-cache-test"),
            vec![Some(vec![Value::Record(vec![Value::Int(1)])])],
            (800.0, 600.0),
            None,
        );
        let handle = AnyWindowHandle::from(cx.add_window({
            let win = Rc::clone(&win);
            move |_, _| CacheHarness {
                win,
                dark: Rc::new(Cell::new(false)),
                build: tainted_build,
                key: "tainted_panel",
                clear_shortcuts_each_frame: false,
            }
        }));
        let base = TAINTED_BUILD_CALLS.with(Cell::get);
        assert!(base >= 1);
        draw_tracked(handle, cx);
        assert_eq!(
            TAINTED_BUILD_CALLS.with(Cell::get),
            base + 1,
            "tainted subtree must rebuild even on a tracked unchanged frame"
        );
    }

    #[test]
    fn listing_bypasses_cache_and_builds_each_time() {
        crate::host::install_test_host(vec![Value::Record(vec![Value::Int(1)])]);
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");
        let win = Win::new(
            0,
            1,
            Rc::from("listing-test"),
            vec![Some(vec![Value::Record(vec![Value::Int(1)])])],
            (800.0, 600.0),
            None,
        );
        let controls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let c = Ctx::root(
            crate::theme::of(false, None),
            (None, None),
            win,
            "main",
            Some(controls),
        );
        assert!(c.listing());
        BUILD_CALLS.with(|n| n.set(0));
        let first = cached_component(&c, "listing_panel", test_layout(), tracked_build);
        assert!(first.is_some());
        assert_eq!(BUILD_CALLS.with(Cell::get), 1);
        let second = cached_component(&c, "listing_panel", test_layout(), tracked_build);
        assert!(second.is_some());
        assert_eq!(BUILD_CALLS.with(Cell::get), 2);
    }

    fn local_build(c: &Ctx) -> Option<El> {
        LOCAL_BUILD_CALLS.with(|n| n.set(n.get() + 1));
        let _ = c.local("cache_param");
        Some(gpui::div().size_full().into_any_element())
    }

    fn player_build(c: &Ctx) -> Option<El> {
        PLAYER_BUILD_CALLS.with(|n| n.set(n.get() + 1));
        let _ = c.player("preview", "position_ms");
        Some(gpui::div().size_full().into_any_element())
    }

    fn nested_inner_build(c: &Ctx) -> Option<El> {
        INNER_BUILD_CALLS.with(|n| n.set(n.get() + 1));
        let _ = c.engine_at(0, &[0]);
        Some(gpui::div().size_full().into_any_element())
    }

    fn nested_outer_build(c: &Ctx) -> Option<El> {
        OUTER_BUILD_CALLS.with(|n| n.set(n.get() + 1));
        cached_component(c, "inner_panel", test_layout(), nested_inner_build)
            .or_else(|| Some(gpui::div().into_any_element()))
    }

    struct LocalCacheHarness {
        win: Rc<Win>,
        param: Rc<Cell<i64>>,
    }

    impl Render for LocalCacheHarness {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            self.win
                .frame_all_tracked
                .set(window.invalidations_all_tracked());
            begin_frame(&self.win.id);
            let c = Ctx::root(
                crate::theme::of(false, None),
                (None, None),
                Rc::clone(&self.win),
                "main",
                None,
            )
            .with_local("cache_param", Value::Int(self.param.get()));
            let cached = cached_component(&c, "local_panel", test_layout(), local_build)
                .unwrap_or_else(|| gpui::div().into_any_element());
            gpui::div().size_full().child(cached)
        }
    }

    struct PlayerCacheHarness {
        win: Rc<Win>,
    }

    impl Render for PlayerCacheHarness {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            self.win
                .frame_all_tracked
                .set(window.invalidations_all_tracked());
            begin_frame(&self.win.id);
            let c = Ctx::root(
                crate::theme::of(false, None),
                (None, None),
                Rc::clone(&self.win),
                "main",
                None,
            );
            let cached = cached_component(&c, "player_panel", test_layout(), player_build)
                .unwrap_or_else(|| gpui::div().into_any_element());
            gpui::div().size_full().child(cached)
        }
    }

    struct NestedCacheHarness {
        win: Rc<Win>,
    }

    impl Render for NestedCacheHarness {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            self.win
                .frame_all_tracked
                .set(window.invalidations_all_tracked());
            begin_frame(&self.win.id);
            let c = Ctx::root(
                crate::theme::of(false, None),
                (None, None),
                Rc::clone(&self.win),
                "main",
                None,
            );
            let cached = cached_component(&c, "outer_panel", test_layout(), nested_outer_build)
                .unwrap_or_else(|| gpui::div().into_any_element());
            gpui::div().size_full().child(cached)
        }
    }

    fn draw_tracked_view<V: Render + 'static>(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            let root = window.root::<V>().flatten().unwrap();
            root.update(cx, |_, cx| cx.notify_tracked());
            window.draw(cx).clear(cx);
        })
        .unwrap();
    }

    #[gpui::test]
    fn cached_component_tracks_local_and_player_dependencies(cx: &mut TestAppContext) {
        crate::host::install_test_host(vec![Value::Record(vec![Value::Int(1)])]);
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");

        LOCAL_BUILD_CALLS.with(|n| n.set(0));
        let param = Rc::new(Cell::new(1i64));
        let local_win = Win::new(
            0,
            1,
            Rc::from("local-cache-test"),
            vec![Some(vec![Value::Record(vec![Value::Int(1)])])],
            (800.0, 600.0),
            None,
        );
        let local_handle = AnyWindowHandle::from(cx.add_window({
            let win = Rc::clone(&local_win);
            let param = Rc::clone(&param);
            move |_, _| LocalCacheHarness { win, param }
        }));
        let local_base = LOCAL_BUILD_CALLS.with(Cell::get);
        assert!(local_base >= 1);
        draw_tracked_view::<LocalCacheHarness>(local_handle, cx);
        assert_eq!(LOCAL_BUILD_CALLS.with(Cell::get), local_base);
        param.set(2);
        draw_tracked_view::<LocalCacheHarness>(local_handle, cx);
        assert_eq!(LOCAL_BUILD_CALLS.with(Cell::get), local_base + 1);
        draw_tracked_view::<LocalCacheHarness>(local_handle, cx);
        assert_eq!(LOCAL_BUILD_CALLS.with(Cell::get), local_base + 1);

        crate::media::set_test_player_field("preview", "position_ms", Value::Int(100));
        PLAYER_BUILD_CALLS.with(|n| n.set(0));
        let player_win = Win::new(
            0,
            2,
            Rc::from("player-cache-test"),
            vec![Some(vec![Value::Record(vec![Value::Int(1)])])],
            (800.0, 600.0),
            None,
        );
        let player_handle = AnyWindowHandle::from(cx.add_window({
            let win = Rc::clone(&player_win);
            move |_, _| PlayerCacheHarness { win }
        }));
        let player_base = PLAYER_BUILD_CALLS.with(Cell::get);
        assert!(player_base >= 1);
        draw_tracked_view::<PlayerCacheHarness>(player_handle, cx);
        assert_eq!(PLAYER_BUILD_CALLS.with(Cell::get), player_base);
        crate::media::set_test_player_field("preview", "position_ms", Value::Int(200));
        draw_tracked_view::<PlayerCacheHarness>(player_handle, cx);
        assert_eq!(PLAYER_BUILD_CALLS.with(Cell::get), player_base + 1);
        draw_tracked_view::<PlayerCacheHarness>(player_handle, cx);
        assert_eq!(PLAYER_BUILD_CALLS.with(Cell::get), player_base + 1);
    }

    #[gpui::test]
    fn escaped_ctx_reads_after_build_do_not_assert(cx: &mut TestAppContext) {
        crate::host::install_test_host(vec![Value::Record(vec![Value::Int(1)])]);
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");
        thread_local! {
            static ESCAPED_CTX: RefCell<Option<Ctx>> = const { RefCell::new(None) };
        }
        fn capture_build(c: &Ctx) -> Option<El> {
            ESCAPED_CTX.with(|slot| *slot.borrow_mut() = Some(c.clone()));
            let _ = c.engine_at(0, &[0]);
            Some(gpui::div().size_full().into_any_element())
        }
        let win = Win::new(
            0,
            4,
            Rc::from("escaped-ctx-test"),
            vec![Some(vec![Value::Record(vec![Value::Int(1)])])],
            (800.0, 600.0),
            None,
        );
        let _handle = AnyWindowHandle::from(cx.add_window({
            let win = Rc::clone(&win);
            move |_, _| CacheHarness {
                win,
                dark: Rc::new(Cell::new(false)),
                build: capture_build,
                key: "escaped_panel",
                clear_shortcuts_each_frame: false,
            }
        }));
        let escaped = ESCAPED_CTX
            .with(|slot| slot.borrow_mut().take())
            .expect("build should capture a cloned Ctx");
        // Reading after the synchronous build returned must not trigger the
        // out-of-scope recording debug_assert.
        let _ = escaped.engine_at(0, &[0]);
        let _ = escaped.session_at(0, 0, &[0]);
        let _ = escaped.window("hovered");
    }

    #[gpui::test]
    fn nested_cached_components_record_dependencies_in_the_parent(cx: &mut TestAppContext) {
        crate::host::install_test_host(vec![Value::Record(vec![Value::Int(1)])]);
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");
        OUTER_BUILD_CALLS.with(|n| n.set(0));
        INNER_BUILD_CALLS.with(|n| n.set(0));
        let win = Win::new(
            0,
            3,
            Rc::from("nested-cache-test"),
            vec![Some(vec![Value::Record(vec![Value::Int(1)])])],
            (800.0, 600.0),
            None,
        );
        let handle = AnyWindowHandle::from(cx.add_window({
            let win = Rc::clone(&win);
            move |_, _| NestedCacheHarness { win }
        }));
        let outer_base = OUTER_BUILD_CALLS.with(Cell::get);
        let inner_base = INNER_BUILD_CALLS.with(Cell::get);
        assert!(outer_base >= 1 && inner_base >= 1);
        draw_tracked_view::<NestedCacheHarness>(handle, cx);
        assert_eq!(OUTER_BUILD_CALLS.with(Cell::get), outer_base);
        assert_eq!(INNER_BUILD_CALLS.with(Cell::get), inner_base);

        crate::host::test_set_engine(0, Value::Record(vec![Value::Int(2)]));
        draw_tracked_view::<NestedCacheHarness>(handle, cx);
        assert_eq!(OUTER_BUILD_CALLS.with(Cell::get), outer_base + 1);
        assert_eq!(INNER_BUILD_CALLS.with(Cell::get), inner_base + 1);
        draw_tracked_view::<NestedCacheHarness>(handle, cx);
        assert_eq!(OUTER_BUILD_CALLS.with(Cell::get), outer_base + 1);
        assert_eq!(INNER_BUILD_CALLS.with(Cell::get), inner_base + 1);
    }
}
