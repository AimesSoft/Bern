//! Native windows: instances and their drafts, page headers, the close
//! protocol and presentation facts.
//!
//! Every declared window is a libadwaita application window. An instance
//! registers with the session runtime when it opens and gets a generation
//! and an id such as `settings#2`; its drafts live in cells mirrored from
//! the runtime. Closing always runs the declared close check first, from
//! the title bar, Ctrl+W, a declared action or an external entry.

use crate::ctx::{BOUNDED_CACHE_CAP, BoundedLru, Page, PageScope};
use crate::host::{host, status, take, with_bytes};
use crate::protocol::{Value, Writer, decode, encode};
use crate::reactive::{Cell, Scope, batch, effect, on_cleanup, untrack};
use crate::text::tr;
use crate::{CloseCheck, Ctx, Done, Failure, Field, Parent, snapshot};
use adw::prelude::*;
use std::cell::{Cell as StdCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A close confirmation waiting for a decision.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PendingClose {
    pub(crate) id: String,
    pub(crate) message: String,
    pub(crate) can_save: bool,
    pub(crate) draft_revision: u64,
}

/// Outcome of a close request or decision, as the session catalog's
/// `CloseResult` describes it.
pub(crate) struct CloseResult {
    pub(crate) outcome: u32,
    pub(crate) window: String,
    pub(crate) confirmation: Option<String>,
    pub(crate) draft_revision: u64,
    pub(crate) decisions: Vec<u32>,
    pub(crate) message: Option<String>,
    pub(crate) reason: Option<String>,
}

pub(crate) const CLOSED: u32 = 0;
pub(crate) const REJECTED: u32 = 1;
pub(crate) const CONFIRMATION_REQUIRED: u32 = 2;

impl CloseResult {
    fn closed(window: &str, draft_revision: u64) -> Self {
        Self {
            outcome: CLOSED,
            window: window.to_string(),
            confirmation: None,
            draft_revision,
            decisions: vec![],
            message: None,
            reason: None,
        }
    }

    fn rejected(window: &str, draft_revision: u64, reason: String) -> Self {
        Self {
            outcome: REJECTED,
            reason: Some(reason),
            ..Self::closed(window, draft_revision)
        }
    }

    pub(crate) fn to_value(&self) -> Value {
        let text = |value: &Option<String>| match value {
            Some(value) => Value::some(Value::Text(value.clone())),
            None => Value::none(),
        };
        Value::Record(vec![
            Value::unit_variant(self.outcome),
            Value::Text(self.window.clone()),
            text(&self.confirmation),
            Value::Int(self.draft_revision as i64),
            Value::List(
                self.decisions
                    .iter()
                    .map(|decision| Value::unit_variant(*decision))
                    .collect(),
            ),
            text(&self.message),
            text(&self.reason),
        ])
    }
}

/// What the platform shows for a window, in the session catalog's terms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Facts {
    /// 0 visible, 1 minimized, 2 hidden.
    pub(crate) visibility: u8,
    /// 0 normal, 1 maximized, 2 full screen.
    pub(crate) size: u8,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) focused: bool,
    pub(crate) actions: u32,
}

/// Window actions, by their index in the session catalog. GTK 4 cannot
/// place windows, so `Move` (5) is never available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Activate = 0,
    Close = 1,
    Minimize = 2,
    Restore = 3,
    Maximize = 4,
    Resize = 6,
}

struct Wait {
    satisfied: Box<dyn Fn(&Facts) -> bool>,
    complete: Option<Done>,
}

/// Delay before trimming surfaces/lists of a parked reusable auxiliary window.
const WARM_WINDOW_TRIM_DELAY_MS: u64 = 300;
/// Maximum parked auxiliary windows kept warm for fast reopen.
const MAX_WARM_WINDOWS: usize = 4;

/// A window instance.
pub(crate) struct Win {
    pub(crate) kind: usize,
    pub(crate) generation: StdCell<u64>,
    pub(crate) id: RefCell<String>,
    pub(crate) key: String,
    cells: HashMap<usize, Vec<Cell<Value>>>,
    /// Persisted scroll offsets along the scroll axis for `ScrollView(restore_key:)`,
    /// bounded to `BOUNDED_CACHE_CAP` (256) LRU entries.
    pub(crate) scroll_offsets: RefCell<BoundedLru<String, f64>>,
    /// Lifecycle scope for reusable auxiliary windows (isolates hidden state
    /// and trims textures/virtualized lists after 300 ms).
    pub(crate) page_scope: Option<Rc<PageScope>>,
    warm_trim_timer: RefCell<Option<glib::SourceId>>,
    pub(crate) window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    pub(crate) pending: Cell<Option<PendingClose>>,
    allow_close: StdCell<bool>,
    pub(crate) scope: Scope,
    command: StdCell<bool>,
    minimize_requested: StdCell<bool>,
    waits: RefCell<Vec<Wait>>,
    dialog: RefCell<Option<adw::AlertDialog>>,
    report_queued: StdCell<bool>,
    closed: StdCell<bool>,
    /// The layer above the content where shared elements leave pictures of
    /// themselves.
    pub(crate) ghosts: gtk::Fixed,
    /// `window.idle`: no input for `idle_after` seconds.
    idle: Cell<bool>,
    /// `window.hovered`: pointer is inside this window (with optional leave delay).
    hovered: Cell<bool>,
    fullscreen: Cell<bool>,
    /// Direct touchscreen capability, not a touchpad or a layout breakpoint.
    touch: Cell<bool>,
    /// Whether rest counts toward `window.idle` (`idle_enabled`).
    idle_enabled: StdCell<bool>,
    /// The `idle_area`s of the window, each with its seconds.
    idle_areas: RefCell<Vec<(glib::WeakRef<gtk::Widget>, f64)>>,
    /// Where the mouse is, for `idle_area`s.
    mouse: StdCell<Mouse>,
    /// Starts the count toward `window.idle` again, with `idle_after`.
    idle_rest: RefCell<Option<Rc<dyn Fn()>>>,
    /// The layout size of the window's width.
    size: Cell<&'static str>,
    /// The width of the window's content: measured, or before the window
    /// is laid out the width it opens at. Layouts chosen by width go by it
    /// until they measure themselves.
    pub(crate) width: StdCell<f64>,
    /// `window.short`: the window is less tall than the compact breakpoint.
    short: Cell<bool>,
    /// The layer above the window's content where modals and palettes
    /// stand.
    pub(crate) overlay: gtk::Overlay,
    /// The window's content below that layer, kept from the focus while a
    /// modal stands above it.
    pub(crate) below: gtk::Widget,
    immersive: Cell<bool>,
    /// Latest reactive `keep_screen_on` value.
    keep_screen_on: StdCell<bool>,
    /// Active `GtkApplication::inhibit(..., IDLE, ...)` cookie (`0` when inactive).
    inhibit_cookie: StdCell<u32>,
    /// Target clamped width/height for dynamic sizing and bounds enforcement.
    target_width: StdCell<Option<i32>>,
    target_height: StdCell<Option<i32>>,
    /// Latest `always_on_top` value for re-application on map/realize under X11.
    always_on_top: StdCell<Option<bool>>,
    /// Latest reactive `hide_on_deactivate` value.
    hide_on_deactivate: StdCell<bool>,
    /// Latest reactive `snap_to_edges` value.
    snap_to_edges: StdCell<bool>,
    /// Active post-drag X11 edge-snap watcher timer, if any.
    snap_timer: RefCell<Option<glib::SourceId>>,
    /// Whether this window is currently hidden because the application deactivated.
    pub(crate) hidden_by_deactivate: StdCell<bool>,
    /// Debounced timer for persisting window width (`persist_frame`).
    persist_timer: RefCell<Option<glib::SourceId>>,
    /// Coalesces pending `set_default_size` applications.
    size_apply_queued: StdCell<bool>,
    /// Toolbar views whose top bars follow `chrome` and `immersive`.
    views: RefCell<Vec<glib::WeakRef<adw::ToolbarView>>>,
    shortcuts: RefCell<Vec<Shortcut>>,
    menu_bar_shortcuts: RefCell<Vec<Shortcut>>,
    menu_bar: RefCell<Option<glib::WeakRef<gtk::PopoverMenuBar>>>,
    modal_depth: StdCell<usize>,
    next_shortcut: StdCell<u64>,
    active_hold: RefCell<Option<ActiveHold>>,
    /// The `ShortcutInput` waiting for a key: it takes every key meanwhile,
    /// and no shortcut runs.
    pub(crate) recorder: RefCell<Option<Recorder>>,
}

impl Drop for Win {
    fn drop(&mut self) {
        if let Some(src) = self.snap_timer.borrow_mut().take() {
            src.remove();
        }
        let cookie = self.inhibit_cookie.replace(0);
        if cookie != 0
            && let Some(app) = host().application.get()
        {
            gtk::prelude::GtkApplicationExt::uninhibit(app, cookie);
        }
    }
}

struct ActiveHold {
    keycode: u32,
    token: u64,
    field: Field,
    run: Rc<dyn Fn()>,
    active: Option<Rc<dyn Fn() -> bool>>,
    held: Rc<StdCell<bool>>,
    timer: Rc<RefCell<Option<glib::SourceId>>>,
    quiet: bool,
}

/// What takes the next key a `ShortcutInput` records: its keys, or `None`
/// when the recording is cancelled.
pub(crate) type Recorder = Rc<dyn Fn(Option<String>)>;

/// Where the mouse is, for `idle_area`s: not known after a touch or a pen,
/// which do not rest over areas; outside the window; or at a point of the
/// window.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mouse {
    Unknown,
    Outside,
    At(f64, f64),
}

/// Whether the event a controller handles now comes from a mouse, a
/// touchpad or a trackpoint, rather than a finger or a pen.
fn from_mouse(controller: &impl IsA<gtk::EventController>) -> bool {
    use gtk::gdk::InputSource;
    let Some(event) = controller.current_event() else {
        return false;
    };
    !event.is_pointer_emulated()
        && event.device().is_some_and(|device| {
            matches!(
                device.source(),
                InputSource::Mouse | InputSource::Touchpad | InputSource::Trackpoint
            )
        })
}

/// A mounted shortcut: its token, keys and action, whether it takes
/// its keys now (always, without one), and whether it leaves `window.idle`
/// undisturbed.
struct Shortcut {
    token: u64,
    keys: KeySource,
    run: Rc<dyn Fn()>,
    active: Option<Rc<dyn Fn() -> bool>>,
    quiet: bool,
    hold: Option<(Field, f64)>,
}

/// The keys of a mounted shortcut: written out, or the text a shortcut
/// follows, read at each key press. A text that is empty or no shortcut
/// takes no keys.
#[derive(Clone)]
enum KeySource {
    Fixed(Keys),
    Bound(Rc<dyn Fn() -> String>),
}

impl KeySource {
    fn keys(&self) -> Option<Keys> {
        match self {
            KeySource::Fixed(keys) => Some(keys.clone()),
            KeySource::Bound(text) => {
                crate::protocol::shortcut::parse_shortcut(&untrack(|| text()))
                    .ok()
                    .map(|text| parse_keys(&text))
            }
        }
    }
}

/// What a key pressed for a `ShortcutInput` gives: `Some(None)` for
/// Escape, which leaves the shortcut, `Some(Some(""))` for Delete alone,
/// which clears it, the keys with their modifiers as Bern writes them, or
/// `None` for a modifier alone and keys Bern has no name for, which it
/// waits past.
fn recorded(
    typed: gtk::gdk::Key,
    unshifted: Option<gtk::gdk::Key>,
    state: gtk::gdk::ModifierType,
) -> Option<Option<String>> {
    use gtk::gdk::{Key, ModifierType};
    if typed == Key::Escape {
        return Some(None);
    }
    let shift = state.contains(ModifierType::SHIFT_MASK);
    let key = key_name(if shift {
        unshifted.unwrap_or(typed)
    } else {
        typed
    })?;
    let mut parts = Vec::new();
    if state.contains(ModifierType::CONTROL_MASK) {
        parts.push("cmd");
    }
    if state.contains(ModifierType::ALT_MASK) {
        parts.push("alt");
    }
    if shift {
        parts.push("shift");
    }
    if key == "delete" && parts.is_empty() {
        return Some(Some(String::new()));
    }
    parts.push(&key);
    crate::protocol::shortcut::parse_shortcut(&parts.join("+"))
        .ok()
        .map(Some)
}

/// How Linux writes a shortcut: `Ctrl+Shift+K`, `cmd` and `ctrl` both
/// Ctrl; "" for none.
pub(crate) fn shortcut_text(text: &str) -> String {
    let Ok(normal) = crate::protocol::shortcut::parse_shortcut(text) else {
        return String::new();
    };
    let parts: Vec<&str> = normal.split('+').collect();
    let key = parts.last().copied().unwrap_or_default();
    let shown = match key {
        "space" => tr("bern.shortcut.space"),
        "escape" => "Esc".into(),
        "return" => "Enter".into(),
        "tab" => "Tab".into(),
        "delete" => "Backspace".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "PgUp".into(),
        "pagedown" => "PgDn".into(),
        other => other.to_uppercase(),
    };
    let mut words: Vec<String> = Vec::new();
    if parts.contains(&"cmd") || parts.contains(&"ctrl") {
        words.push("Ctrl".into());
    }
    if parts.contains(&"alt") {
        words.push("Alt".into());
    }
    if parts.contains(&"shift") {
        words.push("Shift".into());
    }
    words.push(shown);
    words.join("+")
}

/// A keyboard shortcut: the modifiers and the key, lowercase.
#[derive(Clone, Debug, PartialEq)]
struct Keys {
    modifiers: gtk::gdk::ModifierType,
    key: String,
}

/// `cmd+shift+k` as modifiers and a key; `cmd` is Control here.
fn parse_keys(text: &str) -> Keys {
    let mut modifiers = gtk::gdk::ModifierType::empty();
    let mut key = String::new();
    for part in text.split('+') {
        match part {
            "cmd" | "ctrl" => modifiers |= gtk::gdk::ModifierType::CONTROL_MASK,
            "alt" => modifiers |= gtk::gdk::ModifierType::ALT_MASK,
            "shift" => modifiers |= gtk::gdk::ModifierType::SHIFT_MASK,
            other => key = other.to_string(),
        }
    }
    Keys { modifiers, key }
}

/// The name of a pressed key, as shortcuts write keys.
fn key_name(keyval: gtk::gdk::Key) -> Option<String> {
    use gtk::gdk::Key;
    let named = match keyval {
        Key::space => "space",
        Key::Escape => "escape",
        Key::Return | Key::KP_Enter => "return",
        Key::Tab | Key::ISO_Left_Tab => "tab",
        Key::BackSpace | Key::Delete => "delete",
        Key::Up => "up",
        Key::Down => "down",
        Key::Left => "left",
        Key::Right => "right",
        Key::Home => "home",
        Key::End => "end",
        Key::Page_Up => "pageup",
        Key::Page_Down => "pagedown",
        other => {
            return other
                .to_lower()
                .to_unicode()
                .filter(|c| !c.is_control())
                .map(|c| c.to_string());
        }
    };
    Some(named.to_string())
}

/// The shortcuts a key press stands for: the key it typed with the
/// modifiers held and, when Shift changed what the key types, also the key
/// Shift was held on, and the typed key without Shift. On a US layout
/// Ctrl+Shift+/ types `?`: it is `cmd+shift+/` and `cmd+?`.
fn pressed_keys(
    typed: gtk::gdk::Key,
    unshifted: Option<gtk::gdk::Key>,
    state: gtk::gdk::ModifierType,
) -> Vec<Keys> {
    use gtk::gdk::ModifierType;
    let Some(key) = key_name(typed) else {
        return Vec::new();
    };
    let modifiers = state
        & (ModifierType::CONTROL_MASK
            | ModifierType::ALT_MASK
            | ModifierType::SHIFT_MASK
            | ModifierType::SUPER_MASK);
    let mut pressed = Vec::new();
    if modifiers.contains(ModifierType::SHIFT_MASK)
        && let Some(base) = unshifted.and_then(key_name)
        && base != key
    {
        pressed.push(Keys {
            modifiers,
            key: base,
        });
        pressed.push(Keys {
            modifiers: modifiers - ModifierType::SHIFT_MASK,
            key: key.clone(),
        });
    }
    pressed.push(Keys { modifiers, key });
    pressed
}

/// The key `keycode` types without Shift, in the keyboard layout of the
/// event `keys` is handling.
fn unshifted_key(
    keys: &gtk::EventControllerKey,
    keycode: u32,
    state: gtk::gdk::ModifierType,
) -> Option<gtk::gdk::Key> {
    let display = keys.widget()?.display();
    let group = i32::try_from(keys.group()).ok()?;
    display
        .translate_key(keycode, state - gtk::gdk::ModifierType::SHIFT_MASK, group)
        .map(|(key, ..)| key)
}

struct ResolvedShortcut {
    token: u64,
    run: Rc<dyn Fn()>,
    active: Option<Rc<dyn Fn() -> bool>>,
    quiet: bool,
    hold: Option<(Field, f64)>,
}

/// Whether `focus` sits inside an open `GtkPopoverMenu` (dropdown/context/menu-bar menu).
fn focus_in_menu_popover(focus: Option<&gtk::Widget>) -> bool {
    let mut current = focus.cloned();
    while let Some(widget) = current {
        if widget.is::<gtk::PopoverMenu>() {
            return true;
        }
        current = widget.parent();
    }
    false
}

/// Whether `focus` sits inside any open `GtkPopover` (such as `PopoverButton`).
fn focus_in_popover(focus: Option<&gtk::Widget>) -> bool {
    let mut current = focus.cloned();
    while let Some(widget) = current {
        if widget.is::<gtk::Popover>() {
            return true;
        }
        current = widget.parent();
    }
    false
}

/// Whether `focus` (or an ancestor) has a `GtkEventControllerKey` whose
/// `GtkIMContext` currently holds an active IME preedit composition string.
fn has_active_preedit(focus: Option<&gtk::Widget>) -> bool {
    use gtk::gio::prelude::ListModelExt;
    use gtk::prelude::IMContextExt;
    let mut current = focus.cloned();
    while let Some(widget) = current {
        let controllers = widget.observe_controllers();
        for idx in 0..controllers.n_items() {
            if let Some(controller) = controllers
                .item(idx)
                .and_then(|obj| obj.downcast::<gtk::EventControllerKey>().ok())
                && let Some(im) = controller.im_context()
                && !im.preedit_string().0.is_empty()
            {
                return true;
            }
        }
        current = widget.parent();
    }
    false
}

/// Resolve the latest active shortcut matching `pressed` and report whether it
/// is `quiet`. Plain keys and standard text-editing shortcuts yield to a
/// focused text editor, while pure `escape` still matches so callers can close
/// inline inputs or panels (IME preedit and open popovers are guarded before
/// calling this).
fn resolve_shortcut(
    shortcuts: &[Shortcut],
    pressed: &[Keys],
    editing: bool,
) -> Option<ResolvedShortcut> {
    let found = shortcuts.iter().rev().find_map(|shortcut| {
        let keys = shortcut.keys.keys()?;
        (pressed.contains(&keys) && shortcut.active.as_ref().is_none_or(|active| active())).then(
            || {
                (
                    keys,
                    ResolvedShortcut {
                        token: shortcut.token,
                        run: Rc::clone(&shortcut.run),
                        active: shortcut.active.clone(),
                        quiet: shortcut.quiet,
                        hold: shortcut.hold,
                    },
                )
            },
        )
    })?;
    let plain = !found
        .0
        .modifiers
        .intersects(gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::ALT_MASK);
    let plain_escape = found.0.key == "escape"
        && !found.0.modifiers.intersects(
            gtk::gdk::ModifierType::CONTROL_MASK
                | gtk::gdk::ModifierType::ALT_MASK
                | gtk::gdk::ModifierType::SUPER_MASK
                | gtk::gdk::ModifierType::SHIFT_MASK,
        );
    let standard_text_edit = found.0.modifiers == gtk::gdk::ModifierType::CONTROL_MASK
        && matches!(
            found.0.key.to_ascii_lowercase().as_str(),
            "x" | "c" | "v" | "a"
        );
    if (plain || standard_text_edit) && !plain_escape && editing {
        return None;
    }
    Some(found.1)
}

/// Whether any active `quiet` shortcut includes the modifier `mask`.
fn has_quiet_modifier_in(shortcuts: &[Shortcut], mask: gtk::gdk::ModifierType) -> bool {
    shortcuts.iter().any(|shortcut| {
        shortcut.quiet
            && shortcut.active.as_ref().is_none_or(|active| active())
            && shortcut
                .keys
                .keys()
                .is_some_and(|keys| keys.modifiers.contains(mask))
    })
}

impl Win {
    pub(crate) fn generation(&self) -> u64 {
        self.generation.get()
    }

    pub(crate) fn id_string(&self) -> String {
        self.id.borrow().clone()
    }

    pub(crate) fn cell(&self, field: Field) -> Cell<Value> {
        self.cells
            .get(&field.session)
            .and_then(|cells| cells.get(field.field))
            .cloned()
            .unwrap_or_else(|| Cell::new(Value::Unit))
    }

    /// Write a draft field: the session runtime first, then the cell.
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
        let value = match (&value, ty) {
            (Value::Float(number), crate::protocol::Type::Int) => Value::Int(number.round() as i64),
            (Value::Int(number), crate::protocol::Type::Float) => Value::Float(*number as f64),
            _ => value,
        };
        let mut writer = Writer::new();
        encode(&value, ty, &host.def.types, &mut writer);
        let bytes = with_bytes(&writer.bytes, |ptr, len| {
            // SAFETY: the handle is live; the value bytes are valid for
            // this call.
            take(unsafe {
                bern_ffi::bern_session_set(
                    host.app(),
                    self.kind as u32,
                    self.generation(),
                    field.session as u32,
                    field.field as u32,
                    ptr,
                    len,
                )
            })
        });
        match status(&bytes) {
            Ok(_) => {
                self.cell(field).set(value);
                snapshot::schedule();
                true
            }
            Err(failure) => {
                eprintln!("bern: {}: {}", failure.code, failure.message);
                false
            }
        }
    }

    /// Show a failed command to the user.
    pub(crate) fn fail(&self, failure: &Failure) {
        let toast = adw::Toast::new(&format!(
            "{} — {}",
            tr("bern.alert.failed"),
            failure.message
        ));
        toast.set_timeout(6);
        self.toasts.add_toast(toast);
    }

    pub(crate) fn is_blocked(&self) -> bool {
        self.pending.peek().is_some()
    }

    /// Show a notice at the bottom of the window.
    pub(crate) fn show_toast(&self, toast: &adw::Toast) {
        self.toasts.add_toast(toast.clone());
    }

    /// UI state of the window, recording a dependency: `idle`, the layout
    /// size `compact`, `medium`, `expanded` or `large`, `short`, `tv`,
    /// never true: a GNOME desktop is not a television, and `keyboard`,
    /// always true: a desktop has one.
    pub(crate) fn state(&self, field: &str) -> Value {
        match field {
            "key" => Value::Text(self.key.clone()),
            "fullscreen" => Value::Bool(self.fullscreen.get()),
            "touch" => Value::Bool(self.touch.get()),
            "idle" => Value::Bool(self.idle.get()),
            "hovered" => Value::Bool(self.hovered.get()),
            "short" => Value::Bool(self.short.get()),
            "tv" => Value::Bool(false),
            "low_ram" => Value::Bool(false),
            "keyboard" | "menu_bar" => Value::Bool(true),
            size => Value::Bool(self.size.get() == size),
        }
    }

    /// A toolbar view of the window: its top bars follow `chrome` and hide
    /// while the window is immersive.
    pub(crate) fn chrome_view(self: &Rc<Self>, view: &adw::ToolbarView) {
        if self.def().unified {
            view.set_top_bar_style(adw::ToolbarStyle::Flat);
        }
        self.views.borrow_mut().push(view.downgrade());
        view.set_reveal_top_bars(!self.immersive.peek());
    }

    /// Run `run` on `keys` while the current scope lasts. The latest
    /// shortcut for keys wins.
    pub(crate) fn add_shortcut(
        self: &Rc<Self>,
        keys: &str,
        run: Rc<dyn Fn()>,
        active: Option<Rc<dyn Fn() -> bool>>,
        quiet: bool,
    ) {
        self.mount_shortcut(KeySource::Fixed(parse_keys(keys)), run, active, quiet, None);
    }

    pub(crate) fn add_shortcut_hold(
        self: &Rc<Self>,
        keys: &str,
        run: Rc<dyn Fn()>,
        active: Option<Rc<dyn Fn() -> bool>>,
        quiet: bool,
        hold: Option<(Field, f64)>,
    ) {
        self.mount_shortcut(KeySource::Fixed(parse_keys(keys)), run, active, quiet, hold);
    }

    /// Run `run` on the keys `text` names at each key press, while the
    /// current scope lasts.
    pub(crate) fn add_bound_shortcut(
        self: &Rc<Self>,
        text: Rc<dyn Fn() -> String>,
        run: Rc<dyn Fn()>,
        active: Option<Rc<dyn Fn() -> bool>>,
        quiet: bool,
    ) {
        self.mount_shortcut(KeySource::Bound(text), run, active, quiet, None);
    }

    pub(crate) fn add_bound_shortcut_hold(
        self: &Rc<Self>,
        text: Rc<dyn Fn() -> String>,
        run: Rc<dyn Fn()>,
        active: Option<Rc<dyn Fn() -> bool>>,
        quiet: bool,
        hold: Option<(Field, f64)>,
    ) {
        self.mount_shortcut(KeySource::Bound(text), run, active, quiet, hold);
    }

    fn cancel_hold(&self, only_token: Option<u64>) {
        let should_clear = self
            .active_hold
            .borrow()
            .as_ref()
            .is_some_and(|h| only_token.is_none_or(|t| h.token == t));
        if !should_clear {
            return;
        }
        if let Some(active) = self.active_hold.borrow_mut().take() {
            if let Some(source) = active.timer.borrow_mut().take() {
                source.remove();
            }
            if active.held.replace(false) {
                self.write(active.field, Value::Bool(false));
            }
        }
    }

    fn mount_shortcut(
        self: &Rc<Self>,
        keys: KeySource,
        run: Rc<dyn Fn()>,
        active: Option<Rc<dyn Fn() -> bool>>,
        quiet: bool,
        hold: Option<(Field, f64)>,
    ) {
        let token = self.next_shortcut.get();
        self.next_shortcut.set(token + 1);
        self.shortcuts.borrow_mut().push(Shortcut {
            token,
            keys,
            run,
            active,
            quiet,
            hold,
        });
        let win = Rc::downgrade(self);
        crate::reactive::on_cleanup(move || {
            if let Some(win) = win.upgrade() {
                win.cancel_hold(Some(token));
                win.shortcuts
                    .borrow_mut()
                    .retain(|candidate| candidate.token != token);
            }
        });
    }

    /// Track the window's menu bar so `Capture` shortcut dispatch yields while
    /// a menu-bar popover is open.
    pub(crate) fn set_menu_bar(&self, bar: &gtk::PopoverMenuBar) {
        *self.menu_bar.borrow_mut() = Some(bar.downgrade());
    }

    /// Replace the window's active `MenuBar` shortcuts, dispatched in the
    /// capture phase as a fallback after view-level shortcuts so focused
    /// buttons/menus do not swallow plain keys such as Space.
    pub(crate) fn set_menu_bar_shortcuts(&self, items: Vec<(String, Rc<dyn Fn()>)>) {
        let mut list = self.menu_bar_shortcuts.borrow_mut();
        list.clear();
        for (keys, run) in items {
            let token = self.next_shortcut.get();
            self.next_shortcut.set(token + 1);
            list.push(Shortcut {
                token,
                keys: KeySource::Fixed(parse_keys(&keys)),
                run,
                active: None,
                quiet: false,
                hold: None,
            });
        }
    }

    /// Track active in-window modals and alert dialogs so window/menubar
    /// capture shortcuts yield while a modal surface is presented.
    pub(crate) fn enter_modal(&self) {
        self.modal_depth
            .set(self.modal_depth.get().saturating_add(1));
    }

    pub(crate) fn leave_modal(&self) {
        self.modal_depth
            .set(self.modal_depth.get().saturating_sub(1));
    }

    /// The shortcut for a key press, given as [`pressed_keys`]: of those
    /// that take the keys now, the one mounted last, and whether it is `quiet`.
    fn shortcut_for(&self, pressed: &[Keys]) -> Option<ResolvedShortcut> {
        if self.modal_depth.get() > 0 || self.dialog.borrow().is_some() {
            return None;
        }
        if let Some(bar) = self
            .menu_bar
            .borrow()
            .as_ref()
            .and_then(glib::WeakRef::upgrade)
            && crate::menu_bar::is_popover_open(&bar)
        {
            return None;
        }
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        let popovers = crate::features::open_popovers(self.window.upcast_ref());
        if focus_in_menu_popover(focus.as_ref())
            || popovers.iter().any(|p| p.is::<gtk::PopoverMenu>())
        {
            return None;
        }
        let is_plain_escape = pressed
            .iter()
            .any(|k| k.key == "escape" && k.modifiers.is_empty());
        if is_plain_escape
            && (focus_in_popover(focus.as_ref())
                || !popovers.is_empty()
                || has_active_preedit(focus.as_ref()))
        {
            return None;
        }
        let editing = focus.as_ref().is_some_and(|focus| {
            focus.is::<gtk::Text>() || focus.is::<gtk::TextView>() || focus.is::<gtk::Editable>()
        });
        resolve_shortcut(&self.shortcuts.borrow(), pressed, editing)
            .or_else(|| resolve_shortcut(&self.menu_bar_shortcuts.borrow(), pressed, editing))
    }

    /// Whether any active `quiet` shortcut includes the modifier `mask`.
    fn has_quiet_modifier(&self, mask: gtk::gdk::ModifierType) -> bool {
        has_quiet_modifier_in(&self.shortcuts.borrow(), mask)
    }

    /// Notify idle tracking that a non-quiet key arrived.
    fn wake_idle(&self) {
        if let Some(rest) = self.idle_rest.borrow().as_ref().cloned() {
            rest();
        }
    }

    /// Input arrived: `window.idle` is false until the window rests again.
    fn rest(self: &Rc<Self>, seconds: f64, timer: &Rc<RefCell<Option<glib::SourceId>>>) {
        if self.idle.peek() {
            self.idle.set(false);
            snapshot::schedule();
        }
        if let Some(source) = timer.borrow_mut().take() {
            source.remove();
        }
        // While idling is off, rest counts for nothing.
        if !self.idle_enabled.get() {
            return;
        }
        let Some(wait) = self.idle_wait(seconds) else {
            return;
        };
        let win = Rc::downgrade(self);
        let done = Rc::clone(timer);
        *timer.borrow_mut() = Some(glib::timeout_add_local_once(
            Duration::from_secs_f64(wait.max(0.0)),
            move || {
                done.borrow_mut().take();
                // Waking the window can show controls under a still mouse:
                // it rests only if the mouse is over an area still, with no
                // popover or text editor open.
                if let Some(win) = win.upgrade()
                    && win.idle_wait(seconds).is_some()
                {
                    let editing = gtk::prelude::GtkWindowExt::focus(&win.window).is_some_and(|w| {
                        w.is::<gtk::Text>() || w.is::<gtk::TextView>() || w.is::<gtk::Editable>()
                    });
                    let popover =
                        !crate::features::open_popovers(win.window.upcast_ref()).is_empty();
                    if editing || popover {
                        if let Some(rest) = win.idle_rest.borrow().clone() {
                            rest();
                        }
                    } else {
                        win.idle.set(true);
                        snapshot::schedule();
                    }
                }
            },
        ));
    }

    /// How long the window waits before it rests: `seconds`; with
    /// `idle_area`s on screen and a mouse, the seconds of the area under
    /// the mouse, and none while it is over none or outside the window.
    fn idle_wait(&self, seconds: f64) -> Option<f64> {
        let areas: Vec<(gtk::Widget, f64)> = self
            .idle_areas
            .borrow()
            .iter()
            .filter_map(|(area, seconds)| area.upgrade().map(|area| (area, *seconds)))
            .filter(|(area, _)| area.is_mapped())
            .collect();
        if areas.is_empty() {
            return Some(seconds);
        }
        match self.mouse.get() {
            Mouse::Unknown | Mouse::Outside => Some(seconds),
            Mouse::At(x, y) => {
                // What takes the mouse there, as GTK picks it: a control
                // standing over an area takes it off the area.
                let mut hit = self.window.pick(x, y, gtk::PickFlags::DEFAULT);
                while let Some(widget) = hit {
                    if let Some((_, seconds)) = areas.iter().find(|(area, _)| *area == widget) {
                        return Some(*seconds);
                    }
                    hit = widget.parent();
                }
                None
            }
        }
    }

    /// `idle_area`: while `area` is on screen, a mouse lets the window
    /// rest only over it or another area, after `seconds`. Areas coming
    /// and going start the count again, as input does.
    pub(crate) fn watch_idle_area(self: &Rc<Self>, area: &gtk::Widget, seconds: f64) {
        self.idle_areas
            .borrow_mut()
            .push((area.downgrade(), seconds));
        let changed = {
            let win = Rc::downgrade(self);
            move || {
                // Once the change is in place, not while widgets are
                // built or taken down.
                let win = win.clone();
                glib::idle_add_local_once(move || {
                    let rest = win.upgrade().and_then(|win| win.idle_rest.borrow().clone());
                    if let Some(rest) = rest {
                        rest();
                    }
                });
            }
        };
        let mapped = changed.clone();
        area.connect_map(move |_| mapped());
        let unmapped = changed.clone();
        area.connect_unmap(move |_| unmapped());
        let win = Rc::downgrade(self);
        let gone = area.downgrade();
        on_cleanup(move || {
            if let Some(win) = win.upgrade() {
                let gone = gone.upgrade();
                win.idle_areas.borrow_mut().retain(|(area, _)| {
                    area.upgrade()
                        .is_some_and(|area| Some(&area) != gone.as_ref())
                });
            }
            changed();
        });
    }

    pub(crate) fn def(&self) -> &'static crate::WindowDef {
        &host().def.windows[self.kind]
    }

    pub(crate) fn kind_id(&self) -> &'static str {
        self.def().id
    }

    fn resizable(&self) -> bool {
        self.window.is_resizable() && self.def().resizable != crate::WindowResizable::None
    }

    fn schedule_apply_size(self: &Rc<Self>) {
        if self.size_apply_queued.replace(true) {
            return;
        }
        let win = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(win) = win.upgrade() else { return };
            win.size_apply_queued.set(false);
            if win.closed.get() {
                return;
            }
            let def = win.def();
            let raw_w = win
                .target_width
                .get()
                .or_else(|| {
                    let w = win.window.width();
                    (w > 0).then_some(w)
                })
                .or_else(|| def.width.map(|w| w.round() as i32));
            let w = raw_w
                .map(|v| clamp_dimension(f64::from(v), def.min_width, def.max_width).round() as i32)
                .unwrap_or(-1);
            let h = win
                .target_height
                .get()
                .or_else(|| {
                    let h = win.window.height();
                    (h > 0).then_some(h)
                })
                .or_else(|| def.height.map(|h| h.round() as i32))
                .unwrap_or(-1);
            win.window.set_default_size(w, h);
        });
    }

    fn schedule_persist_size(self: &Rc<Self>, width: f64, height: Option<f64>) {
        if !self.def().persist_frame || !width.is_finite() || width <= 0.0 {
            return;
        }
        if let Some(source) = self.persist_timer.borrow_mut().take() {
            source.remove();
        }
        let win = Rc::downgrade(self);
        *self.persist_timer.borrow_mut() = Some(glib::timeout_add_local_once(
            Duration::from_millis(250),
            move || {
                let Some(win) = win.upgrade() else { return };
                win.persist_timer.borrow_mut().take();
                if win.window.is_maximized() || win.window.is_fullscreen() {
                    return;
                }
                save_persisted_size(host().def.bundle_id, win.def(), width, height);
            },
        ));
    }

    pub(crate) fn sync_keep_screen_on(&self) {
        let want = self.should_inhibit_idle();
        let current = self.inhibit_cookie.get();
        if want && current == 0 {
            if let Some(app) = host().application.get() {
                let cookie = gtk::prelude::GtkApplicationExt::inhibit(
                    app,
                    Some(&self.window),
                    gtk::ApplicationInhibitFlags::IDLE,
                    Some("Keeping screen awake"),
                );
                self.inhibit_cookie.set(cookie);
            }
        } else if !want && current != 0 {
            self.inhibit_cookie.set(0);
            if let Some(app) = host().application.get() {
                gtk::prelude::GtkApplicationExt::uninhibit(app, current);
            }
        }
    }

    fn should_inhibit_idle(&self) -> bool {
        if self.closed.get()
            || !self.keep_screen_on.get()
            || !self.window.is_visible()
            || !self.window.is_active()
        {
            return false;
        }
        let state = self
            .window
            .surface()
            .and_then(|surface| surface.downcast::<gtk::gdk::Toplevel>().ok())
            .map(|toplevel| toplevel.state())
            .unwrap_or(gtk::gdk::ToplevelState::empty());
        !state.contains(gtk::gdk::ToplevelState::MINIMIZED)
            && !state.contains(gtk::gdk::ToplevelState::SUSPENDED)
    }

    pub(crate) fn facts(&self) -> Facts {
        let window = &self.window;
        let state = window
            .surface()
            .and_then(|surface| surface.downcast::<gtk::gdk::Toplevel>().ok())
            .map(|toplevel| toplevel.state())
            .unwrap_or(gtk::gdk::ToplevelState::empty());
        let minimized = state.contains(gtk::gdk::ToplevelState::MINIMIZED)
            || (self.minimize_requested.get()
                && state.contains(gtk::gdk::ToplevelState::SUSPENDED));
        let visibility = if !window.is_visible() {
            2
        } else if minimized {
            1
        } else {
            0
        };
        let size = if window.is_fullscreen() {
            2
        } else if window.is_maximized() {
            1
        } else {
            0
        };
        // The window's own size, without the shadow its surface includes.
        let (width, height) = (window.width() as f64, window.height() as f64);
        let mut actions = (1 << Action::Activate as u32) | (1 << Action::Close as u32);
        if visibility == 0 {
            actions |= 1 << Action::Minimize as u32;
        }
        if visibility == 1 || size != 0 {
            actions |= 1 << Action::Restore as u32;
        }
        if self.resizable() && size == 0 {
            actions |= (1 << Action::Maximize as u32) | (1 << Action::Resize as u32);
        }
        Facts {
            visibility,
            size,
            width,
            height,
            focused: window.is_active(),
            actions,
        }
    }

    /// Report the current facts to the session runtime, then finish the
    /// presentation commands they satisfy.
    pub(crate) fn report(self: &Rc<Self>) {
        if self.closed.get() {
            return;
        }
        let facts = self.facts();
        if facts.visibility == 0 {
            self.minimize_requested.set(false);
        }
        // SAFETY: the handle is live while the application runs.
        unsafe {
            bern_ffi::bern_window_facts(
                host().app(),
                self.kind as u32,
                self.generation(),
                if self.command.get() { 0 } else { 1 },
                facts.visibility,
                facts.size,
                0.0,
                0.0,
                facts.width,
                facts.height,
                facts.focused as u8,
                facts.actions,
            )
        };
        let finished: Vec<Wait> = {
            let mut waits = self.waits.borrow_mut();
            let (done, waiting): (Vec<_>, Vec<_>) =
                waits.drain(..).partition(|wait| (wait.satisfied)(&facts));
            *waits = waiting;
            done
        };
        for mut wait in finished {
            if let Some(complete) = wait.complete.take() {
                complete(Ok(()));
            }
        }
        if self.waits.borrow().is_empty() {
            self.command.set(false);
        }
    }

    /// Report facts once after the current changes settle.
    pub(crate) fn schedule_report(self: &Rc<Self>) {
        if self.report_queued.replace(true) {
            return;
        }
        let win = Rc::clone(self);
        glib::idle_add_local_once(move || {
            win.report_queued.set(false);
            win.report();
        });
    }

    /// Perform a presentation change and finish `complete` once the facts
    /// show it, or with `ui_timeout` after five seconds.
    fn perform(
        self: &Rc<Self>,
        change: impl FnOnce(&adw::ApplicationWindow),
        satisfied: impl Fn(&Facts) -> bool + 'static,
        complete: Done,
    ) {
        self.command.set(true);
        self.waits.borrow_mut().push(Wait {
            satisfied: Box::new(satisfied),
            complete: Some(complete),
        });
        change(&self.window);
        self.schedule_report();
        let win = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_secs(5), move || {
            let Some(win) = win.upgrade() else { return };
            win.report();
            let expired: Vec<Wait> = win.waits.borrow_mut().drain(..).collect();
            for mut wait in expired {
                if let Some(complete) = wait.complete.take() {
                    complete(Err(Failure::new(
                        "ui_timeout",
                        "the window system did not report the change in time; the outcome is unknown",
                    )));
                }
            }
            win.command.set(false);
        });
    }
}

struct Manager {
    windows: RefCell<Vec<Rc<Win>>>,
    warm_pool: RefCell<Vec<Rc<Win>>>,
    quit_pending: StdCell<bool>,
}

const PANEL_DEACTIVATE_REOPEN_GUARD: Duration = Duration::from_millis(350);

thread_local! {
    static MANAGER: Manager = const {
        Manager {
            windows: RefCell::new(Vec::new()),
            warm_pool: RefCell::new(Vec::new()),
            quit_pending: StdCell::new(false),
        }
    };
    static DEACTIVATE_CHECK_QUEUED: StdCell<bool> = const { StdCell::new(false) };
    /// Monotonic timestamp when a `StatusItem(panel:)` window was hidden by
    /// application deactivation, used to swallow a tray click that caused that
    /// deactivation instead of immediately reopening the panel.
    static LAST_PANEL_DEACTIVATE_DISMISS: StdCell<Option<Instant>> = const { StdCell::new(None) };
}

fn swallow_recent_panel_deactivate_dismiss() -> bool {
    LAST_PANEL_DEACTIVATE_DISMISS.with(|ts| {
        ts.take()
            .is_some_and(|at| at.elapsed() < PANEL_DEACTIVATE_REOPEN_GUARD)
    })
}

/// Restore any windows hidden when the application deactivated, without
/// stealing focus from whichever window just became active.
fn restore_hidden_on_deactivate() {
    for candidate in all() {
        if !candidate.closed.get() && candidate.hidden_by_deactivate.replace(false) {
            candidate.window.set_visible(true);
        }
    }
}

/// Defer an application-wide deactivation check to the next main-loop tick so
/// switching focus between two windows of this app never hides tool windows.
fn schedule_deactivate_check() {
    let already_queued = DEACTIVATE_CHECK_QUEUED.with(|queued| queued.replace(true));
    if already_queued {
        return;
    }
    glib::idle_add_local_once(|| {
        DEACTIVATE_CHECK_QUEUED.with(|queued| queued.set(false));
        let windows = all();
        let any_active = windows
            .iter()
            .any(|candidate| !candidate.closed.get() && candidate.window.is_active());
        if any_active {
            return;
        }
        let status_panel = crate::status::panel_kind();
        for candidate in windows {
            if !candidate.closed.get()
                && candidate.hide_on_deactivate.get()
                && !candidate.hidden_by_deactivate.get()
                && !candidate.is_blocked()
                && candidate.window.is_visible()
            {
                if status_panel == Some(candidate.kind_id()) {
                    candidate.window.set_visible(false);
                    candidate.schedule_report();
                    LAST_PANEL_DEACTIVATE_DISMISS.with(|ts| ts.set(Some(Instant::now())));
                } else {
                    candidate.hidden_by_deactivate.set(true);
                    candidate.window.set_visible(false);
                }
            }
        }
    });
}

pub(crate) fn all() -> Vec<Rc<Win>> {
    MANAGER.with(|manager| manager.windows.borrow().clone())
}

pub(crate) fn named(id: &str) -> Result<Rc<Win>, Failure> {
    all()
        .into_iter()
        .find(|win| *win.id.borrow() == id)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{id}`")))
}

pub(crate) fn named_keyed(kind_id: &str, key: &str) -> Result<Rc<Win>, Failure> {
    all()
        .into_iter()
        .find(|win| win.kind_id() == kind_id && win.key == key)
        .ok_or_else(|| {
            Failure::new(
                "target_not_found",
                format!("no open window `{kind_id}` for key `{key}`"),
            )
        })
}

pub(crate) fn default_window() -> Result<Rc<Win>, Failure> {
    let open = all();
    open.iter()
        .find(|win| win.window.is_active())
        .or_else(|| open.first())
        .cloned()
        .ok_or_else(|| Failure::new("target_not_found", "no open window"))
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, u32::from);
        let b2 = chunk.get(2).copied().map_or(0, u32::from);
        let v = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((v >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((v >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((v >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(v & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub(crate) fn screenshot(win: &Rc<Win>) -> Result<crate::protocol::Value, Failure> {
    let win_id = win.id_string();
    let w = win.window.width();
    let h = win.window.height();
    if w <= 0 || h <= 0 {
        return Err(Failure::new(
            "capture_failed",
            format!("`{win_id}` has empty bounds"),
        ));
    }
    let scale = f64::from(win.window.scale_factor().max(1));
    let paintable = gtk::WidgetPaintable::new(Some(&win.window));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, f64::from(w), f64::from(h));
    let node = snapshot.to_node().ok_or_else(|| {
        Failure::new(
            "capture_failed",
            format!("`{win_id}` produced an empty render node"),
        )
    })?;
    let renderer = win
        .window
        .native()
        .and_then(|native| native.renderer())
        .ok_or_else(|| {
            Failure::new(
                "capture_failed",
                format!("`{win_id}` has no active GSK renderer"),
            )
        })?;
    let bounds = gtk::graphene::Rect::new(0.0, 0.0, w as f32, h as f32);
    let texture = renderer.render_texture(&node, Some(&bounds));
    let png = texture.save_to_png_bytes();
    let data = encode_base64(png.as_ref());
    Ok(crate::protocol::Value::Record(vec![
        crate::protocol::Value::Text(win_id),
        crate::protocol::Value::Int(i64::from(texture.width())),
        crate::protocol::Value::Int(i64::from(texture.height())),
        crate::protocol::Value::Float(scale),
        crate::protocol::Value::Text("image/png".into()),
        crate::protocol::Value::Optional(None),
        crate::protocol::Value::Optional(Some(Box::new(crate::protocol::Value::Text(data)))),
    ]))
}

fn instance_of(kind: usize) -> Option<Rc<Win>> {
    all().into_iter().find(|win| win.kind == kind)
}

fn instance_of_keyed(kind: usize, key: &str) -> Option<Rc<Win>> {
    all()
        .into_iter()
        .find(|win| win.kind == kind && win.key == key)
}

fn find_by_kind_and_key(kind_id: &str, key: &str) -> Option<Rc<Win>> {
    let open = all();
    open.iter()
        .find(|win| win.kind_id() == kind_id && win.key == key)
        .or_else(|| {
            if key.is_empty() {
                open.iter().find(|win| win.kind_id() == kind_id)
            } else {
                None
            }
        })
        .cloned()
}

/// A page header: an optional leading menu bar slot, a back button while
/// something can go back, leading/trailing page tools, and the innermost
/// title or title widget.
pub(crate) fn header_with_leading(
    page: &Rc<Page>,
    fallback: Option<Rc<dyn Fn() -> String>>,
    leading_menu: Option<&gtk::Box>,
) -> adw::HeaderBar {
    let header = adw::HeaderBar::new();
    let hide_empty_title = leading_menu.is_some();
    if let Some(slot) = leading_menu {
        header.pack_start(slot);
    }
    let back = gtk::Button::from_icon_name("go-previous-symbolic");
    back.add_css_class("flat");
    header.pack_start(&back);
    header.pack_start(&page.leading_tools);
    let clicked = Rc::clone(page);
    back.connect_clicked(move |_| {
        if let Some(back) = clicked.back() {
            back();
        }
    });
    header.pack_end(&page.tools);
    let title = adw::WindowTitle::new("", "");
    let page = Rc::clone(page);
    let shown = header.clone();
    effect(move || {
        page.version.track();
        crate::widgets::set_tooltip_text_gated(&back, Some(&tr("bern.navigation.back")));
        back.set_visible(page.back().is_some());
        match page.title_widget() {
            Some(widget) => {
                if hide_empty_title {
                    shown.set_show_title(true);
                }
                if shown.title_widget().as_ref() != Some(&widget) {
                    shown.set_title_widget(Some(&widget));
                }
            }
            None => {
                let text = page
                    .title()
                    .or_else(|| fallback.as_ref().map(|fallback| fallback()))
                    .unwrap_or_default();
                if hide_empty_title && text.is_empty() {
                    shown.set_show_title(false);
                    if shown.title_widget().is_some() {
                        shown.set_title_widget(None::<&gtk::Widget>);
                    }
                } else {
                    if hide_empty_title {
                        shown.set_show_title(true);
                    }
                    title.set_title(&text);
                    if shown.title_widget().as_ref() != Some(title.upcast_ref()) {
                        shown.set_title_widget(Some(&title));
                    }
                }
            }
        }
    });
    header
}

/// The size a window opens at, before it is laid out: its declared size
/// within the largest monitor, unbounded where neither says.
pub(crate) fn opening_size(
    declared: (Option<f64>, Option<f64>),
    monitors: &[(f64, f64)],
) -> (f64, f64) {
    let largest = |side: fn(&(f64, f64)) -> f64| {
        monitors
            .iter()
            .map(side)
            .reduce(f64::max)
            .unwrap_or(f64::INFINITY)
    };
    (
        declared
            .0
            .unwrap_or(f64::INFINITY)
            .min(largest(|monitor| monitor.0)),
        declared
            .1
            .unwrap_or(f64::INFINITY)
            .min(largest(|monitor| monitor.1)),
    )
}

/// The sizes of the display's monitors.
fn monitor_sizes() -> Vec<(f64, f64)> {
    let Some(display) = gtk::gdk::Display::default() else {
        return Vec::new();
    };
    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|index| monitors.item(index).and_downcast::<gtk::gdk::Monitor>())
        .map(|monitor| {
            let geometry = monitor.geometry();
            (f64::from(geometry.width()), f64::from(geometry.height()))
        })
        .collect()
}

/// Generation, id and draft cells of a new window instance.
type Instance = (u64, String, HashMap<usize, Vec<Cell<Value>>>);

fn decode_instance(bytes: &[u8]) -> Result<Instance, Failure> {
    let host = host();
    let mut reader = status(bytes)?;
    let malformed = |error: crate::protocol::CodecError| Failure::new("invalid_reply", error.0);
    let generation = reader.u64().map_err(malformed)?;
    let id = reader.text().map_err(malformed)?;
    let slots = reader.u32().map_err(malformed)?;
    let mut cells = HashMap::new();
    for _ in 0..slots {
        let session = reader.u32().map_err(malformed)? as usize;
        let def = host
            .def
            .sessions
            .get(session)
            .ok_or_else(|| Failure::new("invalid_reply", "unknown session type"))?;
        let mut values = Vec::new();
        for (_, ty, _) in &def.fields {
            values.push(Cell::new(
                decode(ty, &host.def.types, &mut reader).map_err(malformed)?,
            ));
        }
        cells.insert(session, values);
    }
    Ok((generation, id, cells))
}

/// Whether a window kind mounts the `WindowSet`'s `MenuBar`. Only the primary
/// standard window carries the window-hosted menu bar; secondary, dialog,
/// utility, settings, borderless, and attached windows do not.
fn window_has_menu_bar(app: &crate::AppDef, def: &crate::WindowDef) -> bool {
    app.menu_bar.is_some()
        && def.id == app.primary
        && !def.dialog
        && !def.utility
        && !def.settings
        && !def.borderless
        && def.attach_to.is_none()
}

/// Builds the window's vertical content stack: a zero-height width probe, an
/// optional top menu-bar/fallback slot, and a dedicated `body` box for
/// `Parent::of_window`. Isolating `body` keeps `Parent::add`'s prepend at
/// index 0 from pushing the probe or menu bar to the bottom of the window.
fn build_window_content(
    probe: &gtk::DrawingArea,
    top_slot: Option<&gtk::Widget>,
) -> (gtk::Box, gtk::Box) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);
    content.append(probe);
    if let Some(slot) = top_slot {
        content.append(slot);
    }
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.set_vexpand(true);
    content.append(&body);
    (content, body)
}

/// Routes a unified window's `PopoverMenuBar` between the outer header bar,
/// an inner container's native header bar slot (such as `SplitView`), and the
/// top fallback slot, hiding every inactive slot cleanly.
fn sync_unified_menu_bar(
    menu_bar: &gtk::PopoverMenuBar,
    header_slot: &gtk::Box,
    fallback_slot: &gtk::Box,
    split_slot: Option<&gtk::Box>,
    header_hidden: bool,
    hidden_by_immersive: bool,
) {
    let target: &gtk::Box = if !header_hidden {
        header_slot
    } else if let Some(slot) = split_slot {
        slot
    } else {
        fallback_slot
    };
    if menu_bar.parent().as_ref() != Some(target.upcast_ref()) {
        if let Some(parent) = menu_bar.parent().and_downcast::<gtk::Box>() {
            parent.remove(menu_bar);
            parent.set_visible(false);
        }
        target.append(menu_bar);
    }
    let visible = !hidden_by_immersive;
    header_slot.set_visible(visible && target == header_slot);
    fallback_slot.set_visible(visible && target == fallback_slot);
    if let Some(slot) = split_slot {
        slot.set_visible(visible && target == slot);
    }
    menu_bar.set_visible(visible);
}

fn clamp_dimension(value: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    let mut clamped = if value.is_finite() { value } else { 1.0 };
    if let Some(min) = min.filter(|v| v.is_finite()) {
        clamped = clamped.max(min);
    }
    if let Some(max) = max.filter(|v| v.is_finite()) {
        clamped = clamped.min(max);
    }
    clamped.max(1.0)
}

pub(crate) fn state_base_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        return std::path::PathBuf::from(dir);
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return std::path::PathBuf::from(home).join(".local/state");
    }
    glib::user_data_dir()
}

fn frame_store_path(bundle_id: &str) -> std::path::PathBuf {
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
    state_base_dir()
        .join("bern")
        .join(folder)
        .join("window-frames.json")
}

fn allows_persisted_height(def: &crate::WindowDef) -> bool {
    def.dynamic_height.is_none()
        && matches!(
            def.resizable,
            crate::WindowResizable::Both | crate::WindowResizable::Vertical
        )
}

fn load_persisted_width_from(
    path: &std::path::Path,
    window_id: &str,
    min_width: Option<f64>,
    max_width: Option<f64>,
) -> Option<f64> {
    let text = std::fs::read_to_string(path).ok()?;
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).ok()?;
    let width = map.get(window_id)?.get("width")?.as_f64()?;
    if !width.is_finite() || width <= 0.0 {
        return None;
    }
    Some(clamp_dimension(width, min_width, max_width))
}

fn load_persisted_height_from(
    path: &std::path::Path,
    window_id: &str,
    min_height: Option<f64>,
    max_height: Option<f64>,
) -> Option<f64> {
    let text = std::fs::read_to_string(path).ok()?;
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).ok()?;
    let height = map.get(window_id)?.get("height")?.as_f64()?;
    if !height.is_finite() || height <= 0.0 {
        return None;
    }
    Some(clamp_dimension(height, min_height, max_height))
}

fn save_persisted_size_to(
    path: &std::path::Path,
    window_id: &str,
    width: f64,
    min_width: Option<f64>,
    max_width: Option<f64>,
    height: Option<f64>,
    min_height: Option<f64>,
    max_height: Option<f64>,
) {
    if !width.is_finite() || width <= 0.0 {
        return;
    }
    let clamped_w = clamp_dimension(width, min_width, max_width).round();
    let mut map: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut entry = map
        .get(window_id)
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    entry.insert("width".into(), serde_json::Value::from(clamped_w));
    if let Some(h) = height.filter(|h| h.is_finite() && *h > 0.0) {
        let clamped_h = clamp_dimension(h, min_height, max_height).round();
        entry.insert("height".into(), serde_json::Value::from(clamped_h));
    }
    map.insert(window_id.to_string(), serde_json::Value::Object(entry));
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(serialized) = serde_json::to_string_pretty(&serde_json::Value::Object(map)) {
        let _ = std::fs::write(path, serialized);
    }
}

fn save_persisted_width_to(
    path: &std::path::Path,
    window_id: &str,
    width: f64,
    min_width: Option<f64>,
    max_width: Option<f64>,
) {
    save_persisted_size_to(path, window_id, width, min_width, max_width, None, None, None);
}

fn load_persisted_width(bundle_id: &str, def: &crate::WindowDef) -> Option<f64> {
    let path = frame_store_path(bundle_id);
    load_persisted_width_from(&path, def.id, def.min_width, def.max_width)
}

fn load_persisted_height(bundle_id: &str, def: &crate::WindowDef) -> Option<f64> {
    if !allows_persisted_height(def) {
        return None;
    }
    let path = frame_store_path(bundle_id);
    load_persisted_height_from(&path, def.id, def.min_height, def.max_height)
}

fn save_persisted_size(
    bundle_id: &str,
    def: &crate::WindowDef,
    width: f64,
    height: Option<f64>,
) {
    let path = frame_store_path(bundle_id);
    let effective_h = if allows_persisted_height(def) {
        height
    } else {
        None
    };
    save_persisted_size_to(
        &path,
        def.id,
        width,
        def.min_width,
        def.max_width,
        effective_h,
        def.min_height,
        def.max_height,
    );
}

fn apply_backdrop_class(widget: &impl IsA<gtk::Widget>, value: &str) {
    widget.remove_css_class("bern-backdrop-default");
    widget.remove_css_class("bern-backdrop-acrylic");
    widget.remove_css_class("bern-backdrop-solid");
    match value {
        "acrylic" | "material" => widget.add_css_class("bern-backdrop-acrylic"),
        "solid" => widget.add_css_class("bern-backdrop-solid"),
        _ => widget.add_css_class("bern-backdrop-default"),
    }
}

fn apply_appearance_class(widget: &impl IsA<gtk::Widget>, value: &str) {
    widget.remove_css_class("bern-force-dark");
    widget.remove_css_class("bern-force-light");
    widget.remove_css_class("bern-appearance-dark");
    widget.remove_css_class("bern-appearance-light");
    match value {
        "dark" => {
            crate::theme::use_part(true);
            widget.add_css_class("bern-force-dark");
            widget.add_css_class("bern-appearance-dark");
        }
        "light" => {
            crate::theme::use_part(false);
            widget.add_css_class("bern-force-light");
            widget.add_css_class("bern-appearance-light");
        }
        _ => {}
    }
    crate::theme::notify_changed();
}

const RESIZE_EDGE_PX: f64 = 6.0;

pub(crate) fn resize_edge(
    resizable: crate::WindowResizable,
    borderless: bool,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Option<gtk::gdk::SurfaceEdge> {
    use crate::WindowResizable;
    use gtk::gdk::SurfaceEdge;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let left = x <= RESIZE_EDGE_PX;
    let right = x >= (width - RESIZE_EDGE_PX).max(0.0);
    let top = y <= RESIZE_EDGE_PX;
    let bottom = y >= (height - RESIZE_EDGE_PX).max(0.0);
    match resizable {
        WindowResizable::None => None,
        WindowResizable::Horizontal => {
            if left {
                Some(SurfaceEdge::West)
            } else if right {
                Some(SurfaceEdge::East)
            } else {
                None
            }
        }
        WindowResizable::Vertical => {
            if top {
                Some(SurfaceEdge::North)
            } else if bottom {
                Some(SurfaceEdge::South)
            } else {
                None
            }
        }
        WindowResizable::Both if borderless => match (left, right, top, bottom) {
            (true, _, true, _) => Some(SurfaceEdge::NorthWest),
            (_, true, true, _) => Some(SurfaceEdge::NorthEast),
            (true, _, _, true) => Some(SurfaceEdge::SouthWest),
            (_, true, _, true) => Some(SurfaceEdge::SouthEast),
            (true, _, _, _) => Some(SurfaceEdge::West),
            (_, true, _, _) => Some(SurfaceEdge::East),
            (_, _, true, _) => Some(SurfaceEdge::North),
            (_, _, _, true) => Some(SurfaceEdge::South),
            _ => None,
        },
        WindowResizable::Both => None,
    }
}

fn resize_cursor_name(edge: gtk::gdk::SurfaceEdge) -> &'static str {
    use gtk::gdk::SurfaceEdge;
    match edge {
        SurfaceEdge::West | SurfaceEdge::East => "ew-resize",
        SurfaceEdge::North | SurfaceEdge::South => "ns-resize",
        SurfaceEdge::NorthWest | SurfaceEdge::SouthEast => "nwse-resize",
        SurfaceEdge::NorthEast | SurfaceEdge::SouthWest => "nesw-resize",
        _ => "default",
    }
}

/// Whether `widget` (or one of its ancestors inside the window) is an
/// interactive control that must not start a borderless background drag.
pub(crate) fn is_interactive_widget(widget: &gtk::Widget) -> bool {
    let mut current = Some(widget.clone());
    while let Some(w) = current {
        if w.is::<gtk::Window>() {
            break;
        }
        if w.is::<gtk::Button>()
            || w.is::<gtk::MenuButton>()
            || w.is::<gtk::Switch>()
            || w.is::<gtk::CheckButton>()
            || w.is::<gtk::Scale>()
            || w.is::<gtk::SpinButton>()
            || w.is::<gtk::DropDown>()
            || w.is::<gtk::Editable>()
            || w.is::<gtk::TextView>()
            || w.is::<gtk::Scrollbar>()
            || w.is::<gtk::ScrolledWindow>()
            || w.is::<gtk::ListBox>()
            || w.is::<gtk::ListBoxRow>()
            || w.is::<gtk::ListView>()
            || w.is::<gtk::GridView>()
            || w.is::<gtk::Popover>()
            || w.is::<adw::ActionRow>()
            || w.is::<adw::SwitchRow>()
            || w.is::<adw::ComboRow>()
            || w.is::<adw::EntryRow>()
            || w.has_css_class("bern-content-button")
            || w.has_css_class("bern-control-group")
        {
            return true;
        }
        if let Some(label) = w.downcast_ref::<gtk::Label>()
            && label.is_selectable()
        {
            return true;
        }
        current = w.parent();
    }
    false
}

/// Best-effort EWMH `_NET_WM_STATE` (`ABOVE`, `SKIP_TASKBAR`, `SKIP_PAGER`)
/// on X11 via runtime symbol lookup without link-time X11 dependencies;
/// degrades gracefully to a no-op on Wayland or non-X11 displays.
#[cfg(unix)]
fn apply_x11_wm_state(
    window: &adw::ApplicationWindow,
    always_on_top: Option<bool>,
    skip_taskbar: bool,
) {
    if always_on_top.is_none() && !skip_taskbar {
        return;
    }
    let display = gtk::prelude::WidgetExt::display(window);
    if !display.type_().name().contains("X11") {
        return;
    }
    let Some(surface) = window.surface() else {
        return;
    };
    if !surface.type_().name().contains("X11") {
        return;
    }

    type GetXDisplay = unsafe extern "C" fn(*mut libc::c_void) -> *mut libc::c_void;
    type GetXid = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_ulong;
    type XInternAtomFn =
        unsafe extern "C" fn(*mut libc::c_void, *const libc::c_char, libc::c_int) -> libc::c_ulong;
    type XDefaultRootWindowFn = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_ulong;
    type XSendEventFn = unsafe extern "C" fn(
        *mut libc::c_void,
        libc::c_ulong,
        libc::c_int,
        libc::c_long,
        *mut libc::c_void,
    ) -> libc::c_int;
    type XFlushFn = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_int;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct XClientMessageEvent {
        type_: libc::c_int,
        serial: libc::c_ulong,
        send_event: libc::c_int,
        display: *mut libc::c_void,
        window: libc::c_ulong,
        message_type: libc::c_ulong,
        format: libc::c_int,
        data: [libc::c_long; 5],
    }

    #[repr(C)]
    union XEvent {
        client: XClientMessageEvent,
        _pad: [libc::c_long; 24],
    }

    unsafe fn sym(name: &std::ffi::CStr) -> Option<*mut libc::c_void> {
        let ptr = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
        (!ptr.is_null()).then_some(ptr)
    }

    // SAFETY: Symbols are resolved from already-loaded GTK4 / Xlib libraries in
    // this process only when both display and surface are GdkX11 objects.
    unsafe {
        let (
            Some(get_xdisplay_ptr),
            Some(get_xid_ptr),
            Some(intern_atom_ptr),
            Some(default_root_ptr),
            Some(send_event_ptr),
            Some(flush_ptr),
        ) = (
            sym(c"gdk_x11_display_get_xdisplay"),
            sym(c"gdk_x11_surface_get_xid"),
            sym(c"XInternAtom"),
            sym(c"XDefaultRootWindow"),
            sym(c"XSendEvent"),
            sym(c"XFlush"),
        )
        else {
            return;
        };

        let get_xdisplay = std::mem::transmute::<*mut libc::c_void, GetXDisplay>(get_xdisplay_ptr);
        let get_xid = std::mem::transmute::<*mut libc::c_void, GetXid>(get_xid_ptr);
        let x_intern_atom =
            std::mem::transmute::<*mut libc::c_void, XInternAtomFn>(intern_atom_ptr);
        let x_default_root =
            std::mem::transmute::<*mut libc::c_void, XDefaultRootWindowFn>(default_root_ptr);
        let x_send_event = std::mem::transmute::<*mut libc::c_void, XSendEventFn>(send_event_ptr);
        let x_flush = std::mem::transmute::<*mut libc::c_void, XFlushFn>(flush_ptr);

        let xdisplay = get_xdisplay(display.as_ptr().cast());
        let xid = get_xid(surface.as_ptr().cast());
        if xdisplay.is_null() || xid == 0 {
            return;
        }
        let wm_state = x_intern_atom(xdisplay, c"_NET_WM_STATE".as_ptr(), 0);
        if wm_state == 0 {
            return;
        }
        let root = x_default_root(xdisplay);
        const CLIENT_MESSAGE: libc::c_int = 33;
        const SUBSTRUCTURE_NOTIFY_MASK: libc::c_long = 1 << 19;
        const SUBSTRUCTURE_REDIRECT_MASK: libc::c_long = 1 << 20;
        let mask = SUBSTRUCTURE_REDIRECT_MASK | SUBSTRUCTURE_NOTIFY_MASK;

        let send_state = |action: libc::c_long, atom1: libc::c_ulong, atom2: libc::c_ulong| {
            if atom1 == 0 {
                return;
            }
            let mut event = XEvent { _pad: [0; 24] };
            event.client = XClientMessageEvent {
                type_: CLIENT_MESSAGE,
                serial: 0,
                send_event: 1,
                display: xdisplay,
                window: xid,
                message_type: wm_state,
                format: 32,
                data: [action, atom1 as libc::c_long, atom2 as libc::c_long, 1, 0],
            };
            x_send_event(
                xdisplay,
                root,
                0,
                mask,
                std::ptr::from_mut(&mut event).cast(),
            );
        };

        if let Some(above) = always_on_top {
            let atom = x_intern_atom(xdisplay, c"_NET_WM_STATE_ABOVE".as_ptr(), 0);
            send_state(if above { 1 } else { 0 }, atom, 0);
        }
        if skip_taskbar {
            let taskbar = x_intern_atom(xdisplay, c"_NET_WM_STATE_SKIP_TASKBAR".as_ptr(), 0);
            let pager = x_intern_atom(xdisplay, c"_NET_WM_STATE_SKIP_PAGER".as_ptr(), 0);
            send_state(1, taskbar, pager);
        }
        x_flush(xdisplay);
    }
}

#[cfg(not(unix))]
fn apply_x11_wm_state(
    _window: &adw::ApplicationWindow,
    _always_on_top: Option<bool>,
    _skip_taskbar: bool,
) {
}

/// Pure edge-snapping calculation shared across platforms and unit tests.
pub(crate) fn compute_snapped_origin(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    work: (i32, i32, i32, i32),
    full: (i32, i32, i32, i32),
    threshold: i32,
) -> Option<(i32, i32)> {
    if w <= 0 || h <= 0 || threshold <= 0 {
        return None;
    }
    let snap_axis = |value: i32, targets: [i32; 4]| -> i32 {
        let mut best = value;
        let mut best_dist = threshold + 1;
        for target in targets {
            let dist = (value - target).abs();
            if dist < best_dist {
                best_dist = dist;
                best = target;
            }
        }
        best
    };
    let nx = snap_axis(x, [work.0, full.0, work.2 - w, full.2 - w]);
    let ny = snap_axis(y, [work.1, full.1, work.3 - h, full.3 - h]);
    (nx != x || ny != y).then_some((nx, ny))
}

#[cfg(unix)]
enum X11SnapResult {
    Defer,
    Done,
}

/// Attempt to snap a borderless window to X11 monitor/work-area edges once the
/// primary mouse button is released. Degrades to a no-op on Wayland or when
/// Xlib symbols are unavailable.
#[cfg(unix)]
fn try_snap_x11_window(window: &adw::ApplicationWindow) -> X11SnapResult {
    if window.is_fullscreen() || window.is_maximized() {
        return X11SnapResult::Done;
    }
    let display = gtk::prelude::WidgetExt::display(window);
    if !display.type_().name().contains("X11") {
        return X11SnapResult::Done;
    }
    let Some(surface) = window.surface() else {
        return X11SnapResult::Done;
    };
    if !surface.type_().name().contains("X11") {
        return X11SnapResult::Done;
    }

    #[repr(C, align(8))]
    struct XWindowAttributes {
        x: libc::c_int,
        y: libc::c_int,
        width: libc::c_int,
        height: libc::c_int,
        _pad: [u8; 256],
    }

    type GetXDisplay = unsafe extern "C" fn(*mut libc::c_void) -> *mut libc::c_void;
    type GetXid = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_ulong;
    type XDefaultRootWindowFn = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_ulong;
    type XDefaultScreenFn = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_int;
    type XDisplayWidthFn = unsafe extern "C" fn(*mut libc::c_void, libc::c_int) -> libc::c_int;
    type XDisplayHeightFn = unsafe extern "C" fn(*mut libc::c_void, libc::c_int) -> libc::c_int;
    type XQueryPointerFn = unsafe extern "C" fn(
        *mut libc::c_void,
        libc::c_ulong,
        *mut libc::c_ulong,
        *mut libc::c_ulong,
        *mut libc::c_int,
        *mut libc::c_int,
        *mut libc::c_int,
        *mut libc::c_int,
        *mut libc::c_uint,
    ) -> libc::c_int;
    type XGetWindowAttributesFn = unsafe extern "C" fn(
        *mut libc::c_void,
        libc::c_ulong,
        *mut XWindowAttributes,
    ) -> libc::c_int;
    type XTranslateCoordinatesFn = unsafe extern "C" fn(
        *mut libc::c_void,
        libc::c_ulong,
        libc::c_ulong,
        libc::c_int,
        libc::c_int,
        *mut libc::c_int,
        *mut libc::c_int,
        *mut libc::c_ulong,
    ) -> libc::c_int;
    type XInternAtomFn =
        unsafe extern "C" fn(*mut libc::c_void, *const libc::c_char, libc::c_int) -> libc::c_ulong;
    type XGetWindowPropertyFn = unsafe extern "C" fn(
        *mut libc::c_void,
        libc::c_ulong,
        libc::c_ulong,
        libc::c_long,
        libc::c_long,
        libc::c_int,
        libc::c_ulong,
        *mut libc::c_ulong,
        *mut libc::c_int,
        *mut libc::c_ulong,
        *mut libc::c_ulong,
        *mut *mut u8,
    ) -> libc::c_int;
    type XFreeFn = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_int;
    type XMoveWindowFn = unsafe extern "C" fn(
        *mut libc::c_void,
        libc::c_ulong,
        libc::c_int,
        libc::c_int,
    ) -> libc::c_int;
    type XFlushFn = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_int;

    const BUTTON1_MASK: libc::c_uint = 1 << 8;
    const MOD1_MASK: libc::c_uint = 1 << 3;
    const XA_CARDINAL: libc::c_ulong = 6;

    unsafe fn sym(name: &std::ffi::CStr) -> Option<*mut libc::c_void> {
        let ptr = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
        (!ptr.is_null()).then_some(ptr)
    }

    // SAFETY: Symbols are resolved from already-loaded GTK4 / Xlib libraries in
    // this process only when both display and surface are GdkX11 objects.
    unsafe {
        let (
            Some(get_xdisplay_p),
            Some(get_xid_p),
            Some(root_p),
            Some(screen_p),
            Some(dw_p),
            Some(dh_p),
            Some(query_p),
            Some(attr_p),
            Some(trans_p),
            Some(move_p),
            Some(flush_p),
        ) = (
            sym(c"gdk_x11_display_get_xdisplay"),
            sym(c"gdk_x11_surface_get_xid"),
            sym(c"XDefaultRootWindow"),
            sym(c"XDefaultScreen"),
            sym(c"XDisplayWidth"),
            sym(c"XDisplayHeight"),
            sym(c"XQueryPointer"),
            sym(c"XGetWindowAttributes"),
            sym(c"XTranslateCoordinates"),
            sym(c"XMoveWindow"),
            sym(c"XFlush"),
        )
        else {
            return X11SnapResult::Done;
        };

        let get_xdisplay = std::mem::transmute::<*mut libc::c_void, GetXDisplay>(get_xdisplay_p);
        let get_xid = std::mem::transmute::<*mut libc::c_void, GetXid>(get_xid_p);
        let x_root = std::mem::transmute::<*mut libc::c_void, XDefaultRootWindowFn>(root_p);
        let x_screen = std::mem::transmute::<*mut libc::c_void, XDefaultScreenFn>(screen_p);
        let x_dw = std::mem::transmute::<*mut libc::c_void, XDisplayWidthFn>(dw_p);
        let x_dh = std::mem::transmute::<*mut libc::c_void, XDisplayHeightFn>(dh_p);
        let x_query = std::mem::transmute::<*mut libc::c_void, XQueryPointerFn>(query_p);
        let x_attr = std::mem::transmute::<*mut libc::c_void, XGetWindowAttributesFn>(attr_p);
        let x_trans = std::mem::transmute::<*mut libc::c_void, XTranslateCoordinatesFn>(trans_p);
        let x_move = std::mem::transmute::<*mut libc::c_void, XMoveWindowFn>(move_p);
        let x_flush = std::mem::transmute::<*mut libc::c_void, XFlushFn>(flush_p);

        let xdisplay = get_xdisplay(display.as_ptr().cast());
        let xid = get_xid(surface.as_ptr().cast());
        if xdisplay.is_null() || xid == 0 {
            return X11SnapResult::Done;
        }
        let root = x_root(xdisplay);
        let mut root_ret = 0;
        let mut child_ret = 0;
        let mut ptr_rx = 0;
        let mut ptr_ry = 0;
        let mut ptr_wx = 0;
        let mut ptr_wy = 0;
        let mut mask = 0;
        if x_query(
            xdisplay,
            root,
            &mut root_ret,
            &mut child_ret,
            &mut ptr_rx,
            &mut ptr_ry,
            &mut ptr_wx,
            &mut ptr_wy,
            &mut mask,
        ) != 0
        {
            if (mask & BUTTON1_MASK) != 0 {
                return X11SnapResult::Defer;
            }
            if (mask & MOD1_MASK) != 0 {
                return X11SnapResult::Done;
            }
        }
        let mut attrs = std::mem::MaybeUninit::<XWindowAttributes>::zeroed();
        if x_attr(xdisplay, xid, attrs.as_mut_ptr()) == 0 {
            return X11SnapResult::Done;
        }
        let attrs = attrs.assume_init();
        let mut rx = 0;
        let mut ry = 0;
        let mut child = 0;
        if x_trans(xdisplay, xid, root, 0, 0, &mut rx, &mut ry, &mut child) == 0 {
            return X11SnapResult::Done;
        }
        let scale = window.scale_factor().max(1);
        let mut full = {
            let screen_idx = x_screen(xdisplay);
            let fw = x_dw(xdisplay, screen_idx);
            let fh = x_dh(xdisplay, screen_idx);
            if fw <= 0 || fh <= 0 {
                return X11SnapResult::Done;
            }
            (0, 0, fw, fh)
        };
        let cx = rx + attrs.width / 2;
        let cy = ry + attrs.height / 2;
        let monitors = display.monitors();
        for idx in 0..monitors.n_items() {
            if let Some(obj) = monitors.item(idx)
                && let Ok(mon) = obj.downcast::<gtk::gdk::Monitor>()
            {
                let g = mon.geometry();
                let ms = mon.scale_factor().max(1);
                let mx0 = g.x() * ms;
                let my0 = g.y() * ms;
                let mx1 = mx0 + g.width() * ms;
                let my1 = my0 + g.height() * ms;
                if cx >= mx0 && cx < mx1 && cy >= my0 && cy < my1 {
                    full = (mx0, my0, mx1, my1);
                    break;
                }
            }
        }
        let mut work = full;
        if let (Some(intern_p), Some(get_prop_p), Some(free_p)) = (
            sym(c"XInternAtom"),
            sym(c"XGetWindowProperty"),
            sym(c"XFree"),
        ) {
            let x_intern = std::mem::transmute::<*mut libc::c_void, XInternAtomFn>(intern_p);
            let x_get_prop =
                std::mem::transmute::<*mut libc::c_void, XGetWindowPropertyFn>(get_prop_p);
            let x_free = std::mem::transmute::<*mut libc::c_void, XFreeFn>(free_p);
            let atom = x_intern(xdisplay, c"_NET_WORKAREA".as_ptr(), 1);
            if atom != 0 {
                let mut actual_type = 0;
                let mut actual_format = 0;
                let mut nitems = 0;
                let mut bytes_after = 0;
                let mut data: *mut u8 = std::ptr::null_mut();
                if x_get_prop(
                    xdisplay,
                    root,
                    atom,
                    0,
                    4,
                    0,
                    XA_CARDINAL,
                    &mut actual_type,
                    &mut actual_format,
                    &mut nitems,
                    &mut bytes_after,
                    &mut data,
                ) == 0
                    && !data.is_null()
                {
                    if actual_format == 32 && nitems >= 4 {
                        let vals = std::slice::from_raw_parts(data as *const libc::c_long, 4);
                        let wx0 = vals[0] as i32;
                        let wy0 = vals[1] as i32;
                        let wx1 = wx0 + vals[2] as i32;
                        let wy1 = wy0 + vals[3] as i32;
                        let ix0 = full.0.max(wx0);
                        let iy0 = full.1.max(wy0);
                        let ix1 = full.2.min(wx1);
                        let iy1 = full.3.min(wy1);
                        if ix1 > ix0 && iy1 > iy0 {
                            work = (ix0, iy0, ix1, iy1);
                        }
                    }
                    x_free(data.cast());
                }
            }
        }
        let threshold = (14 * scale).max(8);
        if let Some((nx, ny)) =
            compute_snapped_origin(rx, ry, attrs.width, attrs.height, work, full, threshold)
        {
            x_move(xdisplay, xid, nx, ny);
            x_flush(xdisplay);
        }
        X11SnapResult::Done
    }
}

/// Watch for release of an X11 interactive move and snap the borderless window
/// to screen/work-area edges if `snap_to_edges` is active. Safely no-ops on
/// Wayland and non-Unix platforms.
pub(crate) fn schedule_x11_edge_snap_after_drag(win: &Rc<Win>) {
    #[cfg(unix)]
    {
        if win.closed.get() || !win.def().borderless || !win.snap_to_edges.get() {
            return;
        }
        let display = gtk::prelude::WidgetExt::display(&win.window);
        if !display.type_().name().contains("X11") {
            return;
        }
        if let Some(prev) = win.snap_timer.borrow_mut().take() {
            prev.remove();
        }
        let weak = Rc::downgrade(win);
        let remaining = StdCell::new(750u32);
        let source = glib::timeout_add_local(std::time::Duration::from_millis(40), move || {
            let Some(win) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if win.closed.get() || !win.snap_to_edges.get() {
                win.snap_timer.borrow_mut().take();
                return glib::ControlFlow::Break;
            }
            let left = remaining.get();
            if left == 0 {
                win.snap_timer.borrow_mut().take();
                return glib::ControlFlow::Break;
            }
            remaining.set(left - 1);
            match try_snap_x11_window(&win.window) {
                X11SnapResult::Defer => glib::ControlFlow::Continue,
                X11SnapResult::Done => {
                    win.snap_timer.borrow_mut().take();
                    glib::ControlFlow::Break
                }
            }
        });
        *win.snap_timer.borrow_mut() = Some(source);
    }
    #[cfg(not(unix))]
    {
        let _ = win;
    }
}

fn watch_hover(win: &Rc<Win>, leave_delay: Option<f64>) {
    let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);

    let enter_win = Rc::downgrade(win);
    let enter_timer = Rc::clone(&timer);
    motion.connect_enter(move |_, _, _| {
        if let Some(source) = enter_timer.borrow_mut().take() {
            source.remove();
        }
        if let Some(win) = enter_win.upgrade()
            && !win.hovered.peek()
        {
            win.hovered.set(true);
        }
    });

    let move_win = Rc::downgrade(win);
    let move_timer = Rc::clone(&timer);
    motion.connect_motion(move |_, _, _| {
        if let Some(source) = move_timer.borrow_mut().take() {
            source.remove();
        }
        if let Some(win) = move_win.upgrade()
            && !win.hovered.peek()
        {
            win.hovered.set(true);
        }
    });

    let leave_win = Rc::downgrade(win);
    let leave_timer = Rc::clone(&timer);
    let delay = leave_delay.filter(|d| d.is_finite() && *d > 0.0);
    motion.connect_leave(move |_| {
        if let Some(source) = leave_timer.borrow_mut().take() {
            source.remove();
        }
        if let Some(seconds) = delay {
            let win_ref = leave_win.clone();
            let done = Rc::clone(&leave_timer);
            *leave_timer.borrow_mut() = Some(glib::timeout_add_local_once(
                Duration::from_secs_f64(seconds),
                move || {
                    done.borrow_mut().take();
                    if let Some(win) = win_ref.upgrade() {
                        let popover_open =
                            !crate::features::open_popovers(win.window.upcast_ref()).is_empty();
                        if !popover_open && win.hovered.peek() {
                            win.hovered.set(false);
                        }
                    }
                },
            ));
        } else if let Some(win) = leave_win.upgrade() {
            let popover_open = !crate::features::open_popovers(win.window.upcast_ref()).is_empty();
            if !popover_open && win.hovered.peek() {
                win.hovered.set(false);
            }
        }
    });

    win.window.add_controller(motion);
    let ended = Rc::clone(&timer);
    win.scope.on_dispose(move || {
        if let Some(source) = ended.borrow_mut().take() {
            source.remove();
        }
    });
}

fn should_install_borderless_background_drag(def: &crate::WindowDef) -> bool {
    def.borderless && !def.has_drag_area
}

fn install_borderless_interactions(win: &Rc<Win>) {
    let def = win.def();
    let needs_edge_resize = def.borderless && def.resizable != crate::WindowResizable::None
        || matches!(
            def.resizable,
            crate::WindowResizable::Horizontal | crate::WindowResizable::Vertical
        );
    if !def.borderless && !needs_edge_resize {
        return;
    }

    if needs_edge_resize {
        let resizable = def.resizable;
        let borderless = def.borderless;
        let resize_cursor_active = Rc::new(StdCell::new(false));
        let cursor_motion = gtk::EventControllerMotion::new();
        cursor_motion.set_propagation_phase(gtk::PropagationPhase::Capture);
        let win_move = Rc::downgrade(win);
        let active_move = Rc::clone(&resize_cursor_active);
        cursor_motion.connect_motion(move |_, x, y| {
            let Some(win) = win_move.upgrade() else {
                return;
            };
            if (win.immersive.peek() && win.idle.peek())
                || crate::motion::is_widget_cursor_hidden(&win.window)
            {
                active_move.set(false);
                return;
            }
            let edge = resize_edge(
                resizable,
                borderless,
                x,
                y,
                f64::from(win.window.width()),
                f64::from(win.window.height()),
            );
            match edge {
                Some(edge) => {
                    active_move.set(true);
                    win.window
                        .set_cursor_from_name(Some(resize_cursor_name(edge)));
                }
                None => {
                    if active_move.replace(false) {
                        win.window.set_cursor_from_name(None);
                    }
                }
            }
        });
        let win_leave = Rc::downgrade(win);
        let active_leave = Rc::clone(&resize_cursor_active);
        cursor_motion.connect_leave(move |_| {
            let Some(win) = win_leave.upgrade() else {
                return;
            };
            if active_leave.replace(false)
                && !(win.immersive.peek() && win.idle.peek())
                && !crate::motion::is_widget_cursor_hidden(&win.window)
            {
                win.window.set_cursor_from_name(None);
            }
        });
        win.window.add_controller(cursor_motion);

        let resize_click = gtk::GestureClick::new();
        resize_click.set_propagation_phase(gtk::PropagationPhase::Capture);
        resize_click.set_button(gtk::gdk::BUTTON_PRIMARY);
        let win_resize = Rc::downgrade(win);
        resize_click.connect_pressed(move |gesture, _, x, y| {
            let Some(win) = win_resize.upgrade() else {
                return;
            };
            let Some(edge) = resize_edge(
                resizable,
                borderless,
                x,
                y,
                f64::from(win.window.width()),
                f64::from(win.window.height()),
            ) else {
                return;
            };
            let Some(surface) = win.window.surface() else {
                return;
            };
            let Ok(toplevel) = surface.downcast::<gtk::gdk::Toplevel>() else {
                return;
            };
            gesture.set_state(gtk::EventSequenceState::Claimed);
            toplevel.begin_resize(
                edge,
                gesture.device().as_ref(),
                gesture.current_button() as i32,
                x,
                y,
                gesture.current_event_time(),
            );
        });
        win.window.add_controller(resize_click);
    }

    if should_install_borderless_background_drag(def) {
        let resizable = def.resizable;
        let drag_click = gtk::GestureClick::new();
        drag_click.set_button(gtk::gdk::BUTTON_PRIMARY);
        let win_drag = Rc::downgrade(win);
        drag_click.connect_pressed(move |gesture, _, x, y| {
            let Some(win) = win_drag.upgrade() else {
                return;
            };
            if resize_edge(
                resizable,
                true,
                x,
                y,
                f64::from(win.window.width()),
                f64::from(win.window.height()),
            )
            .is_some()
            {
                return;
            }
            if let Some(picked) = win.window.pick(x, y, gtk::PickFlags::DEFAULT)
                && is_interactive_widget(&picked)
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
                    x,
                    y,
                    gesture.current_event_time(),
                );
                schedule_x11_edge_snap_after_drag(&win);
            }
        });
        win.window.add_controller(drag_click);
    }
}

fn mount_attached_windows(win: &Rc<Win>, edge: crate::AttachEdge, container: &gtk::Box) {
    let host_id = win.def().id;
    let attached_defs: Vec<&'static crate::WindowDef> = host()
        .def
        .windows
        .iter()
        .filter(|w| w.attach_to == Some(host_id) && w.attach_edge == Some(edge))
        .collect();
    for attached in attached_defs {
        let revealer = gtk::Revealer::new();
        revealer.set_transition_duration(160);
        revealer.set_transition_type(match edge {
            crate::AttachEdge::Top => gtk::RevealerTransitionType::SlideUp,
            crate::AttachEdge::Bottom => gtk::RevealerTransitionType::SlideDown,
        });
        revealer.set_hexpand(true);
        revealer.set_vexpand(false);
        revealer.add_css_class("bern-attached-revealer");

        let slot = gtk::Box::new(gtk::Orientation::Vertical, 0);
        slot.add_css_class("bern-attached-bar");
        slot.set_overflow(gtk::Overflow::Hidden);
        slot.set_hexpand(true);
        slot.set_vexpand(false);
        let gap = attached.attach_gap.round().max(0.0) as i32;
        let inset = attached.attach_inset.round().max(0.0) as i32;
        slot.set_margin_start(inset);
        slot.set_margin_end(inset);
        match edge {
            crate::AttachEdge::Top => slot.set_margin_bottom(gap),
            crate::AttachEdge::Bottom => slot.set_margin_top(gap),
        }
        if attached.pass_through {
            slot.set_can_target(false);
        }
        if attached.no_activate {
            slot.set_can_focus(false);
        }
        if let Some(h) = attached.height {
            let clamped =
                clamp_dimension(h, attached.min_height, attached.max_height).round() as i32;
            slot.set_size_request(-1, clamped);
        } else if let Some(min_h) = attached.min_height {
            slot.set_size_request(-1, min_h.round().max(1.0) as i32);
        }

        let attached_ctx = Ctx::for_attached(Rc::clone(win), attached.id);
        if let Some(backdrop) = attached.backdrop {
            let at = attached_ctx.clone();
            let styled = slot.clone();
            effect(move || apply_backdrop_class(&styled, &backdrop(&at)));
        }
        if let Some(appearance) = attached.appearance {
            let at = attached_ctx.clone();
            let styled = slot.clone();
            effect(move || apply_appearance_class(&styled, &appearance(&at)));
        }
        if let Some(dynamic_height) = attached.dynamic_height {
            let at = attached_ctx.clone();
            let sized = slot.clone();
            let (min_h, max_h) = (attached.min_height, attached.max_height);
            let win_resize = Rc::downgrade(win);
            effect(move || {
                let h = clamp_dimension(dynamic_height(&at), min_h, max_h).round() as i32;
                sized.set_size_request(-1, h);
                if let Some(win) = win_resize.upgrade() {
                    win.schedule_apply_size();
                }
            });
        }
        (attached.render)(&Parent::of_window(&slot), &attached_ctx);
        revealer.set_child(Some(&slot));

        if let Some(shown_fn) = attached.shown {
            let at = attached_ctx.clone();
            let rev = revealer.clone();
            let win_resize = Rc::downgrade(win);
            effect(move || {
                let visible = shown_fn(&at);
                rev.set_reveal_child(visible);
                if !visible && let Some(win) = win_resize.upgrade() {
                    win.schedule_apply_size();
                }
            });
            let win_settled = Rc::downgrade(win);
            revealer.connect_child_revealed_notify(move |rev| {
                if !rev.is_child_revealed()
                    && !rev.reveals_child()
                    && let Some(win) = win_settled.upgrade()
                {
                    win.schedule_apply_size();
                }
            });
        } else {
            revealer.set_reveal_child(true);
        }
        container.append(&revealer);
    }
}

/// Whether a window kind is eligible for hot reuse across close/reopen.
fn can_hot_reuse(def: &crate::WindowDef, primary_id: &str, all_defs: &[crate::WindowDef]) -> bool {
    def.reusable
        && def.id != primary_id
        && def.attach_to.is_none()
        && def.overlay.is_none()
        && !def.multi
        && !def.dialog
        && !all_defs.iter().any(|other| other.attach_to == Some(def.id))
}

fn take_warm(kind: usize) -> Option<Rc<Win>> {
    MANAGER.with(|manager| {
        let mut pool = manager.warm_pool.borrow_mut();
        let pos = pool.iter().position(|win| win.kind == kind)?;
        Some(pool.remove(pos))
    })
}

fn destroy_parked_win(win: &Rc<Win>) {
    if let Some(source) = win.warm_trim_timer.borrow_mut().take() {
        source.remove();
    }
    if let Some(source) = win.persist_timer.borrow_mut().take() {
        source.remove();
    }
    if let Some(source) = win.snap_timer.borrow_mut().take() {
        source.remove();
    }
    if let Some(scope) = &win.page_scope {
        scope.set_shown(false);
    }
    win.scope.dispose();
    win.window.destroy();
}

/// Destroy all parked hot-reusable auxiliary windows (called when the primary
/// window closes or the application shuts down).
pub(crate) fn destroy_warm_pool() {
    let parked: Vec<Rc<Win>> =
        MANAGER.with(|manager| manager.warm_pool.borrow_mut().drain(..).collect());
    for win in parked {
        destroy_parked_win(&win);
    }
}

/// Open a window of `kind`, or show the one already open. Returns the
/// instance id.
pub(crate) fn open(kind_id: &str) -> Result<String, Failure> {
    open_keyed(kind_id, "")
}

/// Open a window of `kind` for `key` (or show the matching open instance).
/// Returns the instance id.
pub(crate) fn open_keyed(kind_id: &str, key: &str) -> Result<String, Failure> {
    let host = host();
    let kind = host
        .def
        .windows
        .iter()
        .position(|window| window.id == kind_id)
        .ok_or_else(|| Failure::new("target_not_found", format!("no window kind `{kind_id}`")))?;
    let def = &host.def.windows[kind];
    // Attached windows live inside their host window's revealer slots, never
    // as standalone windows, and never count toward active window exit checks.
    if def.attach_to.is_some() {
        return Ok(String::new());
    }
    let effective_key = if def.multi { key } else { "" };
    if let Some(existing) = instance_of_keyed(kind, effective_key) {
        existing.hidden_by_deactivate.set(false);
        existing.window.set_visible(true);
        if !def.no_activate {
            existing.window.present();
        }
        return Ok(existing.id_string());
    }
    if effective_key.is_empty()
        && let Some(warm) = take_warm(kind)
    {
        if let Some(source) = warm.warm_trim_timer.borrow_mut().take() {
            source.remove();
        }
        // SAFETY: the handle is live while the application runs.
        let bytes = take(unsafe { bern_ffi::bern_window_opened(host.app(), kind as u32) });
        let (generation, id, new_cells) = match decode_instance(&bytes) {
            Ok(instance) => instance,
            Err(failure) => {
                destroy_parked_win(&warm);
                return Err(failure);
            }
        };
        warm.generation.set(generation);
        *warm.id.borrow_mut() = id.clone();
        warm.closed.set(false);
        warm.allow_close.set(false);
        warm.hidden_by_deactivate.set(false);
        warm.pending.set(None);
        batch(|| {
            for (session_idx, fresh_values) in new_cells {
                if let Some(existing_cells) = warm.cells.get(&session_idx) {
                    for (cell, fresh) in existing_cells.iter().zip(fresh_values) {
                        cell.set(fresh.peek());
                    }
                }
            }
            if let Some(scope) = &warm.page_scope {
                scope.set_shown(true);
                scope.restore();
            }
        });
        MANAGER.with(|manager| manager.windows.borrow_mut().push(Rc::clone(&warm)));
        if def.no_activate {
            warm.window.set_visible(true);
        } else {
            warm.window.present();
        }
        warm.schedule_report();
        snapshot::schedule();
        return Ok(id);
    }
    let application = host.application.get().expect("application").clone();
    let bytes = if effective_key.is_empty() {
        // SAFETY: the handle is live while the application runs.
        take(unsafe { bern_ffi::bern_window_opened(host.app(), kind as u32) })
    } else {
        // SAFETY: the handle is live while the application runs; key bytes are valid UTF-8.
        take(unsafe {
            bern_ffi::bern_window_opened_keyed(
                host.app(),
                kind as u32,
                effective_key.as_ptr(),
                effective_key.len(),
            )
        })
    };
    let (generation, id, cells) = decode_instance(&bytes)?;

    let window = adw::ApplicationWindow::new(&application);
    let initial_language = gtk::pango::Language::from_string(&crate::text::peek_language());
    crate::text::apply_pango_language(window.upcast_ref(), &initial_language);
    window.connect_is_active_notify(|window| {
        if window.is_active() {
            crate::pictures::try_again();
        }
    });
    let initial_width = if def.persist_frame {
        load_persisted_width(host.def.bundle_id, def).or(def.width)
    } else {
        def.width
    }
    .map(|w| clamp_dimension(w, def.min_width, def.max_width));
    let initial_height = if def.persist_frame {
        load_persisted_height(host.def.bundle_id, def).or(def.height)
    } else {
        def.height
    }
    .map(|h| clamp_dimension(h, def.min_height, def.max_height));
    let width = initial_width
        .map(|width| width.round() as i32)
        .unwrap_or(-1);
    let height = initial_height
        .map(|height| height.round() as i32)
        .unwrap_or(-1);
    window.set_default_size(width, height);
    // libadwaita's breakpoints need a minimum size; without one declared,
    // borderless windows take a compact floor while standard windows use the
    // smallest size GNOME's own applications take.
    window.set_size_request(
        def.min_width
            .map(|width| width.round() as i32)
            .unwrap_or(if def.borderless {
                120
            } else if def.utility {
                260
            } else {
                360
            }),
        def.min_height
            .map(|height| height.round() as i32)
            .unwrap_or(if def.borderless {
                32
            } else if def.utility {
                200
            } else {
                294
            }),
    );
    let allow_resize = match def.resizable {
        crate::WindowResizable::None => false,
        crate::WindowResizable::Horizontal | crate::WindowResizable::Vertical => true,
        crate::WindowResizable::Both => {
            !(def.utility
                && def.min_width.is_none()
                && def.min_height.is_none()
                && def.max_width.is_none()
                && def.max_height.is_none())
        }
    };
    window.set_resizable(allow_resize);
    if def.borderless {
        window.set_decorated(false);
        window.add_css_class("bern-borderless");
    }
    if def.no_activate {
        window.set_focusable(false);
    }
    if def.dialog {
        // A dialog shows over the primary window and blocks it.
        if let Some(primary) = instance_of(
            host.def
                .windows
                .iter()
                .position(|window| window.id == host.def.primary)
                .unwrap_or(usize::MAX),
        ) {
            window.set_transient_for(Some(&primary.window));
            window.set_modal(true);
            window.set_destroy_with_parent(true);
        }
    } else if def.utility
        && def.always_on_top.is_none()
        && let Some(primary) = primary_window()
    {
        window.set_transient_for(Some(&primary.window));
    }
    let toasts = adw::ToastOverlay::new();
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&toasts));
    // Until the window is laid out, `window.compact` and its siblings
    // follow the size it opens at, so its first content is already built
    // for that size.
    let (opening_width, opening_height) =
        opening_size((initial_width, initial_height), &monitor_sizes());
    let compact = host.def.compact_below.unwrap_or(0.0);
    let ghosts = gtk::Fixed::new();
    ghosts.set_can_target(false);
    overlay.add_overlay(&ghosts);
    overlay.set_clip_overlay(&ghosts, true);
    // A probe over the whole content measures its height for
    // `window.short`.
    let tall = gtk::DrawingArea::new();
    tall.set_can_target(false);
    tall.set_can_focus(false);
    overlay.add_overlay(&tall);
    window.set_content(Some(&overlay));

    let reusable_window = can_hot_reuse(def, host.def.primary, &host.def.windows);
    let win = Rc::new(Win {
        kind,
        generation: StdCell::new(generation),
        id: RefCell::new(id.clone()),
        key: effective_key.to_string(),
        cells,
        scroll_offsets: RefCell::new(BoundedLru::new(BOUNDED_CACHE_CAP)),
        page_scope: reusable_window.then(|| PageScope::new(true)),
        warm_trim_timer: RefCell::new(None),
        window: window.clone(),
        toasts: toasts.clone(),
        pending: Cell::new(None),
        allow_close: StdCell::new(false),
        scope: Scope::detached(),
        command: StdCell::new(false),
        minimize_requested: StdCell::new(false),
        waits: RefCell::new(Vec::new()),
        dialog: RefCell::new(None),
        report_queued: StdCell::new(false),
        closed: StdCell::new(false),
        ghosts,
        idle: Cell::new(false),
        hovered: Cell::new(false),
        fullscreen: Cell::new(window.is_fullscreen()),
        touch: Cell::new(has_touch(&gtk::prelude::WidgetExt::display(&window))),
        idle_enabled: StdCell::new(true),
        idle_areas: RefCell::new(Vec::new()),
        mouse: StdCell::new(Mouse::Unknown),
        idle_rest: RefCell::new(None),
        size: Cell::new(crate::structure::size_of(opening_width)),
        width: StdCell::new(opening_width),
        short: Cell::new(opening_height < compact),
        overlay: overlay.clone(),
        below: toasts.clone().upcast(),
        immersive: Cell::new(false),
        keep_screen_on: StdCell::new(false),
        inhibit_cookie: StdCell::new(0),
        target_width: StdCell::new((width > 0).then_some(width)),
        target_height: StdCell::new((height > 0).then_some(height)),
        always_on_top: StdCell::new(None),
        hide_on_deactivate: StdCell::new(false),
        snap_to_edges: StdCell::new(false),
        snap_timer: RefCell::new(None),
        hidden_by_deactivate: StdCell::new(false),
        persist_timer: RefCell::new(None),
        size_apply_queued: StdCell::new(false),
        views: RefCell::new(Vec::new()),
        shortcuts: RefCell::new(Vec::new()),
        menu_bar_shortcuts: RefCell::new(Vec::new()),
        menu_bar: RefCell::new(None),
        modal_depth: StdCell::new(0),
        next_shortcut: StdCell::new(1),
        active_hold: RefCell::new(None),
        recorder: RefCell::new(None),
    });
    watch_touch(&win);
    watch_hover(&win, def.hover_leave_delay);
    install_borderless_interactions(&win);
    MANAGER.with(|manager| manager.windows.borrow_mut().push(Rc::clone(&win)));

    let has_attached = host
        .def
        .windows
        .iter()
        .any(|candidate| candidate.attach_to == Some(def.id));
    let page = Page::new();
    let title_key = def.title;
    // A probe with no height measures the window's width for its size.
    let probe = gtk::DrawingArea::new();
    probe.set_content_height(0);
    probe.set_hexpand(true);
    let sized = Rc::downgrade(&win);
    probe.connect_resize(move |_, width, _| {
        if width > 0
            && let Some(win) = sized.upgrade()
        {
            win.width.set(f64::from(width));
            win.size.set(crate::structure::size_of(f64::from(width)));
        }
    });
    let measured = Rc::downgrade(&win);
    tall.connect_resize(move |_, _, height| {
        let compact = crate::host::host().def.compact_below.unwrap_or(0.0);
        if let Some(win) = measured.upgrade() {
            win.short.set(height > 0 && f64::from(height) < compact);
        }
    });

    let mut standard_view: Option<adw::ToolbarView> = None;
    let mut header_menu_slot: Option<gtk::Box> = None;
    let mut fallback_menu_slot: Option<gtk::Box> = None;
    let mut popover_bar: Option<gtk::PopoverMenuBar> = None;
    let mut unified_menu_bar = false;
    let top_attached_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let bottom_attached_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let backdrop_target: gtk::Widget;
    let dynamic_height_target: Option<gtk::Box>;
    let content: gtk::Box;
    let body: gtk::Box;

    if def.borderless {
        (content, body) = build_window_content(&probe, None);
        let root_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root_box.add_css_class("bern-borderless-root");
        let body_shell = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body_shell.add_css_class("bern-borderless-surface");
        body_shell.set_overflow(gtk::Overflow::Hidden);
        body_shell.set_hexpand(true);
        let lock_body_vexpand = def.dynamic_height.is_some()
            || (has_attached
                && matches!(
                    def.resizable,
                    crate::WindowResizable::Horizontal | crate::WindowResizable::None
                ));
        body_shell.set_vexpand(!lock_body_vexpand);
        if let Some(h) = initial_height
            && lock_body_vexpand
        {
            body_shell.set_size_request(-1, h.round() as i32);
        }
        body_shell.append(&content);
        if has_attached {
            root_box.append(&top_attached_box);
        }
        root_box.append(&body_shell);
        if has_attached {
            root_box.append(&bottom_attached_box);
        }
        toasts.set_child(Some(&root_box));
        backdrop_target = body_shell.clone().upcast();
        dynamic_height_target = Some(body_shell);
    } else {
        let view = adw::ToolbarView::new();
        let has_menu_bar = window_has_menu_bar(host.def, def);
        unified_menu_bar = def.unified && has_menu_bar;
        if unified_menu_bar {
            page.enable_menu_slot();
        }
        header_menu_slot = unified_menu_bar.then(|| gtk::Box::new(gtk::Orientation::Horizontal, 0));
        fallback_menu_slot = unified_menu_bar.then(|| {
            let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            slot.set_visible(false);
            slot
        });
        let mut top_menu_widget: Option<gtk::Widget> = fallback_menu_slot
            .as_ref()
            .map(|slot| slot.clone().upcast());
        popover_bar = has_menu_bar.then(|| {
            let bar = gtk::PopoverMenuBar::from_model(None::<&gio::MenuModel>);
            if let Some(slot) = &header_menu_slot {
                slot.append(&bar);
            } else {
                top_menu_widget = Some(bar.clone().upcast());
            }
            bar
        });
        (content, body) = build_window_content(&probe, top_menu_widget.as_ref());
        if has_attached {
            let wrapper = gtk::Box::new(gtk::Orientation::Vertical, 0);
            wrapper.append(&top_attached_box);
            wrapper.append(&content);
            wrapper.append(&bottom_attached_box);
            view.set_content(Some(&wrapper));
        } else {
            view.set_content(Some(&content));
        }
        toasts.set_child(Some(&view));
        standard_view = Some(view);
        backdrop_target = window.clone().upcast();
        dynamic_height_target = None;
    }

    let render = def.render;
    let settings = def.settings;
    win.scope.run(|| {
        let title_window = window.clone();
        effect(move || title_window.set_title(Some(&tr(title_key))));
        let language_window = window.clone();
        effect(move || {
            let tag = crate::text::language();
            let language = gtk::pango::Language::from_string(&tag);
            crate::text::apply_pango_language(language_window.upcast_ref(), &language);
            let deferred = language_window.clone();
            glib::idle_add_local_once(move || {
                crate::text::apply_pango_language(deferred.upcast_ref(), &language);
            });
        });
        if let Some(view) = &standard_view {
            let fallback: Option<Rc<dyn Fn() -> String>> = (!unified_menu_bar)
                .then(|| Rc::new(move || tr(title_key)) as Rc<dyn Fn() -> String>);
            let bar = header_with_leading(&page, fallback, header_menu_slot.as_ref());
            view.add_top_bar(&bar);
            if def.unified {
                view.set_top_bar_style(adw::ToolbarStyle::Flat);
            }
            let shown = Rc::clone(&page);
            let revealed = view.clone();
            let immersed = Rc::clone(&win);
            let menu_bar_shown = popover_bar.clone();
            let header_slot = header_menu_slot.clone();
            let fallback_slot = fallback_menu_slot.clone();
            effect(move || {
                shown.version.track();
                let hidden_by_immersive = immersed.immersive.get();
                let header_hidden = shown.header_hidden();
                let split_slot = shown.menu_slot();
                revealed.set_reveal_top_bars(!header_hidden && !hidden_by_immersive);
                if let Some(menu_bar) = &menu_bar_shown {
                    if let (Some(in_header), Some(in_content)) = (&header_slot, &fallback_slot) {
                        sync_unified_menu_bar(
                            menu_bar,
                            in_header,
                            in_content,
                            split_slot.as_ref(),
                            header_hidden,
                            hidden_by_immersive,
                        );
                    } else {
                        menu_bar.set_visible(!hidden_by_immersive);
                    }
                }
            });
            if let Some(menu_bar) = &popover_bar {
                crate::menu_bar::mount(&win, menu_bar);
            }
        }
        let ctx = Ctx::root(Rc::clone(&win), Some(Rc::clone(&page)));
        let rest = watch_input(&win, def.idle_after);
        if let (Some(enabled), Some(rest)) = (def.idle_enabled, rest) {
            let at = ctx.clone();
            let shown = Rc::clone(&win);
            let initialized = StdCell::new(false);
            effect(move || {
                let on = enabled(&at);
                untrack(|| {
                    if initialized.replace(true) && shown.idle_enabled.get() == on {
                        return;
                    }
                    shown.idle_enabled.set(on);
                    // Turning idling on starts the count again; off, the
                    // window is not idle.
                    rest();
                });
            });
        }
        if let Some(immersive) = def.immersive {
            let at = ctx.clone();
            let shown = Rc::clone(&win);
            effect(move || {
                let on = immersive(&at);
                shown.immersive.set(on);
                for view in shown
                    .views
                    .borrow()
                    .iter()
                    .filter_map(|view| view.upgrade())
                {
                    view.set_reveal_top_bars(!on);
                }
                // The pointer hides while the window rests immersed.
                let hidden = on && shown.idle.get();
                crate::motion::set_widget_cursor_hidden(&shown.window, hidden);
            });
        }
        if let Some(keep_screen_on) = def.keep_screen_on {
            let at = ctx.clone();
            let shown = Rc::clone(&win);
            effect(move || {
                let on = keep_screen_on(&at);
                shown.keep_screen_on.set(on);
                shown.sync_keep_screen_on();
            });
        }
        if let Some(backdrop) = def.backdrop {
            let at = ctx.clone();
            let target = backdrop_target.clone();
            effect(move || apply_backdrop_class(&target, &backdrop(&at)));
        } else if def.borderless {
            backdrop_target.add_css_class("bern-backdrop-default");
        }
        if let Some(appearance) = def.appearance {
            let at = ctx.clone();
            let target = window.clone();
            effect(move || apply_appearance_class(&target, &appearance(&at)));
        }
        if let Some(always_on_top) = def.always_on_top {
            let at = ctx.clone();
            let tracked = Rc::clone(&win);
            let skip = def.skip_taskbar;
            effect(move || {
                let on = always_on_top(&at);
                tracked.always_on_top.set(Some(on));
                apply_x11_wm_state(&tracked.window, Some(on), skip);
            });
        }
        if let Some(hide_on_deactivate) = def.hide_on_deactivate {
            let at = ctx.clone();
            let tracked = Rc::clone(&win);
            effect(move || {
                let on = hide_on_deactivate(&at);
                tracked.hide_on_deactivate.set(on);
                if !on && !tracked.closed.get() && tracked.hidden_by_deactivate.replace(false) {
                    tracked.window.set_visible(true);
                }
            });
        }
        if let Some(snap_to_edges) = def.snap_to_edges {
            let at = ctx.clone();
            let tracked = Rc::clone(&win);
            effect(move || {
                let on = snap_to_edges(&at);
                tracked.snap_to_edges.set(on);
                if !on && let Some(src) = tracked.snap_timer.borrow_mut().take() {
                    src.remove();
                }
            });
        }
        if let Some(dynamic_height) = def.dynamic_height {
            let at = ctx.clone();
            let sized = Rc::clone(&win);
            let target = dynamic_height_target.clone();
            let (min_h, max_h) = (def.min_height, def.max_height);
            effect(move || {
                let h = clamp_dimension(dynamic_height(&at), min_h, max_h).round() as i32;
                sized.target_height.set(Some(h));
                if let Some(shell) = &target {
                    shell.set_size_request(-1, h);
                }
                sized.schedule_apply_size();
            });
        }
        let app: &'static crate::AppDef = host.def;
        if let Some(theme) = &app.theme {
            crate::theme::set_fallback_accent(theme.fallback_accent);
            follow_theme(&ctx, theme);
        }
        if has_attached {
            mount_attached_windows(&win, crate::AttachEdge::Top, &top_attached_box);
        }
        render(&Parent::of_window(&body), &ctx);
        if has_attached {
            mount_attached_windows(&win, crate::AttachEdge::Bottom, &bottom_attached_box);
        }
        let blocked = Rc::clone(&win);
        let guarded = content.clone();
        effect(move || guarded.set_sensitive(blocked.pending.get().is_none()));
    });

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let shortcuts = Rc::downgrade(&win);
    keys.connect_key_pressed(move |keys, keyval, keycode, state| {
        let Some(win) = shortcuts.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let unshifted = unshifted_key(keys, keycode, state);
        // A shortcut input waiting for a key takes it, whatever it is.
        let recorder = win.recorder.borrow().clone();
        if let Some(record) = recorder {
            win.wake_idle();
            if let Some(keys) = recorded(keyval, unshifted, state) {
                win.recorder.borrow_mut().take();
                record(keys);
            }
            return glib::Propagation::Stop;
        }
        // A bare modifier pressed for an enabled modified `quiet` shortcut
        // does not wake `window.idle` ahead of the key it modifies.
        let modifier = match keyval {
            gtk::gdk::Key::Control_L | gtk::gdk::Key::Control_R => {
                Some(gtk::gdk::ModifierType::CONTROL_MASK)
            }
            gtk::gdk::Key::Alt_L
            | gtk::gdk::Key::Alt_R
            | gtk::gdk::Key::Meta_L
            | gtk::gdk::Key::Meta_R => Some(gtk::gdk::ModifierType::ALT_MASK),
            gtk::gdk::Key::Shift_L | gtk::gdk::Key::Shift_R => {
                Some(gtk::gdk::ModifierType::SHIFT_MASK)
            }
            _ => None,
        };
        if let Some(mask) = modifier {
            if state.contains(gtk::gdk::ModifierType::SUPER_MASK) || !win.has_quiet_modifier(mask) {
                win.wake_idle();
            }
            return glib::Propagation::Proceed;
        }
        // Ignore key-repeat while a hold shortcut owns this physical key.
        if let Some(active) = win.active_hold.borrow().as_ref()
            && active.keycode == keycode
        {
            if !active.quiet {
                win.wake_idle();
            }
            return glib::Propagation::Stop;
        }
        let pressed = pressed_keys(keyval, unshifted, state);
        match win.shortcut_for(&pressed) {
            Some(found) => {
                if !found.quiet {
                    win.wake_idle();
                }
                if let Some((field, after)) = found.hold {
                    win.cancel_hold(None);
                    let held = Rc::new(StdCell::new(false));
                    let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
                    let held_fire = Rc::clone(&held);
                    let timer_fire = Rc::clone(&timer);
                    let win_fire = Rc::downgrade(&win);
                    *timer.borrow_mut() = Some(glib::timeout_add_local_once(
                        Duration::from_secs_f64(after.max(0.01)),
                        move || {
                            timer_fire.borrow_mut().take();
                            if let Some(win) = win_fire.upgrade() {
                                held_fire.set(true);
                                win.write(field, Value::Bool(true));
                            }
                        },
                    ));
                    *win.active_hold.borrow_mut() = Some(ActiveHold {
                        keycode,
                        token: found.token,
                        field,
                        run: found.run,
                        active: found.active,
                        held,
                        timer,
                        quiet: found.quiet,
                    });
                } else {
                    (found.run)();
                }
                glib::Propagation::Stop
            }
            None => {
                win.wake_idle();
                glib::Propagation::Proceed
            }
        }
    });
    let release_win = Rc::downgrade(&win);
    keys.connect_key_released(move |_, _, keycode, _| {
        let Some(win) = release_win.upgrade() else {
            return;
        };
        let matched = win
            .active_hold
            .borrow()
            .as_ref()
            .is_some_and(|h| h.keycode == keycode);
        if !matched {
            return;
        }
        if let Some(active) = win.active_hold.borrow_mut().take() {
            if let Some(source) = active.timer.borrow_mut().take() {
                source.remove();
            }
            if active.held.replace(false) {
                win.write(active.field, Value::Bool(false));
            } else if win.recorder.borrow().is_none() && active.active.as_ref().is_none_or(|f| f())
            {
                (active.run)();
            }
        }
    });
    window.add_controller(keys);

    if settings || def.dialog {
        let escape = gtk::ShortcutController::new();
        escape.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("Escape"),
            Some(gtk::NamedAction::new("window.close")),
        ));
        window.add_controller(escape);
    }

    let guard = Rc::downgrade(&win);
    window.connect_close_request(move |_| {
        let Some(win) = guard.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let proceed = win.allow_close.get()
            || match request_close_from(&win, false) {
                Ok(result) => result.outcome == CLOSED,
                Err(failure) => {
                    win.fail(&failure);
                    false
                }
            };
        if !proceed {
            return glib::Propagation::Stop;
        }
        let app_def = crate::host::host().def;
        if can_hot_reuse(win.def(), app_def.primary, &app_def.windows) && primary_window().is_some()
        {
            park_reusable(&win);
            return glib::Propagation::Stop;
        }
        // The window goes away now; the instance ends with it.
        closed(&win);
        glib::Propagation::Proceed
    });
    for property in [
        "maximized",
        "fullscreened",
        "is-active",
        "visible",
        "default-width",
        "default-height",
    ] {
        let watched = Rc::downgrade(&win);
        window.connect_notify_local(Some(property), move |_, _| {
            if let Some(win) = watched.upgrade() {
                if property == "is-active" {
                    if win.window.is_active() {
                        restore_hidden_on_deactivate();
                    } else {
                        schedule_deactivate_check();
                    }
                }
                if !win.window.is_active() {
                    win.cancel_hold(None);
                }
                win.fullscreen.set(win.window.is_fullscreen());
                if property == "is-active" || property == "visible" {
                    win.sync_keep_screen_on();
                }
                win.schedule_report();
            }
        });
    }
    let observed = Rc::downgrade(&win);
    window.connect_realize(move |window| {
        let Some(surface) = window.surface() else {
            return;
        };
        let layout = observed.clone();
        surface.connect_layout(move |_, _, _| {
            if let Some(win) = layout.upgrade() {
                let def = win.def();
                let w = win.window.width();
                let h = win.window.height();
                if w > 0 {
                    let clamped_w =
                        clamp_dimension(f64::from(w), def.min_width, def.max_width).round() as i32;
                    win.target_width.set(Some(clamped_w));
                    if (clamped_w - w).abs() > 1 {
                        win.schedule_apply_size();
                    }
                    if def.persist_frame
                        && !win.window.is_maximized()
                        && !win.window.is_fullscreen()
                    {
                        let persisted_h = (h > 0 && allows_persisted_height(def)).then(|| {
                            clamp_dimension(f64::from(h), def.min_height, def.max_height)
                        });
                        win.schedule_persist_size(f64::from(clamped_w), persisted_h);
                    }
                }
                if h > 0 && def.max_height.is_some() && !has_attached {
                    let clamped_h = clamp_dimension(f64::from(h), def.min_height, def.max_height)
                        .round() as i32;
                    if (clamped_h - h).abs() > 1 {
                        win.target_height.set(Some(clamped_h));
                        win.schedule_apply_size();
                    }
                }
                win.schedule_report();
            }
        });
        if let Ok(toplevel) = surface.downcast::<gtk::gdk::Toplevel>() {
            let state = observed.clone();
            toplevel.connect_state_notify(move |_| {
                if let Some(win) = state.upgrade() {
                    win.sync_keep_screen_on();
                    win.schedule_report();
                }
            });
        }
    });
    if def.always_on_top.is_some() || def.skip_taskbar {
        let mapped = Rc::downgrade(&win);
        let skip = def.skip_taskbar;
        window.connect_map(move |_| {
            let Some(win) = mapped.upgrade() else {
                return;
            };
            apply_x11_wm_state(&win.window, win.always_on_top.get(), skip);
            let deferred = Rc::downgrade(&win);
            glib::idle_add_local_once(move || {
                if let Some(win) = deferred.upgrade() {
                    apply_x11_wm_state(&win.window, win.always_on_top.get(), skip);
                }
            });
        });
    }
    if def.no_activate {
        window.set_visible(true);
    } else {
        window.present();
    }
    win.schedule_report();
    snapshot::watch(&win);
    crate::lazy::schedule_idle_memory_trim_after(3000);
    Ok(id)
}

/// GDK distinguishes TOUCH (direct touch) from pointer/touchpad devices.
fn has_touch(display: &gtk::gdk::Display) -> bool {
    display.list_seats().iter().any(|seat| {
        seat.capabilities()
            .contains(gtk::gdk::SeatCapabilities::TOUCH)
    })
}

fn watch_touch_seat(win: &Rc<Win>, seat: &gtk::gdk::Seat) {
    let weak = Rc::downgrade(win);
    let added = seat.connect_device_added(move |seat, _| {
        if let Some(win) = weak.upgrade() {
            win.touch.set(has_touch(&seat.display()));
        }
    });
    let weak = Rc::downgrade(win);
    let removed = seat.connect_device_removed(move |seat, _| {
        if let Some(win) = weak.upgrade() {
            win.touch.set(has_touch(&seat.display()));
        }
    });
    let seat = seat.clone();
    win.scope.on_dispose(move || {
        seat.disconnect(added);
        seat.disconnect(removed);
    });
}

fn watch_touch(win: &Rc<Win>) {
    let display = gtk::prelude::WidgetExt::display(&win.window);
    for seat in display.list_seats() {
        watch_touch_seat(win, &seat);
    }
    let weak = Rc::downgrade(win);
    let added = display.connect_seat_added(move |display, seat| {
        if let Some(win) = weak.upgrade() {
            watch_touch_seat(&win, seat);
            win.touch.set(has_touch(display));
        }
    });
    let weak = Rc::downgrade(win);
    let removed = display.connect_seat_removed(move |display, _| {
        if let Some(win) = weak.upgrade() {
            win.touch.set(has_touch(display));
        }
    });
    win.scope.on_dispose(move || {
        display.disconnect(added);
        display.disconnect(removed);
    });
}

/// `window.idle`: pointer, touch, wheel and key input in the window start
/// the count of `seconds` again. Returns what starts it again.
fn watch_input(win: &Rc<Win>, seconds: Option<f64>) -> Option<Rc<dyn Fn()>> {
    let seconds = seconds?;
    let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let rest = {
        let win = Rc::downgrade(win);
        let timer = Rc::clone(&timer);
        Rc::new(move || {
            if let Some(win) = win.upgrade() {
                win.rest(seconds, &timer);
            }
        })
    };
    // A mouse's place is known before the input that wakes the window
    // counts; `idle_area`s go by it.
    let place = {
        let win = Rc::downgrade(win);
        move |mouse: Mouse| {
            if let Some(win) = win.upgrade() {
                win.mouse.set(mouse);
            }
        }
    };
    let pointer = gtk::EventControllerMotion::new();
    pointer.set_propagation_phase(gtk::PropagationPhase::Capture);
    let moved = Rc::clone(&rest);
    let at = place.clone();
    // Content moving under a still pointer makes GTK report motion at the
    // same place; only a pointer that moves is input.
    let last = StdCell::new(None::<(f64, f64)>);
    pointer.connect_motion(move |pointer, x, y| {
        at(if from_mouse(pointer) {
            Mouse::At(x, y)
        } else {
            Mouse::Unknown
        });
        if last.replace(Some((x, y))) != Some((x, y)) {
            moved();
        }
    });
    let left = Rc::clone(&rest);
    let outside = place.clone();
    let leave_win = Rc::downgrade(win);
    pointer.connect_leave(move |pointer| {
        if from_mouse(pointer) {
            outside(Mouse::Outside);
            // Leaving an already idle window must not wake it; while awake,
            // moving outside the window starts the `idle_after` countdown.
            if leave_win.upgrade().is_some_and(|w| !w.idle.peek()) {
                left();
            }
        }
    });
    win.window.add_controller(pointer);
    // Key input wakes `window.idle` through the window's key controller above,
    // after `quiet` shortcuts have been distinguished from ordinary keys.
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
    let scrolled = Rc::clone(&rest);
    wheel.connect_scroll(move |_, _, _| {
        scrolled();
        glib::Propagation::Proceed
    });
    win.window.add_controller(wheel);
    let press = gtk::GestureClick::new();
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    press.set_button(0);
    let pressed = Rc::clone(&rest);
    press.connect_pressed(move |press, _, x, y| {
        place(if from_mouse(press) {
            Mouse::At(x, y)
        } else {
            Mouse::Unknown
        });
        pressed();
    });
    win.window.add_controller(press);
    let ended = Rc::clone(&timer);
    win.scope.on_dispose(move || {
        if let Some(source) = ended.borrow_mut().take() {
            source.remove();
        }
    });
    *win.idle_rest.borrow_mut() = Some(Rc::clone(&rest) as Rc<dyn Fn()>);
    rest();
    Some(rest)
}

/// `WindowSet(accent:, appearance:, icon:)`: the accent, appearance and
/// icon every window shows, chosen at run time.
fn follow_theme(ctx: &Ctx, theme: &'static crate::ThemeDef) {
    // The icon theme finds every icon beside the executable; a window
    // shows the chosen one in the task switcher and the dock where the
    // desktop takes it from the window.
    if let Some(icon) = theme.icon {
        let at = ctx.clone();
        effect(move || {
            let variant = crate::value::tag(&icon(&at));
            let Some((_, name)) = variant.and_then(|variant| {
                theme
                    .icons
                    .iter()
                    .find(|(candidate, _)| *candidate == variant)
            }) else {
                return;
            };
            untrack(|| {
                let override_name = (*name != crate::host::host().def.bundle_id).then_some(*name);
                crate::host::set_window_icon_override(override_name);
            });
        });
    }
    if let Some(palette) = theme.palette {
        let at = ctx.clone();
        effect(move || {
            if let Value::Text(value) = palette(&at) {
                untrack(|| crate::theme::set_palette(&value));
            }
        });
    }
    if let Some(accent) = theme.accent {
        let at = ctx.clone();
        effect(move || {
            let variant = crate::value::tag(&accent(&at));
            untrack(|| crate::theme::set_accent(theme.accents, variant));
        });
    }
    if let Some(dynamic_color) = theme.dynamic_color {
        let at = ctx.clone();
        effect(move || {
            let enabled = crate::value::truthy(&dynamic_color(&at));
            untrack(|| crate::theme::set_dynamic_color(enabled));
        });
    }
    if let Some(appearance) = theme.appearance {
        let at = ctx.clone();
        effect(move || {
            let variant = crate::value::tag(&appearance(&at));
            let name = variant
                .and_then(|variant| {
                    theme
                        .appearances
                        .iter()
                        .find(|(candidate, _)| *candidate == variant)
                })
                .map(|(_, name)| *name)
                .unwrap_or("system");
            untrack(|| crate::theme::set_appearance(name));
        });
    }
    if let Some(font_family) = theme.font_family {
        let at = ctx.clone();
        effect(move || {
            let value = crate::value::plain(&font_family(&at));
            untrack(|| crate::theme::set_font_family(&value));
        });
    }
}

/// Park a reusable auxiliary window in the warm pool instead of destroying
/// its widget tree: hides it immediately, isolates hidden state, reports
/// `closed` to the session runtime, and trims surfaces/lists after 300 ms.
fn park_reusable(win: &Rc<Win>) {
    if win.closed.replace(true) {
        return;
    }
    win.sync_keep_screen_on();
    win.cancel_hold(None);
    dismiss_dialog(win);
    if let Some(source) = win.persist_timer.borrow_mut().take() {
        source.remove();
    }
    if let Some(source) = win.snap_timer.borrow_mut().take() {
        source.remove();
    }
    if win.def().persist_frame
        && !win.window.is_maximized()
        && !win.window.is_fullscreen()
    {
        let width = win
            .target_width
            .get()
            .filter(|w| *w > 0)
            .map(f64::from)
            .unwrap_or_else(|| f64::from(win.window.width()));
        let height = (win.window.height() > 0 && allows_persisted_height(win.def()))
            .then(|| f64::from(win.window.height()));
        if width > 0.0 {
            save_persisted_size(host().def.bundle_id, win.def(), width, height);
        }
    }
    MANAGER.with(|manager| {
        manager
            .windows
            .borrow_mut()
            .retain(|candidate| !Rc::ptr_eq(candidate, win))
    });
    gtk::prelude::RootExt::set_focus(&win.window, None::<&gtk::Widget>);
    win.window.set_visible(false);
    if let Some(scope) = &win.page_scope {
        scope.set_shown(false);
    }
    let win_id = win.id_string();
    for mut wait in win.waits.borrow_mut().drain(..) {
        if let Some(complete) = wait.complete.take() {
            complete(Err(Failure::new(
                "stale_window",
                format!("`{win_id}` closed while the command ran"),
            )));
        }
    }
    // SAFETY: the handle is live while the application runs.
    unsafe { bern_ffi::bern_window_closed(host().app(), win.kind as u32, win.generation()) };
    if let Some(source) = win.warm_trim_timer.borrow_mut().take() {
        source.remove();
    }
    if let Some(scope) = win.page_scope.clone() {
        let weak = Rc::downgrade(win);
        *win.warm_trim_timer.borrow_mut() = Some(glib::timeout_add_local_once(
            Duration::from_millis(WARM_WINDOW_TRIM_DELAY_MS),
            move || {
                if let Some(win) = weak.upgrade() {
                    win.warm_trim_timer.borrow_mut().take();
                    if win.closed.get() {
                        scope.trim();
                        crate::lazy::schedule_idle_memory_trim();
                    }
                }
            },
        ));
    }
    let evicted = MANAGER.with(|manager| {
        let mut pool = manager.warm_pool.borrow_mut();
        pool.retain(|candidate| !Rc::ptr_eq(candidate, win) && candidate.kind != win.kind);
        pool.push(Rc::clone(win));
        if pool.len() > MAX_WARM_WINDOWS {
            Some(pool.remove(0))
        } else {
            None
        }
    });
    if let Some(old) = evicted {
        destroy_parked_win(&old);
    }
}

/// The window instance ended: release its drafts, controls and
/// subscriptions; application players stay.
fn closed(win: &Rc<Win>) {
    if win.closed.replace(true) {
        return;
    }
    win.sync_keep_screen_on();
    if let Some(source) = win.warm_trim_timer.borrow_mut().take() {
        source.remove();
    }
    if let Some(source) = win.persist_timer.borrow_mut().take() {
        source.remove();
    }
    if let Some(source) = win.snap_timer.borrow_mut().take() {
        source.remove();
    }
    if win.def().persist_frame
        && !win.window.is_maximized()
        && !win.window.is_fullscreen()
    {
        let width = win
            .target_width
            .get()
            .filter(|w| *w > 0)
            .map(f64::from)
            .unwrap_or_else(|| f64::from(win.window.width()));
        let height = (win.window.height() > 0 && allows_persisted_height(win.def()))
            .then(|| f64::from(win.window.height()));
        if width > 0.0 {
            save_persisted_size(host().def.bundle_id, win.def(), width, height);
        }
    }
    MANAGER.with(|manager| {
        manager
            .windows
            .borrow_mut()
            .retain(|candidate| !Rc::ptr_eq(candidate, win))
    });
    win.scope.dispose();
    let win_id = win.id_string();
    for mut wait in win.waits.borrow_mut().drain(..) {
        if let Some(complete) = wait.complete.take() {
            complete(Err(Failure::new(
                "stale_window",
                format!("`{win_id}` closed while the command ran"),
            )));
        }
    }
    // SAFETY: the handle is live while the application runs.
    unsafe { bern_ffi::bern_window_closed(host().app(), win.kind as u32, win.generation()) };
    // Primary window closing tears down any parked warm auxiliary windows and
    // flushes deferred disposals so no hidden windows keep resources alive.
    if win.kind_id() == host().def.primary {
        destroy_warm_pool();
        crate::lazy::flush_deferred_disposes();
    }
    // `StatusItem(shown:)` said no: nothing keeps the application running.
    let follows = host()
        .def
        .status_item
        .as_ref()
        .is_some_and(|item| item.shown.is_some());
    if follows
        && !crate::status::shown()
        && all().is_empty()
        && let Some(application) = host().application.get()
    {
        destroy_warm_pool();
        crate::lazy::flush_deferred_disposes();
        application.quit();
    }
}

fn evaluate(win: &Rc<Win>) -> Option<CloseCheck> {
    let check = win.def().close?;
    let ctx = Ctx::root(Rc::clone(win), None);
    Some(untrack(|| check(&ctx)))
}

/// Run the window's close check and ask the session runtime whether to
/// close now or wait for a decision. A pending confirmation is returned
/// again rather than asked twice. `close` closes the window when the
/// outcome is to close; the window's own close request passes false and
/// lets the close go on.
fn request_close_from(win: &Rc<Win>, close: bool) -> Result<CloseResult, Failure> {
    let check = evaluate(win);
    let needs = check.as_ref().is_some_and(|check| check.needs_confirmation);
    let can_save = check.as_ref().is_some_and(|check| check.save.is_some());
    // SAFETY: the handle is live while the application runs.
    let bytes = take(unsafe {
        bern_ffi::bern_window_request_close(
            host().app(),
            win.kind as u32,
            win.generation(),
            needs as u8,
            can_save as u8,
        )
    });
    let mut reader = status(&bytes)?;
    let malformed = |error: crate::protocol::CodecError| Failure::new("invalid_reply", error.0);
    let win_id = win.id_string();
    if reader.u8().map_err(malformed)? == 0 {
        if close {
            finish_close(win);
        } else {
            win.allow_close.set(true);
        }
        return Ok(CloseResult::closed(&win_id, 0));
    }
    let pending = PendingClose {
        id: reader.text().map_err(malformed)?,
        message: check.map(|check| check.message).unwrap_or_default(),
        can_save,
        draft_revision: reader.u64().map_err(malformed)?,
    };
    win.pending.set(Some(pending.clone()));
    show_dialog(win, &pending);
    snapshot::schedule();
    Ok(CloseResult {
        outcome: CONFIRMATION_REQUIRED,
        window: win_id,
        confirmation: Some(pending.id.clone()),
        draft_revision: pending.draft_revision,
        decisions: if pending.can_save {
            vec![0, 1, 2]
        } else {
            vec![1, 2]
        },
        message: Some(pending.message.clone()),
        reason: None,
    })
}

pub(crate) fn request_close(win: &Rc<Win>) -> Result<CloseResult, Failure> {
    request_close_from(win, true)
}

/// Close the window after the close protocol decided to: park reusable
/// auxiliary windows in the warm pool, or destroy non-reusable windows
/// directly.
fn finish_close(win: &Rc<Win>) {
    win.allow_close.set(true);
    let app_def = host().def;
    if can_hot_reuse(win.def(), app_def.primary, &app_def.windows) && primary_window().is_some() {
        park_reusable(win);
    } else {
        closed(win);
        win.window.destroy();
    }
}

fn show_dialog(win: &Rc<Win>, pending: &PendingClose) {
    if let Some(dialog) = win.dialog.borrow().as_ref() {
        // The same confirmation is already on screen.
        if dialog.heading().map(|heading| heading.to_string()) == Some(pending.message.clone()) {
            return;
        }
    }
    let detail = if pending.can_save {
        tr("bern.close.save_detail")
    } else {
        tr("bern.close.discard_detail")
    };
    let dialog = adw::AlertDialog::new(Some(&pending.message), Some(&detail));
    dialog.add_response("cancel", &tr("bern.close.cancel"));
    if pending.can_save {
        dialog.add_response("discard", &tr("bern.close.dont_save"));
        dialog.add_response("save", &tr("bern.close.save"));
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
    } else {
        dialog.add_response("discard", &tr("bern.close.discard"));
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
    }
    dialog.set_close_response("cancel");
    let decided = Rc::downgrade(win);
    let confirmation = pending.id.clone();
    dialog.connect_response(None, move |dialog, response| {
        let Some(win) = decided.upgrade() else { return };
        // Answered elsewhere, for example by an external entry.
        if win.dialog.borrow().as_ref() != Some(dialog) {
            return;
        }
        win.dialog.borrow_mut().take();
        let decision = match response {
            "save" => 0,
            "discard" => 1,
            _ => 2,
        };
        confirm_close(&win, &confirmation, decision, Box::new(|_| {}));
    });
    *win.dialog.borrow_mut() = Some(dialog.clone());
    dialog.present(Some(&win.window));
}

fn dismiss_dialog(win: &Rc<Win>) {
    let dialog = win.dialog.borrow_mut().take();
    if let Some(dialog) = dialog {
        dialog.force_close();
    }
}

/// Apply a decision from the dialog or from an external entry. A save
/// that fails keeps the window open.
pub(crate) fn confirm_close(
    win: &Rc<Win>,
    confirmation: &str,
    decision: u32,
    completion: Box<dyn FnOnce(Result<CloseResult, Failure>)>,
) {
    let mut writer = Writer::new();
    writer.text(confirmation);
    writer.u32(decision);
    let bytes = with_bytes(&writer.bytes, |ptr, len| {
        // SAFETY: the handle is live; the bytes are valid for this call.
        take(unsafe {
            bern_ffi::bern_window_confirm_close(
                host().app(),
                win.kind as u32,
                win.generation(),
                ptr,
                len,
            )
        })
    });
    let revision = win
        .pending
        .peek()
        .map(|pending| pending.draft_revision)
        .unwrap_or(0);
    let mut reader = match status(&bytes) {
        Ok(reader) => reader,
        Err(failure) => {
            // A stale confirmation no longer describes the window.
            if failure.code == "stale_confirmation"
                && win
                    .pending
                    .peek()
                    .is_some_and(|pending| pending.id == confirmation)
            {
                win.pending.set(None);
                dismiss_dialog(win);
            }
            cancel_quit_if_pending();
            completion(Err(failure));
            return;
        }
    };
    let step = reader.u8().unwrap_or(2);
    win.pending.set(None);
    dismiss_dialog(win);
    snapshot::schedule();
    let win_id = win.id_string();
    match step {
        0 => {
            finish_close(win);
            completion(Ok(CloseResult::closed(&win_id, revision)));
            continue_quit_if_pending();
        }
        1 => {
            let Some(save) = evaluate(win).and_then(|check| check.save) else {
                cancel_quit_if_pending();
                completion(Err(Failure::new("invalid_params", "no save command")));
                return;
            };
            let saved = Rc::clone(win);
            let ctx = Ctx::root(Rc::clone(win), None);
            save(
                &ctx,
                Box::new(move |result| {
                    let saved_id = saved.id_string();
                    match result {
                        Ok(()) => {
                            finish_close(&saved);
                            completion(Ok(CloseResult::closed(&saved_id, revision)));
                            continue_quit_if_pending();
                        }
                        Err(failure) => {
                            cancel_quit_if_pending();
                            completion(Ok(CloseResult::rejected(
                                &saved_id,
                                revision,
                                format!("save_failed: {}: {}", failure.code, failure.message),
                            )))
                        }
                    }
                }),
            );
        }
        _ => {
            cancel_quit_if_pending();
            completion(Ok(CloseResult::rejected(
                &win_id,
                revision,
                "cancelled".into(),
            )))
        }
    }
}

fn cancel_quit_if_pending() {
    MANAGER.with(|manager| manager.quit_pending.set(false));
}

fn continue_quit_if_pending() {
    let pending = MANAGER.with(|manager| manager.quit_pending.get());
    if !pending {
        return;
    }
    if let Some(application) = host().application.get() {
        continue_quit(application);
    } else {
        cancel_quit_if_pending();
    }
}

fn continue_quit(application: &adw::Application) {
    while MANAGER.with(|manager| manager.quit_pending.get()) {
        let target = all().into_iter().find(|win| {
            !win.allow_close.get()
                && (win.pending.peek().is_some()
                    || evaluate(win).is_some_and(|check| check.needs_confirmation))
        });
        let Some(target) = target else {
            cancel_quit_if_pending();
            application.quit();
            return;
        };
        target.window.present();
        if target.pending.peek().is_some() {
            return;
        }
        match request_close(&target) {
            Ok(result) if result.outcome == CONFIRMATION_REQUIRED => return,
            Ok(_) => {}
            Err(failure) => {
                cancel_quit_if_pending();
                target.fail(&failure);
                return;
            }
        }
    }
}

/// Request quitting the application after honoring any window `confirm_close` checks.
pub(crate) fn request_quit(application: &adw::Application) {
    if MANAGER.with(|manager| manager.quit_pending.get()) {
        if let Some(pending) = all().into_iter().find(|win| win.pending.peek().is_some()) {
            pending.window.present();
        }
        return;
    }
    MANAGER.with(|manager| manager.quit_pending.set(true));
    continue_quit(application);
}

/// Whether the window system reports minimized windows. Wayland
/// compositors do not: a minimized window only loses focus.
fn observes_minimize(window: &adw::ApplicationWindow) -> bool {
    !WidgetExt::display(window)
        .type_()
        .name()
        .contains("Wayland")
}

pub(crate) fn minimize(win: &Rc<Win>, done: Done) {
    win.minimize_requested.set(true);
    if !observes_minimize(&win.window) {
        win.window.minimize();
        win.schedule_report();
        done(Err(Failure::new(
            "ui_timeout",
            "the request was sent, but this Wayland compositor does not report minimized windows, so the outcome is unknown; window.activate shows the window again",
        )));
        return;
    }
    win.perform(
        |window| window.minimize(),
        |facts| facts.visibility == 1,
        done,
    );
}

pub(crate) fn restore(win: &Rc<Win>, done: Done) {
    let facts = win.facts();
    if facts.visibility == 1 {
        win.perform(
            |window| window.present(),
            |facts| facts.visibility == 0,
            done,
        );
    } else if facts.size == 2 {
        win.perform(
            |window| window.unfullscreen(),
            |facts| facts.size != 2,
            done,
        );
    } else {
        win.perform(|window| window.unmaximize(), |facts| facts.size == 0, done);
    }
}

pub(crate) fn maximize(win: &Rc<Win>, done: Done) {
    win.perform(|window| window.maximize(), |facts| facts.size == 1, done);
}

pub(crate) fn resize(win: &Rc<Win>, width: f64, height: f64, done: Done) {
    let def = win.def();
    let (minimum_width, minimum_height) = (
        def.min_width
            .unwrap_or(if def.borderless { 120.0 } else { 360.0 }),
        def.min_height
            .unwrap_or(if def.borderless { 32.0 } else { 294.0 }),
    );
    if width < minimum_width || height < minimum_height {
        done(Err(Failure::new(
            "out_of_range",
            format!(
                "`{}` needs at least {} × {}",
                win.id_string(),
                crate::value::number(minimum_width),
                crate::value::number(minimum_height)
            ),
        )));
        return;
    }
    let clamped_width = clamp_dimension(width, def.min_width, def.max_width);
    let clamped_height = clamp_dimension(height, def.min_height, def.max_height);
    win.target_width.set(Some(clamped_width.round() as i32));
    win.target_height.set(Some(clamped_height.round() as i32));
    win.perform(
        move |window| {
            window.set_default_size(clamped_width.round() as i32, clamped_height.round() as i32)
        },
        move |facts| {
            (facts.width - clamped_width.round()).abs() <= 1.0
                && (facts.height - clamped_height.round()).abs() <= 1.0
        },
        done,
    );
}

/// Open the windows declared `initial: open`.
pub(crate) fn open_initial() {
    let kinds: Vec<&'static str> = host()
        .def
        .windows
        .iter()
        .filter(|window| window.initial_open && window.attach_to.is_none())
        .map(|window| window.id)
        .collect();
    for kind in kinds {
        if let Err(failure) = open(kind) {
            eprintln!("bern: cannot open `{kind}`: {}", failure.message);
        }
    }
}

/// The application was activated again, for example from the launcher:
/// show the primary window, opening it when it was closed.
pub(crate) fn primary_window() -> Option<Rc<Win>> {
    let host = host();
    let kind = host
        .def
        .windows
        .iter()
        .position(|window| window.id == host.def.primary)?;
    instance_of(kind)
}

pub(crate) fn reopen_primary() {
    let primary = host().def.primary;
    if let Err(failure) = open(primary) {
        eprintln!("bern: cannot open `{primary}`: {}", failure.message);
    }
}

/// Dismiss the `StatusItem(panel:)` window if currently visible (for example
/// right before the status area presents its context menu).
pub(crate) fn dismiss_panel_if_visible() {
    let Some(kind_id) = crate::status::panel_kind() else {
        return;
    };
    if let Some(win) = find_by_kind_and_key(kind_id, "")
        && !win.closed.get()
        && win.window.is_visible()
        && !win.hidden_by_deactivate.get()
    {
        LAST_PANEL_DEACTIVATE_DISMISS.with(|ts| ts.set(None));
        win.window.set_visible(false);
        win.schedule_report();
    }
}

/// Toggle a `StatusItem(panel:)` window: hide it when currently visible,
/// otherwise open or present it (applying an optional Wayland activation token).
pub(crate) fn toggle_panel(kind_id: &str, token: Option<String>) {
    if let Some(win) = find_by_kind_and_key(kind_id, "") {
        if win.window.is_visible() && !win.hidden_by_deactivate.get() {
            LAST_PANEL_DEACTIVATE_DISMISS.with(|ts| ts.set(None));
            win.window.set_visible(false);
            win.schedule_report();
            return;
        }
        if swallow_recent_panel_deactivate_dismiss() {
            return;
        }
        if let Some(token) = token {
            win.window.set_startup_id(&token);
        }
        win.hidden_by_deactivate.set(false);
        win.window.set_visible(true);
        if !win.def().no_activate {
            win.window.present();
        }
        win.schedule_report();
        return;
    }
    if swallow_recent_panel_deactivate_dismiss() {
        return;
    }
    match open(kind_id) {
        Ok(_) => {
            if let Some(token) = token
                && let Some(win) = find_by_kind_and_key(kind_id, "")
            {
                win.window.set_startup_id(&token);
                if !win.def().no_activate {
                    win.window.present();
                }
            }
        }
        Err(failure) => {
            eprintln!("bern: cannot open panel `{kind_id}`: {}", failure.message);
        }
    }
}

/// `windows.<kind>.open()` in declarations.
pub fn open_window(ctx: &Ctx, kind: &str) {
    open_window_keyed(ctx, kind, "");
}

/// `windows.<kind>.open(key)` in declarations.
pub fn open_window_keyed(ctx: &Ctx, kind: &str, key: &str) {
    if let Err(failure) = open_keyed(kind, key)
        && let Some(win) = ctx.window_of()
    {
        win.fail(&failure);
    }
}

/// `windows.<kind>.activate()` in declarations.
pub fn activate_window(ctx: &Ctx, kind: &str) {
    activate_window_keyed(ctx, kind, "");
}

/// `windows.<kind>.activate(key)` in declarations.
pub fn activate_window_keyed(ctx: &Ctx, kind: &str, key: &str) {
    if let Some(win) = find_by_kind_and_key(kind, key) {
        win.hidden_by_deactivate.set(false);
        win.window.set_visible(true);
        win.window.present();
        return;
    }
    open_window_keyed(ctx, kind, key);
}

/// `windows.<kind>.toggle_fullscreen()` in declarations.
pub fn toggle_fullscreen(ctx: &Ctx, kind: &str) {
    toggle_fullscreen_keyed(ctx, kind, "");
}

/// `windows.<kind>.toggle_fullscreen(key)` in declarations.
pub fn toggle_fullscreen_keyed(_ctx: &Ctx, kind: &str, key: &str) {
    if let Some(win) = find_by_kind_and_key(kind, key) {
        if win.window.is_fullscreen() {
            win.window.unfullscreen();
        } else {
            win.window.fullscreen();
        }
    }
}

/// `windows.<kind>.close()` in declarations: the close protocol, as from
/// the title bar.
pub fn close_window(ctx: &Ctx, kind: &str) {
    close_window_keyed(ctx, kind, "");
}

/// `windows.<kind>.close(key)` in declarations.
pub fn close_window_keyed(ctx: &Ctx, kind: &str, key: &str) {
    if let Some(win) = find_by_kind_and_key(kind, key)
        && let Err(failure) = request_close(&win)
        && let Some(shown) = ctx.window_of()
    {
        shown.fail(&failure);
    }
}

pub(crate) fn sync_overlay(overlay_id: &str, active: bool) {
    if active {
        return;
    }
    let matched: Vec<_> = all()
        .into_iter()
        .filter(|win| win.def().overlay == Some(overlay_id))
        .collect();
    for win in matched {
        let _ = request_close(&win);
    }
}

/// Application actions and their shortcuts.
pub(crate) fn install_actions(application: &adw::Application) {
    let quit = gio::SimpleAction::new("quit", None);
    let quitting = application.clone();
    quit.connect_activate(move |_, _| request_quit(&quitting));
    application.add_action(&quit);
    application.set_accels_for_action("app.quit", &["<Control>q"]);
    application.set_accels_for_action("window.close", &["<Control>w"]);
}

/// A window explaining why the engine could not start.
pub(crate) fn show_startup_error(application: &adw::Application, message: &str) {
    let window = adw::ApplicationWindow::new(application);
    window.set_default_size(480, 320);
    let page = adw::StatusPage::new();
    page.set_icon_name(Some("dialog-error-symbolic"));
    page.set_title(&tr("bern.startup.failed"));
    page.set_description(Some(message));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&page));
    window.set_content(Some(&view));
    window.present();
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::host::tests::{app, start};
    use crate::protocol::{Type, session_catalog};
    use gtk::gdk::{Key, ModifierType};

    #[test]
    fn windows_open_at_their_declared_size_within_the_largest_monitor() {
        let phone = [(360.0, 720.0)];
        assert_eq!(
            opening_size((Some(960.0), Some(680.0)), &phone),
            (360.0, 680.0)
        );
        let desktops = [(1280.0, 800.0), (2560.0, 1440.0)];
        assert_eq!(
            opening_size((Some(960.0), Some(680.0)), &desktops),
            (960.0, 680.0)
        );
        assert_eq!(opening_size((None, None), &desktops), (2560.0, 1440.0));
        assert_eq!(
            opening_size((Some(960.0), None), &[]),
            (960.0, f64::INFINITY)
        );
    }

    #[test]
    fn shortcuts_parse_into_modifiers_and_a_key() {
        assert_eq!(
            parse_keys("cmd+shift+k"),
            Keys {
                modifiers: ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK,
                key: "k".into(),
            }
        );
        assert_eq!(
            parse_keys("ctrl+alt+delete"),
            Keys {
                modifiers: ModifierType::CONTROL_MASK | ModifierType::ALT_MASK,
                key: "delete".into(),
            }
        );
        assert_eq!(
            parse_keys("space"),
            Keys {
                modifiers: ModifierType::empty(),
                key: "space".into(),
            }
        );
        // `cmd` is Control here.
        assert_eq!(parse_keys("cmd+s"), parse_keys("ctrl+s"));
    }

    #[test]
    fn pressed_keys_are_named_as_shortcuts_write_them() {
        for (key, name) in [
            (Key::A, "a"),
            (Key::k, "k"),
            (Key::_1, "1"),
            (Key::slash, "/"),
            (Key::space, "space"),
            (Key::Escape, "escape"),
            (Key::Return, "return"),
            (Key::KP_Enter, "return"),
            (Key::ISO_Left_Tab, "tab"),
            (Key::BackSpace, "delete"),
            (Key::Delete, "delete"),
            (Key::Page_Down, "pagedown"),
            (Key::End, "end"),
        ] {
            assert_eq!(key_name(key).as_deref(), Some(name), "{name}");
        }
        // Keys that type nothing have no name.
        assert_eq!(key_name(Key::F1), None);
        assert_eq!(key_name(Key::Shift_L), None);
    }

    #[test]
    fn keys_pressed_for_a_shortcut_input_are_written_as_bern_writes_them() {
        let control_shift = ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK;
        assert_eq!(
            recorded(Key::K, Some(Key::k), control_shift),
            Some(Some("cmd+shift+k".into()))
        );
        assert_eq!(
            recorded(Key::Left, None, ModifierType::ALT_MASK),
            Some(Some("alt+left".into()))
        );
        assert_eq!(
            recorded(Key::Escape, None, ModifierType::empty()),
            Some(None)
        );
        assert_eq!(
            recorded(Key::BackSpace, None, ModifierType::empty()),
            Some(Some(String::new()))
        );
        assert_eq!(
            recorded(Key::BackSpace, None, ModifierType::CONTROL_MASK),
            Some(Some("cmd+delete".into()))
        );
        // A modifier alone waits for a key.
        assert_eq!(recorded(Key::Shift_L, None, ModifierType::SHIFT_MASK), None);
        assert_eq!(shortcut_text("cmd+shift+k"), "Ctrl+Shift+K");
        assert_eq!(shortcut_text("alt+left"), "Alt+←");
        assert_eq!(shortcut_text(""), "");
    }

    #[test]
    fn a_bound_shortcut_reads_its_keys_at_each_press() {
        let text = Rc::new(RefCell::new(String::from("cmd+o")));
        let read = Rc::clone(&text);
        let source = KeySource::Bound(Rc::new(move || read.borrow().clone()));
        assert_eq!(source.keys(), Some(parse_keys("cmd+o")));
        *text.borrow_mut() = "Shift+Alt+P".into();
        assert_eq!(source.keys(), Some(parse_keys("alt+shift+p")));
        text.borrow_mut().clear();
        assert_eq!(source.keys(), None, "an empty text takes no keys");
    }

    #[test]
    fn quiet_shortcuts_match_and_track_modifiers() {
        let enabled = Rc::new(std::cell::Cell::new(true));
        let is_on = Rc::clone(&enabled);
        let noop: Rc<dyn Fn()> = Rc::new(|| {});
        let shortcuts = vec![
            Shortcut {
                token: 1,
                keys: KeySource::Fixed(parse_keys("right")),
                run: Rc::clone(&noop),
                active: Some(Rc::new(move || is_on.get())),
                quiet: true,
                hold: None,
            },
            Shortcut {
                token: 2,
                keys: KeySource::Fixed(parse_keys("cmd+left")),
                run: Rc::clone(&noop),
                active: None,
                quiet: true,
                hold: None,
            },
            Shortcut {
                token: 3,
                keys: KeySource::Fixed(parse_keys("space")),
                run: Rc::clone(&noop),
                active: None,
                quiet: false,
                hold: None,
            },
        ];
        // Bare quiet shortcut matches outside text editing, not inside it.
        let right = pressed_keys(Key::Right, None, ModifierType::empty());
        assert_eq!(
            resolve_shortcut(&shortcuts, &right, false).map(|s| s.quiet),
            Some(true)
        );
        assert!(resolve_shortcut(&shortcuts, &right, true).is_none());
        // Disabled quiet shortcut no longer matches.
        enabled.set(false);
        assert!(resolve_shortcut(&shortcuts, &right, false).is_none());
        // Modified quiet shortcut matches even during text editing, and its
        // modifier (Ctrl on Linux for `cmd`) stays quiet while Shift does not.
        let ctrl_left = pressed_keys(Key::Left, None, ModifierType::CONTROL_MASK);
        assert_eq!(
            resolve_shortcut(&shortcuts, &ctrl_left, true).map(|s| s.quiet),
            Some(true)
        );
        assert!(has_quiet_modifier_in(
            &shortcuts,
            ModifierType::CONTROL_MASK
        ));
        assert!(!has_quiet_modifier_in(&shortcuts, ModifierType::SHIFT_MASK));
        // Ordinary shortcut returns quiet = false.
        let space = pressed_keys(Key::space, None, ModifierType::empty());
        assert_eq!(
            resolve_shortcut(&shortcuts, &space, false).map(|s| s.quiet),
            Some(false)
        );
    }

    #[test]
    fn pure_escape_fires_while_editing_but_plain_and_text_edit_keys_still_yield() {
        let noop: Rc<dyn Fn()> = Rc::new(|| {});
        let shortcuts = vec![
            Shortcut {
                token: 1,
                keys: KeySource::Fixed(parse_keys("escape")),
                run: Rc::clone(&noop),
                active: None,
                quiet: false,
                hold: None,
            },
            Shortcut {
                token: 2,
                keys: KeySource::Fixed(parse_keys("shift+escape")),
                run: Rc::clone(&noop),
                active: None,
                quiet: false,
                hold: None,
            },
            Shortcut {
                token: 3,
                keys: KeySource::Fixed(parse_keys("space")),
                run: Rc::clone(&noop),
                active: None,
                quiet: false,
                hold: None,
            },
            Shortcut {
                token: 4,
                keys: KeySource::Fixed(parse_keys("k")),
                run: Rc::clone(&noop),
                active: None,
                quiet: false,
                hold: None,
            },
            Shortcut {
                token: 5,
                keys: KeySource::Fixed(parse_keys("cmd+a")),
                run: Rc::clone(&noop),
                active: None,
                quiet: false,
                hold: None,
            },
        ];
        let esc = pressed_keys(Key::Escape, None, ModifierType::empty());
        assert_eq!(
            resolve_shortcut(&shortcuts, &esc, true).map(|s| s.token),
            Some(1),
            "pure Escape must fire while a text field has focus"
        );
        let shift_esc = pressed_keys(Key::Escape, None, ModifierType::SHIFT_MASK);
        assert!(
            resolve_shortcut(&shortcuts, &shift_esc, true).is_none(),
            "Shift+Escape must still yield to text editing"
        );
        let space = pressed_keys(Key::space, None, ModifierType::empty());
        assert!(resolve_shortcut(&shortcuts, &space, true).is_none());
        let letter_k = pressed_keys(Key::k, None, ModifierType::empty());
        assert!(resolve_shortcut(&shortcuts, &letter_k, true).is_none());
        let ctrl_a = pressed_keys(Key::a, None, ModifierType::CONTROL_MASK);
        assert!(resolve_shortcut(&shortcuts, &ctrl_a, true).is_none());
    }

    #[test]
    fn shifted_symbols_match_the_key_shift_is_held_on() {
        let control_shift = ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK;
        // Ctrl+Shift+/ types `?` on a US layout.
        let pressed = pressed_keys(Key::question, Some(Key::slash), control_shift);
        assert!(pressed.contains(&parse_keys("cmd+shift+/")), "{pressed:?}");
        assert!(pressed.contains(&parse_keys("cmd+?")), "{pressed:?}");
        assert!(!pressed.contains(&parse_keys("cmd+/")), "{pressed:?}");
        // A letter is the same key with and without Shift.
        assert_eq!(
            pressed_keys(Key::K, Some(Key::k), control_shift),
            [parse_keys("cmd+shift+k")]
        );
        // Without Shift, the typed key alone.
        assert_eq!(
            pressed_keys(Key::slash, Some(Key::slash), ModifierType::CONTROL_MASK),
            [parse_keys("cmd+/")]
        );
        // Lock and pointer buttons do not change the shortcut.
        assert_eq!(
            pressed_keys(
                Key::s,
                Some(Key::s),
                ModifierType::CONTROL_MASK | ModifierType::LOCK_MASK | ModifierType::BUTTON1_MASK
            ),
            [parse_keys("cmd+s")]
        );
        assert!(pressed_keys(Key::F1, None, ModifierType::empty()).is_empty());
    }

    #[test]
    fn close_results_match_the_session_catalog() {
        let (types, _) = session_catalog();
        let ty = Type::Record {
            name: "CloseResult".into(),
        };
        let outcomes = &types.enum_def("CloseOutcome").expect("outcomes").variants;
        for (outcome, name) in [
            (CLOSED, "Closed"),
            (REJECTED, "Rejected"),
            (CONFIRMATION_REQUIRED, "ConfirmationRequired"),
        ] {
            assert_eq!(outcomes[outcome as usize].name, name);
        }
        let rejected = CloseResult::rejected("main#1", 4, "busy".into()).to_value();
        rejected.check(&ty, &types).expect("a CloseResult");
        assert_eq!(
            rejected,
            Value::Record(vec![
                Value::unit_variant(REJECTED),
                Value::Text("main#1".into()),
                Value::none(),
                Value::Int(4),
                Value::List(Vec::new()),
                Value::none(),
                Value::some(Value::Text("busy".into())),
            ])
        );
        let waiting = CloseResult {
            outcome: CONFIRMATION_REQUIRED,
            confirmation: Some("close-1".into()),
            decisions: vec![0, 1, 2],
            message: Some("Save the draft?".into()),
            ..CloseResult::closed("main#1", 5)
        };
        waiting
            .to_value()
            .check(&ty, &types)
            .expect("a CloseResult");
    }

    #[test]
    fn window_actions_match_the_session_catalog() {
        let (types, _) = session_catalog();
        let actions = &types.enum_def("WindowAction").expect("actions").variants;
        for (action, name) in [
            (Action::Activate, "Activate"),
            (Action::Close, "Close"),
            (Action::Minimize, "Minimize"),
            (Action::Restore, "Restore"),
            (Action::Maximize, "Maximize"),
            (Action::Resize, "Resize"),
        ] {
            assert_eq!(actions[action as usize].name, name);
        }
    }

    /// Start a host whose windows own one draft: a title and whether it is
    /// done.
    fn drafts() {
        let mut def = app();
        def.sessions = vec![crate::SessionDef {
            name: "draft",
            fields: vec![
                ("title", Type::Text, Value::Text(String::new())),
                ("done", Type::Bool, Value::Bool(false)),
            ],
        }];
        start(def);
    }

    /// A registered instance: success, generation, id, then each session
    /// slot and its values.
    fn instance(session: u32) -> Writer {
        let mut writer = Writer::new();
        writer.u8(0);
        writer.u64(2);
        writer.text("editor#2");
        writer.u32(1);
        writer.u32(session);
        writer.text("Notes");
        writer.u8(1);
        writer
    }

    #[test]
    fn new_instances_decode_their_drafts() {
        drafts();
        let (generation, id, cells) = decode_instance(&instance(0).bytes).expect("an instance");
        assert_eq!((generation, id.as_str()), (2, "editor#2"));
        let values: Vec<Value> = cells[&0].iter().map(Cell::peek).collect();
        assert_eq!(values, [Value::Text("Notes".into()), Value::Bool(true)]);
    }

    #[test]
    fn malformed_instances_fail() {
        drafts();
        assert_eq!(
            decode_instance(&instance(3).bytes).err(),
            Some(Failure::new("invalid_reply", "unknown session type"))
        );
        let mut truncated = instance(0).bytes;
        truncated.pop();
        assert_eq!(
            decode_instance(&truncated)
                .err()
                .map(|failure| failure.code),
            Some("invalid_reply".to_string())
        );
        let mut refused = Writer::new();
        refused.u8(1);
        refused.text("window_limit");
        refused.text("Only one editor can be open");
        assert_eq!(
            decode_instance(&refused.bytes).err(),
            Some(Failure::new("window_limit", "Only one editor can be open"))
        );
    }

    #[test]
    fn menu_bar_mounts_only_on_the_primary_standard_window() {
        fn empty_render(_: &Parent, _: &Ctx) {}
        fn empty_menu_bar(_: &Ctx, _: &mut crate::MenuBarBuilder) {}

        let window = |id: &'static str| crate::WindowDef {
            id,
            title: "title",
            settings: false,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            resizable: crate::WindowResizable::Both,
            initial_open: false,
            sessions: Vec::new(),
            render: empty_render,
            close: None,
            dialog: false,
            utility: false,
            overlay: None,
            unified: false,
            borderless: false,
            always_on_top: None,
            skip_taskbar: false,
            backdrop: None,
            appearance: None,
            dynamic_height: None,
            persist_frame: false,
            hover_leave_delay: None,
            attach_to: None,
            attach_edge: None,
            attach_gap: 0.0,
            attach_inset: 0.0,
            pass_through: false,
            no_activate: false,
            shown: None,
            idle_after: None,
            immersive: None,
            idle_enabled: None,
            keep_screen_on: None,
            has_drag_area: false,
            hide_on_deactivate: None,
            snap_to_edges: None,
            multi: false,
            reusable: false,
        };

        let mut def = app();
        let primary = window("main");
        assert!(!window_has_menu_bar(&def, &primary));

        def.menu_bar = Some(empty_menu_bar);
        assert!(window_has_menu_bar(&def, &primary));

        let mut primary_unified = window("main");
        primary_unified.unified = true;
        assert!(window_has_menu_bar(&def, &primary_unified));

        let mut primary_borderless = window("main");
        primary_borderless.borderless = true;
        assert!(!window_has_menu_bar(&def, &primary_borderless));

        let secondary = window("secondary");
        assert!(!window_has_menu_bar(&def, &secondary));

        let mut secondary_unified = window("secondary");
        secondary_unified.unified = true;
        assert!(!window_has_menu_bar(&def, &secondary_unified));

        let mut dialog = window("main");
        dialog.dialog = true;
        assert!(!window_has_menu_bar(&def, &dialog));

        let mut utility = window("main");
        utility.utility = true;
        assert!(!window_has_menu_bar(&def, &utility));

        let mut settings = window("main");
        settings.settings = true;
        assert!(!window_has_menu_bar(&def, &settings));
    }

    #[test]
    fn horizontal_resize_edge_hits_only_left_and_right_strips() {
        use crate::WindowResizable;
        use gtk::gdk::SurfaceEdge;

        assert_eq!(
            resize_edge(WindowResizable::Horizontal, true, 3.0, 40.0, 420.0, 80.0),
            Some(SurfaceEdge::West)
        );
        assert_eq!(
            resize_edge(WindowResizable::Horizontal, true, 416.0, 40.0, 420.0, 80.0),
            Some(SurfaceEdge::East)
        );
        // Top and bottom edges stay locked under `resizable: horizontal`.
        assert_eq!(
            resize_edge(WindowResizable::Horizontal, true, 200.0, 1.0, 420.0, 80.0),
            None
        );
        assert_eq!(
            resize_edge(WindowResizable::Horizontal, true, 200.0, 79.0, 420.0, 80.0),
            None
        );
        assert_eq!(
            resize_edge(WindowResizable::None, true, 1.0, 1.0, 420.0, 80.0),
            None
        );
    }

    #[test]
    fn persisted_frame_width_round_trips_and_clamps_to_bounds() {
        let dir =
            std::env::temp_dir().join(format!("bern-gtk-persist-frame-{}", std::process::id()));
        let path = dir.join("window-frames.json");
        let _ = std::fs::remove_dir_all(&dir);

        save_persisted_width_to(&path, "mini", 512.4, Some(320.0), Some(720.0));
        assert_eq!(
            load_persisted_width_from(&path, "mini", Some(320.0), Some(720.0)),
            Some(512.0)
        );
        // Bounds tighten on a later launch: restored width clamps to [min, max].
        assert_eq!(
            load_persisted_width_from(&path, "mini", Some(320.0), Some(480.0)),
            Some(480.0)
        );
        assert_eq!(
            load_persisted_width_from(&path, "mini", Some(540.0), Some(720.0)),
            Some(540.0)
        );
        assert_eq!(
            load_persisted_width_from(&path, "other", Some(320.0), Some(720.0)),
            None
        );

        save_persisted_size_to(
            &path,
            "main",
            1280.6,
            Some(960.0),
            None,
            Some(840.2),
            Some(700.0),
            Some(1200.0),
        );
        assert_eq!(
            load_persisted_width_from(&path, "main", Some(960.0), None),
            Some(1281.0)
        );
        assert_eq!(
            load_persisted_height_from(&path, "main", Some(700.0), Some(1200.0)),
            Some(840.0)
        );
        assert_eq!(
            load_persisted_height_from(&path, "main", Some(900.0), Some(1200.0)),
            Some(900.0)
        );
        assert_eq!(
            load_persisted_height_from(&path, "mini", Some(48.0), None),
            None
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn borderless_background_drag_is_disabled_only_when_window_declares_drag_area() {
        fn empty_render(_: &Parent, _: &Ctx) {}

        let make = |borderless: bool, has_drag_area: bool| crate::WindowDef {
            id: "tool",
            title: "title",
            settings: false,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            resizable: crate::WindowResizable::Both,
            initial_open: false,
            sessions: Vec::new(),
            render: empty_render,
            close: None,
            dialog: false,
            utility: true,
            overlay: None,
            unified: false,
            borderless,
            always_on_top: None,
            skip_taskbar: false,
            backdrop: None,
            appearance: None,
            dynamic_height: None,
            persist_frame: false,
            hover_leave_delay: None,
            attach_to: None,
            attach_edge: None,
            attach_gap: 0.0,
            attach_inset: 0.0,
            pass_through: false,
            no_activate: false,
            shown: None,
            idle_after: None,
            immersive: None,
            idle_enabled: None,
            keep_screen_on: None,
            has_drag_area,
            hide_on_deactivate: None,
            snap_to_edges: None,
            multi: false,
            reusable: false,
        };

        assert!(should_install_borderless_background_drag(&make(
            true, false
        )));
        assert!(!should_install_borderless_background_drag(&make(
            true, true
        )));
        let work = (0, 28, 1920, 1040);
        let full = (0, 0, 1920, 1080);
        assert_eq!(
            compute_snapped_origin(10, 38, 400, 120, work, full, 14),
            Some((0, 28))
        );
        assert_eq!(
            compute_snapped_origin(1512, 912, 400, 120, work, full, 14),
            Some((1520, 920))
        );
        assert_eq!(
            compute_snapped_origin(400, 400, 400, 120, work, full, 14),
            None
        );
        assert!(!should_install_borderless_background_drag(&make(
            false, false
        )));
        assert!(!should_install_borderless_background_drag(&make(
            false, true
        )));

        // Auxiliary hot-reuse eligibility: non-primary, non-attached, non-overlay,
        // non-multi, non-dialog windows marked `reusable: true` qualify.
        let mut aux = make(false, false);
        aux.reusable = true;
        assert!(can_hot_reuse(&aux, "main", &[]));
        assert!(!can_hot_reuse(&aux, "tool", &[])); // primary window is never hot-reused
        let mut dialog = make(false, false);
        dialog.reusable = true;
        dialog.dialog = true;
        assert!(!can_hot_reuse(&dialog, "main", &[]));
        let mut multi = make(false, false);
        multi.reusable = true;
        multi.multi = true;
        assert!(!can_hot_reuse(&multi, "main", &[]));
        let mut attached = make(false, false);
        attached.reusable = true;
        attached.attach_to = Some("main");
        assert!(!can_hot_reuse(&attached, "main", &[]));
        let mut child_of_aux = make(false, false);
        child_of_aux.id = "aux_bar";
        child_of_aux.attach_to = Some("tool");
        assert!(!can_hot_reuse(&aux, "main", &[child_of_aux]));
    }

    pub(crate) fn window_body_stays_below_menu_bar_after_render() {
        let probe = gtk::DrawingArea::new();
        let menu_bar = gtk::PopoverMenuBar::from_model(None::<&gio::MenuModel>);
        let (content, body) = build_window_content(&probe, Some(menu_bar.upcast_ref()));

        // `Parent::of_window(&body)` inserts index 0 via `insert_child_after(w, None)`,
        // which prepends inside `body` without disturbing `probe` or `menu_bar` above it.
        let root = Parent::of_window(&body);
        let first = gtk::Label::new(Some("first"));
        let second = gtk::Label::new(Some("second"));
        root.add(&first);
        root.add(&second);

        let child0 = content.first_child().expect("probe");
        let child1 = child0.next_sibling().expect("menu bar");
        let child2 = child1.next_sibling().expect("body");
        assert_eq!(&child0, probe.upcast_ref::<gtk::Widget>());
        assert_eq!(&child1, menu_bar.upcast_ref::<gtk::Widget>());
        assert_eq!(&child2, body.upcast_ref::<gtk::Widget>());
        assert!(child2.next_sibling().is_none());

        let body0 = body.first_child().expect("first rendered child");
        let body1 = body0.next_sibling().expect("second rendered child");
        assert_eq!(&body0, first.upcast_ref::<gtk::Widget>());
        assert_eq!(&body1, second.upcast_ref::<gtk::Widget>());
    }

    pub(crate) fn unified_menu_bar_routes_into_split_header_and_restores() {
        let page = Page::new();
        assert!(!page.accepts_menu_slot());
        page.enable_menu_slot();
        assert!(page.accepts_menu_slot());

        let header_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let fallback_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        fallback_slot.set_visible(false);
        let menu_bar = gtk::PopoverMenuBar::from_model(None::<&gio::MenuModel>);
        header_slot.append(&menu_bar);

        // Initial state: outer header visible -> stays in outer header slot.
        sync_unified_menu_bar(
            &menu_bar,
            &header_slot,
            &fallback_slot,
            page.menu_slot().as_ref(),
            page.header_hidden(),
            false,
        );
        assert_eq!(menu_bar.parent().as_ref(), Some(header_slot.upcast_ref()));
        assert!(header_slot.is_visible());
        assert!(!fallback_slot.is_visible());
        assert!(menu_bar.is_visible());

        // Mounting a SplitView hides the outer header and provides a detail header slot.
        let shown = crate::reactive::Cell::new(true);
        let split_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        split_slot.set_visible(false);
        let split_scope = crate::reactive::Scope::detached();
        split_scope.run(|| {
            page.hide_header(vec![shown.clone()]);
            page.push_menu_slot(vec![shown.clone()], split_slot.clone());
        });

        sync_unified_menu_bar(
            &menu_bar,
            &header_slot,
            &fallback_slot,
            page.menu_slot().as_ref(),
            page.header_hidden(),
            false,
        );
        assert_eq!(menu_bar.parent().as_ref(), Some(split_slot.upcast_ref()));
        assert!(!header_slot.is_visible());
        assert!(!fallback_slot.is_visible());
        assert!(split_slot.is_visible());
        assert!(menu_bar.is_visible());

        // Immersive mode hides the active slot and menu bar without moving it to fallback.
        sync_unified_menu_bar(
            &menu_bar,
            &header_slot,
            &fallback_slot,
            page.menu_slot().as_ref(),
            page.header_hidden(),
            true,
        );
        assert_eq!(menu_bar.parent().as_ref(), Some(split_slot.upcast_ref()));
        assert!(!split_slot.is_visible());
        assert!(!fallback_slot.is_visible());
        assert!(!menu_bar.is_visible());

        // Conditionally hiding the SplitView restores the outer header slot cleanly.
        shown.set(false);
        sync_unified_menu_bar(
            &menu_bar,
            &header_slot,
            &fallback_slot,
            page.menu_slot().as_ref(),
            page.header_hidden(),
            false,
        );
        assert_eq!(menu_bar.parent().as_ref(), Some(header_slot.upcast_ref()));
        assert!(header_slot.is_visible());
        assert!(!split_slot.is_visible());
        assert!(!fallback_slot.is_visible());

        // Showing again moves back to split_slot, then disposing the scope restores outer header.
        shown.set(true);
        sync_unified_menu_bar(
            &menu_bar,
            &header_slot,
            &fallback_slot,
            page.menu_slot().as_ref(),
            page.header_hidden(),
            false,
        );
        assert_eq!(menu_bar.parent().as_ref(), Some(split_slot.upcast_ref()));
        split_scope.dispose();
        sync_unified_menu_bar(
            &menu_bar,
            &header_slot,
            &fallback_slot,
            page.menu_slot().as_ref(),
            page.header_hidden(),
            false,
        );
        assert_eq!(menu_bar.parent().as_ref(), Some(header_slot.upcast_ref()));
        assert!(header_slot.is_visible());
        assert!(!split_slot.is_visible());
        assert!(!fallback_slot.is_visible());

        // If another container hides the outer header without registering a menu slot,
        // the menu bar falls back to the top fallback slot (above `body`).
        let other_scope = crate::reactive::Scope::detached();
        other_scope.run(|| {
            page.hide_header(Vec::new());
        });
        sync_unified_menu_bar(
            &menu_bar,
            &header_slot,
            &fallback_slot,
            page.menu_slot().as_ref(),
            page.header_hidden(),
            false,
        );
        assert_eq!(menu_bar.parent().as_ref(), Some(fallback_slot.upcast_ref()));
        assert!(!header_slot.is_visible());
        assert!(fallback_slot.is_visible());
        other_scope.dispose();
    }
}
