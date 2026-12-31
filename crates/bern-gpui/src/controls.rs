//! Controls drawn after Bern's visual specification: buttons, icon
//! buttons, switches, pickers, text fields and drop areas. A pointer press,
//! a key and an external entry (`ui.activate`, `ui.edit`, …) run the same
//! closures.

use crate::ctx::{Act, Ctx, Field, Model};
use crate::look::{self, Colors, ControlStyle, Look, Shape};
use crate::protocol::Value;
use crate::session::{Actions, Control};
use crate::surface::{GpuiRenderer, apply_box, as_box};
use crate::units::px;
use crate::{El, icons};
use bern_surface::controls::{
    ButtonShape, CheckboxSpec, ChipOptionSpec, DropAreaSpec, InputKind as SurfaceInputKind,
    PickerChipsSpec, PickerSegmentedSpec, SegmentOptionSpec, SwitchSpec, TextInputSpec,
    ToggleButtonSpec, checkbox as ir_checkbox, drop_area as ir_drop_area,
    picker_chips as ir_picker_chips, picker_segmented as ir_picker_segmented, switch as ir_switch,
    text_input as ir_text_input, toggle_button as ir_toggle_button,
};
use bern_surface::{ColorValue, Rgba8};
use gpui::{
    App, AppContext, Entity, ExternalPaths, FontWeight, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div,
};
use gpui_base::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// `Button.prominence`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Prominence {
    #[default]
    Standard,
    Prominent,
    Plain,
}

/// `Button.role`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Normal,
    Destructive,
    Cancel,
}

/// How a `Button` shows and what it picks.
/// A file open or save prompt attached to a button or menu item.
#[derive(Clone, Debug)]
pub struct FilePrompt {
    pub field: Field,
    pub kinds: &'static str,
    pub save: bool,
    pub suggested_name: Option<String>,
}

#[derive(Clone)]
pub struct ButtonProps {
    /// Pointer-only double click; keyboard and accessibility always activate the main action.
    pub double_tap: Option<Act>,
    pub label: String,
    pub icon: Option<&'static str>,
    pub prominence: Prominence,
    pub role: Role,
    pub enabled: bool,
    pub shape: Shape,
    /// A height in points in place of the size's.
    pub height: Option<f32>,
    /// The `style!` rules of its kind and variant.
    pub style: Option<&'static ControlStyle>,
    /// A draft field the open or save panel fills before the action runs.
    pub pick: Option<FilePrompt>,
    /// A draft field clipboard text is pasted into before the action runs.
    pub paste: Option<Field>,
    /// A key combination that presses the button, as `cmd+o`.
    pub shortcut: Option<String>,
    /// Pointer cursor on desktop platforms (`"default"` or `"pointer"`).
    pub cursor: Option<&'static str>,
    /// Dragging past the threshold moves the non-fullscreen window and cancels clicks.
    pub window_drag: bool,
    /// Holding the button pressed repeats its action after `repeat_delay` every `repeat_interval`.
    pub repeat: bool,
    /// Delay in seconds before the first repeated action fires while held.
    pub repeat_delay: f64,
    /// Interval in seconds between subsequent repeated actions while held.
    pub repeat_interval: f64,
}

impl Default for ButtonProps {
    fn default() -> Self {
        Self {
            double_tap: None,
            label: String::new(),
            icon: None,
            prominence: Prominence::default(),
            role: Role::default(),
            enabled: false,
            shape: Shape::default(),
            height: None,
            style: None,
            pick: None,
            paste: None,
            shortcut: None,
            cursor: None,
            window_drag: false,
            repeat: false,
            repeat_delay: crate::gestures::DEFAULT_REPEAT_DELAY,
            repeat_interval: crate::gestures::DEFAULT_REPEAT_INTERVAL,
        }
    }
}

/// A `MediaSource` value for a file.
fn media_source(path: &std::path::Path) -> Value {
    let url = url::Url::from_file_path(path)
        .map(|url| url.to_string())
        .unwrap_or_else(|_| format!("file://{}", path.display()));
    Value::Record(vec![Value::Text(url)])
}

fn field_type(field: Field) -> Option<crate::protocol::Type> {
    crate::host::host()
        .def
        .sessions
        .get(field.session)?
        .fields
        .get(field.field)
        .map(|(_, ty, _)| ty.clone())
}

pub fn write_picked_paths(c: &Ctx, field: Field, paths: &[std::path::PathBuf], save: bool) -> bool {
    let ty = field_type(field);
    let value = match ty {
        Some(crate::protocol::Type::Text) if save => {
            let Some(first) = paths.first() else {
                return false;
            };
            Value::Text(first.to_string_lossy().into_owned())
        }
        Some(crate::protocol::Type::List { .. }) => {
            Value::List(paths.iter().map(|p| media_source(p)).collect())
        }
        Some(crate::protocol::Type::Optional { .. }) => {
            let Some(first) = paths.first() else {
                return false;
            };
            Value::some(media_source(first))
        }
        _ => {
            let Some(first) = paths.first() else {
                return false;
            };
            media_source(first)
        }
    };
    c.write(field, value)
}

/// Open the system's open or save panel; the chosen path(s) go into `field`,
/// then `then` runs.
fn pick(c: &Ctx, prompt: FilePrompt, then: Option<Act>, cx: &mut App) {
    let field = prompt.field;
    if prompt.save {
        let dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        let chosen = cx.prompt_for_new_path(&dir, prompt.suggested_name.as_deref());
        let c = c.without_recording();
        cx.spawn(async move |cx| {
            if let Ok(Ok(Some(path))) = chosen.await {
                cx.update(|_| {
                    if write_picked_paths(&c, field, &[path], true)
                        && let Some(then) = &then
                    {
                        then(&c);
                    }
                });
            }
        })
        .detach();
        return;
    }
    let folder = prompt.kinds == "folder";
    let multiple = matches!(field_type(field), Some(crate::protocol::Type::List { .. }));
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: !folder,
        directories: folder,
        multiple,
        prompt: None,
    });
    let c = c.without_recording();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = chosen.await
            && !paths.is_empty()
        {
            cx.update(|_| {
                if write_picked_paths(&c, field, &paths, false)
                    && let Some(then) = &then
                {
                    then(&c);
                }
            });
        }
    })
    .detach();
}

pub(crate) type FileHandler = Rc<dyn Fn(String)>;

/// Build `set_file` + `file_kinds` actions for a control with a `FilePrompt`.
pub fn file_actions(
    c: &Ctx,
    pick: Option<&FilePrompt>,
    action: Option<&Act>,
) -> (Option<FileHandler>, Option<&'static str>) {
    let Some(prompt) = pick else {
        return (None, None);
    };
    let field = prompt.field;
    let kinds = prompt.kinds;
    let c = c.without_recording();
    let action = action.cloned();
    let set_file: Rc<dyn Fn(String)> = Rc::new(move |url: String| {
        let ty = field_type(field);
        let value = crate::files::url_value(ty.as_ref(), &url);
        if c.write(field, value)
            && let Some(action) = &action
        {
            action(&c);
        }
    });
    (Some(set_file), Some(kinds))
}

/// The action of a pressed button: the open/save panel or clipboard paste
/// first, then the declared action.
pub fn press(c: &Ctx, pick_into: Option<FilePrompt>, action: Option<Act>) -> crate::ctx::Press {
    press_with_paste(c, pick_into, None, action)
}

pub fn press_with_paste(
    c: &Ctx,
    pick_into: Option<FilePrompt>,
    paste_into: Option<Field>,
    action: Option<Act>,
) -> crate::ctx::Press {
    let c = c.without_recording();
    Rc::new(move |cx: &mut App| {
        if let Some(field) = paste_into {
            if let Some(text) = crate::native::clipboard_text(cx)
                && c.write(field, Value::Text(text))
                && let Some(action) = &action
            {
                action(&c);
            }
            return;
        }
        match pick_into.clone() {
            Some(prompt) => pick(&c, prompt, action.clone(), cx),
            None => {
                if let Some(action) = &action {
                    action(&c);
                }
            }
        }
    })
}

thread_local! {
    /// The last `clear_key` of each text field, by target.
    static CLEAR_KEYS: RefCell<std::collections::HashMap<String, i64>> = RefCell::new(std::collections::HashMap::new());
}

#[derive(Clone)]
struct ShortcutEntry {
    keys: String,
    press: crate::ctx::Press,
    quiet: bool,
    hold: Option<(Ctx, Field, f64)>,
}

struct ActiveHold {
    keys: String,
    base_key: String,
    ctx: Ctx,
    field: Field,
    press: crate::ctx::Press,
    quiet: bool,
    fired: Rc<Cell<bool>>,
    token: u64,
}

thread_local! {
    /// Key combinations of the buttons and shortcuts shown, as GPUI writes
    /// them, with what they press, whether they are `quiet` for
    /// `window.idle`, and optional hold state; rebuilt as windows draw.
    static SHORTCUTS: RefCell<Vec<ShortcutEntry>> = const { RefCell::new(Vec::new()) };
    static ACTIVE_HOLD: RefCell<Option<ActiveHold>> = const { RefCell::new(None) };
    static HOLD_TOKEN: Cell<u64> = const { Cell::new(0) };
    static MODAL_OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Bern's `cmd+shift+o` as GPUI's `cmd-shift-o`.
fn keystroke(shortcut: &str) -> String {
    shortcut.replace('+', "-").to_lowercase()
}

pub(crate) fn mark_modal_open() {
    if crate::cache::is_journal_suppressed() {
        return;
    }
    MODAL_OPEN.with(|flag| flag.set(true));
    crate::cache::journal(|| {
        MODAL_OPEN.with(|flag| flag.set(true));
    });
}

pub(crate) fn is_modal_open() -> bool {
    MODAL_OPEN.with(Cell::get)
}

pub(crate) fn clear_shortcuts() {
    SHORTCUTS.with(|shortcuts| shortcuts.borrow_mut().clear());
    MODAL_OPEN.with(|flag| flag.set(false));
    crate::behaviors::reset_recording();
}

/// Release any in-flight `Shortcut(hold:)` without triggering its tap action
/// (e.g. when the window loses focus).
pub(crate) fn cancel_hold() {
    let active = ACTIVE_HOLD.with(|slot| slot.borrow_mut().take());
    if let Some(active) = active
        && active.fired.get()
    {
        active.ctx.write(active.field, Value::Bool(false));
    }
}

/// Handle a key release for an active `Shortcut(hold:)`.
pub(crate) fn key_up(keystroke: &gpui::Keystroke, cx: &mut App) {
    let released = keystroke.key.to_ascii_lowercase();
    let is_mod = matches!(
        released.as_str(),
        "shift" | "control" | "alt" | "platform" | "cmd"
    );
    let finished = ACTIVE_HOLD.with(|slot| {
        let mut slot = slot.borrow_mut();
        let matches = slot.as_ref().is_some_and(|active| {
            released == active.base_key || (is_mod && active.keys.contains('-'))
        });
        if matches { slot.take() } else { None }
    });
    if let Some(active) = finished {
        if active.fired.get() {
            active.ctx.write(active.field, Value::Bool(false));
        } else {
            (active.press)(cx);
        }
    }
}

/// Press the button whose shortcut `keystroke` is; false when none has it.
pub(crate) fn run_shortcut(keystroke: &str, cx: &mut App) -> bool {
    let holding_same = ACTIVE_HOLD.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|active| active.keys == keystroke)
    });
    if holding_same {
        return true;
    }
    let found = SHORTCUTS.with(|shortcuts| {
        shortcuts
            .borrow()
            .iter()
            .rev()
            .find(|entry| entry.keys == keystroke)
            .cloned()
    });
    match found {
        Some(entry) => {
            if let Some((ctx, field, hold_after)) = entry.hold {
                cancel_hold();
                let token = HOLD_TOKEN.with(|counter| {
                    let next = counter.get().wrapping_add(1);
                    counter.set(next);
                    next
                });
                let base_key = entry
                    .keys
                    .rsplit('-')
                    .next()
                    .unwrap_or(entry.keys.as_str())
                    .to_string();
                let fired = Rc::new(Cell::new(false));
                ACTIVE_HOLD.with(|slot| {
                    *slot.borrow_mut() = Some(ActiveHold {
                        keys: entry.keys.clone(),
                        base_key,
                        ctx,
                        field,
                        press: entry.press,
                        quiet: entry.quiet,
                        fired: Rc::clone(&fired),
                        token,
                    });
                });
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(Duration::from_secs_f64(hold_after.max(0.0)))
                        .await;
                    cx.update(|_| {
                        ACTIVE_HOLD.with(|slot| {
                            if let Some(active) = slot.borrow().as_ref()
                                && active.token == token
                            {
                                active.fired.set(true);
                                active.ctx.write(active.field, Value::Bool(true));
                            }
                        });
                    });
                })
                .detach();
            } else {
                (entry.press)(cx);
            }
            true
        }
        None => false,
    }
}

pub fn register_shortcut(c: &Ctx, shortcut: Option<&str>, press: &crate::ctx::Press) {
    register_shortcut_with_quiet(c, shortcut, press, false);
}

pub(crate) fn register_shortcut_with_quiet(
    c: &Ctx,
    shortcut: Option<&str>,
    press: &crate::ctx::Press,
    quiet: bool,
) {
    if let Some(shortcut) = shortcut
        && !shortcut.is_empty()
        && !c.listing()
        && !crate::cache::is_journal_suppressed()
    {
        let entry = ShortcutEntry {
            keys: keystroke(shortcut),
            press: Rc::clone(press),
            quiet,
            hold: None,
        };
        let replay = entry.clone();
        SHORTCUTS.with(|shortcuts| shortcuts.borrow_mut().push(entry));
        crate::cache::journal(move || {
            SHORTCUTS.with(|shortcuts| shortcuts.borrow_mut().push(replay.clone()));
        });
    }
}

pub(crate) fn register_hold_shortcut(
    c: &Ctx,
    shortcut: Option<&str>,
    press: &crate::ctx::Press,
    quiet: bool,
    hold: Field,
    hold_after: f64,
) {
    if let Some(shortcut) = shortcut
        && !shortcut.is_empty()
        && !c.listing()
        && !crate::cache::is_journal_suppressed()
    {
        let entry = ShortcutEntry {
            keys: keystroke(shortcut),
            press: Rc::clone(press),
            quiet,
            hold: Some((c.without_recording(), hold, hold_after)),
        };
        let replay = entry.clone();
        SHORTCUTS.with(|shortcuts| shortcuts.borrow_mut().push(entry));
        crate::cache::journal(move || {
            SHORTCUTS.with(|shortcuts| shortcuts.borrow_mut().push(replay.clone()));
        });
    }
}

fn format_keystroke(keystroke: &gpui::Keystroke) -> (String, bool) {
    let mut keys = Vec::new();
    let modifiers = keystroke.modifiers;
    if modifiers.platform {
        keys.push("cmd");
    }
    if modifiers.control {
        keys.push("ctrl");
    }
    if modifiers.alt {
        keys.push("alt");
    }
    if modifiers.shift {
        keys.push("shift");
    }
    let bare = keys.is_empty();
    keys.push(keystroke.key.as_str());
    (keys.join("-"), bare)
}

/// Whether `keystroke` matches a currently mounted `quiet` shortcut that will
/// handle it.
pub(crate) fn is_quiet_keystroke(keystroke: &gpui::Keystroke) -> bool {
    let (formatted, bare) = format_keystroke(keystroke);
    if bare && crate::search::is_open() {
        return false;
    }
    let active_quiet = ACTIVE_HOLD.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|active| active.keys == formatted && active.quiet)
    });
    if active_quiet {
        return true;
    }
    SHORTCUTS.with(|shortcuts| {
        shortcuts
            .borrow()
            .iter()
            .rev()
            .find(|entry| entry.keys == formatted)
            .is_some_and(|entry| entry.quiet)
    })
}

thread_local! {
    /// The control under the pointer and the one being pressed, by window
    /// and target, while `style!` rules scale them.
    static POINTER: RefCell<(Option<String>, Option<String>)> = const { RefCell::new((None, None)) };
}

/// Note that the control `key` is under the pointer or pressed, or no
/// longer, and draw again.
fn track(key: &str, hovered: Option<bool>, pressed: Option<bool>, window: &mut Window) {
    POINTER.with(|pointer| {
        let mut pointer = pointer.borrow_mut();
        let set = |slot: &mut Option<String>, on: Option<bool>| match on {
            Some(true) => *slot = Some(key.to_string()),
            Some(false) if slot.as_deref() == Some(key) => *slot = None,
            _ => {}
        };
        set(&mut pointer.0, hovered);
        set(&mut pointer.1, pressed);
    });
    window.refresh();
}

/// A pressable control painted from its recipe and `style!` rules: its
/// look at rest, and under the pointer and pressed while enabled.
#[allow(clippy::too_many_arguments)]
fn pressable(
    c: &Ctx,
    id: &str,
    build: impl Fn() -> gpui::Div,
    recipe: &'static str,
    bordered: bool,
    style: Option<&'static ControlStyle>,
    enabled: bool,
    press: crate::ctx::Press,
) -> gpui::Stateful<gpui::Div> {
    let element = pressable_face(c, id, build, recipe, bordered, style, enabled);
    if enabled {
        element.on_click(move |_, _, cx| {
            cx.stop_propagation();
            press(cx);
        })
    } else {
        element
    }
}

#[allow(clippy::too_many_arguments)]
fn pressable_face(
    c: &Ctx,
    id: &str,
    build: impl Fn() -> gpui::Div,
    recipe: &'static str,
    bordered: bool,
    style: Option<&'static ControlStyle>,
    enabled: bool,
) -> gpui::Stateful<gpui::Div> {
    let state = if enabled { "rest" } else { "disabled" };
    let rest = Colors::recipe(c, recipe, state, bordered).with(c, style.map(|style| &style.base));
    if !enabled {
        let rest = rest.with(c, style.and_then(|style| style.disabled.as_ref()));
        return look::paint(build().id(c.element_id(id)), rest);
    }
    let state_look = |name: &str, rules: Option<&Look>| -> Option<Colors> {
        match rules {
            Some(rules) if rules.none => None,
            rules => Some(
                Colors::recipe(c, recipe, name, bordered)
                    .with(c, style.map(|style| &style.base))
                    .with(c, rules),
            ),
        }
    };
    let hover = state_look("hover", style.and_then(|style| style.hover.as_ref()));
    let pressed = state_look("pressed", style.and_then(|style| style.pressed.as_ref()));
    painted_face(
        c,
        id,
        build,
        States {
            rest,
            hover,
            pressed,
        },
        style,
    )
}

/// A control's colors at rest, under the pointer and pressed; `None`
/// where a state gives no feedback.
pub struct States {
    pub rest: Colors,
    pub hover: Option<Colors>,
    pub pressed: Option<Colors>,
}

/// An enabled control in its colors in each state, pressed with `press`.
/// `build` makes the control at the current scale; a `style!` rule's
/// `scale` draws it again at that scale over an invisible copy that keeps
/// its place.
pub fn painted(
    c: &Ctx,
    id: &str,
    build: impl Fn() -> gpui::Div,
    states: States,
    style: Option<&'static ControlStyle>,
    press: crate::ctx::Press,
) -> gpui::Stateful<gpui::Div> {
    painted_face(c, id, build, states, style).on_click(move |_, _, cx| {
        cx.stop_propagation();
        press(cx);
    })
}

pub fn painted_face(
    c: &Ctx,
    id: &str,
    build: impl Fn() -> gpui::Div,
    states: States,
    style: Option<&'static ControlStyle>,
) -> gpui::Stateful<gpui::Div> {
    let States {
        rest,
        hover,
        pressed,
    } = states;
    let hover_scale = style.and_then(|style| style.hover?.scale);
    let pressed_scale = style.and_then(|style| style.pressed?.scale);
    let has_scale = hover_scale.is_some() || pressed_scale.is_some();
    let key = format!("{}/{}", c.win().id, c.key(id));
    let (hovering, pressing) = POINTER.with(|pointer| {
        let pointer = pointer.borrow();
        (
            pointer.0.as_deref() == Some(&key),
            pointer.1.as_deref() == Some(&key),
        )
    });
    let state =
        |look: Option<Look>| look.and_then(|look| look.scale.map(|scale| (scale, look.motion)));
    let hovered_state = style.and_then(|style| state(style.hover));
    let pressed_state = style.and_then(|style| state(style.pressed));
    let target = match (pressing, hovering) {
        (true, _) => pressed_state.or(hovered_state.filter(|_| hovering)),
        (false, true) => hovered_state,
        _ => None,
    };
    // The scale springs to the state's with the state's motion, and back
    // to rest with `settle`.
    let smooth = (0.45, 1.0);
    let (to, curve) = match target {
        Some(((x, y), motion)) => (x.min(y), motion.unwrap_or(smooth)),
        None => (
            1.0,
            style
                .and_then(|style| style.settle)
                .or(hovered_state.and_then(|(_, motion)| motion))
                .unwrap_or(smooth),
        ),
    };
    let scale = if has_scale {
        crate::motion::spring_to(c, &format!("{key}^scale"), curve, to, 1.0)
    } else {
        1.0
    };
    let scale = ((scale - 1.0).abs() >= 0.0005).then_some((scale, scale));
    let colors = if pressing {
        pressed.unwrap_or(rest)
    } else if hovering {
        hover.unwrap_or(rest)
    } else {
        rest
    };
    let element = match scale {
        Some((x, y)) => {
            // Keep the rest footprint stable while scaling: `flex_col` stretches
            // `build().invisible()` horizontally to match the outer wrapper's
            // width (e.g. grid cards with `w_full()` + `aspect_ratio(1.0)`),
            // preventing a 0x0 collapse and hover-flicker loop.
            let placeholder = if c.grow().height {
                build().invisible().flex_1().h_full()
            } else {
                build().invisible()
            };
            let face = crate::units::scaled(x.min(y), || look::paint(build(), colors)).size_full();
            let (x, y) = ((1.0 - x) / 2.0, (1.0 - y) / 2.0);
            div()
                .id(c.element_id(id))
                .relative()
                .flex()
                .flex_col()
                .flex_none()
                .child(placeholder)
                .child(
                    div()
                        .absolute()
                        .left(gpui::relative(x))
                        .right(gpui::relative(x))
                        .top(gpui::relative(y))
                        .bottom(gpui::relative(y))
                        .flex()
                        .flex_col()
                        .child(face),
                )
        }
        None if has_scale => {
            // Scalable controls already track hover/press through `POINTER`;
            // paint resting frames from that same state source instead of
            // toggling GPUI `.hover()` / `.active()` across the scale threshold.
            look::paint(build().id(c.element_id(id)), colors)
        }
        None => {
            let element = look::paint(build().id(c.element_id(id)), rest);
            let element = match hover {
                Some(hover) => element.hover(move |refinement| look::refine(refinement, hover)),
                None => element,
            };
            match pressed {
                Some(pressed) => {
                    element.active(move |refinement| look::refine(refinement, pressed))
                }
                None => element,
            }
        }
    };
    if has_scale {
        let (hover_key, down_key, up_key, out_key) = (key.clone(), key.clone(), key.clone(), key);
        element
            .on_hover(move |hovered, window, _| track(&hover_key, Some(*hovered), None, window))
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                // Keep primary presses from bubbling into an enclosing `WindowDragArea`.
                cx.stop_propagation();
                track(&down_key, None, Some(true), window);
            })
            .on_mouse_up(gpui::MouseButton::Left, move |_, window, _| {
                track(&up_key, None, Some(false), window)
            })
            .on_mouse_up_out(gpui::MouseButton::Left, move |_, window, _| {
                track(&out_key, Some(false), Some(false), window)
            })
    } else {
        // Keep primary presses from bubbling into an enclosing `WindowDragArea`
        // (and on Windows, stop `WM_NCLBUTTONDOWN(HTCAPTION)` from starting a drag).
        element.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }
}

/// `Button` with a text label and an optional icon: 36 points high, 14
/// points across, 8 points round by default, in the colors of its recipe
/// and `style!` rules at rest, under the pointer, pressed and disabled.
pub fn button(c: &Ctx, id: &'static str, props: ButtonProps, action: Option<Act>) -> El {
    crate::kit::active().button(c, id, props, action)
}

pub(crate) fn default_button(
    c: &Ctx,
    id: &'static str,
    props: ButtonProps,
    action: Option<Act>,
) -> El {
    button_of(c, id, props, action, None)
}

/// `Button` showing `content` instead of its label, which stays its
/// accessible name.
pub fn button_with(
    c: &Ctx,
    id: &'static str,
    props: ButtonProps,
    action: Option<Act>,
    content: crate::ctx::Content<'_>,
) -> El {
    crate::kit::active().button_with(c, id, props, action, content)
}

pub(crate) fn default_button_with(
    c: &Ctx,
    id: &'static str,
    props: ButtonProps,
    action: Option<Act>,
    content: crate::ctx::Content<'_>,
) -> El {
    button_of(c, id, props, action, Some(content))
}

fn button_of(
    c: &Ctx,
    id: &'static str,
    props: ButtonProps,
    action: Option<Act>,
    content: Option<crate::ctx::Content<'_>>,
) -> El {
    let double_tap = props.double_tap.clone();
    let enabled = props.enabled && c.enabled();
    let recipe = match (props.role, props.prominence) {
        (Role::Destructive, _) => "button.destructive",
        (_, Prominence::Prominent) => "button.prominent",
        (_, Prominence::Plain) => "button.plain",
        _ => "button.standard",
    };
    let (set_file, file_kinds) = file_actions(c, props.pick.as_ref(), action.as_ref());
    let press = press_with_paste(c, props.pick, props.paste, action);
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "button",
        label: props.label.clone(),
        value: None,
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&press)),
            set_file,
            file_kinds,
            ..Actions::default()
        },
    });
    if enabled {
        register_shortcut(c, props.shortcut.as_deref(), &press);
    }
    let style = props.style;
    let (height, padding, text) = look::metrics(style.and_then(|style| style.size), props.shape);
    let height = props.height.unwrap_or(height);
    let padding = style.and_then(|style| style.padding).unwrap_or(padding);
    let corner = match props.shape {
        Shape::Capsule | Shape::Chip => height / 2.0,
        Shape::Default => style.and_then(|style| style.corner).unwrap_or(8.0),
    };
    let foreground = Colors::recipe(c, recipe, if enabled { "rest" } else { "disabled" }, false)
        .with(c, style.map(|style| &style.base))
        .foreground;
    let (icon, label) = (props.icon, props.label);
    let framed = props.shape == Shape::Capsule;
    // Content takes the button's foreground, as its label would.
    let inner = c.grown(crate::Grow::NONE).with_foreground(if framed {
        foreground
    } else {
        style
            .and_then(|style| style.base.foreground)
            .map(|foreground| crate::layout::color(c, foreground))
            .unwrap_or_else(|| c.foreground())
    });
    let group = c.reveals();
    let build = move || {
        let element = div()
            .when(group, |element| element.group(crate::layout::REVEAL))
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .rounded(px(corner))
            .text_size(px(text));
        match content {
            // A capsule is the standard button around the content.
            Some(content) if framed => element
                .px(px(padding))
                .py(px(padding.min(8.0)))
                .children(content(&inner)),
            // Otherwise the content is all there is; a style's room pads it
            // and its corner clips it. It is never wider than its
            // container, so text in it wraps or ends in an ellipsis.
            Some(content) => element
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .max_w(gpui::relative(1.0))
                .when_some(style.and_then(|style| style.padding), |element, padding| {
                    element.p(px(padding))
                })
                .when(style.and_then(|style| style.corner).is_some(), |element| {
                    element.overflow_hidden()
                })
                .children(content(&inner)),
            None => element
                .justify_center()
                .gap(px(6.0))
                .h(px(height))
                .px(px(padding))
                .font_weight(FontWeight::MEDIUM)
                .children(icon.map(|icon| icons::icon(icon, text + 2.5, foreground)))
                .child(label.clone()),
        }
    };
    let element = if content.is_some() && !framed {
        // Only `style!` rules give it a look; pressed, it darkens a little.
        let clear = Colors {
            background: c.color("transparent"),
            foreground: c.color("text.primary"),
            border: None,
            shadow: None,
            opacity: 1.0,
        };
        let rest = clear.with(c, style.map(|style| &style.base));
        if !enabled {
            look::paint(
                build().id(c.element_id(id)),
                rest.with(c, style.and_then(|style| style.disabled.as_ref())),
            )
        } else {
            let state = |rules: Option<&Look>, default: Option<Colors>| match rules {
                Some(rules) if rules.none => None,
                Some(rules) => Some(rest.with(c, Some(rules))),
                None => default,
            };
            let hover = state(style.and_then(|style| style.hover.as_ref()), None);
            let pressed = state(
                style.and_then(|style| style.pressed.as_ref()),
                Some(Colors {
                    opacity: 0.85,
                    ..rest
                }),
            );
            painted_face(
                c,
                id,
                build,
                States {
                    rest,
                    hover,
                    pressed,
                },
                style,
            )
        }
    } else {
        pressable_face(
            c,
            id,
            build,
            recipe,
            recipe == "button.standard",
            style,
            enabled,
        )
    };
    let element = c.grow().apply(element);
    let element = match (enabled, props.cursor) {
        (true, Some("pointer")) => element.cursor_pointer(),
        (_, Some("default")) => element.cursor_default(),
        _ => element,
    };
    let state_key = format!("{}/{}#tap", c.win().id, c.key(id));
    if !enabled {
        crate::gestures::cancel_button_gesture(&state_key);
        return element.into_any_element();
    }
    if double_tap.is_some()
        || props.window_drag
        || props.repeat
        || crate::gestures::button_gesture_suppressing_release(&state_key)
    {
        let double = double_tap.map(|action| {
            let context = c.without_recording();
            Rc::new(move |_: &mut App| action(&context)) as crate::ctx::Press
        });
        let repeat = props.repeat.then(|| {
            crate::gestures::RepeatConfig::from_secs(props.repeat_delay, props.repeat_interval)
        });
        crate::gestures::ButtonGesture {
            key: gpui::ElementId::Name(format!("{}#tap", c.key(id)).into()),
            state_key,
            element,
            press,
            double,
            window_drag: props.window_drag,
            repeat,
            attach_click: true,
        }
        .into_any_element()
    } else {
        crate::gestures::cancel_button_gesture(&state_key);
        element
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                press(cx);
            })
            .into_any_element()
    }
}

/// How an `IconButton` shows and what it picks.
#[derive(Clone)]
pub struct IconButtonProps {
    pub label: String,
    pub prominence: Prominence,
    pub color: Option<&'static str>,
    pub enabled: bool,
    /// The diameter of a round button with a background.
    pub height: Option<f32>,
    /// The icon's size in points.
    pub size: Option<f32>,
    pub style: Option<&'static ControlStyle>,
    pub pick: Option<FilePrompt>,
    pub paste: Option<Field>,
    pub shortcut: Option<String>,
    pub icon_progress: Option<f32>,
    pub badge_icon: Option<&'static str>,
    pub badge_visible: bool,
    pub repeat: bool,
    pub repeat_delay: f64,
    pub repeat_interval: f64,
}

impl Default for IconButtonProps {
    fn default() -> Self {
        Self {
            label: String::new(),
            prominence: Prominence::default(),
            color: None,
            enabled: false,
            height: None,
            size: None,
            style: None,
            pick: None,
            paste: None,
            shortcut: None,
            icon_progress: None,
            badge_icon: None,
            badge_visible: false,
            repeat: false,
            repeat_delay: crate::gestures::DEFAULT_REPEAT_DELAY,
            repeat_interval: crate::gestures::DEFAULT_REPEAT_INTERVAL,
        }
    }
}

/// `IconButton`: an icon without a container, 36 points square, its
/// accessible name `label`; with `height`, a round button of that
/// diameter.
pub fn icon_button(
    c: &Ctx,
    id: &'static str,
    icon: &'static str,
    props: IconButtonProps,
    action: Option<Act>,
) -> El {
    crate::kit::active().icon_button(c, id, icon, props, action)
}

pub(crate) fn default_icon_button(
    c: &Ctx,
    id: &'static str,
    icon: &'static str,
    props: IconButtonProps,
    action: Option<Act>,
) -> El {
    let enabled = props.enabled && c.enabled();
    let (set_file, file_kinds) = file_actions(c, props.pick.as_ref(), action.as_ref());
    let press = press_with_paste(c, props.pick, props.paste, action);
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "button",
        label: props.label,
        value: None,
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&press)),
            set_file,
            file_kinds,
            ..Actions::default()
        },
    });
    if enabled {
        register_shortcut(c, props.shortcut.as_deref(), &press);
    }
    let style = props.style;
    let round = props.height.is_some();
    let recipe = match (props.prominence, round) {
        (Prominence::Prominent, _) => "button.prominent",
        (Prominence::Standard, true) => "button.standard",
        _ => "icon_button",
    };
    let side = props.height.unwrap_or(36.0);
    let foreground = match props.color {
        Some(role) if enabled => c.color(role),
        _ => {
            Colors::recipe(c, recipe, if enabled { "rest" } else { "disabled" }, false)
                .with(c, style.map(|style| &style.base))
                .foreground
        }
    };
    let corner = if round {
        side / 2.0
    } else {
        style.and_then(|style| style.corner).unwrap_or(8.0)
    };
    let size = props.size.unwrap_or(18.0);
    let accent = c.color("accent");
    let surface = c.color("surface.canvas");
    let build = move || {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded(px(corner))
            .child(icons::decorated(
                icon,
                size,
                foreground,
                accent,
                surface,
                props.icon_progress,
                props.badge_icon.filter(|_| props.badge_visible),
            ))
    };
    let state_key = format!("{}/{}#tap", c.win().id, c.key(id));
    if enabled && (props.repeat || crate::gestures::button_gesture_suppressing_release(&state_key))
    {
        let element = pressable_face(
            c,
            id,
            build,
            recipe,
            recipe == "button.standard",
            style,
            true,
        );
        return crate::gestures::ButtonGesture {
            key: gpui::ElementId::Name(format!("{}#tap", c.key(id)).into()),
            state_key,
            element,
            press,
            double: None,
            window_drag: false,
            repeat: props.repeat.then(|| {
                crate::gestures::RepeatConfig::from_secs(props.repeat_delay, props.repeat_interval)
            }),
            attach_click: true,
        }
        .into_any_element();
    }
    crate::gestures::cancel_button_gesture(&state_key);
    let element = pressable(
        c,
        id,
        build,
        recipe,
        recipe == "button.standard",
        style,
        enabled,
        press,
    );
    element.into_any_element()
}

/// `Switch.style`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwitchStyle {
    #[default]
    Switch,
    Checkbox,
    /// A button that stays pressed while on.
    Button,
}

/// How a `Switch` shows.
#[derive(Clone, Debug, Default)]
pub struct SwitchProps {
    pub style: SwitchStyle,
    /// The switch alone, its label the accessible name.
    pub label_hidden: bool,
    pub icon: Option<&'static str>,
    pub shape: Shape,
    pub height: Option<f32>,
    /// Optional `style!` rule (`foreground` colors the on-state knob).
    pub look: Option<&'static crate::Style>,
    pub shortcut: Option<String>,
}

/// `Switch`: its label at the leading edge and the switch at the trailing
/// one, or a box before the label.
pub fn switch(c: &Ctx, id: &'static str, label: String, model: Model, props: SwitchProps) -> El {
    crate::kit::active().switch(c, id, label, model, props)
}

pub(crate) fn default_switch(
    c: &Ctx,
    id: &'static str,
    label: String,
    model: Model,
    props: SwitchProps,
) -> El {
    let style = props.style;
    let enabled = c.enabled();
    let on = model.value(c) == Value::Bool(true);
    let toggle: Rc<dyn Fn(bool)> = {
        let c = c.without_recording();
        let model = model.clone();
        Rc::new(move |value| model.set(&c, Value::Bool(value)))
    };
    let flip = Rc::clone(&toggle);
    let activate: crate::ctx::Press = Rc::new(move |_| flip(!on));
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: match style {
            SwitchStyle::Checkbox => "checkbox",
            SwitchStyle::Button => "toggle_button",
            SwitchStyle::Switch => "switch",
        },
        label: label.clone(),
        value: Some(on.to_string()),
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&activate)),
            set_bool: Some(toggle.clone()),
            ..Actions::default()
        },
    });
    if enabled {
        register_shortcut(c, props.shortcut.as_deref(), &activate);
    }
    if style == SwitchStyle::Button {
        let surface_shape = match props.shape {
            Shape::Default => ButtonShape::Default,
            Shape::Capsule => ButtonShape::Capsule,
            Shape::Chip => ButtonShape::Chip,
        };
        let ir = ir_toggle_button(ToggleButtonSpec {
            label: label.clone(),
            label_hidden: props.label_hidden,
            icon: props.icon,
            checked: on,
            enabled,
            shape: surface_shape,
            height: props.height,
        });
        let fg = if on {
            c.color("accent.text")
        } else {
            c.slot(
                "button.standard",
                if enabled { "rest" } else { "disabled" },
                "foreground",
            )
        };
        let metrics = bern_surface::controls::button_metrics(None, surface_shape, props.height);
        let element = as_box(&ir)
            .map(|b| apply_box(c, div(), b))
            .unwrap_or_else(div)
            .id(c.element_id(id))
            .children(
                props
                    .icon
                    .map(|icon| icons::icon(icon, metrics.icon_size, fg)),
            )
            .when(!props.label_hidden || props.icon.is_none(), |element| {
                element.child(label)
            });
        if !enabled {
            return element.into_any_element();
        }
        return element
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                toggle(!on)
            })
            .into_any_element();
    }
    let text = div()
        .text_size(px(14.0))
        .line_height(px(20.0))
        .text_color(if enabled {
            c.color("text.primary")
        } else {
            c.color("disabled.foreground")
        })
        .child(label.clone());
    let element = div()
        .id(c.element_id(id))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .min_h(px(28.0));
    let element = match style {
        SwitchStyle::Switch => {
            let knob_on_color = props.look.and_then(|s| s.foreground).map(|fg| {
                let resolved = crate::layout::color(c, fg);
                ColorValue::Rgba(Rgba8::new(
                    (resolved.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (resolved.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (resolved.b.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (resolved.a.clamp(0.0, 1.0) * 255.0).round() as u8,
                ))
            });
            let ir = ir_switch(SwitchSpec {
                label,
                label_hidden: true,
                checked: on,
                enabled,
                knob_on_color,
            });
            let track = GpuiRenderer::new(c).render(&ir);
            if props.label_hidden {
                element.child(track)
            } else {
                c.grow().apply(element).child(text.flex_1()).child(track)
            }
        }
        SwitchStyle::Checkbox => {
            let ir = ir_checkbox(CheckboxSpec {
                label,
                label_hidden: true,
                checked: on,
                enabled,
            });
            let mark = GpuiRenderer::new(c).render(&ir);
            element
                .child(mark)
                .when(!props.label_hidden, |element| element.child(text))
        }
        SwitchStyle::Button => unreachable!("drawn above"),
    };
    if !enabled {
        return element.into_any_element();
    }
    element
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            toggle(!on)
        })
        .into_any_element()
}

/// `Picker.style`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickerStyle {
    /// A button showing the chosen option, which opens the list of them.
    #[default]
    Menu,
    /// All options side by side, the chosen one raised.
    Segmented,
    /// Capsule pill chips wrapping in a row.
    Chips,
}

/// `Picker`: one of `options`, each a value and its label.
#[allow(clippy::too_many_arguments)]
pub fn picker(
    c: &Ctx,
    id: &'static str,
    label: String,
    label_hidden: bool,
    model: Model,
    options: Vec<(Value, String)>,
    style: PickerStyle,
    shape: Shape,
    height: Option<f32>,
) -> El {
    crate::kit::active().picker(
        c,
        id,
        label,
        label_hidden,
        model,
        options,
        style,
        shape,
        height,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn default_picker(
    c: &Ctx,
    id: &'static str,
    label: String,
    label_hidden: bool,
    model: Model,
    options: Vec<(Value, String)>,
    style: PickerStyle,
    shape: Shape,
    height: Option<f32>,
) -> El {
    let enabled = c.enabled();
    let capsule = shape != Shape::Default;
    let current = model.value(c);
    let chosen_label = options
        .iter()
        .find(|(value, _)| *value == current)
        .map(|(_, label)| label.clone())
        .unwrap_or_default();
    let choose: Rc<dyn Fn(Value)> = {
        let c = c.without_recording();
        let model = model.clone();
        Rc::new(move |value| model.set(&c, value))
    };
    let select: Rc<dyn Fn(&str) -> bool> = {
        let choose = Rc::clone(&choose);
        let options = options.clone();
        Rc::new(move |wanted: &str| {
            let found = options
                .iter()
                .find(|(value, label)| label == wanted || crate::value::key_text(value) == wanted);
            match found {
                Some((value, _)) => {
                    choose(value.clone());
                    true
                }
                None => false,
            }
        })
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "picker",
        label: label.clone(),
        value: Some(chosen_label.clone()),
        enabled,
        actions: Actions {
            select: Some(select),
            ..Actions::default()
        },
    });
    let field = match style {
        PickerStyle::Segmented => {
            let ir = ir_picker_segmented(PickerSegmentedSpec {
                label: label.clone(),
                label_hidden: true,
                options: options
                    .iter()
                    .map(|(value, text)| SegmentOptionSpec {
                        label: text.clone(),
                        selected: *value == current,
                    })
                    .collect(),
                capsule,
                height,
                enabled,
            });
            let group_box = as_box(&ir).expect("picker_segmented lowers to BoxNode");
            let segments = options
                .into_iter()
                .zip(group_box.children.iter())
                .enumerate()
                .map(|(index, ((value, text), seg_node))| {
                    let selected = value == current;
                    let segment = as_box(seg_node)
                        .map(|b| apply_box(c, div(), b))
                        .unwrap_or_else(div)
                        .id(c.element_id(&format!("{id}.{index}")))
                        .child(text);
                    if !enabled {
                        return segment;
                    }
                    let segment = segment
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
                    if selected {
                        return segment;
                    }
                    let choose = Rc::clone(&choose);
                    segment.on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        choose(value.clone())
                    })
                });
            c.grow()
                .apply(apply_box(c, div(), group_box))
                .children(segments)
                .into_any_element()
        }
        PickerStyle::Chips => {
            let ir = ir_picker_chips(PickerChipsSpec {
                label: label.clone(),
                label_hidden: true,
                options: options
                    .iter()
                    .map(|(value, text)| ChipOptionSpec {
                        label: text.clone(),
                        selected: *value == current,
                    })
                    .collect(),
                enabled,
            });
            let wrap_box = as_box(&ir).expect("picker_chips lowers to BoxNode");
            let chips = options
                .into_iter()
                .zip(wrap_box.children.iter())
                .enumerate()
                .map(|(index, ((value, text), chip_node))| {
                    let selected = value == current;
                    let chip = as_box(chip_node)
                        .map(|b| apply_box(c, div(), b))
                        .unwrap_or_else(div)
                        .id(c.element_id(&format!("{id}.chip.{index}")))
                        .child(text);
                    if !enabled {
                        return chip;
                    }
                    let chip = chip
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
                    if selected {
                        return chip;
                    }
                    let choose = Rc::clone(&choose);
                    chip.on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        choose(value.clone())
                    })
                });
            apply_box(c, div(), wrap_box)
                .children(chips)
                .into_any_element()
        }
        PickerStyle::Menu => crate::overlay::menu_button(
            c,
            id,
            chosen_label,
            shape,
            height,
            options
                .into_iter()
                .map(|(value, text)| {
                    let checked = value == current;
                    let choose = Rc::clone(&choose);
                    (
                        text,
                        checked,
                        Rc::new(move || choose(value.clone())) as Rc<dyn Fn()>,
                    )
                })
                .collect(),
        ),
    };
    if label_hidden {
        return field;
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .min_h(px(36.0))
        .child(
            div()
                .flex_1()
                .text_size(px(14.0))
                .text_color(c.color("text.primary"))
                .child(label),
        )
        .child(field)
        .into_any_element()
}

/// `LanguagePicker`: “Follow System” followed by the supported languages by
/// their own names; choosing one switches the interface language. With
/// `label_hidden` the label is only its accessible name.
pub fn language_picker(c: &Ctx, id: &'static str, label: String, label_hidden: bool) -> El {
    let current = if crate::text::follows_system() {
        "system".to_string()
    } else {
        crate::text::language()
    };
    let mut options: Vec<(Value, String)> = vec![(
        Value::Text("system".to_string()),
        crate::text::tr("bern.language.system"),
    )];
    options.extend(
        crate::text::supported()
            .into_iter()
            .map(|tag| (Value::Text(tag.to_string()), crate::text::autonym(tag))),
    );
    let model = Model::Controlled(
        Value::Text(current),
        Rc::new(|_, value| {
            if let Value::Text(tag) = value {
                crate::text::set_language(&tag);
            }
        }),
    );
    picker(
        c,
        id,
        label,
        label_hidden,
        model,
        options,
        PickerStyle::Menu,
        Shape::Default,
        None,
    )
}

/// `TextInput.kind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputKind {
    #[default]
    Text,
    Secure,
    Multiline,
    /// A search field: a magnifying glass before the text, a way to clear
    /// it after.
    Search,
}

/// How a `TextInput` shows.
#[derive(Clone, Default)]
pub struct InputProps {
    pub label: String,
    pub label_hidden: bool,
    pub prompt: String,
    pub kind: InputKind,
    /// Empty the draft after submitting (`submit: clear`).
    pub clear_on_submit: bool,
    /// A number whose change empties the field (`clear_key`), as after a
    /// message the server took.
    pub clear_key: Option<i64>,
    pub height: Option<f32>,
    pub font_size: Option<f32>,
    /// Without its own border and background, inside a panel that has them.
    pub bare: bool,
    /// Focus the field once when it mounts (`auto_focus`).
    pub auto_focus: bool,
}

impl InputProps {
    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }
}

thread_local! {
    /// Fields with the keyboard, by key, with a count of focus changes so
    /// a late blur does not undo a newer focus.
    static FOCUS: RefCell<std::collections::HashMap<SharedString, (bool, u64)>> =
        RefCell::new(std::collections::HashMap::new());
    /// Weak handles to mounted text editors so shortcut dispatch can check
    /// whether a focused editor currently has active IME preedit composition.
    static EDITORS: RefCell<std::collections::HashMap<SharedString, WeakEditor>> =
        RefCell::new(std::collections::HashMap::new());
    /// The field to take the keyboard when it next draws.
    static FOCUS_REQUEST: RefCell<Option<SharedString>> = const { RefCell::new(None) };
}

enum WeakEditor {
    Line(gpui::WeakEntity<InputState>),
    Lines(gpui::WeakEntity<TextareaState>),
}

/// Track a mounted single-line editor for live IME composition checks.
pub fn register_input_editor(key: &SharedString, editor: &Entity<InputState>) {
    EDITORS.with(|editors| {
        editors
            .borrow_mut()
            .insert(key.clone(), WeakEditor::Line(editor.downgrade()));
    });
}

/// Track a mounted multi-line editor for live IME composition checks.
pub fn register_textarea_editor(key: &SharedString, editor: &Entity<TextareaState>) {
    EDITORS.with(|editors| {
        editors
            .borrow_mut()
            .insert(key.clone(), WeakEditor::Lines(editor.downgrade()));
    });
}

/// Whether the field `key` has the keyboard, or lost it a moment ago.
pub fn focused(key: &str) -> bool {
    FOCUS.with(|focus| focus.borrow().get(key).is_some_and(|(focused, _)| *focused))
}

/// Whether any text input currently has keyboard focus.
pub(crate) fn any_text_focused() -> bool {
    FOCUS.with(|focus| focus.borrow().values().any(|(focused, _)| *focused))
}

/// Whether any currently focused text input has active IME composition text.
pub(crate) fn any_text_composing(cx: &App) -> bool {
    let focused_keys: Vec<SharedString> = FOCUS.with(|focus| {
        focus
            .borrow()
            .iter()
            .filter(|(_, (focused, _))| *focused)
            .map(|(key, _)| key.clone())
            .collect()
    });
    if focused_keys.is_empty() {
        return false;
    }
    EDITORS.with(|editors| {
        let mut editors = editors.borrow_mut();
        editors.retain(|_, weak| match weak {
            WeakEditor::Line(entity) => entity.is_upgradable(),
            WeakEditor::Lines(entity) => entity.is_upgradable(),
        });
        focused_keys.iter().any(|key| match editors.get(key) {
            Some(WeakEditor::Line(entity)) => entity
                .upgrade()
                .is_some_and(|editor| editor.read(cx).is_composing()),
            Some(WeakEditor::Lines(entity)) => entity
                .upgrade()
                .is_some_and(|editor| editor.read(cx).is_composing()),
            None => false,
        })
    })
}

/// Give the field `key` the keyboard when it next draws.
pub fn request_focus(key: &str) {
    FOCUS_REQUEST.with(|request| *request.borrow_mut() = Some(key.to_string().into()));
    crate::host::redraw();
}

pub fn take_focus_request(key: &SharedString) -> bool {
    FOCUS_REQUEST.with(|request| {
        let mut request = request.borrow_mut();
        let mine = request.as_ref() == Some(key);
        if mine {
            *request = None;
        }
        mine
    })
}

pub fn apply_clear_key(c: &Ctx, id: &str, field: Field, key: i64) {
    if !c.listing() {
        let target = c.key(id);
        let changed = CLEAR_KEYS.with(|keys| {
            let mut keys = keys.borrow_mut();
            let previous = keys.insert(target, key);
            previous.is_some_and(|previous| previous != key)
        });
        if changed {
            c.write(field, Value::Text(String::new()));
        }
    }
}

fn focus_changed(key: &SharedString, focused: bool) -> u64 {
    FOCUS.with(|focus| {
        let mut focus = focus.borrow_mut();
        let entry = focus.entry(key.clone()).or_insert((false, 0));
        entry.1 += 1;
        if focused {
            entry.0 = true;
        }
        entry.1
    })
}

fn blurred(key: &SharedString, count: u64) {
    let changed = FOCUS.with(|focus| match focus.borrow_mut().get_mut(key) {
        Some(entry) if entry.1 == count && entry.0 => {
            entry.0 = false;
            true
        }
        _ => false,
    });
    if changed {
        crate::host::redraw();
    }
}

/// What a field's editing calls: the closures of its last build.
#[derive(Default)]
pub struct Hooks {
    pub change: Option<Rc<dyn Fn(String)>>,
    pub submit: Option<Rc<dyn Fn()>>,
}

enum Editor {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

/// A field's editing state, kept by GPUI for the element across builds.
struct FieldState {
    editor: Editor,
    hooks: Rc<RefCell<Hooks>>,
    auto_focused: std::cell::Cell<bool>,
    _events: Subscription,
}

/// The field as an element: it finds or makes its editing state when it
/// is laid out, where GPUI gives it the window.
#[derive(IntoElement)]
struct TextField {
    c: Ctx,
    key: SharedString,
    props: InputProps,
    value: String,
    controlled: bool,
    enabled: bool,
    hooks: Hooks,
}

/// Run a field's hooks for `event`; focus changes are noted by `key`, a
/// blur a moment later so a press on what the field shows still lands.
pub fn hooked<T: 'static>(
    key: &SharedString,
    hooks: &Rc<RefCell<Hooks>>,
    event: &InputEvent,
    value: impl FnOnce() -> String,
    cx: &mut gpui::Context<T>,
) {
    match event {
        InputEvent::Focus => {
            focus_changed(key, true);
            crate::host::redraw();
        }
        InputEvent::Blur => {
            let count = focus_changed(key, false);
            let key = key.clone();
            cx.spawn(async move |_, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(180))
                    .await;
                cx.update(|_| blurred(&key, count));
            })
            .detach();
        }
        InputEvent::Change => {
            let change = hooks.borrow().change.clone();
            if let Some(change) = change {
                change(value());
            }
        }
        InputEvent::PressEnter { .. } => {
            let submit = hooks.borrow().submit.clone();
            if let Some(submit) = submit {
                submit();
            }
        }
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let key = self.key.clone();
        let state = window.use_keyed_state(self.key.clone(), cx, |window, cx| {
            let hooks = Rc::new(RefCell::new(Hooks::default()));
            let events = Rc::clone(&hooks);
            match props.kind {
                InputKind::Multiline => {
                    let editor = cx
                        .new(|cx| TextareaState::new(window, cx).placeholder(props.prompt.clone()));
                    let key = key.clone();
                    let events =
                        cx.subscribe_in(&editor, window, move |_, editor, event, _, cx| {
                            let value = editor.read(cx).value().to_string();
                            hooked(&key, &events, event, || value, cx)
                        });
                    FieldState {
                        editor: Editor::Lines(editor),
                        hooks,
                        auto_focused: std::cell::Cell::new(false),
                        _events: events,
                    }
                }
                kind => {
                    let editor = cx.new(|cx| {
                        InputState::new(window, cx)
                            .placeholder(props.prompt.clone())
                            .masked(kind == InputKind::Secure)
                    });
                    let key = key.clone();
                    let events =
                        cx.subscribe_in(&editor, window, move |_, editor, event, _, cx| {
                            let value = editor.read(cx).value().to_string();
                            hooked(&key, &events, event, || value, cx)
                        });
                    FieldState {
                        editor: Editor::Line(editor),
                        hooks,
                        auto_focused: std::cell::Cell::new(false),
                        _events: events,
                    }
                }
            }
        });
        let clear = self.hooks.change.clone();
        let has_text = !self.value.is_empty();
        *state.read(cx).hooks.borrow_mut() = self.hooks;
        let requested = FOCUS_REQUEST.with(|request| {
            let mut request = request.borrow_mut();
            let mine = request.as_ref() == Some(&self.key);
            if mine {
                *request = None;
            }
            mine
        });
        let auto_focus = props.auto_focus && !state.read(cx).auto_focused.replace(true);
        let focus_now = requested || auto_focus;
        // For draft-bound fields, any difference came from elsewhere (clear /
        // external edit). For engine-controlled `TextInput(current:)`, keep the
        // user's in-progress text while focused so async command replies never
        // snap the caret back.
        let value = self.value;
        let sync_value = !self.controlled || !focused(&self.key);
        let editor = match &state.read(cx).editor {
            Editor::Line(editor) => {
                register_input_editor(&self.key, editor);
                let editor = editor.clone();
                let shown = editor.read(cx).value().to_string();
                if sync_value && shown != value {
                    editor.update(cx, |input, cx| input.set_value(value, window, cx));
                }
                if editor.read(cx).presentation().placeholder().as_str() != props.prompt.as_str() {
                    let prompt = props.prompt.clone();
                    editor.update(cx, |input, cx| input.set_placeholder(prompt, window, cx));
                }
                if focus_now {
                    editor.update(cx, |input, cx| input.focus(window, cx));
                }
                Input::new(&editor).into_any_element()
            }
            Editor::Lines(editor) => {
                register_textarea_editor(&self.key, editor);
                let editor = editor.clone();
                let shown = editor.read(cx).value().to_string();
                if sync_value && shown != value {
                    editor.update(cx, |input, cx| input.set_value(value, window, cx));
                }
                if editor.read(cx).presentation().placeholder().as_str() != props.prompt.as_str() {
                    let prompt = props.prompt.clone();
                    editor.update(cx, |input, cx| input.set_placeholder(prompt, window, cx));
                }
                if focus_now {
                    editor.update(cx, |input, cx| input.focus(window, cx));
                }
                Textarea::new(&editor).into_any_element()
            }
        };
        let search = props.kind == InputKind::Search;
        let surface_kind = match props.kind {
            InputKind::Text => SurfaceInputKind::Text,
            InputKind::Secure => SurfaceInputKind::Secure,
            InputKind::Multiline => SurfaceInputKind::Multiline,
            InputKind::Search => SurfaceInputKind::Search,
        };
        let ir = ir_text_input(TextInputSpec {
            label: props.label.clone(),
            label_hidden: true,
            kind: surface_kind,
            height: props.height,
            font_size: props.font_size,
            bare: props.bare,
            enabled: self.enabled,
            has_text,
        });
        let foreground = self.c.slot(
            "field",
            if self.enabled { "rest" } else { "disabled" },
            "foreground",
        );
        let field = as_box(&ir)
            .map(|b| apply_box(&self.c, div(), b))
            .unwrap_or_else(div)
            // The field takes the presses in it: what lies under it does
            // not get them too.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(search, |field| {
                field.child(icons::icon(
                    "magnifyingglass",
                    14.0,
                    self.c.color("icon.secondary"),
                ))
            })
            .child(div().flex_1().child(editor))
            .when(search && has_text, |field| {
                let key = self.key.clone();
                field.child(
                    div()
                        .id("clear")
                        .flex_none()
                        .child(icons::icon(
                            "xmark.circle.fill",
                            14.0,
                            foreground.opacity(0.45),
                        ))
                        .on_click(move |_, _, _| {
                            if let Some(clear) = &clear {
                                clear(String::new());
                            }
                            request_focus(&key);
                        }),
                )
            });
        if props.label_hidden {
            return field.into_any_element();
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .w_full()
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(foreground)
                    .child(props.label),
            )
            .child(field)
            .into_any_element()
    }
}

/// `TextInput`: a field editing a text draft; Enter submits.
pub fn text_input(c: &Ctx, id: &str, props: InputProps, field: Field, submit: Option<Act>) -> El {
    crate::kit::active().text_input(c, id, props, field, submit)
}

pub(crate) fn default_text_input(
    c: &Ctx,
    id: &str,
    props: InputProps,
    field: Field,
    submit: Option<Act>,
) -> El {
    let enabled = c.enabled();
    let value = crate::value::as_text(&c.read(field));
    let change: Rc<dyn Fn(String)> = {
        let c = c.without_recording();
        Rc::new(move |text| {
            if crate::value::as_text(&c.read(field)) != text {
                c.write(field, Value::Text(text));
            }
        })
    };
    let clear_on_submit = props.clear_on_submit;
    let submit: Option<Rc<dyn Fn()>> = submit.map(|submit| {
        let c = c.without_recording();
        Rc::new(move || {
            submit(&c);
            if clear_on_submit {
                c.write(field, Value::Text(String::new()));
            }
        }) as Rc<dyn Fn()>
    });
    // A new clear key empties the draft once; the first one only counts.
    if let Some(key) = props.clear_key
        && !c.listing()
    {
        let target = c.key(id);
        let changed = CLEAR_KEYS.with(|keys| {
            let mut keys = keys.borrow_mut();
            let previous = keys.insert(target, key);
            previous.is_some_and(|previous| previous != key)
        });
        if changed {
            c.write(field, Value::Text(String::new()));
        }
    }
    let focus_key = c.key(id);
    let focus: crate::ctx::Press = Rc::new(move |_| request_focus(&focus_key));
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: if props.kind == InputKind::Search {
            "search"
        } else {
            "text_input"
        },
        label: props.label.clone(),
        value: Some(if props.kind == InputKind::Secure {
            "•".repeat(value.chars().count())
        } else {
            value.clone()
        }),
        enabled,
        actions: Actions {
            edit: Some(Rc::clone(&change)),
            submit: submit.clone(),
            focus: Some(focus),
            ..Actions::default()
        },
    });
    let element = TextField {
        c: c.clone(),
        key: c.key(id).into(),
        props,
        value,
        controlled: false,
        enabled,
        hooks: Hooks {
            change: enabled.then_some(change),
            submit: if enabled { submit } else { None },
        },
    };
    c.grow()
        .apply(div().flex().flex_col().child(element))
        .into_any_element()
}

/// `TextInput(current:)`: controlled text field showing engine state; each
/// edit commits via `model` while preserving in-progress edits during focus.
pub fn text_input_controlled(c: &Ctx, id: &str, props: InputProps, model: Model) -> El {
    crate::kit::active().text_input_controlled(c, id, props, model)
}

pub(crate) fn default_text_input_controlled(
    c: &Ctx,
    id: &str,
    props: InputProps,
    model: Model,
) -> El {
    let enabled = c.enabled();
    let value = crate::value::as_text(&model.value(c));
    let change: Rc<dyn Fn(String)> = {
        let c = c.without_recording();
        let model = model.clone();
        Rc::new(move |text| {
            model.set(&c, Value::Text(text));
        })
    };
    let focus_key = c.key(id);
    let focus: crate::ctx::Press = Rc::new(move |_| request_focus(&focus_key));
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: if props.kind == InputKind::Search {
            "search"
        } else {
            "text_input"
        },
        label: props.label.clone(),
        value: Some(if props.kind == InputKind::Secure {
            "•".repeat(value.chars().count())
        } else {
            value.clone()
        }),
        enabled,
        actions: Actions {
            edit: Some(Rc::clone(&change)),
            focus: Some(focus),
            ..Actions::default()
        },
    });
    let element = TextField {
        c: c.clone(),
        key: c.key(id).into(),
        props,
        value,
        controlled: true,
        enabled,
        hooks: Hooks {
            change: enabled.then_some(change),
            submit: None,
        },
    };
    c.grow()
        .apply(div().flex_col().flex().child(element))
        .into_any_element()
}

/// `Drop`: content that takes a file dropped on it into `field`, then runs
/// its action; it lights up while a file is over it. Also accepts external
/// `ui.set_file` calls validated against `files`, and system file-open events
/// when `opens` is true.
#[allow(clippy::too_many_arguments)]
pub fn drop_area(
    c: &Ctx,
    id: &'static str,
    label: String,
    files: &'static str,
    opens: bool,
    field: Field,
    over: Option<Field>,
    action: Option<Act>,
    children: Vec<El>,
) -> El {
    crate::kit::active().drop_area(c, id, label, files, opens, field, over, action, children)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn default_drop_area(
    c: &Ctx,
    id: &'static str,
    label: String,
    files: &'static str,
    opens: bool,
    field: Field,
    over: Option<Field>,
    action: Option<Act>,
    children: Vec<El>,
) -> El {
    let enabled = c.enabled();
    let prompt = FilePrompt {
        field,
        kinds: files,
        save: false,
        suggested_name: None,
    };
    let (set_file, file_kinds) = file_actions(c, Some(&prompt), action.as_ref());
    if opens
        && enabled
        && let Some(deliver) = set_file.as_ref()
    {
        crate::host::register_opener(&c.win().id, files, Rc::clone(deliver));
    }
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "drop",
        label,
        value: None,
        enabled,
        actions: Actions {
            set_file,
            file_kinds,
            ..Actions::default()
        },
    });
    let ir = ir_drop_area(DropAreaSpec { active: false });
    let hover = c.color("hover.overlay");
    let ctx = c.without_recording();
    let moved = c.without_recording();
    let element = as_box(&ir)
        .map(|b| {
            crate::surface::apply_visual(
                c,
                crate::surface::apply_layout(div(), &b.layout),
                &b.style,
            )
        })
        .unwrap_or_else(div)
        .id(c.element_id(id))
        .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(hover))
        // `over` follows a file held above the content.
        .when_some(over, |element, over| {
            element.on_drag_move::<ExternalPaths>(move |event, _, _| {
                let inside = event.bounds.contains(&event.event.position);
                if crate::value::truthy(&moved.read(over)) != inside {
                    moved.write(over, Value::Bool(inside));
                }
            })
        })
        .on_drop(move |paths: &ExternalPaths, _, _| {
            if let Some(over) = over {
                ctx.write(over, Value::Bool(false));
            }
            if !enabled {
                return;
            }
            if let Some(path) = paths.paths().first()
                && write_picked_paths(&ctx, field, std::slice::from_ref(path), false)
                && let Some(action) = &action
            {
                action(&ctx);
            }
        })
        .children(children);
    c.grow().apply(element).into_any_element()
}

/// Pure decision for whether a keystroke should dispatch to app shortcuts
/// given current overlay, modal, text-focus, and IME composition state.
fn should_dispatch_shortcut(
    keystroke: &gpui::Keystroke,
    formatted: &str,
    overlay_open: bool,
    modal_open: bool,
    text_focused: bool,
    text_composing: bool,
) -> bool {
    let plain =
        !keystroke.modifiers.platform && !keystroke.modifiers.control && !keystroke.modifiers.alt;
    let plain_escape = plain && !keystroke.modifiers.shift && keystroke.key == "escape";
    if plain_escape && overlay_open {
        return false;
    }
    if modal_open && !plain_escape {
        return false;
    }
    let standard_text_edit = matches!(
        formatted,
        "cmd-x" | "cmd-c" | "cmd-v" | "cmd-a" | "ctrl-x" | "ctrl-c" | "ctrl-v" | "ctrl-a"
    );
    !(text_focused && (plain || standard_text_edit) && (!plain_escape || text_composing))
}

/// Run the button shortcut a keystroke names, if one does.
pub(crate) fn keystroke_pressed(keystroke: &gpui::Keystroke, cx: &mut App) {
    if crate::behaviors::is_recording() || crate::bar::is_menu_open() {
        return;
    }
    let (formatted, bare) = format_keystroke(keystroke);
    if bare && crate::search::keystroke(&keystroke.key, cx) {
        return;
    }
    let text_focused = any_text_focused();
    let text_composing = text_focused && any_text_composing(cx);
    if !should_dispatch_shortcut(
        keystroke,
        &formatted,
        crate::overlay::any_open(),
        is_modal_open(),
        text_focused,
        text_composing,
    ) {
        return;
    }
    run_shortcut(&formatted, cx);
}

use gpui::prelude::FluentBuilder;

#[cfg(test)]
mod shortcut_tests {
    use super::*;

    fn press(key: &str, platform: bool, control: bool) -> gpui::Keystroke {
        gpui::Keystroke {
            modifiers: gpui::Modifiers {
                platform,
                control,
                ..gpui::Modifiers::default()
            },
            key: key.to_string(),
            key_char: None,
        }
    }

    #[test]
    fn quiet_keystrokes_match_latest_mounted_entry() {
        clear_shortcuts();
        let noop: crate::ctx::Press = Rc::new(|_| {});
        SHORTCUTS.with(|s| {
            let mut s = s.borrow_mut();
            s.push(ShortcutEntry {
                keys: keystroke("right"),
                press: Rc::clone(&noop),
                quiet: true,
                hold: None,
            });
            s.push(ShortcutEntry {
                keys: keystroke("cmd+left"),
                press: Rc::clone(&noop),
                quiet: true,
                hold: None,
            });
            s.push(ShortcutEntry {
                keys: keystroke("space"),
                press: Rc::clone(&noop),
                quiet: false,
                hold: None,
            });
        });
        assert!(is_quiet_keystroke(&press("right", false, false)));
        assert!(is_quiet_keystroke(&press("left", true, false)));
        assert!(!is_quiet_keystroke(&press("left", false, false)));
        assert!(!is_quiet_keystroke(&press("space", false, false)));
        assert!(!is_quiet_keystroke(&press("a", false, false)));
        // A later non-quiet shortcut on the same key overrides an earlier quiet one.
        SHORTCUTS.with(|s| {
            s.borrow_mut().push(ShortcutEntry {
                keys: keystroke("right"),
                press: Rc::clone(&noop),
                quiet: false,
                hold: None,
            })
        });
        assert!(!is_quiet_keystroke(&press("right", false, false)));
        clear_shortcuts();
    }

    #[test]
    fn escape_dispatch_in_text_input_respects_ime_and_overlays() {
        let esc = press("escape", false, false);
        let (esc_fmt, _) = format_keystroke(&esc);
        assert!(should_dispatch_shortcut(
            &esc, &esc_fmt, false, false, true, false
        ));
        assert!(
            !should_dispatch_shortcut(&esc, &esc_fmt, false, false, true, true),
            "IME composition must consume Escape first"
        );
        assert!(
            !should_dispatch_shortcut(&esc, &esc_fmt, true, false, true, false),
            "open popover/menu overlay must consume Escape before window shortcuts"
        );
        let shift_esc = gpui::Keystroke {
            modifiers: gpui::Modifiers {
                shift: true,
                ..gpui::Modifiers::default()
            },
            key: "escape".to_string(),
            key_char: None,
        };
        let (shift_esc_fmt, _) = format_keystroke(&shift_esc);
        assert!(!should_dispatch_shortcut(
            &shift_esc,
            &shift_esc_fmt,
            false,
            false,
            true,
            false
        ));
        let space = press("space", false, false);
        let (space_fmt, _) = format_keystroke(&space);
        assert!(!should_dispatch_shortcut(
            &space, &space_fmt, false, false, true, false
        ));
        let cmd_a = press("a", true, false);
        let (cmd_a_fmt, _) = format_keystroke(&cmd_a);
        assert!(!should_dispatch_shortcut(
            &cmd_a, &cmd_a_fmt, false, false, true, false
        ));
    }
}

#[cfg(all(test, feature = "test-support"))]
mod gpui_hover_tests {
    use super::*;
    use crate::ctx::Win;
    use crate::layout::{Align, Flex, GridProps, Grow, column, grid};
    use crate::look::{ControlStyle, Look};
    use crate::theme;
    use gpui::{
        AppContext, Context, InputEvent, Modifiers, MouseMoveEvent, Render, TestAppContext, Window,
        point, px,
    };
    use std::cell::Cell;

    const CARD_STYLE: ControlStyle = ControlStyle {
        corner: Some(12.0),
        hover: Some(Look {
            scale: Some((1.03, 1.03)),
            motion: Some((0.25, 0.9)),
            ..Look::NONE
        }),
        pressed: Some(Look {
            scale: Some((0.97, 0.97)),
            ..Look::NONE
        }),
        ..ControlStyle::NONE
    };

    struct CardGridView {
        win: Rc<Win>,
        card_size: Rc<Cell<(f32, f32)>>,
    }

    impl Render for CardGridView {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let viewport = window.viewport_size();
            self.win.width.set(f32::from(viewport.width));
            self.win.height.set(f32::from(viewport.height));
            crate::motion::begin(&self.win.id);
            let c = Ctx::root(
                theme::of(false, None),
                (None, None),
                Rc::clone(&self.win),
                "main",
                None,
            );
            let card_size = Rc::clone(&self.card_size);
            let card = column(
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
                vec![
                    button_with(
                        &c.grown(Grow {
                            flex: false,
                            width: true,
                            height: false,
                            keep: false,
                        }),
                        "open_list",
                        ButtonProps {
                            label: "Card".into(),
                            enabled: true,
                            style: Some(&CARD_STYLE),
                            ..ButtonProps::default()
                        },
                        None,
                        &move |_| {
                            let card_size = Rc::clone(&card_size);
                            vec![
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .w_full()
                                    .aspect_ratio(1.0)
                                    .child(
                                        gpui::canvas(
                                            move |bounds, _, _| {
                                                let w = f32::from(bounds.size.width);
                                                let h = f32::from(bounds.size.height);
                                                if w > 0.0 || h > 0.0 {
                                                    card_size.set((w, h));
                                                }
                                            },
                                            |_, _, _, _| {},
                                        )
                                        .absolute()
                                        .inset_0(),
                                    )
                                    .into_any_element(),
                            ]
                        },
                    ),
                    div().h(px(20.0)).child("Title").into_any_element(),
                ],
            );
            let out = div().size_full().child(grid(
                &c.grown(Grow {
                    flex: false,
                    width: true,
                    height: false,
                    keep: false,
                }),
                "picks",
                GridProps {
                    min_width: 160.0,
                    gap: 22.0,
                    cell_ratio: Some(1.0),
                    cell_extra: 58.0,
                    ..Default::default()
                },
                vec![card],
            ));
            let _ = crate::motion::end(&self.win.id);
            out
        }
    }

    #[gpui::test]
    fn card_button_hover_scale_keeps_square_footprint_without_flicker(cx: &mut TestAppContext) {
        let win = Win::new(0, 1, "hover-test".into(), Vec::new(), (800.0, 600.0), None);
        let card_size = Rc::new(Cell::new((0.0f32, 0.0f32)));
        let window = cx.add_window({
            let win = Rc::clone(&win);
            let card_size = Rc::clone(&card_size);
            move |_, _| CardGridView { win, card_size }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        // Frame 1 & 2 settle initial grid width.
        for _ in 0..2 {
            cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
        }
        let rest = card_size.get();
        assert!(
            rest.0 > 120.0 && (rest.0 - rest.1).abs() < 2.0,
            "rest card should be square and >120pt, got {rest:?}"
        );

        // Move pointer into the card center to trigger hover scale animation.
        handle
            .update(cx, |_, window, cx| {
                window.dispatch_event(
                    MouseMoveEvent {
                        position: point(px(rest.0 * 0.5), px(rest.1 * 0.5)),
                        pressed_button: None,
                        modifiers: Modifiers::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();

        // Advance through several animation frames while scaling: card must never
        // collapse to 0x0 and hover must stay latched without flickering.
        for step in 0..8 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            card_size.set((0.0, 0.0));
            handle
                .update(cx, |_, window, cx| {
                    window.draw(cx).clear(cx);
                    window.dispatch_event(
                        MouseMoveEvent {
                            position: point(px(rest.0 * 0.5), px(rest.1 * 0.5)),
                            pressed_button: None,
                            modifiers: Modifiers::default(),
                        }
                        .to_platform_input(),
                        cx,
                    );
                })
                .unwrap();
            let now = card_size.get();
            assert!(
                now.0 >= rest.0 * 0.99 && now.1 >= rest.1 * 0.99,
                "frame {step}: hovered card collapsed from {rest:?} to {now:?}"
            );
            let still_hovered = POINTER.with(|p| p.borrow().0.is_some());
            assert!(
                still_hovered,
                "frame {step}: hover lost during scale animation (flicker loop)"
            );
        }
    }

    const SCALABLE_ITEM_STYLE: ControlStyle = ControlStyle {
        hover: Some(Look {
            scale: Some((1.03, 1.03)),
            motion: Some((0.25, 0.7)),
            ..Look::NONE
        }),
        ..ControlStyle::NONE
    };

    struct ScalableItemView {
        win: Rc<Win>,
        rest_fg: gpui::Rgba,
        hover_fg: gpui::Rgba,
        observed_color: Rc<Cell<gpui::Hsla>>,
    }

    impl Render for ScalableItemView {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let viewport = window.viewport_size();
            self.win.width.set(f32::from(viewport.width));
            self.win.height.set(f32::from(viewport.height));
            crate::motion::begin(&self.win.id);
            let c = Ctx::root(
                theme::of(true, None),
                (None, None),
                Rc::clone(&self.win),
                "main",
                None,
            );
            let rest = Colors {
                background: gpui::rgba(0x00000000),
                foreground: self.rest_fg,
                border: None,
                shadow: None,
                opacity: 1.0,
            };
            let hover = Colors {
                background: gpui::rgba(0xffffff1a),
                foreground: self.hover_fg,
                border: None,
                shadow: None,
                opacity: 1.0,
            };
            let observed_color = Rc::clone(&self.observed_color);
            let item = painted_face(
                &c,
                "scalable_item",
                move || {
                    let observed_color = Rc::clone(&observed_color);
                    div().w(px(160.0)).h(px(36.0)).child(
                        gpui::canvas(
                            |_, _, _| {},
                            move |_, _, window, _| {
                                observed_color.set(window.text_style().color);
                            },
                        )
                        .size_full(),
                    )
                },
                States {
                    rest,
                    hover: Some(hover),
                    pressed: Some(hover),
                },
                Some(&SCALABLE_ITEM_STYLE),
            );
            let out = div().size_full().pt(px(40.0)).pl(px(40.0)).child(item);
            let _ = crate::motion::end(&self.win.id);
            out
        }
    }

    #[gpui::test]
    fn scalable_control_hover_leave_does_not_flicker_text_color(cx: &mut TestAppContext) {
        let win = Win::new(
            0,
            2,
            "scale-text-color-test".into(),
            Vec::new(),
            (400.0, 200.0),
            None,
        );
        let rest_fg = gpui::rgba(0x888888ff);
        let hover_fg = gpui::rgba(0xffffffff);
        let observed_color = Rc::new(Cell::new(gpui::Hsla::default()));
        let window = cx.add_window({
            let win = Rc::clone(&win);
            let observed_color = Rc::clone(&observed_color);
            move |_, _| ScalableItemView {
                win,
                rest_fg,
                hover_fg,
                observed_color,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        let rest_hsla: gpui::Hsla = rest_fg.into();
        let hover_hsla: gpui::Hsla = hover_fg.into();

        // Initial rest frame (default test pointer at (0, 0) is outside the padded item).
        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        assert_eq!(observed_color.get(), rest_hsla);

        // Enter the control to trigger hover color and scale spring.
        handle
            .update(cx, |_, window, cx| {
                window.dispatch_event(
                    MouseMoveEvent {
                        position: point(px(80.0), px(58.0)),
                        pressed_button: None,
                        modifiers: Modifiers::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();
        for _ in 0..3 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
            assert_eq!(observed_color.get(), hover_hsla);
        }

        // Quickly leave the control and step through the underdamped settle frames
        // (crossing the 0.0005 scale threshold back to rest): text color must stay
        // at rest on every single frame without flickering back to hover.
        handle
            .update(cx, |_, window, cx| {
                window.dispatch_event(
                    MouseMoveEvent {
                        position: point(px(300.0), px(150.0)),
                        pressed_button: None,
                        modifiers: Modifiers::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();
        for frame in 0..40 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
            assert_eq!(
                observed_color.get(),
                rest_hsla,
                "frame {frame}: text color flickered to hover after pointer left"
            );
        }
    }

    #[gpui::test]
    fn gpui_hover_state_clears_when_hover_style_removed_and_restored(cx: &mut TestAppContext) {
        struct ToggleHoverStyleView {
            enable_hover: bool,
            prepaint_color: Rc<Cell<gpui::Hsla>>,
        }

        impl Render for ToggleHoverStyleView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let prepaint_color = Rc::clone(&self.prepaint_color);
                let target = div()
                    .id("toggle-hover-target")
                    .w(px(100.0))
                    .h(px(40.0))
                    .text_color(gpui::blue())
                    .child(
                        gpui::canvas(
                            move |_, window, _| {
                                prepaint_color.set(window.text_style().color);
                            },
                            |_, _, _, _| {},
                        )
                        .size_full(),
                    );
                let target = if self.enable_hover {
                    target.hover(|style| style.text_color(gpui::red()))
                } else {
                    target
                };
                div().size_full().pt(px(40.0)).pl(px(40.0)).child(target)
            }
        }

        let prepaint_color = Rc::new(Cell::new(gpui::Hsla::default()));
        let window = cx.add_window({
            let prepaint_color = Rc::clone(&prepaint_color);
            move |_, _| ToggleHoverStyleView {
                enable_hover: true,
                prepaint_color,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);

        // Hover the element so `hover_state.element` becomes true.
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(60.0), px(60.0)),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert_eq!(prepaint_color.get(), gpui::red());

        // Drop `.hover(...)` on the same ElementId and move the pointer away.
        window
            .update(cx, |view, _, cx| {
                view.enable_hover = false;
                cx.notify();
            })
            .unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(260.0), px(200.0)),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert_eq!(prepaint_color.get(), gpui::blue());

        // Re-attach `.hover(...)` while pointer is still outside: prepaint must
        // not observe a stale `hover_state.element == true`.
        window
            .update(cx, |view, _, cx| {
                view.enable_hover = true;
                cx.notify();
            })
            .unwrap();
        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        assert_eq!(prepaint_color.get(), gpui::blue());
    }

    #[gpui::test]
    fn gpui_hover_style_clears_cached_state_on_mouse_exit(cx: &mut TestAppContext) {
        struct HoverExitView {
            prepaint_color: Rc<Cell<gpui::Hsla>>,
        }

        impl Render for HoverExitView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let prepaint_color = Rc::clone(&self.prepaint_color);
                div().size_full().pt(px(40.0)).pl(px(40.0)).child(
                    div()
                        .id("hover-exit-target")
                        .w(px(100.0))
                        .h(px(40.0))
                        .text_color(gpui::blue())
                        .hover(|style| style.text_color(gpui::red()))
                        .child(
                            gpui::canvas(
                                move |_, window, _| {
                                    prepaint_color.set(window.text_style().color);
                                },
                                |_, _, _, _| {},
                            )
                            .size_full(),
                        ),
                )
            }
        }

        let prepaint_color = Rc::new(Cell::new(gpui::Hsla::default()));
        let window = cx.add_window({
            let prepaint_color = Rc::clone(&prepaint_color);
            move |_, _| HoverExitView { prepaint_color }
        });
        let handle = gpui::AnyWindowHandle::from(window);

        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(60.0), px(60.0)),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert_eq!(prepaint_color.get(), gpui::red());

        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                gpui::MouseExitEvent {
                    position: point(px(60.0), px(60.0)),
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        prepaint_color.set(gpui::Hsla::default());
        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        // `MouseExitEvent` cleared `hover_state.element` and notified the view so
        // the next prepaint runs with the rest text color.
        assert_eq!(prepaint_color.get(), gpui::blue());

        // Moving the pointer back into the window restores hover immediately.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(60.0), px(60.0)),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        assert_eq!(prepaint_color.get(), gpui::red());
    }

    #[gpui::test]
    fn gpui_hover_state_reconciles_when_element_moves_away_from_stationary_pointer(
        cx: &mut TestAppContext,
    ) {
        struct MovingTargetView {
            left: f32,
            prepaint_color: Rc<Cell<gpui::Hsla>>,
        }

        impl Render for MovingTargetView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let prepaint_color = Rc::clone(&self.prepaint_color);
                div().size_full().pt(px(40.0)).pl(px(self.left)).child(
                    div()
                        .id("moving-hover-target")
                        .w(px(100.0))
                        .h(px(40.0))
                        .text_color(gpui::blue())
                        .hover(|style| style.text_color(gpui::red()))
                        .child(
                            gpui::canvas(
                                move |_, window, _| {
                                    prepaint_color.set(window.text_style().color);
                                },
                                |_, _, _, _| {},
                            )
                            .size_full(),
                        ),
                )
            }
        }

        let prepaint_color = Rc::new(Cell::new(gpui::Hsla::default()));
        let window = cx.add_window({
            let prepaint_color = Rc::clone(&prepaint_color);
            move |_, _| MovingTargetView {
                left: 40.0,
                prepaint_color,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);

        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(
                MouseMoveEvent {
                    position: point(px(60.0), px(60.0)),
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert_eq!(prepaint_color.get(), gpui::red());

        // Move the element away while the pointer does not move at all.
        // Paint reconciles stale `hover_state.element` against `hitbox.is_hovered(window)`
        // and schedules a refresh so the next draw converges to the rest text color.
        window
            .update(cx, |view, _, cx| {
                view.left = 220.0;
                cx.notify();
            })
            .unwrap();
        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        assert_eq!(prepaint_color.get(), gpui::blue());
    }

    #[gpui::test]
    fn window_drag_area_allows_interactive_controls_and_drags_blank_space(cx: &mut TestAppContext) {
        use gpui::{MouseButton, MouseDownEvent, MouseUpEvent};

        static SCALED_STYLE: ControlStyle = ControlStyle {
            hover: Some(Look {
                scale: Some((1.04, 1.04)),
                ..Look::NONE
            }),
            pressed: Some(Look {
                scale: Some((0.96, 0.96)),
                ..Look::NONE
            }),
            ..ControlStyle::NONE
        };

        struct DragAreaHarness {
            ctx: Ctx,
            drag_count: Rc<Cell<usize>>,
            btn_clicks: Rc<Cell<usize>>,
            scaled_clicks: Rc<Cell<usize>>,
            switch_toggles: Rc<Cell<usize>>,
        }

        impl Render for DragAreaHarness {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let drag_count = Rc::clone(&self.drag_count);
                let btn_clicks = Rc::clone(&self.btn_clicks);
                let scaled_clicks = Rc::clone(&self.scaled_clicks);
                let switch_toggles = Rc::clone(&self.switch_toggles);

                let btn = pressable(
                    &self.ctx,
                    "drag-btn",
                    || div().w(px(80.0)).h(px(32.0)).child("Click"),
                    "button.standard",
                    true,
                    None,
                    true,
                    Rc::new(move |_| btn_clicks.set(btn_clicks.get() + 1)),
                );
                let scaled_btn = pressable(
                    &self.ctx,
                    "drag-scaled-btn",
                    || div().w(px(80.0)).h(px(32.0)).child("Scaled"),
                    "button.standard",
                    true,
                    Some(&SCALED_STYLE),
                    true,
                    Rc::new(move |_| scaled_clicks.set(scaled_clicks.get() + 1)),
                );
                let toggle = switch(
                    &self.ctx,
                    "drag-switch",
                    "Pin".into(),
                    Model::Controlled(
                        Value::Bool(false),
                        Rc::new(move |_, _| switch_toggles.set(switch_toggles.get() + 1)),
                    ),
                    SwitchProps {
                        label_hidden: true,
                        ..SwitchProps::default()
                    },
                );

                // Outer drag container simulates `WindowDragArea`'s primary
                // mouse-down handler (macOS / Linux) while we also inspect
                // `DispatchEventResult::propagate` (Windows `WM_NCLBUTTONDOWN`).
                div()
                    .size_full()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(12.0))
                    .p(px(16.0))
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        drag_count.set(drag_count.get() + 1);
                    })
                    .child(btn)
                    .child(scaled_btn)
                    .child(toggle)
                    .child(div().w(px(80.0)).h(px(32.0)).child("Title"))
            }
        }

        let win = crate::ctx::Win::new(
            0,
            1,
            Rc::from("drag-test"),
            Vec::new(),
            (480.0, 120.0),
            None,
        );
        let ctx = Ctx::root(
            crate::theme::of(false, None),
            (None, None),
            win,
            "drag-test",
            None,
        );
        let drag_count = Rc::new(Cell::new(0));
        let btn_clicks = Rc::new(Cell::new(0));
        let scaled_clicks = Rc::new(Cell::new(0));
        let switch_toggles = Rc::new(Cell::new(0));

        let window = cx.add_window({
            let drag_count = Rc::clone(&drag_count);
            let btn_clicks = Rc::clone(&btn_clicks);
            let scaled_clicks = Rc::clone(&scaled_clicks);
            let switch_toggles = Rc::clone(&switch_toggles);
            move |_, _| DragAreaHarness {
                ctx,
                drag_count,
                btn_clicks,
                scaled_clicks,
                switch_toggles,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);

        let click_at = |cx: &mut TestAppContext, x: f32, y: f32| -> bool {
            let mut down_propagated = true;
            cx.update_window(handle, |_, window, cx| {
                window.draw(cx).clear(cx);
                let pos = point(px(x), px(y));
                window.dispatch_event(
                    MouseMoveEvent {
                        position: pos,
                        pressed_button: None,
                        modifiers: Modifiers::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
                let down = window.dispatch_event(
                    MouseDownEvent {
                        button: MouseButton::Left,
                        position: pos,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                        first_mouse: false,
                    }
                    .to_platform_input(),
                    cx,
                );
                down_propagated = down.propagate;
                window.dispatch_event(
                    MouseUpEvent {
                        button: MouseButton::Left,
                        position: pos,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();
            down_propagated
        };

        // 1. Standard button at x in [16..96], y in [16..48]: click fires, drag does NOT.
        assert!(
            !click_at(cx, 48.0, 32.0),
            "mouse_down on Button must stop propagation so Windows HTCAPTION & macOS/Linux drag do not fire"
        );
        assert_eq!(btn_clicks.get(), 1);
        assert_eq!(drag_count.get(), 0);

        // 2. Scaled button at x in [108..188], y in [16..48]: click fires, drag does NOT.
        assert!(
            !click_at(cx, 140.0, 32.0),
            "mouse_down on scaled Button must stop propagation"
        );
        assert_eq!(scaled_clicks.get(), 1);
        assert_eq!(drag_count.get(), 0);

        // 3. Switch at x ~ 200..244, y in [16..44]: toggle fires, drag does NOT.
        assert!(
            !click_at(cx, 216.0, 30.0),
            "mouse_down on Switch must stop propagation"
        );
        assert_eq!(switch_toggles.get(), 1);
        assert_eq!(drag_count.get(), 0);

        // 4. Non-interactive Title text / blank drag space at x ~ 280, y ~ 32: drag DOES fire.
        assert!(
            click_at(cx, 280.0, 32.0),
            "mouse_down on non-interactive Title/blank space must propagate to trigger window drag"
        );
        assert_eq!(drag_count.get(), 1);
    }
}
