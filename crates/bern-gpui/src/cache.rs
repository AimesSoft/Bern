//! Dependency-tracked prepaint/paint cache for static generated UI subtrees.
//!
//! A cached component builds its element tree only when a state value it read
//! during its last render changes, when its structural context/theme changes,
//! or when GPUI itself invalidates its cached bounds. On cache hits GPUI
//! replays the previous prepaint and paint ranges, even while the window is
//! being refreshed for an unrelated canvas/engine update.

use crate::ctx::Ctx;
use crate::gpui::{
    self, ElementId, IntoElement, Render, StyleRefinement, Styled as _, Window,
};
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
}

#[derive(Clone)]
pub(crate) struct Dep {
    key: DepKey,
    hash: u64,
}

thread_local! {
    /// One dependency list per active cached-subtree render; nested cached
    /// subtrees (when present) work on their own list.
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
        let hash = match &dep.key {
            DepKey::Engine { field, path } => crate::host::state_at_hash(*field, path),
            DepKey::Session {
                session,
                field,
                path,
            } => current
                .win()
                .read_hash_at(crate::ctx::Field { session: *session, field: *field }, path),
            DepKey::Window { field } => hash_value(&current.window(field)),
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
        let entity = window.use_keyed_state(
            ElementId::Name(key.into()),
            cx,
            |_, _| CachedSubtreeView::default(),
        );
        let ctx = self.ctx;
        let build = self.build;
        entity.update(cx, |view, cx| {
            let signature = ctx.cache_signature();
            let changed =
                !view.rendered || view.signature != signature || !deps_match(&view.deps, &ctx);
            view.ctx = Some(ctx.clone());
            view.build = Some(build);
            view.signature = signature;
            if changed && view.rendered {
                cx.notify();
            }
        });
        entity.cached_persistent(style)
    }
}

/// Build a dependency-tracked cached component subtree.
///
/// On cached frames the component body is not run; GPUI reuses its prepaint
/// and paint ranges. Control/accessibility listing (`c.listing()`) always
/// builds directly so external controls remain visible.
pub fn cached_component(
    c: &Ctx,
    name: &'static str,
    layout: CachedLayout,
    build: fn(&Ctx) -> Option<El>,
) -> Option<El> {
    if c.listing() {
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
