//! What generated content reads while it builds: engine state, the drafts
//! of its window, local variables, the window's size, and where its
//! controls are declared; and the actions and draft writes it runs.

use crate::host::{host, status, take};
use crate::layout::Grow;
use crate::protocol::{Type, Value, Writer, encode};
use crate::session::Control;
use crate::theme::Theme;
use gpui::Rgba;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// A draft field of the window's sessions: the session's index in the
/// application's catalog and the field's in the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub session: usize,
    pub field: usize,
}

/// An action a control runs, given the context it runs in.
pub type Act = Rc<dyn Fn(&Ctx)>;

/// An action from a closure.
pub fn act(run: impl Fn(&Ctx) + 'static) -> Act {
    Rc::new(run)
}

/// What a control does when pressed, with the application at hand.
pub type Press = Rc<dyn Fn(&mut gpui::App)>;

/// Content built in a context, each time it shows.
pub type Content<'a> = &'a dyn Fn(&Ctx) -> Vec<crate::El>;

/// How a controlled value reports a change.
pub type Commit = Rc<dyn Fn(&Ctx, Value)>;

/// What a control shows and changes: a draft field, after which its action
/// runs; or a value the engine controls, which a change commits by running
/// the action's command with the new value.
#[derive(Clone)]
pub enum Model {
    Field(Field, Option<Act>),
    Controlled(Value, Commit),
}

impl Model {
    pub fn value(&self, c: &Ctx) -> Value {
        match self {
            Model::Field(field, _) => c.read(*field),
            Model::Controlled(value, _) => value.clone(),
        }
    }

    pub fn set(&self, c: &Ctx, value: Value) {
        match self {
            Model::Field(field, then) => {
                if c.write(*field, value)
                    && let Some(then) = then
                {
                    then(c);
                }
            }
            Model::Controlled(_, commit) => commit(c, value),
        }
    }
}

pub(crate) type WindowBoundsPair = ((i32, i32), (i32, i32));

/// A window instance as content sees it: its drafts and its size.
pub struct Win {
    pub(crate) kind: usize,
    pub(crate) generation: u64,
    /// `main#1`.
    pub id: Rc<str>,
    /// Multi-instance key, or empty for single-instance windows.
    pub key: Rc<str>,
    /// Draft values by session index; none for sessions the window does
    /// not host.
    drafts: RefCell<Vec<Option<Vec<Value>>>>,
    /// Per-field write revisions mirroring `drafts`, used by the cache to skip
    /// rehashing fields that have not been written since the last check.
    draft_revisions: RefCell<Vec<Option<Vec<u64>>>>,
    /// Whether every invalidation drained into the frame currently being
    /// rendered came from a tracked source (engine/session updates) without a
    /// full `Window::refresh`.
    pub(crate) frame_all_tracked: Cell<bool>,
    /// The content's size in points, as the window last drew.
    pub width: Cell<f32>,
    pub height: Cell<f32>,
    /// Content runs under a transparent title bar this tall, as the window
    /// last drew.
    pub title_bar: Cell<f32>,
    /// The frame's shadow around the content (Linux): where the content
    /// starts in the window.
    pub inset: Cell<f32>,
    /// The room the title bar's own buttons take at the leading and the
    /// trailing end, which a toolbar under the title bar leaves free.
    pub caption: Cell<(f32, f32)>,
    /// A toolbar stands in the title bar's row: as the window last drew,
    /// which sizes the title bar, and in the frame being built.
    pub(crate) bar_toolbar: Cell<bool>,
    pub bar_toolbar_built: Cell<bool>,
    /// A desktop horizontal menu bar occupies the unified title bar's row,
    /// so window content starts strictly below it instead of extending under it.
    pub inline_menu: Cell<bool>,
    /// macOS's window buttons where AppKit put them, before they were
    /// moved, and where they were put last.
    #[cfg(target_os = "macos")]
    pub(crate) lights: Cell<Option<crate::native::Lights>>,
    #[cfg(target_os = "macos")]
    pub(crate) lights_at: Cell<Option<(f32, f32)>>,
    /// Seconds without input after which the window is idle.
    pub(crate) idle_after: Option<f64>,
    pub(crate) last_input: Cell<std::time::Instant>,
    pub(crate) pointer_inside: Cell<bool>,
    pub(crate) has_idle_areas: Cell<bool>,
    pub(crate) hovered_idle_area: Cell<Option<f64>>,
    pub(crate) fullscreen: Cell<bool>,
    /// `idle_enabled` is false: the window does not go idle.
    pub(crate) paused: Cell<bool>,
    /// `immersive` holds.
    pub immersive: Cell<bool>,
    /// `keep_screen_on` holds.
    pub(crate) keep_screen_on: Cell<bool>,
    /// Whether display idle sleep inhibition is currently active for this window.
    pub(crate) applied_keep_screen_on: Cell<bool>,
    /// `hide_on_deactivate` holds.
    pub(crate) hide_on_deactivate: Cell<bool>,
    /// Last `hide_on_deactivate` value applied to the native window.
    pub(crate) applied_hides_on_deactivate: Cell<Option<bool>>,
    /// Whether this window is currently hidden because the application deactivated.
    pub(crate) hidden_by_deactivate: Cell<bool>,
    /// `snap_to_edges` holds.
    pub(crate) snap_to_edges: Cell<bool>,
    /// Generation counter for debounced edge-snap settling tasks.
    pub(crate) snap_generation: Cell<u64>,
    /// Last snapped origin applied by this window (suppresses async echo loops).
    pub(crate) snap_last_target: Cell<Option<(i32, i32)>>,
    /// Expiration timestamp of the async echo suppression window.
    pub(crate) snap_suppress_until: Cell<Option<std::time::Instant>>,
    /// Last observed `(origin, size)` pair so edge snapping only runs on pure moves.
    pub(crate) last_window_bounds: Cell<Option<WindowBoundsPair>>,
    /// Pending close confirmation dialog, if the window asked before closing.
    pub(crate) pending_close: RefCell<Option<crate::windows::PendingClose>>,
    pub(crate) close_decision_key: Cell<Option<&'static str>>,
    /// Dedicated focus handle used to isolate keyboard/IME focus while close
    /// confirmation is active (and while filtering held repeats of its decision key).
    pub(crate) close_focus: RefCell<Option<gpui::FocusHandle>>,
    pub(crate) close_focus_active: Cell<bool>,
    pub(crate) close_previous_focus: RefCell<Option<gpui::FocusHandle>>,
    /// The close protocol approved closing this window without asking again.
    pub(crate) allow_close: Cell<bool>,
    /// True once `cleanup_closed` has run for this window instance.
    pub(crate) cleaned_up: Cell<bool>,
    /// Last reported platform window facts, to avoid redundant FFI calls.
    pub(crate) last_facts: Cell<Option<crate::native::WindowFacts>>,
    /// Generation counter for debounced `persist_frame` writes.
    pub(crate) persist_generation: Cell<u64>,
    /// Render frame counter used to detect unmounted/remounted scroll views.
    pub(crate) frame_seq: Cell<u64>,
    /// Persisted scroll offsets along the scroll axis for `ScrollView(restore_key:)`.
    pub(crate) scroll_offsets: RefCell<HashMap<String, f32>>,
}

impl Win {
    pub fn new(
        kind: usize,
        generation: u64,
        id: Rc<str>,
        drafts: Vec<Option<Vec<Value>>>,
        size: (f32, f32),
        idle_after: Option<f64>,
    ) -> Rc<Self> {
        Self::new_keyed(kind, generation, id, Rc::from(""), drafts, size, idle_after)
    }

    pub(crate) fn new_keyed(
        kind: usize,
        generation: u64,
        id: Rc<str>,
        key: Rc<str>,
        drafts: Vec<Option<Vec<Value>>>,
        size: (f32, f32),
        idle_after: Option<f64>,
    ) -> Rc<Self> {
        let draft_revisions = drafts
            .iter()
            .map(|session| session.as_ref().map(|fields| vec![0u64; fields.len()]))
            .collect();
        Rc::new(Win {
            kind,
            generation,
            id,
            key,
            drafts: RefCell::new(drafts),
            draft_revisions: RefCell::new(draft_revisions),
            frame_all_tracked: Cell::new(false),
            width: Cell::new(size.0),
            height: Cell::new(size.1),
            title_bar: Cell::new(0.0),
            inset: Cell::new(0.0),
            caption: Cell::new((0.0, 0.0)),
            bar_toolbar: Cell::new(false),
            bar_toolbar_built: Cell::new(false),
            inline_menu: Cell::new(false),
            #[cfg(target_os = "macos")]
            lights: Cell::new(None),
            #[cfg(target_os = "macos")]
            lights_at: Cell::new(None),
            idle_after,
            last_input: Cell::new(std::time::Instant::now()),
            pointer_inside: Cell::new(false),
            has_idle_areas: Cell::new(false),
            hovered_idle_area: Cell::new(None),
            fullscreen: Cell::new(false),
            paused: Cell::new(false),
            immersive: Cell::new(false),
            keep_screen_on: Cell::new(false),
            applied_keep_screen_on: Cell::new(false),
            hide_on_deactivate: Cell::new(false),
            applied_hides_on_deactivate: Cell::new(None),
            hidden_by_deactivate: Cell::new(false),
            snap_to_edges: Cell::new(false),
            snap_generation: Cell::new(0),
            snap_last_target: Cell::new(None),
            snap_suppress_until: Cell::new(None),
            last_window_bounds: Cell::new(None),
            pending_close: RefCell::new(None),
            close_decision_key: Cell::new(None),
            close_focus: RefCell::new(None),
            close_focus_active: Cell::new(false),
            close_previous_focus: RefCell::new(None),
            allow_close: Cell::new(false),
            cleaned_up: Cell::new(false),
            last_facts: Cell::new(None),
            persist_generation: Cell::new(0),
            frame_seq: Cell::new(0),
            scroll_offsets: RefCell::new(HashMap::new()),
        })
    }

    /// Claims one-shot close cleanup for this window instance. Returns `true`
    /// only on the first call so repeated close notifications stay idempotent.
    pub(crate) fn take_cleanup(&self) -> bool {
        !self.cleaned_up.replace(true)
    }

    /// Whether an in-window close confirmation sheet is currently active.
    pub fn has_pending_close(&self) -> bool {
        self.pending_close.borrow().is_some()
    }

    /// Set or clear a synthetic `pending_close` state in unit tests (used by
    /// external kit crates such as `bern-gpui-md3e`).
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn set_test_pending_close(&self, id: Option<&str>, can_save: bool) {
        *self.pending_close.borrow_mut() = id.map(|id| crate::windows::PendingClose {
            id: id.to_string(),
            message: "Unsaved changes".into(),
            can_save,
            draft_revision: 1,
            keyboard_choice: None,
        });
    }

    /// Return (creating lazily) the dedicated non-tab-stop focus handle used by
    /// the close confirmation overlay.
    pub(crate) fn ensure_close_focus(&self, cx: &mut gpui::App) -> gpui::FocusHandle {
        if let Some(handle) = self.close_focus.borrow().as_ref() {
            return handle.clone();
        }
        let handle = cx.focus_handle().tab_stop(false);
        *self.close_focus.borrow_mut() = Some(handle.clone());
        handle
    }

    /// Whether the window has gone without input for its `idle_after` (or the
    /// hovered `idle_area`'s timeout while the pointer is inside the window).
    pub fn idle(&self) -> bool {
        if self.paused.get()
            || self.pending_close.borrow().is_some()
            || crate::controls::is_modal_open()
        {
            return false;
        }
        let after = if self.has_idle_areas.get() && self.pointer_inside.get() {
            self.hovered_idle_area.get()
        } else {
            self.idle_after
        };
        after.is_some_and(|after| self.last_input.get().elapsed().as_secs_f64() >= after)
    }

    pub(crate) fn read(&self, field: Field) -> Value {
        self.drafts
            .borrow()
            .get(field.session)
            .and_then(|fields| fields.as_ref())
            .and_then(|fields| fields.get(field.field).cloned())
            .unwrap_or(Value::Unit)
    }

    pub(crate) fn read_at(&self, field: Field, path: &[usize]) -> Value {
        if path.is_empty() {
            return self.read(field);
        }
        self.drafts
            .borrow()
            .get(field.session)
            .and_then(|fields| fields.as_ref())
            .and_then(|fields| fields.get(field.field))
            .map(|value| crate::value::at_ref(value, path))
            .unwrap_or(Value::Unit)
    }

    /// Current write revision of draft field `field`.
    pub(crate) fn draft_revision(&self, field: Field) -> u64 {
        self.draft_revisions
            .borrow()
            .get(field.session)
            .and_then(|fields| fields.as_ref())
            .and_then(|fields| fields.get(field.field).copied())
            .unwrap_or(0)
    }

    /// Hash the draft value at `path` without cloning it.
    pub(crate) fn read_hash_at(&self, field: Field, path: &[usize]) -> u64 {
        let drafts = self.drafts.borrow();
        match drafts
            .get(field.session)
            .and_then(|fields| fields.as_ref())
            .and_then(|fields| fields.get(field.field))
        {
            Some(value) => crate::cache::hash_at_path(value, path),
            None => crate::cache::hash_value(&Value::Unit),
        }
    }

    /// Write a draft: the session runtime first, then the window's copy,
    /// which every window then shows. False when the runtime refused it.
    pub(crate) fn write(&self, field: Field, value: Value) -> bool {
        let host = host();
        let Some((_, ty, _)) = host
            .def
            .sessions
            .get(field.session)
            .and_then(|session| session.fields.get(field.field))
        else {
            return false;
        };
        // A whole number written to a float field, as a slider's step.
        let value = match (ty, value) {
            (Type::Float, Value::Int(number)) => Value::Float(number as f64),
            (_, value) => value,
        };
        let mut writer = Writer::new();
        encode(&value, ty, &host.def.types, &mut writer);
        // SAFETY: the handle is live while windows are open; the value
        // bytes are valid for this call.
        let bytes = take(unsafe {
            bern_ffi::bern_session_set(
                host.app(),
                self.kind as u32,
                self.generation,
                field.session as u32,
                field.field as u32,
                writer.bytes.as_ptr(),
                writer.bytes.len(),
            )
        });
        match status(&bytes) {
            Ok(_) => {
                self.set(field, value);
                crate::host::redraw_window_tracked(self.id.as_ref());
                true
            }
            Err(failure) => {
                eprintln!("bern: {}: {}", failure.code, failure.message);
                false
            }
        }
    }

    /// Change the window's copy of a draft, as the session runtime did.
    pub(crate) fn set(&self, field: Field, value: Value) {
        if let Some(Some(fields)) = self.drafts.borrow_mut().get_mut(field.session)
            && let Some(slot) = fields.get_mut(field.field)
        {
            *slot = value;
            if let Some(Some(revs)) = self.draft_revisions.borrow_mut().get_mut(field.session)
                && let Some(rev) = revs.get_mut(field.field)
            {
                *rev = rev.wrapping_add(1);
            }
        }
    }
}

struct Local {
    name: &'static str,
    value: Value,
    next: Option<Rc<Local>>,
}

/// The theme's seed in the light and the dark appearance.
pub(crate) type Seeds = (Option<(u8, u8, u8)>, Option<(u8, u8, u8)>);

#[derive(Clone)]
pub struct Ctx {
    theme: Rc<Theme>,
    /// Whether the root window itself is dark (preserved across `with_appearance`).
    window_dark: bool,
    seeds: Seeds,
    win: Rc<Win>,
    /// The component the controls are written in, or the window kind.
    scope: Rc<str>,
    /// Where each component on the way here is called, outermost first: the
    /// same component called twice gives its controls the same targets, and
    /// this keeps what each draws apart.
    instance: Rc<str>,
    locals: Option<Rc<Local>>,
    /// Row keys, outermost first: a control inside a list is its row's.
    keys: Rc<[Rc<str>]>,
    /// False inside a disabled `Stack`.
    enabled: bool,
    /// The form the content is in, whose row metrics its sections take.
    form: crate::form::FormProps,
    /// Inside a grouped `Section`, which already supplies row insets.
    section_row: bool,
    /// The path of the navigation the content is in, which its links push
    /// onto.
    nav: Option<Field>,
    /// The selection of the sidebar the content is in, which its items set.
    sidebar: Option<Field>,
    /// Inside a `Toolbar`, whose fields keep a width of their own.
    toolbar: bool,
    /// A container with content that shows only while the pointer is over
    /// it (`reveal: hover`).
    reveal: bool,
    /// The color text and icons take where nothing names one: a style's
    /// foreground around them; the theme's primary text color without one.
    foreground: Option<gpui::Rgba>,
    /// Semantic color role overriding the accent roles for this subtree (`tint`).
    tint: Option<&'static str>,
    /// The scroll view whose items the rows of the next list are.
    scroll: Option<Rc<str>>,
    /// The scroll view this row is an item of.
    item_of: Option<Rc<str>>,
    /// The scroll view the content is in, and whether it scrolls across.
    scroller: Option<(Rc<str>, bool)>,
    /// Content of a `Stack(under_bars:)`, which reaches under the title bar.
    under_bars: bool,
    /// How the element built with this context takes its container's
    /// space.
    grow: Grow,
    /// Whether `grow.flex` runs horizontally along a parent `Row`.
    in_row: bool,
    /// The radius of each corner of its box (top-left, top-right,
    /// bottom-right, bottom-left) where it lies on a rounded corner of a
    /// container: what it paints there is rounded too, as GPUI clips only to
    /// rectangles.
    round: Corners,
    /// The same for what it contains: its own corner, or `round` without the
    /// sides its padding keeps clear.
    inner: Corners,
    /// Inside a `Modal`, where there is no page to take a form's title.
    modal: bool,
    /// Where controls list themselves while an external entry looks for
    /// them; none while the window draws.
    controls: Option<Rc<RefCell<Vec<Control>>>>,
    /// The opacity of an element in motion, which the container it builds
    /// takes on its outermost box; not passed on to what it contains.
    fade: Option<Rc<Fade>>,
    /// How blurred what is built here is, in points: the `blur` of the
    /// element and of the containers around it, together.
    blur: f32,
    /// The element built with this context has a `blur` of its own: the
    /// container it builds keeps the blur within its box. Not passed on to
    /// what it contains.
    blur_own: bool,
    /// Active cache-dependency recording token while a synchronous
    /// `cached_component` build is running. Cleared as soon as the synchronous
    /// build returns so closures that captured a cloned `Ctx` (event handlers,
    /// async tasks, `Drop`) never trip the build-scope assertion later.
    recording: Option<Rc<Cell<bool>>>,
}

/// An opacity for an element's outermost box, and whether it took it.
pub(crate) struct Fade {
    opacity: f32,
    taken: Cell<bool>,
}

impl Fade {
    pub(crate) fn taken(&self) -> bool {
        self.taken.get()
    }
}

/// Radii of a box's corners: top-left, top-right, bottom-right,
/// bottom-left.
pub type Corners = [f32; 4];

impl Ctx {
    /// A context detached from any open window, used by background surfaces
    /// such as `StatusItem` when all windows are closed.
    pub(crate) fn detached(scope: &str) -> Self {
        let def = host().def;
        let drafts: Vec<Option<Vec<Value>>> = def
            .sessions
            .iter()
            .map(|session| {
                Some(
                    session
                        .fields
                        .iter()
                        .map(|(_, _, initial)| initial.clone())
                        .collect(),
                )
            })
            .collect();
        let win = Win::new(0, 0, Rc::from(scope), drafts, (0.0, 0.0), None);
        let probe = Self::root(
            crate::theme::of(false, None),
            (None, None),
            Rc::clone(&win),
            scope,
            None,
        );
        let follow_system = def
            .dynamic_color_binding
            .map_or(def.dynamic_color, |binding| binding(&probe));
        let dynamic = if follow_system {
            crate::dynamic_color::seeds()
        } else {
            crate::dynamic_color::Seeds::default()
        };
        let seed = dynamic.light.or(def.brand_seed);
        let theme = crate::theme::of(false, seed);
        let seeds = (seed, dynamic.dark.or(def.brand_seed));
        Self::root(theme, seeds, win, scope, None)
    }

    pub fn root(
        theme: Rc<Theme>,
        seeds: Seeds,
        win: Rc<Win>,
        scope: &str,
        controls: Option<Rc<RefCell<Vec<Control>>>>,
    ) -> Self {
        let window_dark = theme.dark;
        Ctx {
            theme,
            window_dark,
            seeds,
            win,
            scope: scope.into(),
            instance: "".into(),
            locals: None,
            keys: Rc::from([]),
            enabled: true,
            form: crate::form::FormProps::default(),
            section_row: false,
            nav: None,
            sidebar: None,
            toolbar: false,
            reveal: false,
            foreground: None,
            tint: None,
            scroll: None,
            item_of: None,
            scroller: None,
            under_bars: false,
            grow: Grow::NONE,
            in_row: false,
            round: [0.0; 4],
            inner: [0.0; 4],
            modal: false,
            controls,
            fade: None,
            blur: 0.0,
            blur_own: false,
            recording: None,
        }
    }

    /// A context that records engine, draft and window reads into the active
    /// dependency collector while `token` remains true.
    pub(crate) fn with_recording(&self, token: Rc<Cell<bool>>) -> Self {
        let mut inner = self.clone();
        inner.recording = Some(token);
        inner
    }

    /// A context with dependency recording disabled, for event handlers that
    /// capture a context built inside a cached subtree and run later outside
    /// any build scope.
    pub(crate) fn without_recording(&self) -> Self {
        let mut inner = self.clone();
        inner.recording = None;
        inner
    }

    fn is_recording(&self) -> bool {
        self.recording.as_ref().is_some_and(|flag| flag.get())
    }

    fn with(&self, change: impl FnOnce(&mut Ctx)) -> Self {
        let mut inner = self.clone();
        inner.fade = None;
        change(&mut inner);
        inner
    }

    /// The context of an element shown at `opacity` while it moves; whether
    /// its container took the opacity tells after it is built.
    pub(crate) fn with_fade(&self, opacity: f32) -> (Self, Rc<Fade>) {
        let fade = Rc::new(Fade {
            opacity,
            taken: Cell::new(false),
        });
        let held = Rc::clone(&fade);
        (self.with(|inner| inner.fade = Some(held)), fade)
    }

    /// `element`, the outermost box of a container, at the opacity its
    /// motion has it.
    pub fn faded<E: gpui::Styled>(&self, element: E) -> E {
        // What a blurred container draws stays within its box.
        let element = if self.blur_own {
            element.overflow_hidden()
        } else {
            element
        };
        match &self.fade {
            Some(fade) => {
                fade.taken.set(true);
                element.opacity(fade.opacity)
            }
            None => element,
        }
    }

    /// Engine state field `field`.
    pub fn engine(&self, field: usize) -> Value {
        let value = crate::host::state(field);
        if self.is_recording() {
            crate::cache::record_engine_value(field, &[], &value);
        }
        value
    }

    /// The value at `path` inside engine state field `field`, without cloning
    /// the whole record along the way.
    pub fn engine_at(&self, field: usize, path: &[usize]) -> Value {
        let value = crate::host::state_at(field, path);
        if self.is_recording() {
            crate::cache::record_engine_value(field, path, &value);
        }
        value
    }

    /// A field of the window's drafts.
    pub fn session(&self, session: usize, field: usize) -> Value {
        self.read(Field { session, field })
    }

    /// The value at `path` inside one of the window's draft fields.
    pub fn session_at(&self, session: usize, field: usize, path: &[usize]) -> Value {
        let value = self.win.read_at(Field { session, field }, path);
        if self.is_recording() {
            crate::cache::record_session_value(&self.win, session, field, path, &value);
        }
        value
    }

    /// A local variable: a component parameter, row variable or pattern
    /// binding.
    pub fn local(&self, name: &str) -> Value {
        let mut local = self.locals.as_deref();
        while let Some(current) = local {
            if current.name == name {
                return current.value.clone();
            }
            local = current.next.as_deref();
        }
        Value::Unit
    }

    /// The value at `path` inside a local variable, without cloning the whole
    /// record along the way.
    pub fn local_at(&self, name: &str, path: &[usize]) -> Value {
        let mut local = self.locals.as_deref();
        while let Some(current) = local {
            if current.name == name {
                return if path.is_empty() {
                    current.value.clone()
                } else {
                    crate::value::at_ref(&current.value, path)
                };
            }
            local = current.next.as_deref();
        }
        Value::Unit
    }

    /// UI state of the window: its layout size (`compact`, `medium`,
    /// `expanded`, `large`), `short`; `idle` and `tv` never hold here.
    pub fn window(&self, field: &str) -> Value {
        let value = if field == "key" {
            Value::Text(self.win.key.to_string())
        } else {
            let def = host().def;
            let width = f64::from(self.win.width.get());
            let height = f64::from(self.win.height.get());
            let compact = def.compact_below.unwrap_or(600.0);
            let below = |limit: Option<f64>| limit.is_some_and(|limit| width < limit);
            let size = if width < compact {
                "compact"
            } else if def.medium_below.is_some() && below(def.medium_below) {
                "medium"
            } else if def.expanded_below.is_none() || below(def.expanded_below) {
                "expanded"
            } else {
                "large"
            };
            Value::Bool(match field {
                "compact" | "medium" | "expanded" | "large" => field == size,
                "short" => height < compact,
                "keyboard" => true,
                "touch" => crate::native::touchscreen(),
                "low_ram" => false,
                "idle" => self.win.idle(),
                "hovered" => self.win.pointer_inside.get(),
                "fullscreen" => self.win.fullscreen.get(),
                "menu_bar" => true,
                _ => false,
            })
        };
        if self.is_recording() {
            crate::cache::record_window(field, &value);
        }
        value
    }

    /// Playback state of an application player: one of the fields a
    /// declaration reads, such as `players.preview.position`.
    pub fn player(&self, player: &str, field: &str) -> Value {
        let value = crate::media::player_field_for_window(&self.win.id, player, field);
        if self.is_recording() {
            crate::cache::record_player_value(player, field, &value);
        }
        value
    }

    /// The context of a referenced component: its own name and parameters.
    pub fn child(&self, component: &str, site: &str, params: Vec<(&'static str, Value)>) -> Self {
        let mut locals = None;
        for (name, value) in params {
            locals = Some(Rc::new(Local {
                name,
                value,
                next: locals,
            }));
        }
        self.with(|inner| {
            inner.scope = component.into();
            inner.instance = format!("{}/{site}", inner.instance).into();
            inner.locals = locals;
        })
    }

    /// The context with a local variable: a row variable or a binding of a
    /// pattern.
    pub fn with_local(&self, name: &'static str, value: Value) -> Self {
        let next = self.locals.clone();
        self.with(|inner| {
            inner.locals = Some(Rc::new(Local { name, value, next }));
        })
    }

    /// The context of a list row, by its key.
    pub fn with_key(&self, key: String) -> Self {
        self.with(|inner| {
            let mut next = Vec::with_capacity(inner.keys.len() + 1);
            next.extend(inner.keys.iter().cloned());
            next.push(key.into());
            inner.keys = Rc::from(next);
        })
    }

    /// The context of a list row by its key value; inside a scroll view
    /// that rests on items, the row is one of them.
    pub fn with_item(&self, key: &Value) -> Self {
        self.with(|inner| {
            let mut next = Vec::with_capacity(inner.keys.len() + 1);
            next.extend(inner.keys.iter().cloned());
            next.push(crate::value::key_text(key).into());
            inner.keys = Rc::from(next);
            inner.item_of = inner.scroll.take();
        })
    }

    /// The context of a scroll view's content, whose first lists' rows are
    /// its items.
    pub fn in_scroll(&self, scroll: Option<Rc<str>>) -> Self {
        self.with(|inner| inner.scroll = scroll)
    }

    /// The context of the content of the scroll view `key`, across when
    /// `horizontal`, which what follows scrolling there measures itself
    /// against.
    pub fn within_scroll(&self, key: Rc<str>, horizontal: bool) -> Self {
        self.with(|inner| inner.scroller = Some((key, horizontal)))
    }

    pub(crate) fn scroller(&self) -> Option<(Rc<str>, bool)> {
        self.scroller.clone()
    }

    /// The context of the layers of a `Stack(under_bars:)`.
    pub fn under_bars(&self) -> Self {
        self.with(|inner| inner.under_bars = true)
    }

    /// Whether this content reaches under the title bar.
    pub fn is_under_bars(&self) -> bool {
        self.under_bars
    }

    pub(crate) fn item_of(&self) -> Option<Rc<str>> {
        self.item_of.clone()
    }

    /// The scroll view whose items the rows of a list here are.
    pub(crate) fn scroll_of(&self) -> Option<Rc<str>> {
        self.scroll.clone()
    }

    /// Whether the enclosing window itself is in dark appearance, ignoring
    /// local `appearance: dark` / `light` overrides.
    pub fn window_dark(&self) -> bool {
        self.window_dark
    }

    /// The context of content shown in the light or dark appearance
    /// whatever the window's (`appearance: dark`).
    pub fn with_appearance(&self, dark: bool) -> Self {
        let seed = if dark { self.seeds.1 } else { self.seeds.0 };
        self.with(|inner| {
            inner.theme = crate::theme::of(dark, seed);
            inner.foreground = None;
        })
    }

    /// The context inside something whose foreground is `color`.
    pub fn with_foreground(&self, color: gpui::Rgba) -> Self {
        self.with(|inner| inner.foreground = Some(color))
    }

    /// The context inside a subtree whose accent is overridden by `role` (`tint`).
    pub fn with_tint(&self, role: &'static str) -> Self {
        self.with(|inner| inner.tint = Some(role))
    }

    /// The context inside a surface with `style`, whose foreground its
    /// text and icons take.
    pub fn with_surface(&self, style: Option<&'static crate::Style>) -> Self {
        match style.and_then(|style| style.foreground) {
            Some(foreground) => self.with_foreground(crate::layout::color(self, foreground)),
            None => self.clone(),
        }
    }

    /// The color of text and icons that name none.
    pub fn foreground(&self) -> gpui::Rgba {
        self.foreground
            .unwrap_or_else(|| self.color("text.primary"))
    }

    /// The context inside a `Stack(enabled:)`.
    pub fn with_enabled(&self, enabled: bool) -> Self {
        self.with(|inner| inner.enabled = inner.enabled && enabled)
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// The context of a form's sections.
    pub fn in_form(&self, form: crate::form::FormProps) -> Self {
        self.with(|inner| inner.form = form)
    }

    pub fn form(&self) -> crate::form::FormProps {
        self.form
    }

    /// Whether rows built in this context already receive grouped `Section` insets.
    pub fn in_section(&self, inside: bool) -> Self {
        self.with(|inner| inner.section_row = inside)
    }

    pub fn in_section_row(&self) -> bool {
        self.section_row
    }

    /// The context inside a `Navigation` whose path is `path`.
    pub fn in_navigation(&self, path: Field) -> Self {
        self.with(|inner| {
            inner.nav = Some(path);
            inner.section_row = false;
        })
    }

    pub fn nav(&self) -> Option<Field> {
        self.nav
    }

    /// The context of a sidebar's items, which set `selection`.
    pub fn in_sidebar(&self, selection: Field) -> Self {
        self.with(|inner| inner.sidebar = Some(selection))
    }

    pub fn sidebar(&self) -> Option<Field> {
        self.sidebar
    }

    pub fn in_toolbar(&self, inside: bool) -> Self {
        self.with(|inner| inner.toolbar = inside)
    }

    pub fn toolbar(&self) -> bool {
        self.toolbar
    }

    /// The context of a container with content shown only while the
    /// pointer is over it.
    pub fn revealing(&self) -> Self {
        self.with(|inner| inner.reveal = true)
    }

    pub fn reveals(&self) -> bool {
        self.reveal
    }

    /// The context of one element, with how it takes its container's
    /// space.
    /// The context of a child that lies on the corners in `mask` (bits for
    /// top-left, top-right, bottom-right and bottom-left) of its container.
    pub fn corners(&self, mask: u8) -> Self {
        let mut round = [0.0; 4];
        for (corner, radius) in round.iter_mut().enumerate() {
            if mask & (1 << corner) != 0 {
                *radius = self.inner[corner];
            }
        }
        if round == self.round && round == self.inner && self.fade.is_none() {
            return self.clone();
        }
        self.with(|inner| {
            inner.round = round;
            inner.inner = round;
        })
    }

    /// Effective corner radii for an element with own radius `own` that lies
    /// on its container's rounded corners (`self.round()`).
    ///
    /// GPUI's `overflow_hidden` clips to a rectangle rather than a rounded
    /// path, so any corner flush against an enclosing rounded surface must
    /// stay at least as rounded as that enclosing corner to avoid bleeding
    /// past its border.
    pub fn effective_corners(&self, own: Option<f32>) -> Corners {
        match own {
            Some(radius) => self.round.map(|outer| outer.max(radius)),
            None => self.round,
        }
    }

    /// The context of a container's content: its own corner radius (clamped
    /// to any larger enclosing corners it lies on), or the corners it lies
    /// on; none on the sides in `padded` (bits for top, right, bottom and
    /// left), which its padding keeps clear.
    pub fn rounding(&self, own: Option<f32>, padded: u8) -> Self {
        let mut corners = self.effective_corners(own);
        // Each corner lies between two sides: top-left between left and
        // top, and so on clockwise.
        for (corner, sides) in [(0, 0b1001), (1, 0b0011), (2, 0b0110), (3, 0b1100)] {
            if padded & sides != 0 {
                corners[corner] = 0.0;
            }
        }
        if corners == self.inner && self.fade.is_none() {
            return self.clone();
        }
        self.with(|inner| inner.inner = corners)
    }

    /// The context of a `Modal`'s content, which lies on its card's inner
    /// corners unless the card covers a compact window.
    pub fn in_modal(&self, cover_compact: bool) -> Self {
        let covered = cover_compact && crate::value::truthy(&self.window("compact"));
        self.with(|inner| {
            inner.modal = true;
            inner.section_row = false;
            inner.inner = if covered {
                [0.0; 4]
            } else {
                [crate::overlay::modal_inner_corner(); 4]
            };
        })
    }

    /// The context of a `PopoverButton` or `SplitButton` panel's content,
    /// which lies on the panel's inner corners.
    pub fn in_popover(&self) -> Self {
        self.with(|inner| {
            inner.inner = [crate::overlay::popup_inner_corner(); 4];
        })
    }

    /// Whether the content is in a `Modal`.
    pub fn in_modal_content(&self) -> bool {
        self.modal
    }

    /// The corners of the element's box that lie on rounded corners.
    pub fn round(&self) -> Corners {
        self.round
    }

    pub fn grown(&self, grow: Grow) -> Self {
        if self.grow == grow && !self.in_row && self.fade.is_none() && !self.blur_own {
            return self.clone();
        }
        self.with(|inner| {
            inner.grow = grow;
            inner.in_row = false;
            inner.blur_own = false;
        })
    }

    pub fn in_row(&self) -> Self {
        if self.in_row {
            return self.clone();
        }
        self.with(|inner| {
            inner.in_row = true;
        })
    }

    pub fn is_in_row(&self) -> bool {
        self.in_row
    }

    /// The context of an element blurred with `radius` points (`blur`),
    /// blurred as much as it already was too.
    pub fn blurred(&self, radius: f32) -> Self {
        let radius = radius.max(0.0);
        let fade = self.fade.clone();
        self.with(|inner| {
            inner.blur = (inner.blur * inner.blur + radius * radius).sqrt();
            inner.blur_own = true;
            inner.fade = fade;
        })
    }

    /// How blurred what is built here is, in points.
    pub fn blur(&self) -> f32 {
        self.blur
    }

    pub fn grow(&self) -> Grow {
        self.grow
    }

    pub fn theme(&self) -> &Rc<Theme> {
        &self.theme
    }

    pub fn win(&self) -> &Rc<Win> {
        &self.win
    }

    #[doc(hidden)]
    pub fn has_pending_close(&self) -> bool {
        self.win.has_pending_close()
    }

    #[doc(hidden)]
    pub fn close_confirmation_keyboard_choice(&self) -> Option<u32> {
        self.win
            .pending_close
            .borrow()
            .as_ref()
            .and_then(|pending| pending.keyboard_choice)
    }

    /// The control target of `id` here: `component.id`, with the row keys
    /// inside lists.
    pub fn target(&self, id: &str) -> String {
        let mut target = format!("{}.{id}", self.scope);
        for key in self.keys.iter() {
            target.push_str(&format!("[{key}]"));
        }
        target
    }

    /// The key of what the control `id` keeps while it shows (its element
    /// id, whether it is open, under the pointer, scrolled): its target,
    /// apart for each place its component is called.
    pub fn key(&self, id: &str) -> String {
        format!("{}|{}", self.instance, self.target(id))
    }

    /// An element id unique in the window for the control `id`.
    pub fn element_id(&self, id: &str) -> gpui::ElementId {
        gpui::ElementId::Name(self.key(id).into())
    }

    pub fn read(&self, field: Field) -> Value {
        let value = self.win.read(field);
        if self.is_recording() {
            crate::cache::record_session_value(&self.win, field.session, field.field, &[], &value);
        }
        value
    }

    pub fn write(&self, field: Field, value: Value) -> bool {
        self.win.write(field, value)
    }

    pub fn color(&self, role: &str) -> Rgba {
        if let Some(tint) = self.tint {
            match role {
                "accent" | "accent.text" | "focus.indicator" | "selection.background" => {
                    return self.theme.color(tint);
                }
                "button.prominent.hover" => {
                    let mut c = self.theme.color(tint);
                    c.a *= 0.9;
                    return c;
                }
                "button.prominent.pressed" => {
                    let mut c = self.theme.color(tint);
                    c.a *= 0.8;
                    return c;
                }
                "on_accent" | "selection.foreground" => {
                    return self.theme.color("surface.canvas");
                }
                _ => {}
            }
        }
        self.theme.color(role)
    }

    /// Whether the hosting window currently uses a dark appearance.
    pub fn theme_is_dark(&self) -> bool {
        self.theme.dark
    }

    /// Resolve a Bern semantic color role in the hosting window's theme.
    pub fn theme_color(&self, role: &str) -> Rgba {
        self.color(role)
    }

    /// Resolve a theme role to light and dark RGB byte tuples for `WindowSet(accent:)`.
    pub fn role_accent(&self, role: &str) -> ((u8, u8, u8), (u8, u8, u8)) {
        let light = crate::theme::of(false, self.seeds.0).role_rgb(role);
        let dark = crate::theme::of(true, self.seeds.1).role_rgb(role);
        (light, dark)
    }

    /// The color of a recipe slot, such as the `background` of
    /// `button.prominent` at `hover`; the `rest` state's when the state
    /// does not name the slot.
    pub fn slot(&self, recipe: &str, state: &str, slot: &str) -> Rgba {
        self.color(Theme::slot_role(recipe, state, slot))
    }

    /// List a control for external entries, while they look.
    pub fn list(&self, control: Control) {
        if let Some(controls) = &self.controls {
            controls.borrow_mut().push(control);
        }
    }

    pub fn listing(&self) -> bool {
        self.controls.is_some()
    }

    /// Structural/theme/window signature that invalidates cached subtrees
    /// even when no engine/session dependency itself changed.
    pub(crate) fn cache_signature(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (Rc::as_ptr(&self.theme) as usize).hash(&mut hasher);
        self.theme.dark.hash(&mut hasher);
        self.window_dark.hash(&mut hasher);
        self.seeds.hash(&mut hasher);
        crate::theme::palette_revision().hash(&mut hasher);
        crate::text::revision().hash(&mut hasher);
        crate::units::scale().to_bits().hash(&mut hasher);
        self.scope.hash(&mut hasher);
        self.instance.hash(&mut hasher);
        self.keys.hash(&mut hasher);
        self.enabled.hash(&mut hasher);
        (
            self.form.gap.to_bits(),
            self.form.row_height.map(f32::to_bits),
            self.form.padding_x.map(f32::to_bits),
            self.form.padding_y.map(f32::to_bits),
        )
            .hash(&mut hasher);
        self.section_row.hash(&mut hasher);
        (
            self.nav.map(|f| (f.session, f.field)),
            self.sidebar.map(|f| (f.session, f.field)),
        )
            .hash(&mut hasher);
        self.toolbar.hash(&mut hasher);
        self.reveal.hash(&mut hasher);
        self.foreground
            .map(|c| [c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()])
            .hash(&mut hasher);
        self.tint.hash(&mut hasher);
        (
            self.scroll.as_deref(),
            self.item_of.as_deref(),
            self.scroller.as_ref().map(|(k, h)| (k.as_ref(), *h)),
        )
            .hash(&mut hasher);
        self.under_bars.hash(&mut hasher);
        (
            self.grow.flex,
            self.grow.width,
            self.grow.height,
            self.grow.keep,
        )
            .hash(&mut hasher);
        self.in_row.hash(&mut hasher);
        (self.round.map(f32::to_bits), self.inner.map(f32::to_bits)).hash(&mut hasher);
        self.modal.hash(&mut hasher);
        self.fade
            .as_ref()
            .map(|f| f.opacity.to_bits())
            .hash(&mut hasher);
        (self.blur.to_bits(), self.blur_own).hash(&mut hasher);
        let mut local_count = 0usize;
        let mut local = self.locals.as_deref();
        while let Some(current) = local {
            local_count += 1;
            local = current.next.as_deref();
        }
        local_count.hash(&mut hasher);
        let mut local = self.locals.as_deref();
        while let Some(current) = local {
            current.name.hash(&mut hasher);
            crate::cache::hash_value(&current.value).hash(&mut hasher);
            local = current.next.as_deref();
        }
        (
            self.win.id.as_ref(),
            self.win.key.as_ref(),
            self.win.width.get().to_bits(),
            self.win.height.get().to_bits(),
            self.win.title_bar.get().to_bits(),
            self.win.inset.get().to_bits(),
            self.win.caption.get().0.to_bits(),
            self.win.caption.get().1.to_bits(),
            self.win.inline_menu.get(),
            self.win.fullscreen.get(),
            self.win.bar_toolbar.get(),
        )
            .hash(&mut hasher);
        hasher.finish()
    }
}

/// `draft.field = value`.
pub fn session_set(c: &Ctx, field: Field, value: Value) {
    c.write(field, value);
}

/// `draft.field.toggle()` on a `bool`.
pub fn session_toggle(c: &Ctx, field: Field) {
    let on = c.read(field) == Value::Bool(true);
    c.write(field, Value::Bool(!on));
}

/// `draft.field.push_str(text)`: the text after the field's.
pub fn session_push_str(c: &Ctx, field: Field, text: Value) {
    let mut value = match c.read(field) {
        Value::Text(value) => value,
        _ => String::new(),
    };
    if let Value::Text(text) = text {
        value.push_str(&text);
    }
    c.write(field, Value::Text(value));
}

/// `draft.field.pop()`: the field's text without its last character.
pub fn session_pop(c: &Ctx, field: Field) {
    let mut value = match c.read(field) {
        Value::Text(value) => value,
        _ => String::new(),
    };
    value.pop();
    c.write(field, Value::Text(value));
}

/// `draft.field.add(delta)` on an `i64`.
pub fn session_add(c: &Ctx, field: Field, delta: Value) {
    let current = match c.read(field) {
        Value::Int(value) => value,
        _ => 0,
    };
    let delta = match delta {
        Value::Int(value) => value,
        _ => 0,
    };
    c.write(field, Value::Int(current.wrapping_add(delta)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_key_returns_text_value_for_keyed_and_unkeyed_windows() {
        let unkeyed = Win::new(0, 1, Rc::from("main#1"), Vec::new(), (800.0, 600.0), None);
        let ctx_unkeyed = Ctx::root(
            crate::theme::of(false, None),
            (None, None),
            unkeyed,
            "main",
            None,
        );
        assert_eq!(ctx_unkeyed.window("key"), Value::Text(String::new()));

        let keyed = Win::new_keyed(
            1,
            2,
            Rc::from("tool@inspector#2"),
            Rc::from("inspector"),
            Vec::new(),
            (300.0, 240.0),
            None,
        );
        let ctx_keyed = Ctx::root(
            crate::theme::of(false, None),
            (None, None),
            keyed,
            "tool",
            None,
        );
        assert_eq!(
            ctx_keyed.window("key"),
            Value::Text("inspector".to_string())
        );
    }

    #[test]
    fn session_at_and_local_at_read_nested_fields() {
        let draft = Value::Record(vec![
            Value::Int(7),
            Value::Record(vec![Value::Text("nested".into()), Value::Bool(true)]),
        ]);
        let win = Win::new(
            1,
            2,
            Rc::from("main#1"),
            vec![None, Some(vec![draft.clone(), Value::Int(3)])],
            (800.0, 600.0),
            None,
        );
        let root = Ctx::root(
            crate::theme::of(false, None),
            (None, None),
            win,
            "main",
            None,
        );

        assert_eq!(root.session_at(1, 0, &[]), draft);
        assert_eq!(root.session_at(1, 0, &[1, 0]), Value::Text("nested".into()));
        assert_eq!(root.session_at(1, 1, &[0]), Value::Unit);
        assert_eq!(root.session_at(0, 0, &[0]), Value::Unit);
        assert_eq!(root.session_at(2, 0, &[0]), Value::Unit);

        let with_local = root.with_local("item", draft.clone()).with_local(
            "scalar",
            Value::Record(vec![Value::Text("a".into()), Value::Int(5)]),
        );
        assert_eq!(
            with_local.local_at("item", &[1, 0]),
            Value::Text("nested".into())
        );
        assert_eq!(with_local.local_at("item", &[]), draft);
        assert_eq!(with_local.local_at("scalar", &[1]), Value::Int(5));
        assert_eq!(with_local.local_at("item", &[9]), Value::Unit);
        assert_eq!(with_local.local_at("missing", &[0]), Value::Unit);
        // Shadowing looks up the innermost binding first.
        let shadowed = with_local.with_local("item", Value::Text("shadow".into()));
        assert_eq!(shadowed.local_at("item", &[]), Value::Text("shadow".into()));
        assert_eq!(with_local.local_at("item", &[0]), Value::Int(7));
        assert_eq!(root.local_at("item", &[]), Value::Unit);
    }

    #[test]
    fn effective_corners_clamps_smaller_child_radius_to_enclosing_modal_and_popover() {
        let win = Win::new(0, 1, Rc::from("main#1"), Vec::new(), (1200.0, 800.0), None);
        let root = Ctx::root(
            crate::theme::of(false, None),
            (None, None),
            win,
            "main",
            None,
        );

        // Flush child inside a Modal inherits MODAL_INNER_CORNER even if its
        // own style asks for a smaller corner (e.g. corner: 4).
        let modal_child = root.in_modal(false).corners(0b1111);
        let expected_modal = crate::overlay::modal_inner_corner();
        assert_eq!(modal_child.round(), [expected_modal; 4]);
        assert_eq!(
            modal_child.effective_corners(Some(4.0)),
            [expected_modal; 4]
        );
        // A child larger than the modal's inner radius keeps its own larger radius.
        assert_eq!(modal_child.effective_corners(Some(40.0)), [40.0; 4]);

        // Unpadded grandchild inside a Stack(corner: 4) keeps the modal's corner.
        let grandchild = modal_child.rounding(Some(4.0), 0).corners(0b0011);
        assert_eq!(
            grandchild.round(),
            [expected_modal, expected_modal, 0.0, 0.0]
        );
        assert_eq!(
            grandchild.effective_corners(Some(4.0)),
            [expected_modal, expected_modal, 4.0, 4.0]
        );

        // Padded child clears all corners.
        let padded_grandchild = modal_child.rounding(Some(4.0), 0b1111).corners(0b1111);
        assert_eq!(padded_grandchild.round(), [0.0; 4]);
        assert_eq!(padded_grandchild.effective_corners(Some(4.0)), [4.0; 4]);

        // Popover panel child inherits POPUP_INNER_CORNER on flush edges only.
        let popover_top = root.in_popover().corners(0b0011);
        let expected_popup = crate::overlay::popup_inner_corner();
        assert_eq!(
            popover_top.effective_corners(Some(2.0)),
            [expected_popup, expected_popup, 2.0, 2.0]
        );
    }
}
