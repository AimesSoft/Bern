//! Dependency-tracked prepaint/paint cache for static generated UI subtrees.
//!
//! A cached component builds its element tree only when a state value it read
//! during its last render changes, when its structural context/theme changes,
//! or when GPUI itself invalidates its cached bounds. On cache hits GPUI
//! replays the previous prepaint and paint ranges, even while the window is
//! being refreshed for an unrelated canvas/engine update.

use crate::ctx::Ctx;
use crate::gpui::{self, ElementId, IntoElement, Render, StyleRefinement, Styled as _, Window};
use crate::protocol::Value;
use crate::{El, Len};
use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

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
    hash: u64,
}

thread_local! {
    /// Dependency list of the cached-subtree build currently running. Nested
    /// `cached_component` calls run inline and record into the same list, so
    /// child state changes invalidate the enclosing cached subtree.
    static DEP_STACK: RefCell<Vec<Vec<Dep>>> = const { RefCell::new(Vec::new()) };
    /// Changes to transient interaction state that is read outside
    /// engine/session state (hover/pressed scale state, tooltip visibility and
    /// bounds). Cached subtrees include this in their structural signature so
    /// those interactions still repaint.
    static INTERACTION_REVISION: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn bump_interaction_revision() {
    INTERACTION_REVISION.with(|rev| rev.set(rev.get().wrapping_add(1)));
}

pub(crate) fn interaction_revision() -> u64 {
    INTERACTION_REVISION.with(Cell::get)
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

fn record(key: DepKey, hash: u64) {
    DEP_STACK.with(|stack| {
        let mut stack = stack.borrow_mut();
        if let Some(deps) = stack.last_mut() {
            deps.push(Dep { key, hash });
        }
    });
}

pub(crate) fn record_engine_value(field: usize, path: &[usize], value: &Value) {
    record(
        DepKey::Engine {
            field,
            path: path.to_vec(),
        },
        hash_value(value),
    );
}

pub(crate) fn record_session_value(session: usize, field: usize, path: &[usize], value: &Value) {
    record(
        DepKey::Session {
            session,
            field,
            path: path.to_vec(),
        },
        hash_value(value),
    );
}

pub(crate) fn record_window(field: &str, value: &Value) {
    record(
        DepKey::Window {
            field: field.to_string(),
        },
        hash_value(value),
    );
}

pub(crate) fn record_player_value(player: &str, field: &str, value: &Value) {
    record(
        DepKey::Player {
            player: player.to_string(),
            field: field.to_string(),
        },
        hash_value(value),
    );
}

fn collecting_dependencies() -> bool {
    DEP_STACK.with(|stack| !stack.borrow().is_empty())
}

pub(crate) fn collect_deps<T>(f: impl FnOnce() -> T) -> (T, Vec<Dep>) {
    DEP_STACK.with(|stack| stack.borrow_mut().push(Vec::new()));
    let result = f();
    let mut deps = DEP_STACK
        .with(|stack| stack.borrow_mut().pop())
        .unwrap_or_default();
    deps.sort_by(|a, b| a.key.cmp(&b.key));
    deps.dedup_by(|a, b| a.key == b.key);
    (result, deps)
}

fn deps_match(deps: &[Dep], current: &Ctx) -> bool {
    for dep in deps {
        let hash =
            match &dep.key {
                DepKey::Engine { field, path } => crate::host::state_at_hash(*field, path),
                DepKey::Session {
                    session,
                    field,
                    path,
                } => current.win().read_hash_at(
                    crate::ctx::Field {
                        session: *session,
                        field: *field,
                    },
                    path,
                ),
                DepKey::Window { field } => hash_value(&current.window(field)),
                DepKey::Player { player, field } => hash_value(
                    &crate::media::player_field_for_window(&current.win().id, player, field),
                ),
            };
        if hash != dep.hash {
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

#[derive(Default)]
struct CachedSubtreeView {
    ctx: Option<Ctx>,
    build: Option<fn(&Ctx) -> Option<El>>,
    deps: Vec<Dep>,
    rendered: bool,
    signature: u64,
}

impl Render for CachedSubtreeView {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let Some(ctx) = self.ctx.clone() else {
            return gpui::div().into_any_element();
        };
        let Some(build) = self.build else {
            return gpui::div().into_any_element();
        };
        let recording_ctx = ctx.with_recording();
        let (result, deps) = collect_deps(|| build(&recording_ctx));
        self.deps = deps;
        self.rendered = true;
        result.unwrap_or_else(|| gpui::div().into_any_element())
    }
}

#[derive(gpui::IntoElement)]
struct CachedSubtreeHost {
    ctx: Ctx,
    name: &'static str,
    layout: CachedLayout,
    build: fn(&Ctx) -> Option<El>,
}

impl gpui::RenderOnce for CachedSubtreeHost {
    fn render(self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let style = cached_style(&self.ctx, self.layout);
        let key = format!("{}#deps-cache", self.ctx.key(self.name));
        let entity = window.use_keyed_state(ElementId::Name(key.into()), cx, |_, _| {
            CachedSubtreeView::default()
        });
        let ctx = self.ctx;
        let build = self.build;
        let changed = entity.update(cx, |view, _cx| {
            let signature = ctx.cache_signature();
            let changed =
                !view.rendered || view.signature != signature || !deps_match(&view.deps, &ctx);
            if changed {
                view.ctx = Some(ctx.clone());
                view.build = Some(build);
                view.signature = signature;
            }
            changed
        });
        if changed {
            // Invalidate in this frame so updates show immediately rather
            // than one frame late. The entity renders below through its
            // cached-persistent ViewElement.
            window.invalidate_cached_view_now(entity.entity_id());
        }
        entity.cached_persistent(style)
    }
}

/// Build a dependency-tracked cached component subtree.
///
/// On cached frames the component body is not run; GPUI reuses its prepaint
/// and paint ranges. Control/accessibility listing (`c.listing()`) always
/// builds directly so external controls remain visible. Nested cached
/// components build inline so their state reads are tracked by the enclosing
/// cache instead of becoming an isolated, unpropagated dependency set.
pub fn cached_component(
    c: &Ctx,
    name: &'static str,
    layout: CachedLayout,
    build: fn(&Ctx) -> Option<El>,
) -> Option<El> {
    if c.listing() || collecting_dependencies() {
        return build(c);
    }
    Some(
        CachedSubtreeHost {
            ctx: c.clone(),
            name,
            layout,
            build,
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
        Window, point, px, size,
    };
    use std::rc::Rc;

    thread_local! {
        static BUILD_CALLS: Cell<usize> = const { Cell::new(0) };
        static INNER_PAINT_CALLS: Cell<usize> = const { Cell::new(0) };
        static OUTER_PAINT_CALLS: Cell<usize> = const { Cell::new(0) };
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

    struct CacheHarness {
        win: Rc<Win>,
        dark: Rc<Cell<bool>>,
    }

    impl Render for CacheHarness {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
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
            let cached = cached_component(
                &c,
                "test_panel",
                CachedLayout {
                    width: Len::Fixed(200.0),
                    height: Len::Fixed(100.0),
                },
                tracked_build,
            )
            .unwrap_or_else(|| gpui::div().into_any_element());
            let outer = gpui::canvas(
                |_, _, _| {},
                |_, _, _, _| OUTER_PAINT_CALLS.with(|n| n.set(n.get() + 1)),
            )
            .size(px(50.0));
            gpui::div().size_full().flex().child(outer).child(cached)
        }
    }

    fn draw(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            window.refresh();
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
    fn cached_component_tracks_dependencies_and_reuses_paint(cx: &mut TestAppContext) {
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
            move |_, _| CacheHarness { win, dark }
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

        // `add_window` draws its mount frame. Subsequent frames with
        // unchanged state must reuse both prepaint and paint of the cache.
        let base = counts();
        assert!(base.0 >= 1, "initial mount should build the cached subtree");
        assert_eq!(
            base.1, base.0,
            "each build should paint its inner canvas once"
        );
        let mut expected_build = base.0;
        let mut expected_inner = base.1;
        let mut outer = base.2;

        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "unchanged refresh 1");
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "unchanged refresh 2");

        // Engine dependency change -> rebuild in the same frame.
        crate::host::test_set_engine(0, Value::Record(vec![Value::Int(2)]));
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "engine change");
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "engine unchanged");

        // Session/draft dependency change.
        win.set(
            Field {
                session: 0,
                field: 0,
            },
            Value::Record(vec![Value::Int(3)]),
        );
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "session change");
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "session unchanged");

        // Window dependency change on a field outside the structural key.
        win.pointer_inside.set(true);
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "window change");
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "window unchanged");

        // Theme change.
        dark.set(true);
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "theme change");

        // Language revision change.
        assert!(crate::text::set_language("ja"));
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "language change");

        // Unit scale change (as inside a ScaleBox).
        crate::units::scaled(2.0, || draw(handle, cx));
        expected_build += 1;
        expected_inner += 1;
        outer = check_frame!(expected_build, expected_inner, outer, "scale change");

        // Hover and press interaction revision changes (real `track` path).
        cx.update_window(handle, |_, window, _| {
            crate::controls::test_track("cache-key", Some(true), None, window);
        })
        .unwrap();
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "hover revision");
        cx.update_window(handle, |_, window, _| {
            crate::controls::test_track("cache-key", None, Some(true), window);
        })
        .unwrap();
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(expected_build, expected_inner, outer, "press revision");

        // Tooltip hover, bounds and mouse-down revision changes.
        cx.update(|cx| crate::extra::tooltip_handle_hover("cache-tip", true, false, 0.0, cx));
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(
            expected_build,
            expected_inner,
            outer,
            "tooltip hover revision"
        );
        crate::extra::tooltip_record_bounds(
            "cache-tip".into(),
            gpui::Bounds::new(point(px(0.0), px(0.0)), size(px(10.0), px(10.0))),
        );
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(
            expected_build,
            expected_inner,
            outer,
            "tooltip bounds revision"
        );
        crate::extra::tooltip_handle_mouse_down("cache-tip");
        expected_build += 1;
        expected_inner += 1;
        draw(handle, cx);
        outer = check_frame!(
            expected_build,
            expected_inner,
            outer,
            "tooltip mouse-down revision"
        );

        // After all interactions settle, unchanged refresh reuses cache again.
        draw(handle, cx);
        let _ = check_frame!(expected_build, expected_inner, outer, "settled unchanged");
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
        let layout = CachedLayout {
            width: Len::Fixed(200.0),
            height: Len::Fixed(100.0),
        };
        let first = cached_component(&c, "listing_panel", layout, tracked_build);
        assert!(first.is_some());
        assert_eq!(BUILD_CALLS.with(Cell::get), 1);
        let second = cached_component(&c, "listing_panel", layout, tracked_build);
        assert!(second.is_some());
        assert_eq!(BUILD_CALLS.with(Cell::get), 2);
    }

    thread_local! {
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
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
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
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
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
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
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
        assert!(
            local_base >= 1,
            "initial mount should build the local cache"
        );
        draw(local_handle, cx);
        assert_eq!(
            LOCAL_BUILD_CALLS.with(Cell::get),
            local_base,
            "unchanged local should reuse the cache"
        );
        param.set(2);
        draw(local_handle, cx);
        assert_eq!(
            LOCAL_BUILD_CALLS.with(Cell::get),
            local_base + 1,
            "changed local parameter should rebuild the cache"
        );
        draw(local_handle, cx);
        assert_eq!(
            LOCAL_BUILD_CALLS.with(Cell::get),
            local_base + 1,
            "settled local parameter should reuse the cache"
        );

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
        assert!(
            player_base >= 1,
            "initial mount should build the player cache"
        );
        draw(player_handle, cx);
        assert_eq!(
            PLAYER_BUILD_CALLS.with(Cell::get),
            player_base,
            "unchanged player should reuse the cache"
        );
        crate::media::set_test_player_field("preview", "position_ms", Value::Int(200));
        draw(player_handle, cx);
        assert_eq!(
            PLAYER_BUILD_CALLS.with(Cell::get),
            player_base + 1,
            "changed player field should rebuild the cache"
        );
        draw(player_handle, cx);
        assert_eq!(
            PLAYER_BUILD_CALLS.with(Cell::get),
            player_base + 1,
            "settled player field should reuse the cache"
        );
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
        draw(handle, cx);
        assert_eq!(OUTER_BUILD_CALLS.with(Cell::get), outer_base);
        assert_eq!(INNER_BUILD_CALLS.with(Cell::get), inner_base);

        crate::host::test_set_engine(0, Value::Record(vec![Value::Int(2)]));
        draw(handle, cx);
        assert_eq!(OUTER_BUILD_CALLS.with(Cell::get), outer_base + 1);
        assert_eq!(INNER_BUILD_CALLS.with(Cell::get), inner_base + 1);
        draw(handle, cx);
        assert_eq!(OUTER_BUILD_CALLS.with(Cell::get), outer_base + 1);
        assert_eq!(INNER_BUILD_CALLS.with(Cell::get), inner_base + 1);
    }
}
