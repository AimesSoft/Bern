//! Native windows of the `WindowSet`: GPUI opens one platform window per
//! instance on every desktop, and the session runtime learns of each,
//! including window facts (`bern_window_facts`), close confirmation
//! (`bern_window_request_close` / `bern_window_confirm_close`), modal dialog
//! blocking, presentation commands and screenshots.

use crate::ctx::Win;
use crate::host::{host, status, take};
use crate::protocol::{Value, Writer, decode};
use crate::session::Control;
use crate::units::px;
use crate::{Appearance, CloseCheck, Ctx, Failure, WindowDef, text, theme};
#[cfg(target_os = "linux")]
use gpui::deferred;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Context, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, KeyUpEvent, MouseButton, ParentElement, Render, StatefulInteractiveElement,
    Styled, TitlebarOptions, WeakEntity, Window, WindowAppearance, WindowBounds, WindowOptions,
    div, point, size,
};
use std::cell::RefCell;
use std::rc::Rc;

/// Pending close confirmation awaiting the user or `window.confirm_close`.
#[derive(Clone, Debug)]
pub(crate) struct PendingClose {
    pub(crate) id: String,
    pub(crate) message: String,
    pub(crate) can_save: bool,
    pub(crate) draft_revision: u64,
    #[cfg(target_os = "linux")]
    pub(crate) keyboard_choice: Option<u32>,
}

/// Outcome of `window.close` / `window.confirm_close`, matching the session
/// catalog's `CloseResult` record.
pub(crate) struct CloseResult {
    pub(crate) outcome: u32, // 0 Closed, 1 Rejected, 2 ConfirmationRequired
    pub(crate) window: String,
    pub(crate) confirmation: Option<String>,
    pub(crate) draft_revision: u64,
    pub(crate) decisions: Vec<u32>,
    pub(crate) message: Option<String>,
    pub(crate) reason: Option<String>,
}

const CLOSED: u32 = 0;
const REJECTED: u32 = 1;
const CONFIRMATION_REQUIRED: u32 = 2;

impl CloseResult {
    pub(crate) fn closed(window: &str, draft_revision: u64) -> Self {
        Self {
            outcome: CLOSED,
            window: window.to_string(),
            confirmation: None,
            draft_revision,
            decisions: Vec::new(),
            message: None,
            reason: None,
        }
    }

    pub(crate) fn rejected(window: &str, draft_revision: u64, reason: String) -> Self {
        Self {
            outcome: REJECTED,
            window: window.to_string(),
            confirmation: None,
            draft_revision,
            decisions: Vec::new(),
            message: None,
            reason: Some(reason),
        }
    }

    pub(crate) fn to_value(&self) -> Value {
        let opt = |value: &Option<String>| match value {
            Some(text) => Value::some(Value::Text(text.clone())),
            None => Value::none(),
        };
        Value::Record(vec![
            Value::Enum {
                variant: self.outcome,
                fields: Vec::new(),
            },
            Value::Text(self.window.clone()),
            opt(&self.confirmation),
            Value::Int(self.draft_revision as i64),
            Value::List(
                self.decisions
                    .iter()
                    .map(|&d| Value::Enum {
                        variant: d,
                        fields: Vec::new(),
                    })
                    .collect(),
            ),
            opt(&self.message),
            opt(&self.reason),
        ])
    }
}

/// The root view of a window instance: its content, built again on every
/// render in the colors of the window's appearance.
struct WindowView {
    def: &'static WindowDef,
    win: Rc<Win>,
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    applied_background: std::cell::Cell<Option<gpui::WindowBackgroundAppearance>>,
}

/// Desired Linux/FreeBSD surface background appearance for a window frame.
///
/// Floating client-side decorated windows need a transparent surface so their
/// outer shadow padding (`inset > 0`) and rounded corners (`corner > 0`)
/// composite cleanly. Tiled, maximized, fullscreen, borderless, and
/// server-decorated windows (`inset == 0 && corner == 0`) can switch to an
/// opaque surface unless the window itself requires transparency or blur.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn linux_window_background_appearance(
    base: gpui::WindowBackgroundAppearance,
    inset: f32,
    corner: f32,
) -> gpui::WindowBackgroundAppearance {
    if base != gpui::WindowBackgroundAppearance::Opaque {
        return base;
    }
    if inset > 0.0 || corner > 0.0 {
        gpui::WindowBackgroundAppearance::Transparent
    } else {
        gpui::WindowBackgroundAppearance::Opaque
    }
}

/// Returns `Some(desired)` only when the window's surface background
/// appearance actually changes, updating the cached value in place.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn next_window_background_appearance(
    applied: &std::cell::Cell<Option<gpui::WindowBackgroundAppearance>>,
    desired: gpui::WindowBackgroundAppearance,
) -> Option<gpui::WindowBackgroundAppearance> {
    if applied.get() == Some(desired) {
        return None;
    }
    applied.set(Some(desired));
    Some(desired)
}

struct PendingOpen {
    kind: usize,
    key: Rc<str>,
    id: String,
    waiters: Vec<OpenCallback>,
}

const PANEL_DEACTIVATE_REOPEN_GUARD: std::time::Duration = std::time::Duration::from_millis(350);
const IDLE_TRIM_DEBOUNCE: std::time::Duration = std::time::Duration::from_secs(2);

thread_local! {
    /// The root views of the open windows.
    static VIEWS: RefCell<Vec<WeakEntity<WindowView>>> = const { RefCell::new(Vec::new()) };
    /// Open dialog window instance ids; while non-empty, non-dialog windows are blocked.
    static OPEN_DIALOGS: RefCell<Vec<Rc<str>>> = const { RefCell::new(Vec::new()) };
    /// Window instances currently being created asynchronously by `App::open_window`.
    static PENDING_OPENS: RefCell<Vec<PendingOpen>> = const { RefCell::new(Vec::new()) };
    /// Monotonic timestamp when a `StatusItem(panel:)` window was dismissed by
    /// application deactivation, used to swallow a tray click that caused that
    /// deactivation instead of immediately reopening the panel.
    static LAST_PANEL_DEACTIVATE_DISMISS: std::cell::Cell<Option<std::time::Instant>> =
        const { std::cell::Cell::new(None) };
    /// Monotonic timestamp of the last idle/background memory trim.
    static LAST_IDLE_TRIM: std::cell::Cell<Option<std::time::Instant>> =
        const { std::cell::Cell::new(None) };
    /// Monotonic timestamp of the last UI redraw/activity, used to debounce
    /// post-interaction idle memory trimming without spawning per-frame tasks.
    static LAST_UI_ACTIVITY: std::cell::Cell<Option<std::time::Instant>> =
        const { std::cell::Cell::new(None) };
    /// True while an application quit request is walking open windows with
    /// `confirm_close` checks.
    static QUIT_PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether a single debounced post-interaction idle trim task is armed.
    static IDLE_TRIM_ARMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Open GPUI window handles mapped to their `Win` metadata so window
    /// closures via `remove_window()` always run `cleanup_closed` exactly once.
    static OPEN_WINS: RefCell<std::collections::HashMap<gpui::WindowId, Rc<Win>>> =
        RefCell::new(std::collections::HashMap::new());
}

const POST_INTERACTION_IDLE_TRIM_DELAY: std::time::Duration = std::time::Duration::from_secs(3);

fn release_system_memory() {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        unsafe {
            let _ = malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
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

fn trim_memory_now(cx: &mut App) {
    LAST_IDLE_TRIM.with(|ts| ts.set(Some(std::time::Instant::now())));
    crate::pictures::trim_idle();
    crate::content::trim_idle(cx);
    crate::filters::trim_idle(cx);
    crate::canvas::trim_idle();
    release_system_memory();
}

fn trim_memory_on_idle(cx: &mut App) {
    let recent =
        LAST_IDLE_TRIM.with(|ts| ts.get().is_some_and(|at| at.elapsed() < IDLE_TRIM_DEBOUNCE));
    if recent {
        return;
    }
    trim_memory_now(cx);
}

/// Record UI activity and ensure a single debounced idle memory trim runs
/// once activity stays quiet for `POST_INTERACTION_IDLE_TRIM_DELAY`.
pub(crate) fn schedule_idle_trim(cx: &mut App) {
    LAST_UI_ACTIVITY.with(|ts| ts.set(Some(std::time::Instant::now())));
    let already_armed = IDLE_TRIM_ARMED.with(|armed| {
        if armed.get() {
            true
        } else {
            armed.set(true);
            false
        }
    });
    if already_armed {
        return;
    }
    cx.spawn(async move |cx| {
        loop {
            let wait = LAST_UI_ACTIVITY.with(|ts| {
                ts.get().map_or(std::time::Duration::ZERO, |at| {
                    POST_INTERACTION_IDLE_TRIM_DELAY.saturating_sub(at.elapsed())
                })
            });
            if wait.is_zero() {
                break;
            }
            cx.background_executor().timer(wait).await;
        }
        cx.update(|cx| {
            IDLE_TRIM_ARMED.with(|armed| armed.set(false));
            trim_memory_on_idle(cx);
        });
    })
    .detach();
}

fn swallow_recent_panel_deactivate_dismiss() -> bool {
    LAST_PANEL_DEACTIVATE_DISMISS.with(|ts| {
        ts.take()
            .is_some_and(|at| at.elapsed() < PANEL_DEACTIVATE_REOPEN_GUARD)
    })
}

/// Whether `window_id` is currently blocked by an open modal dialog window
/// or a close confirmation dialog on itself.
pub(crate) fn is_blocked(window_id: &str) -> bool {
    OPEN_DIALOGS.with(|dialogs| {
        let dialogs = dialogs.borrow();
        !dialogs.is_empty() && !dialogs.iter().any(|id| id.as_ref() == window_id)
    })
}

/// Parse `BERN_APPEARANCE=light|dark` override for runtime visual verification.
fn parse_appearance_override(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "light" => Some(false),
        "dark" => Some(true),
        _ => None,
    }
}

fn env_appearance_override() -> Option<bool> {
    let raw = std::env::var("BERN_APPEARANCE").ok()?;
    parse_appearance_override(&raw)
}

/// Whether the window draws dark: the application's choice, else
/// `BERN_APPEARANCE`, else the system's appearance.
fn dark(win: &Rc<Win>, system: WindowAppearance) -> bool {
    let def = host().def;
    let chosen = def.appearance.map(|appearance| {
        appearance(&Ctx::root(
            theme::of(false, None),
            (None, None),
            Rc::clone(win),
            "",
            None,
        ))
    });
    match chosen {
        Some(Appearance::Light) => false,
        Some(Appearance::Dark) => true,
        _ => env_appearance_override().unwrap_or(matches!(
            system,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        )),
    }
}

impl WindowView {
    fn ctx(&self, system: WindowAppearance, controls: Option<Rc<RefCell<Vec<Control>>>>) -> Ctx {
        let def = host().def;
        let dark = dark(&self.win, system);
        // The palette and accent the application chooses, else its brand.
        let probe = Ctx::root(
            theme::of(dark, None),
            (None, None),
            Rc::clone(&self.win),
            "",
            None,
        );
        if let Some(palette) = def.palette {
            theme::set_palette(&palette(&probe));
        }
        let follow_system = def
            .dynamic_color_binding
            .map_or(def.dynamic_color, |binding| binding(&probe));
        let seeds = match theme::palette_accent()
            .or_else(|| def.accent.and_then(|accent| accent(&probe)))
        {
            Some((light, dark)) => (Some(light), Some(dark)),
            None => {
                let dynamic = if follow_system {
                    crate::dynamic_color::seeds()
                } else {
                    crate::dynamic_color::Seeds::default()
                };
                (
                    dynamic.light.or(def.brand_seed),
                    dynamic.dark.or(def.brand_seed),
                )
            }
        };
        let seed = if dark { seeds.1 } else { seeds.0 };
        Ctx::root(
            theme::of(dark, seed),
            seeds,
            Rc::clone(&self.win),
            self.def.id,
            controls,
        )
    }
}

fn views() -> Vec<WeakEntity<WindowView>> {
    VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        views.retain(|view| view.upgrade().is_some());
        views.clone()
    })
}

fn resizable(def: &WindowDef) -> bool {
    def.resizable
        && ((!def.utility && !def.dialog) || def.min_width.is_some() || def.min_height.is_some())
}

/// Report platform window facts to `bern_window_facts` (`source`: 0 Command, 1 System).
fn report_facts(win: &Win, def: &WindowDef, window: &Window, source: u8, force: bool) {
    let facts = crate::native::window_facts(window, resizable(def));
    if !force && win.last_facts.get() == Some(facts) {
        return;
    }
    win.last_facts.set(Some(facts));
    // SAFETY: the handle is live while windows are open.
    unsafe {
        bern_ffi::bern_window_facts(
            host().app(),
            win.kind as u32,
            win.generation,
            source,
            facts.visibility,
            facts.size,
            facts.x,
            facts.y,
            facts.width,
            facts.height,
            u8::from(facts.focused),
            facts.actions,
        );
    }
}

/// Something every window shows changed: each builds its content again,
/// at once where it is shown and when it is next shown elsewhere (macOS
/// draws no frames for a window hidden behind others).
pub(crate) fn changed(cx: &mut App) {
    for view in views() {
        let _ = view.update(cx, |_, cx| cx.notify());
    }
}

/// Redraw only the single window matching `window_id`.
pub(crate) fn changed_window(cx: &mut App, window_id: &str) {
    for view in views() {
        let _ = view.update(cx, |window, cx| {
            if window.win.id.as_ref() == window_id {
                cx.notify();
            }
        });
    }
}

/// Redraw only the single window matching `window_id`, marking the
/// invalidation as tracked (session draft updates).
pub(crate) fn changed_window_tracked(cx: &mut App, window_id: &str) {
    for view in views() {
        let _ = view.update(cx, |window, cx| {
            if window.win.id.as_ref() == window_id {
                cx.notify_tracked();
            }
        });
    }
}

/// Redraw only the windows whose ids are in `window_ids`.
pub(crate) fn changed_windows(cx: &mut App, window_ids: &std::collections::HashSet<String>) {
    if window_ids.is_empty() {
        return;
    }
    for view in views() {
        let _ = view.update(cx, |window, cx| {
            if window_ids.contains(window.win.id.as_ref()) {
                cx.notify();
            }
        });
    }
}

/// Redraw only the windows that read at least one of `fields`.
pub(crate) fn changed_fields(cx: &mut App, fields: &[usize]) {
    if fields.is_empty() {
        return;
    }
    for view in views() {
        let _ = view.update(cx, |window, cx| {
            if window
                .def
                .engine_fields
                .iter()
                .any(|read| fields.contains(read))
            {
                cx.notify_tracked();
            }
        });
    }
}

/// The controls of every open window, from its content built once more
/// for the purpose.
pub(crate) fn controls(cx: &mut App) -> Vec<Control> {
    let listed = Rc::new(RefCell::new(Vec::new()));
    for view in views() {
        let _ = view.update(cx, |view, _| {
            let ctx = view.ctx(WindowAppearance::Light, Some(Rc::clone(&listed)));
            let ctx = ctx.grown(crate::Grow::ALL);
            drop((view.def.content)(&ctx));
        });
    }
    listed.take()
}

/// Find an open window handle matching `window_id`.
fn find_handle(window_id: &str, cx: &mut App) -> Result<AnyWindowHandle, Failure> {
    cx.windows()
        .into_iter()
        .find(|handle| {
            handle
                .update(cx, |root, _, cx| {
                    root.downcast::<gpui_base::Root>()
                        .ok()
                        .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                        .is_some_and(|view| view.read(cx).win.id.as_ref() == window_id)
                })
                .unwrap_or(false)
        })
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))
}

fn find_handle_by_kind_and_key(
    kind_id: &str,
    key: &str,
    cx: &mut App,
) -> Result<AnyWindowHandle, Failure> {
    cx.windows()
        .into_iter()
        .find(|handle| {
            handle
                .update(cx, |root, _, cx| {
                    root.downcast::<gpui_base::Root>()
                        .ok()
                        .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                        .is_some_and(|view| {
                            let view = view.read(cx);
                            view.def.id == kind_id && view.win.key.as_ref() == key
                        })
                })
                .unwrap_or(false)
        })
        .ok_or_else(|| {
            Failure::new(
                "target_not_found",
                format!("no open window `{kind_id}` for key `{key}`"),
            )
        })
}

/// Find the default window for commands that take an optional window id
/// (active window, else primary window, else first open window).
fn default_handle(cx: &mut App) -> Result<AnyWindowHandle, Failure> {
    let primary = host().def.primary;
    let windows = cx.windows();
    if let Some(active) = windows.iter().copied().find(|handle| {
        handle
            .update(cx, |_, window, _| window.is_window_active())
            .unwrap_or(false)
    }) {
        return Ok(active);
    }
    if let Some(main) = windows.iter().copied().find(|handle| {
        handle
            .update(cx, |root, _, cx| {
                root.downcast::<gpui_base::Root>()
                    .ok()
                    .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                    .is_some_and(|view| view.read(cx).def.id == primary)
            })
            .unwrap_or(false)
    }) {
        return Ok(main);
    }
    windows
        .into_iter()
        .next()
        .ok_or_else(|| Failure::new("target_not_found", "no open window"))
}

fn view_info(handle: AnyWindowHandle, cx: &mut App) -> Option<(&'static WindowDef, Rc<Win>)> {
    handle
        .update(cx, |root, _, cx| {
            let view = root
                .downcast::<gpui_base::Root>()
                .ok()
                .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())?;
            let read = view.read(cx);
            Some((read.def, Rc::clone(&read.win)))
        })
        .ok()
        .flatten()
}

fn evaluate_close(def: &'static WindowDef, win: &Rc<Win>) -> Option<CloseCheck> {
    let check = def.close?;
    let ctx = Ctx::root(
        theme::of(false, host().def.brand_seed),
        (host().def.brand_seed, host().def.brand_seed),
        Rc::clone(win),
        def.id,
        None,
    );
    Some(check(&ctx))
}

fn sync_keep_screen_on(win: &Win, window: &gpui::Window) {
    let want = !win.cleaned_up.get()
        && win.keep_screen_on.get()
        && window.is_window_active()
        && crate::native::window_facts(window, false).visibility == 0;
    if win.applied_keep_screen_on.get() != want {
        win.applied_keep_screen_on.set(want);
        crate::native::set_keep_screen_on(&win.id, Some(window), want);
    }
}

fn cleanup_closed(win: &Win, cx: &mut App) {
    if !win.take_cleanup() {
        return;
    }
    if win.applied_keep_screen_on.replace(false) {
        crate::native::set_keep_screen_on(&win.id, None, false);
    }
    OPEN_DIALOGS.with(|dialogs| {
        dialogs
            .borrow_mut()
            .retain(|id| id.as_ref() != win.id.as_ref())
    });
    crate::query::end(&win.id, true);
    crate::media::end(&win.id, true);
    crate::media::forget_window(&win.id);
    crate::webpage::end(&win.id, true, cx);
    crate::skeleton::end(&win.id, true);
    crate::content::end_streaming(&win.id, true);
    crate::motion::forget(&win.id);
    crate::layout::forget_window(&win.id);
    crate::table::forget_window(&win.id);
    crate::content::forget_window(&win.id);
    crate::filters::forget_window(&win.id, cx);
    crate::svg::forget_window(&win.id, cx);
    trim_memory_now(cx);
    // SAFETY: the handle is live while windows are open.
    unsafe { bern_ffi::bern_window_closed(host().app(), win.kind as u32, win.generation) };
}

/// Ensures every removed window runs `cleanup_closed` and notifies `bern-ffi`
/// even when closed programmatically via `window.remove_window()`.
pub(crate) fn on_window_closed(window_id: gpui::WindowId, cx: &mut App) {
    let win = OPEN_WINS.with(|wins| wins.borrow_mut().remove(&window_id));
    if let Some(win) = win {
        cleanup_closed(&win, cx);
    }
}

enum CloseTarget<'a> {
    Current(&'a mut Window),
    Handle(AnyWindowHandle),
}

fn remove_window_target(target: CloseTarget<'_>, cx: &mut App) -> bool {
    match target {
        CloseTarget::Current(window) => {
            // Callbacks triggered from inside this window (such as clicking a
            // close dialog button or pressing Escape) cannot update the window
            // through its handle: GPUI temporarily takes the window out of the
            // app during the event.
            window.remove_window();
            true
        }
        CloseTarget::Handle(handle) => handle
            .update(cx, |_, window, _| window.remove_window())
            .is_ok(),
    }
}

fn remove_window_and_cleanup(win: &Win, target: CloseTarget<'_>, cx: &mut App) {
    remove_window_target(target, cx);
    cleanup_closed(win, cx);
}

fn request_close_inner(
    def: &'static WindowDef,
    win: &Rc<Win>,
    close_target: Option<(CloseTarget<'_>, &mut App)>,
) -> Result<CloseResult, Failure> {
    let check = evaluate_close(def, win);
    let needs = check.as_ref().is_some_and(|check| check.needs_confirmation);
    let can_save = check.as_ref().is_some_and(|check| check.save.is_some());
    // SAFETY: the handle is live while the application runs.
    let bytes = take(unsafe {
        bern_ffi::bern_window_request_close(
            host().app(),
            win.kind as u32,
            win.generation,
            u8::from(needs),
            u8::from(can_save),
        )
    });
    let mut reader = status(&bytes)?;
    let malformed = |error: crate::protocol::CodecError| Failure::new("invalid_reply", error.0);
    if reader.u8().map_err(malformed)? == 0 {
        win.allow_close.set(true);
        win.pending_close.borrow_mut().take();
        if let Some((target, cx)) = close_target {
            remove_window_and_cleanup(win, target, cx);
        }
        return Ok(CloseResult::closed(&win.id, 0));
    }
    let pending = PendingClose {
        id: reader.text().map_err(malformed)?,
        message: check.map(|check| check.message).unwrap_or_default(),
        can_save,
        draft_revision: reader.u64().map_err(malformed)?,
        #[cfg(target_os = "linux")]
        keyboard_choice: None,
    };
    *win.pending_close.borrow_mut() = Some(pending.clone());
    crate::host::redraw_window(win.id.as_ref());
    Ok(CloseResult {
        outcome: CONFIRMATION_REQUIRED,
        window: win.id.to_string(),
        confirmation: Some(pending.id.clone()),
        draft_revision: pending.draft_revision,
        decisions: if pending.can_save {
            vec![0, 1, 2]
        } else {
            vec![1, 2]
        },
        message: Some(pending.message),
        reason: None,
    })
}

fn confirm_close_inner(
    def: &'static WindowDef,
    win: &Rc<Win>,
    target: CloseTarget<'_>,
    confirmation: &str,
    decision: u32,
    cx: &mut App,
    completion: Box<dyn FnOnce(Result<CloseResult, Failure>)>,
) {
    let mut writer = Writer::new();
    writer.text(confirmation);
    writer.u32(decision);
    // SAFETY: the handle is live; the bytes are valid for this call.
    let bytes = take(unsafe {
        bern_ffi::bern_window_confirm_close(
            host().app(),
            win.kind as u32,
            win.generation,
            writer.bytes.as_ptr(),
            writer.bytes.len(),
        )
    });
    let revision = win
        .pending_close
        .borrow()
        .as_ref()
        .map(|pending| pending.draft_revision)
        .unwrap_or(0);
    let mut reader = match status(&bytes) {
        Ok(reader) => reader,
        Err(failure) => {
            if failure.code == "stale_confirmation"
                && win
                    .pending_close
                    .borrow()
                    .as_ref()
                    .is_some_and(|pending| pending.id == confirmation)
            {
                win.pending_close.borrow_mut().take();
                changed_window(cx, &win.id);
            }
            cancel_quit_if_pending();
            completion(Err(failure));
            return;
        }
    };
    let step = reader.u8().unwrap_or(2);
    win.pending_close.borrow_mut().take();
    changed_window(cx, &win.id);
    match step {
        0 => {
            win.allow_close.set(true);
            remove_window_and_cleanup(win, target, cx);
            completion(Ok(CloseResult::closed(&win.id, revision)));
            cx.defer(continue_quit_if_pending);
        }
        1 => {
            let Some(save) = evaluate_close(def, win).and_then(|check| check.save) else {
                cancel_quit_if_pending();
                completion(Err(Failure::new("invalid_params", "no save command")));
                return;
            };
            let saved_win = Rc::clone(win);
            let ctx = Ctx::root(
                theme::of(false, host().def.brand_seed),
                (host().def.brand_seed, host().def.brand_seed),
                Rc::clone(win),
                def.id,
                None,
            );
            let window_id = win.id.to_string();
            save(
                &ctx,
                Box::new(move |result| match result {
                    Ok(()) => {
                        saved_win.allow_close.set(true);
                        crate::host::window_command_close_id(window_id.clone());
                        completion(Ok(CloseResult::closed(&saved_win.id, revision)));
                    }
                    Err(failure) => {
                        cancel_quit_if_pending();
                        completion(Ok(CloseResult::rejected(
                            &saved_win.id,
                            revision,
                            format!("save_failed: {}: {}", failure.code, failure.message),
                        )))
                    }
                }),
            );
        }
        _ => {
            cancel_quit_if_pending();
            completion(Ok(CloseResult::rejected(
                &win.id,
                revision,
                "cancelled".into(),
            )))
        }
    }
}

fn cancel_quit_if_pending() {
    QUIT_PENDING.with(|pending| pending.set(false));
}

fn continue_quit_if_pending(cx: &mut App) {
    if QUIT_PENDING.with(|pending| pending.get()) {
        continue_quit(cx);
    }
}

fn next_quit_candidate(cx: &mut App) -> Option<(AnyWindowHandle, &'static WindowDef, Rc<Win>)> {
    let mut candidates = Vec::new();
    for handle in cx.windows() {
        let info = handle
            .update(cx, |root, _, cx| {
                root.downcast::<gpui_base::Root>()
                    .ok()
                    .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                    .map(|view| {
                        let view = view.read(cx);
                        (view.def, Rc::clone(&view.win))
                    })
            })
            .ok()
            .flatten();
        if let Some((def, win)) = info {
            candidates.push((handle, def, win));
        }
    }
    let primary = host().def.primary;
    candidates.sort_by(|(_, def_a, win_a), (_, def_b, win_b)| {
        let a_primary = def_a.id == primary && win_a.key.is_empty();
        let b_primary = def_b.id == primary && win_b.key.is_empty();
        b_primary
            .cmp(&a_primary)
            .then_with(|| win_a.id.as_ref().cmp(win_b.id.as_ref()))
    });
    for (handle, def, win) in candidates {
        if win.allow_close.get() {
            continue;
        }
        if win.pending_close.borrow().is_some()
            || evaluate_close(def, &win).is_some_and(|check| check.needs_confirmation)
        {
            return Some((handle, def, win));
        }
    }
    None
}

fn continue_quit(cx: &mut App) {
    while QUIT_PENDING.with(|pending| pending.get()) {
        let Some((handle, def, win)) = next_quit_candidate(cx) else {
            cancel_quit_if_pending();
            cx.quit();
            return;
        };
        cx.activate(true);
        let _ = handle.update(cx, |_, window, _| window.activate_window());
        if win.pending_close.borrow().is_some() {
            return;
        }
        match request_close_inner(def, &win, Some((CloseTarget::Handle(handle), cx))) {
            Ok(result) if result.outcome == CONFIRMATION_REQUIRED => return,
            Ok(_) => {}
            Err(_) => {
                cancel_quit_if_pending();
                return;
            }
        }
    }
}

/// Request quitting the application after honoring any window `confirm_close` checks.
pub(crate) fn request_quit(cx: &mut App) {
    if QUIT_PENDING.with(|pending| pending.get()) {
        if let Some((handle, _, _)) = next_quit_candidate(cx) {
            cx.activate(true);
            let _ = handle.update(cx, |_, window, _| window.activate_window());
        }
        return;
    }
    QUIT_PENDING.with(|pending| pending.set(true));
    continue_quit(cx);
}

#[cfg(target_os = "linux")]
pub(crate) fn intercept_close_confirmation(
    event: &gpui::KeystrokeEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let window_id = window.window_handle().window_id();
    let Some(win) = OPEN_WINS.with(|wins| wins.borrow().get(&window_id).cloned()) else {
        return;
    };
    let stroke = &event.keystroke;
    if win.close_decision_key.get() == Some(stroke.key.as_str()) {
        cx.stop_propagation();
        return;
    }
    let mut pending = win.pending_close.borrow_mut();
    let Some(pending_close) = pending.as_mut() else {
        return;
    };
    cx.stop_propagation();
    let mut modifiers = stroke.modifiers;
    let reverse = modifiers.shift;
    if stroke.key == "tab" {
        modifiers.shift = false;
    }
    if modifiers.modified() {
        return;
    }
    let (key, decision) = match stroke.key.as_str() {
        "escape" => ("escape", 2),
        "enter" => ("enter", pending_close.keyboard_choice.unwrap_or(2)),
        "space" => ("space", pending_close.keyboard_choice.unwrap_or(2)),
        "tab" => {
            // Decisions are displayed in descending order: Cancel, Discard, Save.
            let last = u32::from(!pending_close.can_save);
            let next = match (pending_close.keyboard_choice, reverse) {
                (None | Some(2), true) => last,
                (Some(choice), true) => choice + 1,
                (None, false) => 2,
                (Some(choice), false) if choice == last => 2,
                (Some(choice), false) => choice - 1,
            };
            pending_close.keyboard_choice = Some(next);
            window.refresh();
            return;
        }
        _ => return,
    };
    win.close_decision_key.set(Some(key));
    let confirmation = pending_close.id.clone();
    drop(pending);
    confirm_close_inner(
        &host().def.windows[win.kind],
        &win,
        CloseTarget::Current(window),
        &confirmation,
        decision,
        cx,
        Box::new(|_| {}),
    );
}

/// Render the in-window close confirmation sheet over the window content.
fn close_dialog_overlay(
    ctx: &Ctx,
    def: &'static WindowDef,
    win: &Rc<Win>,
    pending: &PendingClose,
) -> gpui::AnyElement {
    crate::controls::mark_modal_open();
    let win_rc = Rc::clone(win);
    let confirmation = pending.id.clone();
    let decide: crate::kit::CloseDecisionFn = Rc::new(move |decision, window, cx| {
        confirm_close_inner(
            def,
            &win_rc,
            CloseTarget::Current(window),
            &confirmation,
            decision,
            cx,
            Box::new(|_| {}),
        );
    });
    let overlay = crate::kit::active().close_dialog_overlay(
        ctx,
        pending.message.clone(),
        pending.can_save,
        decide,
    );
    // Keep the close confirmation above all deferred content in this window.
    #[cfg(target_os = "linux")]
    let overlay = deferred(overlay)
        .with_priority(usize::MAX)
        .into_any_element();
    overlay
}

pub(crate) fn default_close_dialog_overlay(
    ctx: &Ctx,
    message: String,
    can_save: bool,
    decide_fn: crate::kit::CloseDecisionFn,
) -> gpui::AnyElement {
    let detail = if can_save {
        text::tr("bern.close.save_detail")
    } else {
        text::tr("bern.close.discard_detail")
    };
    let decide = |decision: u32| {
        let decide_fn = Rc::clone(&decide_fn);
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            cx.stop_propagation();
            decide_fn(decision, window, cx);
        }
    };
    let cancel_bg = ctx.slot("button.standard", "rest", "background");
    let cancel_fg = ctx.slot("button.standard", "rest", "foreground");
    let cancel_border = ctx.slot("button.standard", "rest", "border");
    let popup_border = ctx.color("popup.border");
    let destructive_bg = ctx.slot("button.destructive", "rest", "background");
    let destructive_fg = ctx.slot("button.destructive", "rest", "foreground");
    let primary_bg = ctx.slot("button.prominent", "rest", "background");
    let primary_fg = ctx.slot("button.prominent", "rest", "foreground");

    let mut buttons = div().flex().flex_row().justify_end().gap(px(8.0));
    let keyboard_ring = |button: gpui::Stateful<gpui::Div>, decision| {
        button.when(
            ctx.close_confirmation_keyboard_choice() == Some(decision),
            |button| button.border_2().border_color(ctx.color("text.primary")),
        )
    };
    buttons = buttons.child(
        div()
            .id("bern-close-cancel")
            .px(px(14.0))
            .h(px(32.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .border_1()
            .border_color(cancel_border)
            .bg(cancel_bg)
            .text_color(cancel_fg)
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .child(text::tr("bern.close.cancel"))
            .on_click(decide(2))
            .map(|button| keyboard_ring(button, 2)),
    );
    buttons = buttons.child(
        div()
            .id("bern-close-discard")
            .px(px(14.0))
            .h(px(32.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .bg(destructive_bg)
            .text_color(destructive_fg)
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .child(if can_save {
                text::tr("bern.close.dont_save")
            } else {
                text::tr("bern.close.discard")
            })
            .on_click(decide(1))
            .map(|button| keyboard_ring(button, 1)),
    );
    if can_save {
        buttons = buttons.child(
            div()
                .id("bern-close-save")
                .px(px(14.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .bg(primary_bg)
                .text_color(primary_fg)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .child(text::tr("bern.close.save"))
                .on_click(decide(0))
                .map(|button| keyboard_ring(button, 0)),
        );
    }

    div()
        .id("bern-close-backdrop")
        // Modal backdrop must block hit-testing beneath it so hover, scroll,
        // and custom cursors do not leak through to the window content.
        .occlude()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(ctx.color("scrim"))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w(px(380.0))
                .p(px(20.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(popup_border)
                .backdrop_filter(px(24.0), 1.6)
                .bg(ctx.color("popup.surface"))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ctx.color("text.primary"))
                        .child(message),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(ctx.color("text.secondary"))
                        .child(detail),
                )
                .child(buttons),
        )
        .into_any_element()
}

impl Render for WindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame_t0 = crate::trace::enabled().then(crate::trace::now);
        crate::content::flush_pending_drops(window);
        self.win
            .frame_all_tracked
            .set(window.invalidations_all_tracked());
        crate::cache::begin_frame(&self.win.id);
        self.win
            .frame_seq
            .set(self.win.frame_seq.get().wrapping_add(1));
        crate::host::menus_follow_language(cx);
        let viewport = window.viewport_size();
        self.win.fullscreen.set(window.is_fullscreen());
        report_facts(&self.win, self.def, window, 1, false);
        // The frame the system leaves to the window: the title bar content
        // runs under or starts below, and on Linux a shadow around it.
        #[allow(unused_mut)]
        let mut frame = crate::chrome::frame(
            window,
            self.def.unified,
            self.def.borderless,
            self.win.bar_toolbar.get(),
        );
        // The corners and shadow inset of the content: none while square, full
        // screen, or server-decorated. Both calls are no-ops while the frame
        // keeps its shape.
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        {
            window.set_client_inset(gpui::px(frame.inset));
            window.set_client_corner_radii(gpui::Corners::all(gpui::px(frame.corner)));
            let desired = linux_window_background_appearance(
                gpui::WindowBackgroundAppearance::Opaque,
                frame.inset,
                frame.corner,
            );
            if let Some(background) =
                next_window_background_appearance(&self.applied_background, desired)
            {
                window.set_background_appearance(background);
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
        if frame.drawn {
            window.set_client_inset(gpui::px(frame.inset));
        } else if self.def.borderless {
            window.set_client_inset(gpui::px(0.0));
        }
        #[cfg(target_os = "macos")]
        crate::chrome::place_lights(window, &self.win, frame);
        let top = frame.top;
        self.win.title_bar.set(top);
        self.win.inset.set(frame.inset);
        self.win.caption.set(crate::chrome::caption_room(
            frame,
            self.win.idle() && self.win.immersive.get(),
            cx.button_layout(),
            window,
            &self.win,
        ));
        self.win
            .width
            .set(f32::from(viewport.width) - 2.0 * frame.inset);
        self.win
            .height
            .set(f32::from(viewport.height) - top - 2.0 * frame.inset);
        crate::controls::clear_shortcuts();
        crate::media::begin(&self.win.id);
        let ctx = self.ctx(window.appearance(), None);
        {
            let theme = ctx.theme();
            crate::kit::active().sync_window_theme(theme.dark, theme.seed, window, cx);
        }
        if let Some(enabled) = self.def.idle_enabled {
            let enabled = enabled(&ctx);
            if !enabled {
                self.win.last_input.set(std::time::Instant::now());
            }
            self.win.paused.set(!enabled);
        }
        if let Some(immersive) = self.def.immersive {
            self.win.immersive.set(immersive(&ctx));
        }
        if let Some(keep_screen_on) = self.def.keep_screen_on {
            self.win.keep_screen_on.set(keep_screen_on(&ctx));
            sync_keep_screen_on(&self.win, window);
        } else if self.win.applied_keep_screen_on.get() {
            self.win.keep_screen_on.set(false);
            sync_keep_screen_on(&self.win, window);
        }
        if let Some(hide_on_deactivate) = self.def.hide_on_deactivate {
            let on = hide_on_deactivate(&ctx);
            self.win.hide_on_deactivate.set(on);
            if self.win.applied_hides_on_deactivate.get() != Some(on) {
                self.win.applied_hides_on_deactivate.set(Some(on));
                // For `StatusItem(panel:)` windows we actively close on
                // deactivation instead of letting AppKit's `hidesOnDeactivate`
                // silently resurrect the panel when the main window activates.
                let is_status_panel = crate::status::panel_kind() == Some(self.def.id);
                crate::native::set_hides_on_deactivate(window, on && !is_status_panel);
                if !on && self.win.hidden_by_deactivate.replace(false) {
                    crate::native::set_window_visible_no_activate(window, true);
                }
            }
        } else if self.win.applied_hides_on_deactivate.get() != Some(false) {
            self.win.applied_hides_on_deactivate.set(Some(false));
            crate::native::set_hides_on_deactivate(window, false);
        }
        // The application's icon follows the window set's choice, and the
        // menu bar's items read and write the primary window's state.
        let def = crate::host::host().def;
        if self.def.id == def.primary {
            let default_icon = if ctx.theme_is_dark() {
                def.app_icon_dark.or(def.app_icon)
            } else {
                def.app_icon
            };
            if let Some(icon) = def.window_icon {
                crate::native::show_icon(icon(&ctx).or(default_icon));
            } else if def.app_icon_dark.is_some() && def.app_icon.is_some() {
                crate::native::show_icon(default_icon);
            }
            if let Some(menu_bar) = def.menu_bar {
                crate::bar::show(menu_bar(&ctx), cx);
            }
        }
        #[cfg(not(target_os = "macos"))]
        let inline_menu = self.def.id == def.primary
            && frame.drawn
            && !frame.titled
            && !frame.toolbar
            && crate::bar::has_visible_menus();
        #[cfg(target_os = "macos")]
        let inline_menu = false;
        self.win.inline_menu.set(inline_menu);
        #[cfg(not(target_os = "macos"))]
        {
            frame.inline_menu = inline_menu;
        }
        crate::query::begin(&self.win.id);
        crate::webpage::begin(&self.win.id);
        crate::motion::begin(&self.win.id);
        crate::skeleton::begin(&self.win.id);
        crate::content::begin_streaming(&self.win.id);
        crate::host::begin_openers(&self.win.id);
        self.win.bar_toolbar_built.set(false);
        self.win.has_idle_areas.set(false);
        let content = (self.def.content)(&ctx.grown(crate::Grow::ALL));
        // A toolbar came into the title bar's row or left it: the bar
        // takes its height from the next frame on.
        let toolbar = self.win.bar_toolbar_built.get();
        if toolbar != self.win.bar_toolbar.get() {
            self.win.bar_toolbar.set(toolbar);
            window.request_animation_frame();
        }
        // While something moves, the next frame shows where it is by then.
        if crate::motion::end(&self.win.id)
            || crate::skeleton::end(&self.win.id, false)
            || crate::content::end_streaming(&self.win.id, false)
        {
            window.request_animation_frame();
        }
        crate::query::end(&self.win.id, false);
        crate::media::end(&self.win.id, false);
        crate::webpage::end(&self.win.id, false, cx);
        crate::host::end_openers();
        // Under a video the window paints nothing, so the video shows.
        let canvas = ctx.color("surface.canvas");
        let video = crate::media::has_video(&self.win.id);
        // An immersive window at rest shows no title bar buttons.
        let hidden = self.win.idle() && self.win.immersive.get();
        #[cfg(not(target_os = "macos"))]
        let menu_strip = if self.def.id == def.primary && crate::bar::has_visible_menus() {
            if frame.inline_menu {
                let (lead, trail) = self.win.caption.get();
                crate::bar::bar_strip(&ctx, Some((frame.top, lead, trail)))
            } else {
                crate::bar::bar_strip(&ctx, None)
            }
        } else {
            None
        };
        let title_bar = crate::chrome::title_bar(
            &ctx,
            frame,
            &text::tr(self.def.title),
            hidden,
            cx.button_layout(),
            window,
        );
        let close_overlay = self
            .win
            .pending_close
            .borrow()
            .as_ref()
            .map(|pending| close_dialog_overlay(&ctx, self.def, &self.win, pending));
        let global_font = def
            .font_family
            .map(|f| f(&ctx))
            .map(|f| f.trim().to_string())
            .filter(|f| !f.is_empty());
        #[cfg(not(target_os = "macos"))]
        let root_top = if frame.inline_menu { 0.0 } else { top };
        #[cfg(target_os = "macos")]
        let root_top = top;
        let root = div()
            .id("bern-window")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .pt(px(root_top))
            .map(|root| match video {
                true => root.child(crate::media::backdrop(&self.win.id, canvas, frame.corner)),
                false => root.bg(canvas),
            })
            .text_color(ctx.color("text.primary"))
            .when_some(global_font, |root, family| root.font_family(family))
            .on_key_down({
                let win = Rc::clone(&self.win);
                let def = self.def;
                move |event: &KeyDownEvent, window, cx| {
                    if !crate::controls::is_quiet_keystroke(&event.keystroke) {
                        woke(&win);
                    }
                    if event.keystroke.key == "escape" {
                        #[cfg(not(target_os = "macos"))]
                        if crate::bar::close_menu() {
                            return;
                        }
                        if crate::overlay::any_open() {
                            crate::overlay::close_all();
                        } else if def.settings || def.dialog {
                            let _ = request_close_inner(
                                def,
                                &win,
                                Some((CloseTarget::Current(window), cx)),
                            );
                        }
                    }
                }
            })
            .on_key_up({
                #[cfg(target_os = "linux")]
                let win = Rc::clone(&self.win);
                move |event: &KeyUpEvent, _, cx| {
                    #[cfg(target_os = "linux")]
                    if win.close_decision_key.get() == Some(event.keystroke.key.as_str()) {
                        win.close_decision_key.set(None);
                        cx.stop_propagation();
                        return;
                    }
                    crate::controls::key_up(&event.keystroke, cx);
                }
            })
            .on_hover({
                let win = Rc::clone(&self.win);
                move |hovered, _, _| {
                    let was_idle = win.idle();
                    win.pointer_inside.set(*hovered);
                    if !*hovered {
                        win.hovered_idle_area.set(None);
                        if !was_idle {
                            win.last_input.set(std::time::Instant::now());
                        }
                    }
                }
            })
            .on_mouse_move({
                let win = Rc::clone(&self.win);
                move |_, _, _| {
                    win.pointer_inside.set(true);
                    woke(&win)
                }
            });
        // On macOS, a unified window runs under a transparent title bar and
        // GPUI's `NSView` consumes `mouseDown:` without forwarding to
        // `NSThemeFrame`, so double-clicking blank top-bar space (above a
        // sidebar, in the 28pt/52pt title bar strip, or in toolbar gaps) would
        // otherwise never trigger zoom/fill/minimize. Using `on_click` ensures
        // child controls and `DoubleTap` handlers stop propagation first.
        #[cfg(target_os = "macos")]
        let root = root.on_click({
            let win = Rc::clone(&self.win);
            let def = self.def;
            move |event: &gpui::ClickEvent, window, cx| {
                if let gpui::ClickEvent::Mouse(mouse) = event
                    && mouse.down.button == MouseButton::Left
                    && mouse.down.click_count == 2
                    && top > 0.0
                    && !def.utility
                    && !def.dialog
                    && !window.is_fullscreen()
                    && f32::from(mouse.down.position.y) >= 0.0
                    && f32::from(mouse.down.position.y) < top
                    && f32::from(mouse.up.position.y) >= 0.0
                    && f32::from(mouse.up.position.y) < top
                    && win.pending_close.borrow().is_none()
                {
                    cx.stop_propagation();
                    crate::chrome::titlebar_double_click(window);
                }
            }
        });
        #[cfg(not(target_os = "macos"))]
        let root = if let Some(strip) = menu_strip {
            root.child(strip).child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(content),
            )
        } else {
            root.child(content)
        };
        #[cfg(target_os = "macos")]
        let root = root.child(content);
        let root = root.children(title_bar).children(close_overlay);
        if let Some(dump_path) = layout_dump_path() {
            dump_window_layout(
                &dump_path,
                self,
                window.appearance(),
                viewport,
                top,
                frame.inset,
                ctx.theme().dark,
            );
        }
        if let Some(t0) = frame_t0 {
            crate::trace::frame(&self.win.id, t0, crate::trace::now());
        }
        crate::chrome::around(&ctx, frame, window.is_window_active(), root)
    }
}

/// Input arrived: the window is awake again, and shows it if it was idle.
fn woke(win: &Rc<Win>) {
    let was_idle = win.idle();
    win.last_input.set(std::time::Instant::now());
    if was_idle {
        crate::host::redraw_window(win.id.as_ref());
    }
}

/// `BERN_WINDOW_OFFSCREEN`, for checks on a computer someone is using:
/// windows open far outside every display, where they cover nothing and,
/// never hidden behind another window, keep drawing for window captures.
/// The application stays out of the Dock and does not take the keyboard
/// from the application in use.
fn offscreen() -> bool {
    std::env::var_os("BERN_WINDOW_OFFSCREEN").is_some()
}

/// Run a window command an action asked for: open (or bring forward) a
/// window of a kind, close it, or turn full screen on or off.
pub(crate) fn command(cx: &mut App, op: crate::WindowOp, kind_id: &str, key: Option<&str>) {
    let host = host();
    let Some(kind) = host.def.windows.iter().position(|def| def.id == kind_id) else {
        return;
    };
    let def = &host.def.windows[kind];
    let effective_key = if def.multi { key.unwrap_or("") } else { "" };
    let handle = cx
        .windows()
        .into_iter()
        .find(|handle| {
            handle
                .update(cx, |root, _, cx| {
                    root.downcast::<gpui_base::Root>()
                        .ok()
                        .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                        .is_some_and(|view| {
                            let win = &view.read(cx).win;
                            win.kind == kind && win.key.as_ref() == effective_key
                        })
                })
                .unwrap_or(false)
        })
        .or_else(|| {
            if key.is_none() && op != crate::WindowOp::Open {
                cx.windows().into_iter().find(|handle| {
                    handle
                        .update(cx, |root, _, cx| {
                            root.downcast::<gpui_base::Root>()
                                .ok()
                                .and_then(|root| {
                                    root.read(cx).view().clone().downcast::<WindowView>().ok()
                                })
                                .is_some_and(|view| view.read(cx).win.kind == kind)
                        })
                        .unwrap_or(false)
                })
            } else {
                None
            }
        });
    match (op, handle) {
        (crate::WindowOp::Open, None) => {
            if find_pending_open(kind, effective_key).is_some() {
                return;
            }
            if let Err(failure) = open(kind, def, effective_key, cx, None) {
                eprintln!("bern: window `{kind_id}` did not open: {}", failure.message);
            }
        }
        (crate::WindowOp::Open, Some(handle)) => {
            let _ = handle.update(cx, |root, window, cx| {
                if let Some(win) = root
                    .downcast::<gpui_base::Root>()
                    .ok()
                    .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                    .map(|view| Rc::clone(&view.read(cx).win))
                    && win.hidden_by_deactivate.replace(false)
                {
                    crate::native::set_window_visible_no_activate(window, true);
                }
                if !def.no_activate {
                    window.activate_window();
                }
            });
        }
        (crate::WindowOp::Close, Some(handle)) => {
            if let Some((def, win)) = view_info(handle, cx) {
                let _ = request_close_inner(def, &win, Some((CloseTarget::Handle(handle), cx)));
            }
        }
        (crate::WindowOp::ToggleFullscreen, Some(handle)) => {
            let _ = handle.update(cx, |_, window, _| window.toggle_fullscreen());
        }
        _ => {}
    }
}

/// Force-close a window instance after an async save succeeded.
pub(crate) fn force_close_id(window_id: &str, cx: &mut App) {
    if let Ok(handle) = find_handle(window_id, cx) {
        let win = view_info(handle, cx).map(|(_, win)| win);
        remove_window_target(CloseTarget::Handle(handle), cx);
        if let Some(win) = win {
            cleanup_closed(&win, cx);
        }
    }
    cx.defer(continue_quit_if_pending);
}

/// Bring the primary window forward, reopening it if closed.
pub(crate) fn reopen_primary(cx: &mut App) {
    let primary = host().def.primary;
    let _ = open_kind(primary, cx);
}

/// Dismiss a `StatusItem(panel:)` window if currently visible (for example
/// right before presenting the status item's native context menu).
pub(crate) fn dismiss_status_panel(kind_id: &'static str, cx: &mut App) {
    let host = host();
    let Some(kind) = host.def.windows.iter().position(|def| def.id == kind_id) else {
        return;
    };
    let existing = cx.windows().into_iter().find(|handle| {
        handle
            .update(cx, |root, _, cx| {
                root.downcast::<gpui_base::Root>()
                    .ok()
                    .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                    .is_some_and(|view| {
                        let win = &view.read(cx).win;
                        win.kind == kind && win.key.as_ref().is_empty()
                    })
            })
            .unwrap_or(false)
    });
    let Some(handle) = existing else {
        return;
    };
    let is_visible = handle
        .update(cx, |root, window, cx| {
            let hidden_flag = root
                .downcast::<gpui_base::Root>()
                .ok()
                .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                .is_some_and(|view| view.read(cx).win.hidden_by_deactivate.get());
            let facts = crate::native::window_facts(window, false);
            !hidden_flag && facts.visibility == 0
        })
        .unwrap_or(false);
    if is_visible && let Some((def, win)) = view_info(handle, cx) {
        LAST_PANEL_DEACTIVATE_DISMISS.with(|ts| ts.set(None));
        let _ = request_close_inner(def, &win, Some((CloseTarget::Handle(handle), cx)));
    }
}

/// Handle an application-level deactivation signal (macOS `didResignActive`)
/// by dismissing any visible `StatusItem(panel:)` with `hide_on_deactivate`.
pub(crate) fn handle_app_deactivated(cx: &mut App) {
    hide_if_app_inactive(cx);
}

/// Toggle a `StatusItem(panel:)` window: close it when currently visible,
/// or open/show it anchored near the status item.
pub(crate) fn toggle_status_panel(
    kind_id: &'static str,
    anchor: Option<crate::status::StatusAnchor>,
    cx: &mut App,
) {
    let host = host();
    let Some(kind) = host.def.windows.iter().position(|def| def.id == kind_id) else {
        return;
    };
    let def = &host.def.windows[kind];
    let existing = cx.windows().into_iter().find(|handle| {
        handle
            .update(cx, |root, _, cx| {
                root.downcast::<gpui_base::Root>()
                    .ok()
                    .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                    .is_some_and(|view| {
                        let win = &view.read(cx).win;
                        win.kind == kind && win.key.as_ref().is_empty()
                    })
            })
            .unwrap_or(false)
    });
    if let Some(handle) = existing {
        let mut is_visible = false;
        let mut win_size = (0.0f64, 0.0f64);
        let _ = handle.update(cx, |root, window, cx| {
            let hidden_flag = root
                .downcast::<gpui_base::Root>()
                .ok()
                .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                .is_some_and(|view| view.read(cx).win.hidden_by_deactivate.get());
            let facts = crate::native::window_facts(window, false);
            is_visible = !hidden_flag && facts.visibility == 0;
            win_size = (facts.width, facts.height);
        });
        if is_visible {
            LAST_PANEL_DEACTIVATE_DISMISS.with(|ts| ts.set(None));
            if let Some((def, win)) = view_info(handle, cx) {
                let _ = request_close_inner(def, &win, Some((CloseTarget::Handle(handle), cx)));
            }
            return;
        }
        if swallow_recent_panel_deactivate_dismiss() {
            return;
        }
        let _ = handle.update(cx, |root, window, cx| {
            if let Some(anchor) = anchor {
                let w = if win_size.0 > 0.0 {
                    win_size.0
                } else {
                    def.width.unwrap_or(if def.utility { 300.0 } else { 420.0 })
                };
                let h = if win_size.1 > 0.0 {
                    win_size.1
                } else {
                    def.height
                        .unwrap_or(if def.utility { 360.0 } else { 480.0 })
                };
                let _ = crate::native::place_status_panel(window, anchor, w, h);
            }
            if let Some(win) = root
                .downcast::<gpui_base::Root>()
                .ok()
                .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                .map(|view| Rc::clone(&view.read(cx).win))
            {
                win.hidden_by_deactivate.set(false);
                crate::native::set_window_visible_no_activate(window, true);
            }
            if !def.no_activate {
                window.activate_window();
            }
        });
        if !def.no_activate {
            cx.activate(true);
        }
        return;
    }
    if swallow_recent_panel_deactivate_dismiss() {
        return;
    }
    if find_pending_open(kind, "").is_some() {
        return;
    }
    if !def.no_activate {
        cx.activate(true);
    }
    if let Err(failure) = open_with_anchor(kind, def, "", cx, None, anchor) {
        eprintln!(
            "bern: status panel `{kind_id}` did not open: {}",
            failure.message
        );
    }
}

/// Open (or bring forward) the application's settings window, if declared.
pub(crate) fn open_settings(cx: &mut App) {
    let def = host().def;
    if let Some(settings) = def.windows.iter().find(|w| w.settings) {
        let _ = open_kind(settings.id, cx);
    }
}

type OpenCallback = Box<dyn FnOnce(Result<String, Failure>)>;

/// Open a window kind (or bring its open instance forward), returning its
/// instance id.
pub(crate) fn open_kind(kind_id: &str, cx: &mut App) -> Result<String, Failure> {
    open_kind_keyed(kind_id, "", cx, None)
}

/// Open a keyed window instance `(kind_id, key)` (or bring its existing
/// instance forward). When `on_done` is provided and opening runs
/// asynchronously, `on_done` is invoked once the window is created and
/// `Ok(None)` is returned; when an existing instance is already open,
/// `Ok(Some(id))` is returned immediately.
pub(crate) fn open_kind_keyed_async(
    kind_id: &str,
    key: &str,
    cx: &mut App,
    on_done: OpenCallback,
) -> Result<Option<String>, Failure> {
    let host = host();
    let Some(kind) = host.def.windows.iter().position(|def| def.id == kind_id) else {
        return Err(Failure::new(
            "target_not_found",
            format!("no window kind `{kind_id}`"),
        ));
    };
    let def = &host.def.windows[kind];
    let effective_key = if def.multi { key } else { "" };
    if let Some(id) = find_or_activate_existing(kind, def, effective_key, cx) {
        return Ok(Some(id));
    }
    let Some(on_done) = attach_pending_open_waiter(kind, effective_key, on_done) else {
        return Ok(None);
    };
    open(kind, def, effective_key, cx, Some(on_done))?;
    Ok(None)
}

fn open_kind_keyed(
    kind_id: &str,
    key: &str,
    cx: &mut App,
    on_done: Option<OpenCallback>,
) -> Result<String, Failure> {
    let host = host();
    let Some(kind) = host.def.windows.iter().position(|def| def.id == kind_id) else {
        return Err(Failure::new(
            "target_not_found",
            format!("no window kind `{kind_id}`"),
        ));
    };
    let def = &host.def.windows[kind];
    let effective_key = if def.multi { key } else { "" };
    if let Some(id) = find_or_activate_existing(kind, def, effective_key, cx) {
        return Ok(id);
    }
    if let Some(id) = find_pending_open(kind, effective_key) {
        return Ok(id);
    }
    open(kind, def, effective_key, cx, on_done)
}

fn find_or_activate_existing(
    kind: usize,
    def: &'static WindowDef,
    effective_key: &str,
    cx: &mut App,
) -> Option<String> {
    for handle in cx.windows() {
        let existing = handle
            .update(cx, |root, window, cx| {
                let view = root
                    .downcast::<gpui_base::Root>()
                    .ok()
                    .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())?;
                let win = &view.read(cx).win;
                if win.kind == kind && win.key.as_ref() == effective_key {
                    if win.hidden_by_deactivate.replace(false) {
                        crate::native::set_window_visible_no_activate(window, true);
                    }
                    if !def.no_activate {
                        window.activate_window();
                    }
                    Some(win.id.to_string())
                } else {
                    None
                }
            })
            .ok()
            .flatten();
        if existing.is_some() {
            return existing;
        }
    }
    None
}

fn find_pending_open(kind: usize, effective_key: &str) -> Option<String> {
    PENDING_OPENS.with(|pending| {
        pending
            .borrow()
            .iter()
            .find(|entry| entry.kind == kind && entry.key.as_ref() == effective_key)
            .map(|entry| entry.id.clone())
    })
}

fn attach_pending_open_waiter(
    kind: usize,
    effective_key: &str,
    waiter: OpenCallback,
) -> Option<OpenCallback> {
    PENDING_OPENS.with(|pending| {
        let mut list = pending.borrow_mut();
        if let Some(entry) = list
            .iter_mut()
            .find(|entry| entry.kind == kind && entry.key.as_ref() == effective_key)
        {
            entry.waiters.push(waiter);
            None
        } else {
            Some(waiter)
        }
    })
}

fn take_pending_open_waiters(window_id: &str) -> Vec<OpenCallback> {
    PENDING_OPENS.with(|pending| {
        let mut list = pending.borrow_mut();
        if let Some(pos) = list.iter().position(|entry| entry.id == window_id) {
            list.remove(pos).waiters
        } else {
            Vec::new()
        }
    })
}

/// Request closing an open window instance by id, running the close protocol.
pub(crate) fn request_close_instance(
    window_id: &str,
    cx: &mut App,
) -> Result<CloseResult, Failure> {
    let handle = find_handle(window_id, cx)?;
    let (def, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))?;
    request_close_inner(def, &win, Some((CloseTarget::Handle(handle), cx)))
}

/// Request closing an open keyed window instance `(kind_id, key)`.
pub(crate) fn request_close_keyed(
    kind_id: &str,
    key: &str,
    cx: &mut App,
) -> Result<CloseResult, Failure> {
    let handle = find_handle_by_kind_and_key(kind_id, key, cx)?;
    let (def, win) = view_info(handle, cx).ok_or_else(|| {
        Failure::new(
            "target_not_found",
            format!("no open window `{kind_id}` for key `{key}`"),
        )
    })?;
    request_close_inner(def, &win, Some((CloseTarget::Handle(handle), cx)))
}

/// Decide a pending close confirmation for `window_id`.
pub(crate) fn confirm_close_instance(
    window_id: &str,
    confirmation: &str,
    decision: u32,
    cx: &mut App,
    completion: Box<dyn FnOnce(Result<CloseResult, Failure>)>,
) -> Result<(), Failure> {
    let handle = find_handle(window_id, cx)?;
    let (def, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))?;
    confirm_close_inner(
        def,
        &win,
        CloseTarget::Handle(handle),
        confirmation,
        decision,
        cx,
        completion,
    );
    Ok(())
}

/// Activate (bring forward and focus) `window_id`.
pub(crate) fn activate_instance(window_id: &str, cx: &mut App) -> Result<(), Failure> {
    let handle = find_handle(window_id, cx)?;
    let (def, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))?;
    let _ = handle.update(cx, |_, window, _| {
        if win.hidden_by_deactivate.replace(false) {
            crate::native::set_window_visible_no_activate(window, true);
        }
        window.activate_window();
        report_facts(&win, def, window, 0, true);
    });
    Ok(())
}

/// Activate (bring forward and focus) a keyed window instance `(kind_id, key)`.
pub(crate) fn activate_keyed(kind_id: &str, key: &str, cx: &mut App) -> Result<(), Failure> {
    let handle = find_handle_by_kind_and_key(kind_id, key, cx)?;
    let (def, win) = view_info(handle, cx).ok_or_else(|| {
        Failure::new(
            "target_not_found",
            format!("no open window `{kind_id}` for key `{key}`"),
        )
    })?;
    let _ = handle.update(cx, |_, window, _| {
        if win.hidden_by_deactivate.replace(false) {
            crate::native::set_window_visible_no_activate(window, true);
        }
        window.activate_window();
        report_facts(&win, def, window, 0, true);
    });
    Ok(())
}

/// Minimize `window_id` and report updated facts.
pub(crate) fn minimize_instance(window_id: &str, cx: &mut App) -> Result<(), Failure> {
    let handle = find_handle(window_id, cx)?;
    let (def, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))?;
    let mut outcome = Ok(());
    let _ = handle.update(cx, |_, window, _| {
        outcome = crate::native::minimize_window(window);
        if outcome.is_ok() {
            report_facts(&win, def, window, 0, true);
        }
    });
    if outcome.is_ok() {
        trim_memory_on_idle(cx);
    }
    outcome
}

/// Restore `window_id` and report updated facts.
pub(crate) fn restore_instance(window_id: &str, cx: &mut App) -> Result<(), Failure> {
    let handle = find_handle(window_id, cx)?;
    let (def, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))?;
    let mut outcome = Ok(());
    let _ = handle.update(cx, |_, window, _| {
        outcome = crate::native::restore_window(window);
        if outcome.is_ok() {
            report_facts(&win, def, window, 0, true);
        }
    });
    outcome
}

/// Maximize `window_id` and report updated facts.
pub(crate) fn maximize_instance(window_id: &str, cx: &mut App) -> Result<(), Failure> {
    let handle = find_handle(window_id, cx)?;
    let (def, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))?;
    let mut outcome = Ok(());
    let _ = handle.update(cx, |_, window, _| {
        outcome = crate::native::maximize_window(window);
        if outcome.is_ok() {
            report_facts(&win, def, window, 0, true);
        }
    });
    outcome
}

/// Move `window_id` to `(x, y)` and report updated facts.
pub(crate) fn move_instance(window_id: &str, x: f64, y: f64, cx: &mut App) -> Result<(), Failure> {
    let handle = find_handle(window_id, cx)?;
    let (def, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))?;
    let mut outcome = Ok(());
    let _ = handle.update(cx, |_, window, _| {
        outcome = crate::native::move_window(window, x, y);
        if outcome.is_ok() {
            report_facts(&win, def, window, 0, true);
        }
    });
    outcome
}

/// Resize `window_id` to `(width, height)` and report updated facts.
pub(crate) fn resize_instance(
    window_id: &str,
    width: f64,
    height: f64,
    cx: &mut App,
) -> Result<(), Failure> {
    let handle = find_handle(window_id, cx)?;
    let (def, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", format!("no open window `{window_id}`")))?;
    let mut outcome = Ok(());
    let _ = handle.update(cx, |_, window, _| {
        outcome = crate::native::resize_window(window, width, height);
        if outcome.is_ok() {
            report_facts(&win, def, window, 0, true);
        }
    });
    outcome
}

/// Capture `window_id` (or the default window) as a `Screenshot` protocol record.
pub(crate) fn screenshot_instance(window_id: Option<&str>, cx: &mut App) -> Result<Value, Failure> {
    let handle = match window_id {
        Some(id) => find_handle(id, cx)?,
        None => default_handle(cx)?,
    };
    let (_, win) = view_info(handle, cx)
        .ok_or_else(|| Failure::new("target_not_found", "window is no longer open"))?;
    let mut captured: Result<(i64, i64, f64, Vec<u8>), Failure> = Err(Failure::new(
        "capture_failed",
        "window handle could not be updated",
    ));
    let _ = handle.update(cx, |_, window, _| {
        captured = crate::native::capture_window_png(window);
    });
    let (width, height, scale, png) = captured?;
    let data = crate::files::encode_base64(&png);
    Ok(Value::Record(vec![
        Value::Text(win.id.to_string()),
        Value::Int(width),
        Value::Int(height),
        Value::Float(scale),
        Value::Text("image/png".into()),
        Value::Optional(None),
        Value::Optional(Some(Box::new(Value::Text(data)))),
    ]))
}

/// Close utility windows anchored to `overlay_id` when the overlay is hidden
/// or locked.
pub(crate) fn sync_overlay(overlay_id: &str, cx: &mut App) {
    let mut ox = 0.0;
    let mut oy = 0.0;
    let mut ow = 0.0;
    let mut oh = 0.0;
    // SAFETY: valid slice pointer & length and four valid out pointers.
    let active = unsafe {
        bern_ffi::bern_overlay_rect(
            overlay_id.as_ptr(),
            overlay_id.len(),
            &mut ox,
            &mut oy,
            &mut ow,
            &mut oh,
        ) != 0
    };
    if active {
        return;
    }
    let to_close: Vec<_> = cx
        .windows()
        .into_iter()
        .filter(|handle| {
            handle
                .update(cx, |root, _, cx| {
                    root.downcast::<gpui_base::Root>()
                        .ok()
                        .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                        .is_some_and(|view| view.read(cx).def.overlay == Some(overlay_id))
                })
                .unwrap_or(false)
        })
        .collect();
    for handle in to_close {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// Compute a clamped top-left screen origin for a utility window of
/// `(width, height)` placed beside an overlay rectangle `(ox, oy, ow, oh)`
/// inside display work area `(vx, vy, vw, vh)`.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
fn compute_beside_overlay_origin(
    owner: (f64, f64, f64, f64),
    win_size: (f64, f64),
    visible: (f64, f64, f64, f64),
) -> (f32, f32) {
    let (ox, oy, ow, oh) = owner;
    let (width, height) = win_size;
    let (vx, vy, vw, vh) = visible;
    const GAP: f64 = 8.0;
    let owner_right = ox + ow;
    let owner_bottom = oy + oh;
    let vis_right = vx + vw;
    let vis_bottom = vy + vh;
    let max_x = (vis_right - width).max(vx);
    let max_y = (vis_bottom - height).max(vy);
    let clamp_x = |v: f64| v.clamp(vx, max_x);
    let clamp_y = |v: f64| v.clamp(vy, max_y);
    let center_x = clamp_x(ox + (ow - width) * 0.5);
    let center_y = clamp_y(oy + (oh - height) * 0.5);

    let (x, y) = if owner_right + GAP + width <= vis_right {
        (owner_right + GAP, center_y)
    } else if ox - GAP - width >= vx {
        (ox - GAP - width, center_y)
    } else if oy - GAP - height >= vy {
        (center_x, oy - GAP - height)
    } else if owner_bottom + GAP + height <= vis_bottom {
        (center_x, owner_bottom + GAP)
    } else {
        let candidates = [
            (clamp_x(owner_right + GAP), center_y),
            (clamp_x(ox - GAP - width), center_y),
            (center_x, clamp_y(oy - GAP - height)),
            (center_x, clamp_y(owner_bottom + GAP)),
        ];
        let overlap_area = |(cx, cy): (f64, f64)| -> f64 {
            let ix0 = cx.max(ox);
            let iy0 = cy.max(oy);
            let ix1 = (cx + width).min(owner_right);
            let iy1 = (cy + height).min(owner_bottom);
            (ix1 - ix0).max(0.0) * (iy1 - iy0).max(0.0)
        };
        candidates
            .into_iter()
            .min_by(|a, b| {
                overlap_area(*a)
                    .partial_cmp(&overlap_area(*b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or((clamp_x(owner_right + GAP), center_y))
    };
    (x as f32, y as f32)
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn place_beside_overlay(overlay_id: &str, width: f32, height: f32, cx: &App) -> Option<(f32, f32)> {
    let (ox, oy, ow, oh) = bern_ffi::overlay::screen_rect(overlay_id)?;
    if ow <= 0.0 || oh <= 0.0 {
        return None;
    }
    let displays = cx.displays();
    let display = displays
        .iter()
        .find(|d| {
            let b = d.bounds();
            let dx = f64::from(f32::from(b.origin.x));
            let dy = f64::from(f32::from(b.origin.y));
            let dw = f64::from(f32::from(b.size.width));
            let dh = f64::from(f32::from(b.size.height));
            ox < dx + dw && ox + ow > dx && oy < dy + dh && oy + oh > dy
        })
        .cloned()
        .or_else(|| cx.primary_display());
    let visible = display
        .map(|d| {
            let b = d.bounds();
            (
                f64::from(f32::from(b.origin.x)),
                f64::from(f32::from(b.origin.y)),
                f64::from(f32::from(b.size.width)).max(320.0),
                f64::from(f32::from(b.size.height)).max(240.0),
            )
        })
        .unwrap_or((0.0, 0.0, 1440.0, 900.0));
    Some(compute_beside_overlay_origin(
        (ox, oy, ow, oh),
        (f64::from(width), f64::from(height)),
        visible,
    ))
}

/// Restore windows hidden on application deactivation without stealing focus
/// from the newly activated window (Windows GPUI).
#[cfg(target_os = "windows")]
fn restore_hidden_on_deactivate(cx: &mut App) {
    for handle in cx.windows() {
        let _ = handle.update(cx, |root, window, cx| {
            let Some(win) = root
                .downcast::<gpui_base::Root>()
                .ok()
                .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
                .map(|view| Rc::clone(&view.read(cx).win))
            else {
                return;
            };
            if win.hidden_by_deactivate.replace(false) {
                crate::native::set_window_visible_no_activate(window, true);
            }
        });
    }
}

/// Hide (or for `StatusItem(panel:)`, dismiss) windows with `hide_on_deactivate`
/// enabled once no GPUI window of this application remains active.
fn hide_if_app_inactive(cx: &mut App) {
    let windows = cx.windows();
    let any_active = windows.iter().copied().any(|handle| {
        handle
            .update(cx, |_, window, _| window.is_window_active())
            .unwrap_or(false)
    });
    if any_active {
        return;
    }
    trim_memory_on_idle(cx);
    let status_panel = crate::status::panel_kind();
    let mut panels_to_close: Vec<(AnyWindowHandle, &'static WindowDef, Rc<Win>)> = Vec::new();
    for handle in windows {
        let mut close_panel = None;
        let _ = handle.update(cx, |root, window, cx| {
            let Some(view) = root
                .downcast::<gpui_base::Root>()
                .ok()
                .and_then(|root| root.read(cx).view().clone().downcast::<WindowView>().ok())
            else {
                return;
            };
            let (def, win) = {
                let read = view.read(cx);
                (read.def, Rc::clone(&read.win))
            };
            if !win.hide_on_deactivate.get()
                || win.hidden_by_deactivate.get()
                || win.pending_close.borrow().is_some()
                || crate::overlay::any_open()
            {
                return;
            }
            if status_panel == Some(def.id) {
                let facts = crate::native::window_facts(window, false);
                if facts.visibility == 0 {
                    close_panel = Some((def, win));
                }
            } else {
                #[cfg(target_os = "windows")]
                if crate::native::set_window_visible_no_activate(window, false) {
                    win.hidden_by_deactivate.set(true);
                }
            }
        });
        if let Some((def, win)) = close_panel {
            panels_to_close.push((handle, def, win));
        }
    }
    for (handle, def, win) in panels_to_close {
        if let Ok(result) = request_close_inner(def, &win, Some((CloseTarget::Handle(handle), cx)))
            && result.outcome == CLOSED
        {
            LAST_PANEL_DEACTIVATE_DISMISS.with(|ts| ts.set(Some(std::time::Instant::now())));
        }
    }
}

/// Open the windows the application starts with.
pub(crate) fn open_initial(cx: &mut App) {
    if offscreen() {
        cx.set_activation_policy(gpui::ActivationPolicy::Accessory);
    }
    let host = host();
    for (kind, def) in host.def.windows.iter().enumerate() {
        if def.open
            && let Err(failure) = open(kind, def, "", cx, None)
        {
            eprintln!(
                "bern: window `{}` did not open: {}: {}",
                def.id, failure.code, failure.message
            );
        }
    }
}

/// The instance the session runtime made: its generation, its id and the
/// drafts of the sessions it hosts, by session index.
type Instance = (u64, Rc<str>, Vec<Option<Vec<Value>>>);

fn instance(bytes: &[u8]) -> Result<Instance, Failure> {
    let host = host();
    let malformed = |error: crate::protocol::CodecError| Failure::new("invalid_reply", error.0);
    let mut reply = status(bytes)?;
    let generation = reply.u64().map_err(malformed)?;
    let id: Rc<str> = reply.text().map_err(malformed)?.into();
    let mut drafts = vec![None; host.def.sessions.len()];
    let count = reply.u32().map_err(malformed)?;
    for _ in 0..count {
        let session = reply.u32().map_err(malformed)? as usize;
        let Some(def) = host.def.sessions.get(session) else {
            return Err(Failure::new("invalid_reply", "unknown session"));
        };
        let values = def
            .fields
            .iter()
            .map(|(_, ty, _)| decode(ty, &host.def.types, &mut reply).map_err(malformed))
            .collect::<Result<Vec<_>, _>>()?;
        drafts[session] = Some(values);
    }
    Ok((generation, id, drafts))
}

fn open(
    kind: usize,
    def: &'static WindowDef,
    key: &str,
    cx: &mut App,
    on_done: Option<OpenCallback>,
) -> Result<String, Failure> {
    open_with_anchor(kind, def, key, cx, on_done, None)
}

fn open_with_anchor(
    kind: usize,
    def: &'static WindowDef,
    key: &str,
    cx: &mut App,
    on_done: Option<OpenCallback>,
    anchor: Option<crate::status::StatusAnchor>,
) -> Result<String, Failure> {
    let _ = crate::login_item::refresh();
    let host = host();
    let bytes = if key.is_empty() {
        // SAFETY: the handle is live while the application runs.
        take(unsafe { bern_ffi::bern_window_opened(host.app(), kind as u32) })
    } else {
        // SAFETY: the handle is live while the application runs; key bytes are valid UTF-8.
        take(unsafe {
            bern_ffi::bern_window_opened_keyed(host.app(), kind as u32, key.as_ptr(), key.len())
        })
    };
    let (generation, id, drafts) = instance(&bytes)?;
    let width = def.width.unwrap_or(if def.utility {
        300.0
    } else if def.dialog {
        480.0
    } else {
        800.0
    }) as f32;
    let height = def.height.unwrap_or(if def.utility || def.dialog {
        360.0
    } else {
        600.0
    }) as f32;
    let mut bounds = Bounds::centered(None, size(px(width), px(height)), cx);
    #[cfg(not(target_os = "windows"))]
    if let Some((ax, ay)) = anchor.map(|a| a.place(f64::from(width), f64::from(height))) {
        bounds.origin = point(px(ax as f32), px(ay as f32));
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    if anchor.is_none()
        && let Some(overlay_id) = def.overlay
        && let Some((ox, oy)) = place_beside_overlay(overlay_id, width, height, cx)
    {
        bounds.origin = point(px(ox), px(oy));
    }
    let offscreen = offscreen();
    // Windows would give a window outside every display a size of its own:
    // it opens on the display and moves out.
    if offscreen && cfg!(target_os = "macos") {
        bounds.origin = point(px(-10000.0), px(-10000.0));
    }
    let win = Win::new_keyed(
        kind,
        generation,
        id,
        Rc::from(key),
        drafts,
        (width, height),
        def.idle_after,
    );
    if def.dialog {
        OPEN_DIALOGS.with(|dialogs| dialogs.borrow_mut().push(Rc::clone(&win.id)));
    }
    let initial_background =
        if cfg!(any(target_os = "linux", target_os = "freebsd")) && !def.borderless {
            gpui::WindowBackgroundAppearance::Transparent
        } else {
            gpui::WindowBackgroundAppearance::Opaque
        };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        focus: !offscreen && !def.no_activate,
        titlebar: if def.borderless {
            None
        } else {
            Some(TitlebarOptions {
                title: Some(text::tr(def.title).into()),
                appears_transparent: def.unified,
                ..Default::default()
            })
        },
        window_min_size: match (def.min_width, def.min_height) {
            (None, None) => None,
            (min_width, min_height) => Some(size(
                px(min_width.unwrap_or(0.0) as f32),
                px(min_height.unwrap_or(0.0) as f32),
            )),
        },
        kind: if def.utility || def.dialog {
            gpui::WindowKind::PopUp
        } else {
            gpui::WindowKind::Normal
        },
        is_resizable: resizable(def),
        is_minimizable: !def.utility && !def.dialog,
        app_id: Some(host.def.bundle_id.to_string()),
        window_decorations: crate::chrome::decorations(def.unified, def.borderless),
        // Floating CSD windows on Linux/FreeBSD need a transparent surface for
        // their outer shadow and rounded corners; square/tiled/fullscreen/SSD
        // frames switch to `Opaque` during render.
        window_background: initial_background,
        ..Default::default()
    };
    let returned = win.id.to_string();
    let close_win = Rc::clone(&win);
    let facts_win = Rc::clone(&win);
    let fail_win = Rc::clone(&win);
    PENDING_OPENS.with(|pending| {
        let mut waiters = Vec::new();
        if let Some(done) = on_done {
            waiters.push(done);
        }
        pending.borrow_mut().push(PendingOpen {
            kind,
            key: Rc::clone(&win.key),
            id: returned.clone(),
            waiters,
        });
    });
    let open_task = cx.open_window(options, move |window, cx| {
        if offscreen {
            crate::native::move_offscreen(window);
        } else if let Some(anchor) = anchor {
            let _ = crate::native::place_status_panel(
                window,
                anchor,
                f64::from(width),
                f64::from(height),
            );
        }
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(3))
                .await;
            cx.update(trim_memory_on_idle);
        })
        .detach();
        crate::native::apply_window_icon(window);
        report_facts(&facts_win, def, window, 1, true);
        OPEN_WINS.with(|wins| {
            wins.borrow_mut()
                .insert(window.window_handle().window_id(), Rc::clone(&win));
        });
        // The close handler evaluates declared close checks before letting
        // the window close; once approved, cleans up and notifies bern-ffi.
        window.on_window_should_close(cx, move |_, cx| {
            if !close_win.allow_close.get() && def.close.is_some() {
                match request_close_inner(def, &close_win, None) {
                    Ok(result) if result.outcome == CLOSED => {}
                    _ => return false,
                }
            }
            cleanup_closed(&close_win, cx);
            true
        });
        // The window goes idle when its `idle_after` passes without input.
        if let Some(after) = def.idle_after {
            let watched = Rc::downgrade(&win);
            cx.spawn(async move |cx| {
                let mut idle = false;
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs_f64(
                            (after / 4.0).clamp(0.1, 0.25),
                        ))
                        .await;
                    let Some(win) = watched.upgrade() else { break };
                    if win.idle() != idle {
                        idle = win.idle();
                        // Immersive, the pointer hides until it moves.
                        if idle && win.immersive.get() {
                            crate::native::hide_pointer();
                        }
                        let win_id = win.id.to_string();
                        cx.update(|cx| {
                            if idle {
                                trim_memory_on_idle(cx);
                            }
                            crate::host::redraw_window(win_id);
                        });
                    }
                }
            })
            .detach();
        }
        let view = cx.new(|cx| {
            // Colors follow the window's light or dark appearance.
            cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                .detach();
            // A window coming to the front tries what the network failed,
            // refreshes reported facts, and releases any held shortcut on blur.
            let act_win = Rc::clone(&win);
            cx.observe_window_activation(window, move |_, window, cx| {
                cx.notify();
                sync_keep_screen_on(&act_win, window);
                let prev_vis = act_win.last_facts.get().map(|f| f.visibility);
                report_facts(&act_win, def, window, 1, false);
                let now_vis = act_win.last_facts.get().map(|f| f.visibility);
                if prev_vis == Some(0) && now_vis.is_some_and(|v| v != 0) {
                    cx.defer(trim_memory_on_idle);
                }
                if window.is_window_active() {
                    crate::pictures::try_again();
                    #[cfg(target_os = "windows")]
                    cx.defer(|cx| restore_hidden_on_deactivate(cx));
                } else {
                    #[cfg(target_os = "linux")]
                    act_win.close_decision_key.set(None);
                    crate::controls::cancel_hold();
                    cx.defer(hide_if_app_inactive);
                }
            })
            .detach();
            // Keep reported facts in sync when the user resizes or moves.
            let bnd_win = Rc::clone(&win);
            cx.observe_window_bounds(window, move |_, window, cx| {
                sync_keep_screen_on(&bnd_win, window);
                let prev_vis = bnd_win.last_facts.get().map(|f| f.visibility);
                report_facts(&bnd_win, def, window, 1, false);
                let now_vis = bnd_win.last_facts.get().map(|f| f.visibility);
                if prev_vis == Some(0) && now_vis.is_some_and(|v| v != 0) {
                    cx.defer(trim_memory_on_idle);
                }
            })
            .detach();
            WindowView {
                def,
                win,
                #[cfg(any(target_os = "linux", target_os = "freebsd"))]
                applied_background: std::cell::Cell::new(Some(initial_background)),
            }
        });
        VIEWS.with(|views| views.borrow_mut().push(view.downgrade()));
        cx.new(|cx| gpui_base::Root::new(view, window, cx))
    });
    let win_id = returned.clone();
    cx.spawn(async move |cx| match open_task.await {
        Ok(_) => {
            for done in take_pending_open_waiters(&win_id) {
                done(Ok(win_id.clone()));
            }
        }
        Err(error) => {
            let waiters = take_pending_open_waiters(&win_id);
            cx.update(|cx| cleanup_closed(&fail_win, cx));
            let failure = Failure::new("window_failed", error.to_string());
            if waiters.is_empty() {
                eprintln!(
                    "bern: window `{}` did not open: {}: {}",
                    def.id, failure.code, failure.message
                );
            } else {
                for done in waiters {
                    done(Err(failure.clone()));
                }
            }
        }
    })
    .detach();
    Ok(returned)
}

fn layout_dump_path() -> Option<String> {
    std::env::var("BERN_LAYOUT_DUMP")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

thread_local! {
    static LAYOUT_DUMPS: RefCell<std::collections::BTreeMap<String, serde_json::Value>> =
        const { RefCell::new(std::collections::BTreeMap::new()) };
}

fn bounds_to_json(b: gpui::Bounds<gpui::Pixels>) -> serde_json::Value {
    serde_json::json!({
        "x": f32::from(b.origin.x),
        "y": f32::from(b.origin.y),
        "width": f32::from(b.size.width),
        "height": f32::from(b.size.height),
    })
}

fn known_control_bounds(window_id: &str, target: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    let keyed = format!("{window_id}/{target}");
    crate::overlay::opener_bounds(target)
        .or_else(|| crate::overlay::opener_bounds(&keyed))
        .or_else(|| crate::search::field_bounds(target))
        .or_else(|| crate::search::field_bounds(&keyed))
        .or_else(|| crate::extra::tooltip_bounds(target))
        .or_else(|| crate::extra::tooltip_bounds(&keyed))
        .or_else(|| crate::extra::split_bounds(target))
        .or_else(|| crate::extra::split_bounds(&keyed))
}

struct WindowLayoutSnapshotInput<'a> {
    window_id: &'a str,
    def_id: &'a str,
    dark: bool,
    viewport: (f32, f32),
    content: (f32, f32),
    title_bar: f32,
    inset: f32,
    frame_seq: u64,
    controls: &'a [Control],
}

fn build_window_layout_snapshot(input: WindowLayoutSnapshotInput<'_>) -> serde_json::Value {
    let entries: Vec<serde_json::Value> = input
        .controls
        .iter()
        .map(|ctrl| {
            let bounds = known_control_bounds(input.window_id, &ctrl.target).map(bounds_to_json);
            serde_json::json!({
                "target": ctrl.target,
                "window": ctrl.window.as_ref(),
                "role": ctrl.role,
                "label": ctrl.label,
                "value": ctrl.value,
                "enabled": ctrl.enabled,
                "bounds": bounds,
            })
        })
        .collect();
    serde_json::json!({
        "kit_id": crate::kit::active().descriptor().id,
        "window_id": input.window_id,
        "def_id": input.def_id,
        "dark": input.dark,
        "frame_seq": input.frame_seq,
        "viewport": {
            "width": input.viewport.0,
            "height": input.viewport.1,
        },
        "content": {
            "width": input.content.0,
            "height": input.content.1,
        },
        "title_bar": input.title_bar,
        "inset": input.inset,
        "control_count": entries.len(),
        "controls": entries,
    })
}

fn dump_window_layout(
    path: &str,
    view: &WindowView,
    system: WindowAppearance,
    viewport: gpui::Size<gpui::Pixels>,
    title_bar: f32,
    inset: f32,
    dark: bool,
) {
    let listed = Rc::new(RefCell::new(Vec::new()));
    let listing_ctx = view.ctx(system, Some(Rc::clone(&listed)));
    drop((view.def.content)(&listing_ctx.grown(crate::Grow::ALL)));
    let controls = listed.take();
    let snapshot = build_window_layout_snapshot(WindowLayoutSnapshotInput {
        window_id: &view.win.id,
        def_id: view.def.id,
        dark,
        viewport: (f32::from(viewport.width), f32::from(viewport.height)),
        content: (view.win.width.get(), view.win.height.get()),
        title_bar,
        inset,
        frame_seq: view.win.frame_seq.get(),
        controls: &controls,
    });
    let payload = LAYOUT_DUMPS.with(|dumps| {
        let mut map = dumps.borrow_mut();
        map.insert(view.win.id.to_string(), snapshot.clone());
        serde_json::json!({
            "kit_id": crate::kit::active().descriptor().id,
            "dark": dark,
            "viewport": snapshot["viewport"],
            "content": snapshot["content"],
            "controls": snapshot["controls"],
            "windows": map.values().cloned().collect::<Vec<_>>(),
        })
    });
    if let Ok(json) = serde_json::to_string_pretty(&payload) {
        if let Some(parent) = std::path::Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = std::fs::write(path, json) {
            eprintln!("bern: failed to write BERN_LAYOUT_DUMP to `{path}`: {error}");
        }
    }
}

#[cfg(test)]
mod runtime_probe_tests {
    use super::*;

    #[test]
    fn appearance_override_parses_light_and_dark() {
        assert_eq!(parse_appearance_override("light"), Some(false));
        assert_eq!(parse_appearance_override("LIGHT"), Some(false));
        assert_eq!(parse_appearance_override(" dark "), Some(true));
        assert_eq!(parse_appearance_override("system"), None);
        assert_eq!(parse_appearance_override(""), None);
    }

    #[test]
    fn layout_dump_snapshot_includes_window_dimensions_and_controls() {
        let controls = vec![Control {
            target: "main.submit".into(),
            window: Rc::from("main#1"),
            role: "button",
            label: "Save".into(),
            value: None,
            enabled: true,
            actions: crate::session::Actions::default(),
        }];
        let snapshot = build_window_layout_snapshot(WindowLayoutSnapshotInput {
            window_id: "main#1",
            def_id: "main",
            dark: true,
            viewport: (1280.0, 800.0),
            content: (1280.0, 772.0),
            title_bar: 28.0,
            inset: 0.0,
            frame_seq: 3,
            controls: &controls,
        });
        assert_eq!(snapshot["kit_id"], "default");
        assert_eq!(snapshot["dark"], true);
        assert_eq!(snapshot["viewport"]["width"], 1280.0);
        assert_eq!(snapshot["viewport"]["height"], 800.0);
        assert_eq!(snapshot["control_count"], 1);
        assert_eq!(snapshot["controls"][0]["target"], "main.submit");
        assert_eq!(snapshot["controls"][0]["role"], "button");
    }
}

#[cfg(test)]
mod linux_background_tests {
    use super::*;
    use gpui::WindowBackgroundAppearance;
    use std::cell::Cell;

    #[test]
    fn square_or_server_decorated_windows_use_opaque_background() {
        assert_eq!(
            linux_window_background_appearance(WindowBackgroundAppearance::Opaque, 0.0, 0.0),
            WindowBackgroundAppearance::Opaque
        );
    }

    #[test]
    fn floating_csd_shadow_or_rounded_corners_use_transparent_background() {
        assert_eq!(
            linux_window_background_appearance(WindowBackgroundAppearance::Opaque, 44.0, 12.0),
            WindowBackgroundAppearance::Transparent
        );
        assert_eq!(
            linux_window_background_appearance(WindowBackgroundAppearance::Opaque, 44.0, 0.0),
            WindowBackgroundAppearance::Transparent
        );
        assert_eq!(
            linux_window_background_appearance(WindowBackgroundAppearance::Opaque, 0.0, 12.0),
            WindowBackgroundAppearance::Transparent
        );
    }

    #[test]
    fn explicit_transparent_or_blurred_background_is_preserved() {
        assert_eq!(
            linux_window_background_appearance(WindowBackgroundAppearance::Transparent, 0.0, 0.0),
            WindowBackgroundAppearance::Transparent
        );
        assert_eq!(
            linux_window_background_appearance(WindowBackgroundAppearance::Blurred, 0.0, 0.0),
            WindowBackgroundAppearance::Blurred
        );
        assert_eq!(
            linux_window_background_appearance(WindowBackgroundAppearance::Blurred, 44.0, 12.0),
            WindowBackgroundAppearance::Blurred
        );
    }

    #[test]
    fn background_sync_cache_emits_only_on_transitions() {
        let applied = Cell::new(Some(WindowBackgroundAppearance::Transparent));
        // Floating CSD stays Transparent: no redundant update.
        assert_eq!(
            next_window_background_appearance(&applied, WindowBackgroundAppearance::Transparent),
            None
        );
        // Entering tiled/maximized/fullscreen switches once to Opaque.
        assert_eq!(
            next_window_background_appearance(&applied, WindowBackgroundAppearance::Opaque),
            Some(WindowBackgroundAppearance::Opaque)
        );
        // Subsequent frames in the same state do not re-trigger updates.
        assert_eq!(
            next_window_background_appearance(&applied, WindowBackgroundAppearance::Opaque),
            None
        );
        // Returning to floating CSD switches back once to Transparent.
        assert_eq!(
            next_window_background_appearance(&applied, WindowBackgroundAppearance::Transparent),
            Some(WindowBackgroundAppearance::Transparent)
        );
    }
}

#[cfg(all(test, feature = "test-support"))]
mod stylus_cursor_tests {
    use gpui::{
        AppContext as _, Context, HitboxBehavior, IntoElement, Modifiers, MouseExitEvent,
        MouseMoveEvent, PlatformInput, Render, Styled, StylusDevice, StylusEvent, StylusPhase,
        TestAppContext, Window, canvas, point, px,
    };

    struct HiddenCursorCanvas;

    impl Render for HiddenCursorCanvas {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                |_, hitbox, window, _| window.set_cursor_hidden(&hitbox),
            )
            .size_full()
        }
    }

    #[gpui::test]
    fn stylus_proximity_keeps_hidden_cursor_when_mouse_exits(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| HiddenCursorCanvas);
        let handle = window.into();

        cx.simulate_window_active_status_change(handle, true);
        cx.simulate_window_hover_status_change(handle, true);
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: point(px(20.), px(20.)),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
            window.refresh();
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            assert!(
                !cx.is_cursor_visible(),
                "canvas cursor request should hide the platform cursor"
            );
        });

        // Stylus enters proximity over the hidden-cursor canvas.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::Stylus(StylusEvent {
                    phase: StylusPhase::Hover,
                    position: point(px(20.), px(20.)),
                    device: StylusDevice::Pen,
                    ..Default::default()
                }),
                cx,
            );
        })
        .unwrap();
        cx.update(|cx| assert!(!cx.is_cursor_visible()));

        // Mouse leaves the window: real backends emit MouseExited followed by
        // on_hover_status_change(false). Neither must unhide the cursor while
        // the stylus remains in proximity.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseExited(MouseExitEvent {
                    position: point(px(200.), px(200.)),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
        })
        .unwrap();
        cx.update(|cx| {
            assert!(
                !cx.is_cursor_visible(),
                "MouseExited must not restore the cursor during stylus proximity"
            );
        });

        cx.simulate_window_hover_status_change(handle, false);
        cx.update(|cx| {
            assert!(
                !cx.is_cursor_visible(),
                "hover_status_change(false) must not restore the cursor during stylus proximity"
            );
        });

        // Continued stylus hover must not clear mouse_exited, so leaving
        // proximity restores the cursor on every platform (including macOS).
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::Stylus(StylusEvent {
                    phase: StylusPhase::Hover,
                    position: point(px(24.), px(24.)),
                    device: StylusDevice::Pen,
                    ..Default::default()
                }),
                cx,
            );
            assert!(!cx.is_cursor_visible());

            window.dispatch_event(
                PlatformInput::Stylus(StylusEvent {
                    phase: StylusPhase::ProximityOut,
                    position: point(px(24.), px(24.)),
                    device: StylusDevice::Pen,
                    ..Default::default()
                }),
                cx,
            );
            assert!(
                cx.is_cursor_visible(),
                "leaving proximity with the mouse outside should restore the platform cursor"
            );
        })
        .unwrap();

        // Losing window focus during stylus proximity must clear proximity and
        // restore the platform cursor.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::Stylus(StylusEvent {
                    phase: StylusPhase::Hover,
                    position: point(px(20.), px(20.)),
                    device: StylusDevice::Pen,
                    ..Default::default()
                }),
                cx,
            );
            assert!(!cx.is_cursor_visible());
        })
        .unwrap();

        cx.simulate_window_active_status_change(handle, false);
        cx.update(|cx| {
            assert!(
                cx.is_cursor_visible(),
                "losing focus during stylus proximity should restore the platform cursor"
            );
        });
    }
}

#[cfg(test)]
mod close_cleanup_tests {
    use super::*;

    #[test]
    fn win_cleanup_guard_is_idempotent() {
        let win = Win::new(0, 1, Rc::from("main#1"), Vec::new(), (800.0, 600.0), None);
        assert!(win.take_cleanup(), "first cleanup claim should succeed");
        assert!(
            !win.take_cleanup(),
            "subsequent cleanup claims must be ignored"
        );
        assert!(
            !win.take_cleanup(),
            "repeated cleanup claims must remain idempotent"
        );
    }
}

#[cfg(all(test, feature = "test-support"))]
mod gpui_close_target_tests {
    use super::*;
    use gpui::{Context, IntoElement, Render, TestAppContext, Window, div};
    use std::cell::Cell;

    struct DummyWindow;

    impl Render for DummyWindow {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn close_target_current_removes_window_inside_active_window_callback(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| DummyWindow);
        let handle = AnyWindowHandle::from(window);
        let closed_count = Rc::new(Cell::new(0usize));
        let closed_count_cb = Rc::clone(&closed_count);
        cx.update(|cx| {
            cx.on_window_closed(move |_, closed_id| {
                if closed_id == handle.window_id() {
                    closed_count_cb.set(closed_count_cb.get() + 1);
                }
            })
            .detach();
        });

        cx.update_window(handle, |_, window, cx| {
            // Re-entrant `handle.update` inside this window's own callback fails
            // because GPUI temporarily takes the window out of `cx.windows`.
            assert!(
                !remove_window_target(CloseTarget::Handle(handle), cx),
                "handle update must fail while the target window is checked out"
            );
            assert!(
                remove_window_target(CloseTarget::Current(window), cx),
                "Current target must mark the active window for removal"
            );
        })
        .unwrap();

        assert_eq!(
            closed_count.get(),
            1,
            "removing the current window must trigger on_window_closed once"
        );
        assert!(cx.update(|cx| cx.windows().is_empty()));
    }

    #[gpui::test]
    fn close_target_handle_removes_window_and_fires_on_window_closed(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| DummyWindow);
        let handle = AnyWindowHandle::from(window);
        let closed_count = Rc::new(Cell::new(0usize));
        let closed_count_cb = Rc::clone(&closed_count);
        cx.update(|cx| {
            cx.on_window_closed(move |_, closed_id| {
                if closed_id == handle.window_id() {
                    closed_count_cb.set(closed_count_cb.get() + 1);
                }
            })
            .detach();
            assert!(remove_window_target(CloseTarget::Handle(handle), cx));
            assert!(cx.windows().is_empty());
        });

        assert_eq!(closed_count.get(), 1);
    }
}

#[cfg(all(test, feature = "test-support"))]
mod modal_occlusion_tests {
    use super::*;
    use gpui::{
        Bounds, Context, HitboxBehavior, InputEvent as _, InteractiveElement, IntoElement,
        Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
        Pixels, Point, Render, ScrollDelta, ScrollEvent, StatefulInteractiveElement, Styled,
        TestAppContext, Window, canvas, div, point, px, size,
    };
    use std::cell::Cell;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum OverlayKind {
        None,
        CloseDialog,
        Modal,
        Alert,
        BottomSheet,
    }

    struct OcclusionState {
        overlay: Cell<OverlayKind>,
        underlying_hover_enter: Cell<usize>,
        underlying_scroll: Cell<usize>,
        underlying_left_down: Cell<usize>,
        underlying_right_down: Cell<usize>,
        dialog_decision: Cell<Option<u32>>,
        inner_button_clicks: Cell<usize>,
        dismiss_count: Cell<usize>,
        inner_button_bounds: Cell<Option<Bounds<Pixels>>>,
    }

    impl OcclusionState {
        fn new() -> Rc<Self> {
            Rc::new(Self {
                overlay: Cell::new(OverlayKind::None),
                underlying_hover_enter: Cell::new(0),
                underlying_scroll: Cell::new(0),
                underlying_left_down: Cell::new(0),
                underlying_right_down: Cell::new(0),
                dialog_decision: Cell::new(None),
                inner_button_clicks: Cell::new(0),
                dismiss_count: Cell::new(0),
                inner_button_bounds: Cell::new(None),
            })
        }

        fn reset_counters(&self) {
            self.underlying_hover_enter.set(0);
            self.underlying_scroll.set(0);
            self.underlying_left_down.set(0);
            self.underlying_right_down.set(0);
            self.dialog_decision.set(None);
            self.inner_button_clicks.set(0);
            self.dismiss_count.set(0);
            self.inner_button_bounds.set(None);
        }
    }

    struct ModalOcclusionHarness {
        win: Rc<Win>,
        state: Rc<OcclusionState>,
    }

    impl Render for ModalOcclusionHarness {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let viewport = window.viewport_size();
            self.win.width.set(f32::from(viewport.width));
            self.win.height.set(f32::from(viewport.height));
            crate::controls::clear_shortcuts();

            let ctx = Ctx::root(
                theme::of(false, None),
                (None, None),
                Rc::clone(&self.win),
                "main",
                None,
            );

            let s_hover = Rc::clone(&self.state);
            let s_scroll = Rc::clone(&self.state);
            let s_left = Rc::clone(&self.state);
            let s_right = Rc::clone(&self.state);

            let hidden_cursor_layer = canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                |_, hitbox, window, _| window.set_cursor_hidden(&hitbox),
            )
            .absolute()
            .inset_0();

            let underlying = div()
                .id("underlying-content")
                .relative()
                .size_full()
                .child(hidden_cursor_layer)
                .on_hover(move |hovered, _, _| {
                    if *hovered {
                        s_hover
                            .underlying_hover_enter
                            .set(s_hover.underlying_hover_enter.get() + 1);
                    }
                })
                .on_scroll(move |_, _, _| {
                    s_scroll
                        .underlying_scroll
                        .set(s_scroll.underlying_scroll.get() + 1);
                })
                .on_mouse_down(MouseButton::Left, move |_, _, _| {
                    s_left
                        .underlying_left_down
                        .set(s_left.underlying_left_down.get() + 1);
                })
                .on_mouse_down(MouseButton::Right, move |_, _, _| {
                    s_right
                        .underlying_right_down
                        .set(s_right.underlying_right_down.get() + 1);
                });

            let overlay_el = match self.state.overlay.get() {
                OverlayKind::None => None,
                OverlayKind::CloseDialog => {
                    crate::controls::mark_modal_open();
                    let s_dec = Rc::clone(&self.state);
                    Some(default_close_dialog_overlay(
                        &ctx,
                        "Unsaved changes".into(),
                        false,
                        Rc::new(move |decision, _, _| {
                            s_dec.dialog_decision.set(Some(decision));
                        }),
                    ))
                }
                OverlayKind::Modal => {
                    let s_btn = Rc::clone(&self.state);
                    let s_bounds = Rc::clone(&self.state);
                    let s_dismiss = Rc::clone(&self.state);
                    let button = div()
                        .id("modal-inner-button")
                        .relative()
                        .w(px(160.0))
                        .h(px(40.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            s_btn
                                .inner_button_clicks
                                .set(s_btn.inner_button_clicks.get() + 1);
                        })
                        .child(
                            canvas(
                                move |bounds, _, _| s_bounds.inner_button_bounds.set(Some(bounds)),
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .into_any_element();
                    Some(crate::overlay::modal(
                        &ctx,
                        crate::overlay::ModalProps {
                            width: Some(360.0),
                            height: Some(200.0),
                            dismiss: Some(crate::ctx::act(move |_: &Ctx| {
                                s_dismiss
                                    .dismiss_count
                                    .set(s_dismiss.dismiss_count.get() + 1);
                            })),
                            ..crate::overlay::ModalProps::default()
                        },
                        vec![button],
                    ))
                }
                OverlayKind::Alert => {
                    let s_btn = Rc::clone(&self.state);
                    let s_dismiss = Rc::clone(&self.state);
                    Some(crate::extra::alert(
                        &ctx,
                        "Confirm".into(),
                        Some("Proceed with action?".into()),
                        vec![crate::extra::AlertActionSpec {
                            id: "alert-ok",
                            label: "OK".into(),
                            role: "normal",
                            enabled: true,
                            action: Some(crate::ctx::act(move |_: &Ctx| {
                                s_btn
                                    .inner_button_clicks
                                    .set(s_btn.inner_button_clicks.get() + 1);
                            })),
                        }],
                        Some(crate::ctx::act(move |_: &Ctx| {
                            s_dismiss
                                .dismiss_count
                                .set(s_dismiss.dismiss_count.get() + 1);
                        })),
                    ))
                }
                OverlayKind::BottomSheet => {
                    let s_btn = Rc::clone(&self.state);
                    let s_bounds = Rc::clone(&self.state);
                    let s_dismiss = Rc::clone(&self.state);
                    let button = div()
                        .id("sheet-inner-button")
                        .relative()
                        .w(px(180.0))
                        .h(px(40.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            s_btn
                                .inner_button_clicks
                                .set(s_btn.inner_button_clicks.get() + 1);
                        })
                        .child(
                            canvas(
                                move |bounds, _, _| s_bounds.inner_button_bounds.set(Some(bounds)),
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .into_any_element();
                    Some(crate::extra::bottom_sheet(
                        &ctx,
                        crate::extra::BottomSheetProps {
                            detents: "medium",
                            drag_indicator: true,
                        },
                        vec![button],
                        Some(crate::ctx::act(move |_: &Ctx| {
                            s_dismiss
                                .dismiss_count
                                .set(s_dismiss.dismiss_count.get() + 1);
                        })),
                    ))
                }
            };

            div()
                .relative()
                .size_full()
                .child(underlying)
                .children(overlay_el)
        }
    }

    fn open_harness(cx: &mut TestAppContext) -> (AnyWindowHandle, Rc<Win>, Rc<OcclusionState>) {
        crate::host::install_test_host(Vec::new());
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");
        let win = Win::new(0, 1, Rc::from("main#1"), Vec::new(), (800.0, 600.0), None);
        let state = OcclusionState::new();
        let window = cx.open_window(size(px(800.0), px(600.0)), {
            let win = Rc::clone(&win);
            let state = Rc::clone(&state);
            move |_, _| ModalOcclusionHarness { win, state }
        });
        let handle = AnyWindowHandle::from(window);
        cx.simulate_window_active_status_change(handle, true);
        cx.simulate_window_hover_status_change(handle, true);
        (handle, win, state)
    }

    fn redraw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
        cx.update_window(handle, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }

    fn dispatch_move(cx: &mut TestAppContext, handle: AnyWindowHandle, pos: Point<Pixels>) {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseMoveEvent {
                    position: pos,
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.refresh();
        })
        .unwrap();
        cx.run_until_parked();
    }

    fn dispatch_scroll(cx: &mut TestAppContext, handle: AnyWindowHandle, pos: Point<Pixels>) {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                ScrollEvent {
                    position: pos,
                    delta: ScrollDelta::Lines(point(0.0, -3.0)),
                    ..ScrollEvent::default()
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
    }

    fn dispatch_click(
        cx: &mut TestAppContext,
        handle: AnyWindowHandle,
        pos: Point<Pixels>,
        button: MouseButton,
    ) {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button,
                    position: pos,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button,
                    position: pos,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
    }

    fn assert_scrim_blocks_underlying(
        cx: &mut TestAppContext,
        handle: AnyWindowHandle,
        state: &OcclusionState,
        scrim_pos: Point<Pixels>,
        label: &str,
    ) {
        // Move over scrim blank space: underlying hidden cursor and hover must be blocked.
        dispatch_move(cx, handle, scrim_pos);
        cx.update(|cx| {
            assert!(
                cx.is_cursor_visible(),
                "{label}: scrim must block underlying cursor_hidden"
            );
        });
        assert_eq!(
            state.underlying_hover_enter.get(),
            0,
            "{label}: scrim must block underlying on_hover"
        );

        // Scroll over scrim blank space must not leak to underlying content.
        dispatch_scroll(cx, handle, scrim_pos);
        assert_eq!(
            state.underlying_scroll.get(),
            0,
            "{label}: scrim must block underlying on_scroll_wheel"
        );

        // Right-click over scrim blank space must not leak to underlying content.
        dispatch_click(cx, handle, scrim_pos, MouseButton::Right);
        assert_eq!(
            state.underlying_right_down.get(),
            0,
            "{label}: scrim must block underlying right mouse_down"
        );
    }

    #[gpui::test]
    fn close_dialog_backdrop_occludes_underlying_and_fires_dialog_button(cx: &mut TestAppContext) {
        let (handle, _win, state) = open_harness(cx);
        let scrim_pos = point(px(20.0), px(20.0));

        // Baseline: without overlay, underlying cursor_hidden and hover are active.
        redraw(cx, handle);
        dispatch_move(cx, handle, scrim_pos);
        cx.update(|cx| {
            assert!(
                !cx.is_cursor_visible(),
                "baseline: underlying canvas should hide cursor without overlay"
            );
        });
        assert!(state.underlying_hover_enter.get() > 0);

        // Show close confirmation dialog and verify scrim blocks all underlying interactions.
        state.overlay.set(OverlayKind::CloseDialog);
        state.reset_counters();
        redraw(cx, handle);
        assert!(crate::controls::is_modal_open());

        assert_scrim_blocks_underlying(cx, handle, &state, scrim_pos, "CloseDialog");

        // Left-click on scrim blank space must not leak to underlying content.
        dispatch_click(cx, handle, scrim_pos, MouseButton::Left);
        assert_eq!(
            state.underlying_left_down.get(),
            0,
            "CloseDialog: scrim must block underlying left mouse_down"
        );
        assert_eq!(state.dialog_decision.get(), None);

        // Click inside the dialog's rightmost button (bern-close-discard) inside the
        // centered 380px card in the 800x600 viewport.
        let mut fired = false;
        for y in (310..=360).step_by(8) {
            for x in [540, 520, 500] {
                dispatch_click(
                    cx,
                    handle,
                    point(px(x as f32), px(y as f32)),
                    MouseButton::Left,
                );
                if state.dialog_decision.get().is_some() {
                    fired = true;
                    break;
                }
            }
            if fired {
                break;
            }
        }
        assert_eq!(
            state.dialog_decision.get(),
            Some(1),
            "CloseDialog: clicking inner discard button must invoke decision callback"
        );
        assert_eq!(
            state.underlying_left_down.get(),
            0,
            "CloseDialog: clicking dialog button must not pass through to underlying content"
        );

        crate::controls::clear_shortcuts();
    }

    #[gpui::test]
    fn modal_alert_and_bottom_sheet_scrims_occlude_and_dismiss(cx: &mut TestAppContext) {
        let (handle, _win, state) = open_harness(cx);
        let scrim_pos = point(px(20.0), px(20.0));

        // 1. Modal
        state.overlay.set(OverlayKind::Modal);
        state.reset_counters();
        redraw(cx, handle);
        assert!(crate::controls::is_modal_open());

        let modal_btn_center = state
            .inner_button_bounds
            .get()
            .expect("Modal inner button should be laid out")
            .center();
        dispatch_click(cx, handle, modal_btn_center, MouseButton::Left);
        assert_eq!(
            state.inner_button_clicks.get(),
            1,
            "Modal: inner button click must fire"
        );
        assert_eq!(
            state.dismiss_count.get(),
            0,
            "Modal: clicking inner button must not dismiss"
        );
        assert_eq!(state.underlying_left_down.get(), 0);

        assert_scrim_blocks_underlying(cx, handle, &state, scrim_pos, "Modal");
        state.dismiss_count.set(0);

        dispatch_click(cx, handle, scrim_pos, MouseButton::Left);
        assert_eq!(
            state.dismiss_count.get(),
            1,
            "Modal: clicking scrim blank space must trigger dismiss"
        );
        assert_eq!(
            state.underlying_left_down.get(),
            0,
            "Modal: scrim dismiss click must not pass through to underlying content"
        );

        // 2. Alert
        state.overlay.set(OverlayKind::Alert);
        state.reset_counters();
        redraw(cx, handle);
        assert!(crate::controls::is_modal_open());
        assert_scrim_blocks_underlying(cx, handle, &state, scrim_pos, "Alert");

        let mut alert_clicked = false;
        for y in (310..=365).step_by(8) {
            for x in [550, 535, 515] {
                dispatch_click(
                    cx,
                    handle,
                    point(px(x as f32), px(y as f32)),
                    MouseButton::Left,
                );
                if state.inner_button_clicks.get() > 0 {
                    alert_clicked = true;
                    break;
                }
            }
            if alert_clicked {
                break;
            }
        }
        assert_eq!(
            state.inner_button_clicks.get(),
            1,
            "Alert: clicking inner action button must fire"
        );
        assert_eq!(
            state.dismiss_count.get(),
            0,
            "Alert: clicking inside alert card must not dismiss"
        );
        assert_eq!(state.underlying_left_down.get(), 0);

        dispatch_click(cx, handle, scrim_pos, MouseButton::Left);
        assert_eq!(
            state.dismiss_count.get(),
            1,
            "Alert: clicking scrim blank space must trigger dismiss"
        );
        assert_eq!(
            state.underlying_left_down.get(),
            0,
            "Alert: scrim dismiss click must not pass through to underlying content"
        );

        // 3. BottomSheet
        state.overlay.set(OverlayKind::BottomSheet);
        state.reset_counters();
        redraw(cx, handle);
        assert!(
            crate::controls::is_modal_open(),
            "BottomSheet must mark modal open"
        );
        assert_scrim_blocks_underlying(cx, handle, &state, scrim_pos, "BottomSheet");

        let sheet_btn_center = state
            .inner_button_bounds
            .get()
            .expect("BottomSheet inner button should be laid out")
            .center();
        dispatch_click(cx, handle, sheet_btn_center, MouseButton::Left);
        assert_eq!(
            state.inner_button_clicks.get(),
            1,
            "BottomSheet: inner button click must fire"
        );
        assert_eq!(
            state.dismiss_count.get(),
            0,
            "BottomSheet: clicking inner button must not dismiss"
        );
        assert_eq!(state.underlying_left_down.get(), 0);

        dispatch_click(cx, handle, scrim_pos, MouseButton::Left);
        assert_eq!(
            state.dismiss_count.get(),
            1,
            "BottomSheet: clicking scrim blank space must trigger dismiss"
        );
        assert_eq!(
            state.underlying_left_down.get(),
            0,
            "BottomSheet: scrim dismiss click must not pass through to underlying content"
        );

        crate::controls::clear_shortcuts();
    }

    #[gpui::test]
    fn win_idle_stays_false_while_close_dialog_or_modal_is_open(_cx: &mut TestAppContext) {
        crate::host::install_test_host(Vec::new());
        crate::text::install(crate::host::TEST_STRINGS, &["en", "ja"], "en");
        crate::controls::clear_shortcuts();
        let win = Win::new(
            0,
            1,
            Rc::from("idle-modal#1"),
            Vec::new(),
            (800.0, 600.0),
            Some(0.0),
        );
        win.last_input
            .set(std::time::Instant::now() - std::time::Duration::from_secs(10));

        assert!(
            win.idle(),
            "window past idle_after with no modal or pending close should be idle"
        );

        // Close confirmation dialog pending must suppress idle.
        *win.pending_close.borrow_mut() = Some(PendingClose {
            id: "confirm-1".into(),
            message: "Save changes?".into(),
            can_save: true,
            draft_revision: 1,
            #[cfg(target_os = "linux")]
            keyboard_choice: None,
        });
        assert!(
            !win.idle(),
            "Win::idle() must return false while pending_close is active"
        );
        win.pending_close.borrow_mut().take();
        assert!(win.idle());

        // Modal / Alert / BottomSheet open must suppress idle.
        let ctx = Ctx::root(
            theme::of(false, None),
            (None, None),
            Rc::clone(&win),
            "main",
            None,
        );

        let _ = crate::overlay::modal(&ctx, crate::overlay::ModalProps::default(), Vec::new());
        assert!(
            !win.idle(),
            "Win::idle() must return false while Modal is open"
        );
        crate::controls::clear_shortcuts();
        assert!(win.idle());

        let _ = crate::extra::alert(&ctx, "Title".into(), None, Vec::new(), None);
        assert!(
            !win.idle(),
            "Win::idle() must return false while Alert is open"
        );
        crate::controls::clear_shortcuts();
        assert!(win.idle());

        let _ = crate::extra::bottom_sheet(
            &ctx,
            crate::extra::BottomSheetProps {
                detents: "medium",
                drag_indicator: false,
            },
            Vec::new(),
            None,
        );
        assert!(
            !win.idle(),
            "Win::idle() must return false while BottomSheet is open"
        );
        crate::controls::clear_shortcuts();
        assert!(win.idle());
    }
}

#[cfg(test)]
mod overlay_placement_tests {
    use super::compute_beside_overlay_origin;

    #[test]
    fn places_right_then_left_then_above_within_display_bounds() {
        let screen = (0.0, 0.0, 1440.0, 900.0);
        // Plenty of room to the right of overlay.
        let (x, y) =
            compute_beside_overlay_origin((400.0, 760.0, 400.0, 80.0), (280.0, 320.0), screen);
        assert_eq!(x, 808.0);
        assert_eq!(y, 580.0);

        // Too close to the right edge -> flips to the left.
        let (x, y) =
            compute_beside_overlay_origin((1100.0, 760.0, 300.0, 80.0), (280.0, 320.0), screen);
        assert_eq!(x, 812.0);
        assert_eq!(y, 580.0);

        // Wide overlay near bottom -> places centered above.
        let (x, y) =
            compute_beside_overlay_origin((100.0, 760.0, 1240.0, 80.0), (280.0, 320.0), screen);
        assert_eq!(x, 580.0);
        assert_eq!(y, 432.0);
    }
}
