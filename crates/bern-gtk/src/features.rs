//! The controls media applications need: buttons showing content,
//! toggle, split and popover buttons, notices, the inspector panel, drop
//! areas, pinch and swipe, rails, scroll views that come to rest on an
//! item, pictures from engine state, file panels and keyboard shortcuts.

use crate::controls::{self, Actions};
use crate::ctx::Field;
use crate::layout::{Clip, Placement, Rail as RailBox};
use crate::motion::{self, Curve, MotionBox, Num, Spring, bind_number};
use crate::parent::keeps_width;
use crate::protocol::Value;
use crate::reactive::{Scope, effect, on_cleanup, untrack};
use crate::style::StyleDef;
use crate::widgets::{Bound, bound_action, bound_enabled, bound_text, place};
use crate::{Act, Build, Ctx, Get, Parent, Str, icons};
use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

// MARK: - Files

/// Takes a file by its URL, as a drop or the open panel gives it.
pub(crate) type Give = Rc<dyn Fn(String)>;

/// A `MediaSource` value for a URL.
pub(crate) fn media_source(url: String) -> Value {
    Value::Record(vec![Value::Text(url)])
}

fn extension_of(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let name = path.rsplit('/').next().unwrap_or_default();
    match name.rsplit_once('.') {
        Some((_, extension)) if !extension.is_empty() => extension.to_lowercase(),
        _ => String::new(),
    }
}

/// Whether a file at `url` is one of `kinds`, by its extension; a `file:`
/// URL of a folder is one only where `kinds` has `folder`.
pub(crate) fn accepts(url: &str, kinds: &str) -> bool {
    let mut words = kinds
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|word| !word.is_empty());
    if words.clone().any(|word| word == "any") {
        return true;
    }
    if url.starts_with("file:")
        && gio::File::for_uri(url)
            .query_file_type(gio::FileQueryInfoFlags::NONE, gio::Cancellable::NONE)
            == gio::FileType::Directory
    {
        return words.any(|word| word == "folder");
    }
    let extension = extension_of(url);
    let table = crate::host::host().def.file_kinds;
    words.any(|word| match word {
        "any" => true,
        "folder" => false,
        word if word.starts_with('.') => extension == word[1..],
        kind => table
            .iter()
            .find(|(name, _)| *name == kind)
            .is_some_and(|(_, extensions)| extensions.contains(&extension.as_str())),
    })
}

/// Filters of the open panel for `kinds`: one for all of them.
fn filters(kinds: &str) -> Option<gio::ListStore> {
    let table = crate::host::host().def.file_kinds;
    let filter = gtk::FileFilter::new();
    let mut any = false;
    for word in kinds
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|word| !word.is_empty())
    {
        match word {
            "any" | "folder" => return None,
            word if word.starts_with('.') => {
                filter.add_suffix(&word[1..]);
                any = true;
            }
            // A kind is its extensions, as a drop judges it. No MIME
            // pattern: KDE's open panel, through the portal, matches MIME
            // types exactly, so `video/*` matched no file and hid every
            // video, the extensions beside it too.
            kind => {
                if let Some((_, extensions)) = table.iter().find(|(name, _)| *name == kind) {
                    for extension in *extensions {
                        filter.add_suffix(extension);
                        any = true;
                    }
                }
            }
        }
    }
    if !any {
        return None;
    }
    filter.set_name(Some(kinds));
    let store = gio::ListStore::new::<gtk::FileFilter>();
    store.append(&filter);
    Some(store)
}

/// The declared schema type of a session field.
pub(crate) fn field_type(field: Field) -> Option<crate::protocol::Type> {
    crate::host::host()
        .def
        .sessions
        .get(field.session)?
        .fields
        .get(field.field)
        .map(|(_, ty, _)| ty.clone())
}

/// Write a picked or dropped file URL into `field` matching its schema type
/// (`MediaSource`, `Option<MediaSource>`, `Vec<MediaSource>`, or `String`).
pub(crate) fn write_file(ctx: &Ctx, field: Field, url: String) {
    let value = match field_type(field) {
        Some(crate::protocol::Type::Text) => Value::Text(url),
        Some(crate::protocol::Type::Optional { .. }) => Value::some(media_source(url)),
        Some(crate::protocol::Type::List { .. }) => Value::List(vec![media_source(url)]),
        _ => media_source(url),
    };
    ctx.write(field, value);
}

/// Write multiple picked file URLs into a `Vec<MediaSource>` (or fallback to first).
pub(crate) fn write_files(ctx: &Ctx, field: Field, urls: Vec<String>) {
    if matches!(field_type(field), Some(crate::protocol::Type::List { .. })) {
        ctx.write(
            field,
            Value::List(urls.into_iter().map(media_source).collect()),
        );
    } else if let Some(first) = urls.into_iter().next() {
        write_file(ctx, field, first);
    }
}

/// Write a save destination (`gio::File`) into `field` (`String` path or `MediaSource`).
pub(crate) fn write_save_target(ctx: &Ctx, field: Field, uri: String, path: Option<String>) {
    if matches!(field_type(field), Some(crate::protocol::Type::Text)) {
        ctx.write(field, Value::Text(path.unwrap_or(uri)));
    } else {
        write_file(ctx, field, uri);
    }
}

/// The system's open panel for `kinds`; `give` runs with the chosen file's
/// URL, nothing on cancel.
pub(crate) fn pick(ctx: &Ctx, kinds: &'static str, give: Rc<dyn Fn(String)>) {
    let dialog = gtk::FileDialog::new();
    dialog.set_modal(true);
    if let Some(filters) = filters(kinds) {
        dialog.set_filters(Some(&filters));
    }
    let window = ctx.win().window.clone();
    let chosen = move |result: Result<gio::File, glib::Error>| {
        if let Ok(file) = result {
            give(file.uri().to_string());
        }
    };
    if kinds.split_whitespace().any(|word| word == "folder") {
        dialog.select_folder(Some(&window), None::<&gio::Cancellable>, chosen);
    } else {
        dialog.open(Some(&window), None::<&gio::Cancellable>, chosen);
    }
}

/// Multi-file open panel for `kinds`.
pub(crate) fn pick_many(ctx: &Ctx, kinds: &'static str, give: Rc<dyn Fn(Vec<String>)>) {
    let dialog = gtk::FileDialog::new();
    dialog.set_modal(true);
    if let Some(filters) = filters(kinds) {
        dialog.set_filters(Some(&filters));
    }
    let window = ctx.win().window.clone();
    let chosen = move |result: Result<gio::ListModel, glib::Error>| {
        if let Ok(model) = result {
            let mut urls = Vec::new();
            for i in 0..model.n_items() {
                if let Some(file) = model
                    .item(i)
                    .and_then(|obj| obj.downcast::<gio::File>().ok())
                {
                    urls.push(file.uri().to_string());
                }
            }
            if !urls.is_empty() {
                give(urls);
            }
        }
    };
    if kinds.split_whitespace().any(|word| word == "folder") {
        dialog.select_multiple_folders(Some(&window), None::<&gio::Cancellable>, chosen);
    } else {
        dialog.open_multiple(Some(&window), None::<&gio::Cancellable>, chosen);
    }
}

/// Native save file dialog with optional suggested filename.
pub(crate) fn save_file(
    ctx: &Ctx,
    kinds: &'static str,
    suggested: Option<String>,
    give: Rc<dyn Fn(String, Option<String>)>,
) {
    let dialog = gtk::FileDialog::new();
    dialog.set_modal(true);
    if let Some(name) = suggested
        && !name.is_empty()
    {
        dialog.set_initial_name(Some(&name));
    }
    if let Some(filters) = filters(kinds) {
        dialog.set_filters(Some(&filters));
    }
    let window = ctx.win().window.clone();
    dialog.save(
        Some(&window),
        None::<&gio::Cancellable>,
        move |result: Result<gio::File, glib::Error>| {
            if let Ok(file) = result {
                let uri = file.uri().to_string();
                let path = file.path().map(|p| p.to_string_lossy().into_owned());
                give(uri, path);
            }
        },
    );
}

/// `pick:` or `save:` of a button or menu item: the field the file goes into,
/// the kinds it takes, whether it is a save dialog, and optional suggested name.
#[derive(Clone)]
pub struct Pick {
    pub field: Field,
    pub kinds: &'static str,
    pub save: bool,
    pub suggested_name: Option<Str>,
}

/// For a control with `pick` or `save`: what pressing it does (ask for file(s)
/// or save destination, then act) and what `ui.set_file` does (take the file, then act).
pub(crate) fn picking(
    ctx: &Ctx,
    pick: Option<Pick>,
    action: Option<Rc<dyn Fn()>>,
) -> (Option<crate::Thunk>, Option<Give>) {
    let Some(pick) = pick else {
        return (action, None);
    };
    let field = pick.field;
    let kinds = pick.kinds;
    let give: Rc<dyn Fn(String)> = {
        let at = ctx.clone();
        let act = action.clone();
        Rc::new(move |url| {
            write_file(&at, field, url);
            if let Some(action) = &act {
                action();
            }
        })
    };
    let press: Rc<dyn Fn()> = if pick.save {
        let at = ctx.clone();
        let act = action.clone();
        let suggested = pick.suggested_name.as_ref().map(|s| bound_text(ctx, s));
        Rc::new(move || {
            let at_cb = at.clone();
            let act_cb = act.clone();
            let name = suggested.as_ref().map(|s| s());
            save_file(
                &at,
                kinds,
                name,
                Rc::new(move |uri, path| {
                    write_save_target(&at_cb, field, uri, path);
                    if let Some(action) = &act_cb {
                        action();
                    }
                }),
            );
        })
    } else if matches!(field_type(field), Some(crate::protocol::Type::List { .. })) {
        let at = ctx.clone();
        let act = action.clone();
        Rc::new(move || {
            let at_cb = at.clone();
            let act_cb = act.clone();
            pick_many(
                &at,
                kinds,
                Rc::new(move |urls| {
                    write_files(&at_cb, field, urls);
                    if let Some(action) = &act_cb {
                        action();
                    }
                }),
            );
        })
    } else {
        let at = ctx.clone();
        let give = Rc::clone(&give);
        Rc::new(move || pick_file(&at, kinds, Rc::clone(&give)))
    };
    (Some(press), Some(give))
}

/// For a control with `paste`: pressing it reads the clipboard's text into
/// the draft, then acts; an empty clipboard leaves both alone.
pub(crate) fn pasting(
    ctx: &Ctx,
    paste: Option<Field>,
    run: Option<crate::Thunk>,
) -> Option<crate::Thunk> {
    let Some(field) = paste else {
        return run;
    };
    let at = ctx.clone();
    Some(Rc::new(move || {
        let Some(display) = gtk::gdk::Display::default() else {
            return;
        };
        let at = at.clone();
        let run = run.clone();
        display
            .clipboard()
            .read_text_async(None::<&gio::Cancellable>, move |result| {
                if let Ok(Some(text)) = result
                    && !text.is_empty()
                {
                    at.write(field, Value::Text(text.to_string()));
                    if let Some(run) = &run {
                        run();
                    }
                }
            });
    }))
}

fn pick_file(ctx: &Ctx, kinds: &'static str, give: Rc<dyn Fn(String)>) {
    pick(ctx, kinds, give);
}

// MARK: - Shortcuts

fn shown_active(ctx: &Ctx, extra: Option<Rc<dyn Fn() -> bool>>) -> Option<Rc<dyn Fn() -> bool>> {
    if ctx.shown_cells().is_empty() {
        return extra;
    }
    let at = ctx.clone();
    Some(match extra {
        Some(extra) => Rc::new(move || at.shown_peek() && extra()),
        None => Rc::new(move || at.shown_peek()),
    })
}

/// Run `run` on `keys` (such as `cmd+o`, where `cmd` is Control) while the
/// current scope lasts.
pub fn shortcut(ctx: &Ctx, keys: &'static str, run: Act) {
    let at = ctx.clone();
    let active = shown_active(ctx, None);
    ctx.win()
        .add_shortcut(keys, Rc::new(move || run(&at)), active, false);
}

/// Run `run` on the keys the text `keys` names at each key press, while
/// the current scope lasts: a shortcut that follows state.
pub fn bound_shortcut(ctx: &Ctx, keys: Str, run: Act) {
    let at = ctx.clone();
    let text = bound_text(ctx, &keys);
    let active = shown_active(ctx, None);
    ctx.win()
        .add_bound_shortcut(text, Rc::new(move || run(&at)), active, false);
}

/// Props of `Shortcut`.
pub struct KeyShortcutProps {
    pub keys: &'static str,
    /// The text the keys follow instead of `keys`, read at each press.
    pub bound: Option<Str>,
    pub enabled: Option<Get>,
    /// The keys do not wake `window.idle` or restart its countdown.
    pub quiet: bool,
    /// Draft boolean held true while the key is held past `hold_after`.
    pub hold: Option<crate::ctx::Field>,
    /// Seconds the key must stay down before `hold` turns true.
    pub hold_after: Option<f64>,
}

/// `Shortcut`: `keys` runs the action while it is mounted and enabled,
/// without a control on screen.
#[allow(non_snake_case)]
pub fn KeyShortcut(_p: &Parent, ctx: &Ctx, props: KeyShortcutProps, action: Option<Act>) {
    if action.is_none() && props.hold.is_none() {
        return;
    }
    // A disabled or hidden-page shortcut leaves its keys to the one mounted before it.
    let enabled = props.enabled.map(|enabled| {
        let at = ctx.clone();
        Rc::new(move || crate::value::truthy(&untrack(|| enabled(&at)))) as Rc<dyn Fn() -> bool>
    });
    let active = shown_active(ctx, enabled);
    let at = ctx.clone();
    let run: Rc<dyn Fn()> = match action {
        Some(action) => Rc::new(move || action(&at)),
        None => Rc::new(|| {}),
    };
    let hold = props
        .hold
        .map(|field| (field, props.hold_after.unwrap_or(0.3).max(0.01)));
    match &props.bound {
        Some(keys) => {
            ctx.win()
                .add_bound_shortcut_hold(bound_text(ctx, keys), run, active, props.quiet, hold)
        }
        None => ctx
            .win()
            .add_shortcut_hold(props.keys, run, active, props.quiet, hold),
    }
}

/// Props of `ShortcutInput`.
#[derive(Default)]
pub struct ShortcutInputProps {
    pub id: &'static str,
    pub label: Option<Str>,
    pub model: Option<crate::widgets::Model>,
    pub prompt: Option<Str>,
    pub empty: Option<Str>,
    pub enabled: Option<Get>,
    /// The label names the button for assistive technology only.
    pub label_hidden: bool,
}

/// `ShortcutInput`: a button showing the shortcut as Linux writes it;
/// pressed, it takes the next key with its modifiers. Escape leaves the
/// shortcut as it was, Delete alone clears it, and pressing the button
/// again stops waiting. While it waits, keys reach no other shortcut.
#[allow(non_snake_case)]
pub fn ShortcutInput(p: &Parent, ctx: &Ctx, props: ShortcutInputProps) {
    let Some(model) = props.model else { return };
    let bound = Bound::model(ctx, model);
    let label = props.label.as_ref().map(|label| bound_text(ctx, label));
    let prompt = props.prompt.as_ref().map(|prompt| bound_text(ctx, prompt));
    let empty = props.empty.as_ref().map(|empty| bound_text(ctx, empty));
    let enabled = bound_enabled(ctx, &props.enabled);
    let recording = crate::reactive::Cell::new(false);
    let button = gtk::Button::new();
    let shown = button.clone();
    let (waiting, current) = (recording.clone(), bound.clone());
    effect(move || {
        let text = if waiting.get() {
            prompt
                .as_ref()
                .map(|prompt| prompt())
                .unwrap_or_else(|| crate::text::tr("bern.shortcut.prompt"))
        } else {
            let keys = crate::value::as_text(&current.get());
            let text = crate::windows::shortcut_text(&keys);
            if text.is_empty() {
                empty
                    .as_ref()
                    .map(|empty| empty())
                    .unwrap_or_else(|| crate::text::tr("bern.shortcut.none"))
            } else {
                text
            }
        };
        shown.set_label(&text);
    });
    if let Some(enabled) = enabled.clone() {
        let sensitive = button.clone();
        let stop = recording.clone();
        effect(move || {
            let on = enabled();
            sensitive.set_sensitive(on);
            if !on {
                stop.set(false);
            }
        });
    }
    // The window gives the recorder the next key; stopping takes it back.
    // Reference-count active recorders per thread so newly mounted or sibling
    // `ShortcutInput` widgets never clear another active recorder or
    // prematurely resume system-wide global shortcuts.
    fn sync_global_recorder(active_flag: &std::cell::Cell<bool>, next: bool) {
        thread_local! {
            static ACTIVE_SHORTCUT_RECORDERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }
        if active_flag.get() == next {
            return;
        }
        active_flag.set(next);
        ACTIVE_SHORTCUT_RECORDERS.with(|count| {
            if next {
                let n = count.get() + 1;
                count.set(n);
                if n == 1 {
                    bern_ffi::bern_global_shortcut_set_suspended(1);
                }
            } else {
                let current = count.get();
                if current > 0 {
                    let n = current - 1;
                    count.set(n);
                    if n == 0 {
                        bern_ffi::bern_global_shortcut_set_suspended(0);
                    }
                }
            }
        });
    }
    let recorder_active = Rc::new(std::cell::Cell::new(false));
    let win = Rc::downgrade(ctx.win());
    let (watched, taking, active_eff) = (recording.clone(), bound.clone(), recorder_active.clone());
    effect(move || {
        let Some(win) = win.upgrade() else {
            sync_global_recorder(&active_eff, false);
            return;
        };
        if watched.get() {
            sync_global_recorder(&active_eff, true);
            let (stop, keep) = (watched.clone(), taking.clone());
            *win.recorder.borrow_mut() = Some(Rc::new(move |keys: Option<String>| {
                stop.set(false);
                if let Some(keys) = keys {
                    keep.set(Value::Text(keys));
                }
            }));
        } else if active_eff.get() {
            win.recorder.borrow_mut().take();
            sync_global_recorder(&active_eff, false);
        }
    });
    let gone = Rc::downgrade(ctx.win());
    let active_cleanup = recorder_active;
    on_cleanup(move || {
        if active_cleanup.get() {
            if let Some(win) = gone.upgrade() {
                win.recorder.borrow_mut().take();
            }
            sync_global_recorder(&active_cleanup, false);
        }
    });
    let focus_ctrl = gtk::EventControllerFocus::new();
    let blur_stop = recording.clone();
    focus_ctrl.connect_leave(move |_| {
        if blur_stop.peek() {
            blur_stop.set(false);
        }
    });
    button.add_controller(focus_ctrl);
    let toggle = recording.clone();
    button.connect_clicked(move |_| toggle.set(!toggle.peek()));
    if props.label_hidden
        && let Some(label) = label.clone()
    {
        let named = button.clone();
        effect(move || named.update_property(&[gtk::accessible::Property::Label(&label())]));
    }
    let shown_label = label.clone().filter(|_| !props.label_hidden);
    p.add(&crate::widgets::beside(shown_label, &button));
    let (edit, value) = (bound.clone(), bound);
    controls::register(
        ctx,
        props.id,
        "shortcut_input",
        label,
        enabled,
        Actions {
            edit: Some(Rc::new(move |text: String| {
                if let Ok(keys) = crate::protocol::shortcut::parse_shortcut(&text) {
                    edit.set(Value::Text(keys));
                } else if text.trim().is_empty() {
                    edit.set(Value::Text(String::new()));
                }
            })),
            value: Some(Rc::new(move || Some(crate::value::as_text(&value.peek())))),
            ..Actions::default()
        },
    );
}

/// Take the keyboard focus to `widget`, while it lives.
pub(crate) fn focus_of(widget: &gtk::Widget) -> Rc<dyn Fn()> {
    let weak = widget.downgrade();
    Rc::new(move || {
        if let Some(widget) = weak.upgrade() {
            widget.grab_focus();
        }
    })
}

/// `default_focus`: the keyboard focus starts on the control `id` once its
/// window shows it, unless a control there has it already.
pub fn default_focus(ctx: &Ctx, id: &'static str) {
    let at = ctx.clone();
    glib::idle_add_local_once(move || {
        let Some(entry) = controls::find(&at, id) else {
            return;
        };
        let focused = entry
            .win
            .upgrade()
            .and_then(|win| gtk::prelude::GtkWindowExt::focus(&win.window))
            .is_some_and(|widget| widget.is_focusable() && !widget.is::<gtk::Window>());
        if !focused && let Some(focus) = entry.actions.focus {
            focus();
        }
    });
}

/// `auto_focus`: focuses an input control `id` once when it mounts, even if
/// another control in its window already holds focus.
pub fn auto_focus(ctx: &Ctx, id: &'static str) {
    let at = ctx.clone();
    glib::idle_add_local_once(move || {
        if let Some(focus) = controls::find(&at, id).and_then(|entry| entry.actions.focus) {
            focus();
        }
    });
}

/// Give the keyboard focus to the control `id`, as `ui.focus` does.
pub fn focus_target(ctx: &Ctx, id: &str) {
    if let Some(focus) = controls::find(ctx, id).and_then(|entry| entry.actions.focus) {
        focus();
    }
}

/// Run the control `id`'s `activate`, as `ui.activate` does.
pub fn activate_target(ctx: &Ctx, id: &str) {
    if let Some(activate) = controls::find(ctx, id).and_then(|entry| entry.actions.activate) {
        activate();
    }
}

// MARK: - Buttons with content

pub struct ContentButtonProps {
    pub id: &'static str,
    pub label: Option<Str>,
    pub enabled: Option<Get>,
    pub style: Option<&'static StyleDef>,
    pub pick: Option<Pick>,
    /// `paste:`: the clipboard's text goes into this draft first.
    pub paste: Option<Field>,
    pub shape: crate::widgets::Shape,
    /// `ContextMenu`: what a secondary click or a long touch opens.
    pub menu: Vec<Option<crate::widgets::MenuItem>>,
    pub double_tap: Option<Act>,
    pub cursor: Option<&'static str>,
    pub window_drag: Option<Get>,
    pub repeat: Option<Get>,
    pub repeat_delay: Option<f64>,
    pub repeat_interval: Option<f64>,
}

/// A button showing its content instead of a label: no frame of its own,
/// the content as it is; a style's corner clips it and its shadow follows
/// the clipped shape. Without a style the content dims while pressed.
#[allow(non_snake_case)]
pub fn ContentButton(
    p: &Parent,
    ctx: &Ctx,
    props: ContentButtonProps,
    action: Option<Act>,
    content: Build,
) {
    let button = gtk::Button::new();
    // A capsule is the platform's button around the content, as it is
    // around a label; otherwise the content is all there is.
    let framed = props.shape.capsule;
    if !framed {
        button.add_css_class("bern-content-button");
        button.set_overflow(gtk::Overflow::Hidden);
    }
    let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
    // In the platform's button the content stands in the middle, as its
    // label does; a capsule of a declared height was taller than the
    // content, which kept to its top.
    if framed {
        holder.set_halign(gtk::Align::Center);
        holder.set_valign(gtk::Align::Center);
    }
    content(&Parent::of_box(&holder), ctx);
    button.set_child(Some(&holder));
    let label = props.label.as_ref().map(|label| bound_text(ctx, label));
    if let Some(label) = label.clone() {
        let named = button.clone();
        effect(move || named.update_property(&[gtk::accessible::Property::Label(&label())]));
    }
    let enabled = bound_enabled(ctx, &props.enabled);
    if let Some(enabled) = enabled.clone() {
        let shown = button.clone();
        let cursor = props.cursor;
        effect(move || {
            let sensitive = enabled();
            shown.set_sensitive(sensitive);
            match cursor {
                Some("pointer") => shown.set_cursor_from_name(sensitive.then_some("pointer")),
                Some("default") => shown.set_cursor_from_name(Some("default")),
                _ => {}
            }
        });
    } else if matches!(props.cursor, Some("pointer" | "default")) {
        button.set_cursor_from_name(props.cursor);
    }
    let (run, set_file) = picking(ctx, props.pick.clone(), bound_action(ctx, &action));
    let run = pasting(ctx, props.paste, run);
    let window_drag = props.window_drag.as_ref().map(|get| {
        let at = ctx.clone();
        let get = Rc::clone(get);
        Rc::new(move || crate::value::truthy(&get(&at))) as Rc<dyn Fn() -> bool>
    });
    let repeat = crate::gestures::repeat_config(
        ctx,
        &props.repeat,
        props.repeat_delay,
        props.repeat_interval,
    );
    crate::gestures::button_clicks(
        ctx.win(),
        &button,
        run.clone(),
        bound_action(ctx, &props.double_tap),
        window_drag,
        repeat,
    );
    controls::register(
        ctx,
        props.id,
        "button",
        label,
        enabled,
        Actions {
            activate: run,
            set_file,
            file_kinds: props.pick.map(|pick| pick.kinds),
            focus: Some(focus_of(button.upcast_ref())),
            ..Actions::default()
        },
    );
    crate::widgets::shape(ctx, button.upcast_ref(), &props.shape);
    if !props.menu.is_empty() {
        crate::table::context_menu(ctx, button.upcast_ref(), props.menu);
    }
    let motion = MotionBox::wrap(&button);
    match props.style {
        Some(style) => {
            crate::style::apply(style, button.upcast_ref(), button.upcast_ref(), &motion)
        }
        None if !framed => button.add_css_class("bern-content-plain"),
        None => {}
    }
    keeps_width(&motion);
    place(p, &motion);
}

// MARK: - Toggle buttons

pub struct ToggleProps {
    pub id: &'static str,
    pub label: Option<Str>,
    pub model: crate::widgets::Model,
    pub icon: Option<&'static str>,
    pub shape: crate::widgets::Shape,
}

/// A button that stays pressed while `bound` is on.
fn toggle_widget(
    label: Option<Rc<dyn Fn() -> String>>,
    bound: Bound,
    icon: Option<&'static str>,
    icon_only: bool,
    in_tooltip: bool,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    match (icon, label.clone()) {
        (Some(icon), _) if icon_only => button.set_icon_name(icons::name(icon)),
        (Some(icon), Some(label)) => {
            let content = adw::ButtonContent::new();
            content.set_icon_name(icons::name(icon));
            let shown = content.clone();
            effect(move || shown.set_label(&label()));
            button.set_child(Some(&content));
        }
        (Some(icon), None) => button.set_icon_name(icons::name(icon)),
        (None, Some(label)) => {
            let shown = button.clone();
            effect(move || shown.set_label(&label()));
        }
        (None, None) => {}
    }
    button.set_valign(gtk::Align::Center);
    if let Some(label) = label {
        let named = button.clone();
        effect(move || {
            let text = label();
            if !in_tooltip {
                crate::widgets::set_tooltip_text_gated(&named, Some(&text));
            }
            named.update_property(&[gtk::accessible::Property::Label(&text)]);
        });
    }
    let updating = Rc::new(Cell::new(false));
    let guard = Rc::clone(&updating);
    let shown = button.clone();
    let read = bound.clone();
    effect(move || {
        let on = read.get() == Value::Bool(true);
        if shown.is_active() != on {
            guard.set(true);
            shown.set_active(on);
            guard.set(false);
        }
    });
    button.connect_toggled(move |button| {
        if !updating.get() {
            bound.set(Value::Bool(button.is_active()));
        }
    });
    button
}

/// The actions of a control bound to a `bool`.
fn switch_actions(bound: Bound) -> Actions {
    let set = bound.clone();
    let toggle = bound.clone();
    Actions {
        set_bool: Some(Rc::new(move |on| set.set(Value::Bool(on)))),
        activate: Some(Rc::new(move || {
            toggle.set(Value::Bool(toggle.peek() != Value::Bool(true)))
        })),
        value: Some(Rc::new(move || {
            Some((bound.peek() == Value::Bool(true)).to_string())
        })),
        ..Actions::default()
    }
}

/// `Switch(style: button)`, and a switch in a toolbar: a button that stays
/// pressed while on. In a toolbar one with an icon shows only the icon.
pub(crate) fn toggle_button(p: &Parent, ctx: &Ctx, props: ToggleProps) {
    let label = props.label.as_ref().map(|label| bound_text(ctx, label));
    let icon_only = props.icon.is_some() && ctx.in_toolbar();
    let bound = Bound::model(ctx, props.model);
    let button = toggle_widget(
        label.clone(),
        bound.clone(),
        props.icon,
        icon_only,
        ctx.in_tooltip(),
    );
    if ctx.in_toolbar() {
        button.add_css_class("flat");
    }
    crate::widgets::shape(ctx, button.upcast_ref(), &props.shape);
    keeps_width(&button);
    place(p, &button);
    controls::register(ctx, props.id, "switch", label, None, switch_actions(bound));
}

// MARK: - Split and popover buttons

/// The content of a popover: a scrolling column with room around it.
fn popover_content() -> (gtk::Popover, gtk::Box) {
    let popover = gtk::Popover::new();
    let column = gtk::Box::new(gtk::Orientation::Vertical, 12);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    column.set_size_request(240, -1);
    popover.set_child(Some(&column));
    (popover, column)
}

/// Opens `button`'s popover from code: its bound state, or the session's
/// `activate`. The popovers open elsewhere in the window close first, as a
/// click outside them would; those it stands in stay. On Wayland a popover
/// that grabs input opens only above the topmost one: opened beside another
/// it was never shown though GTK counted it open, and every press after
/// went to it (a danmaku popover's way to the playback settings).
fn present(button: &gtk::MenuButton) {
    if let Some(root) = button.root() {
        let own = button.popover();
        for popover in open_popovers(root.upcast_ref()) {
            if own.as_ref() != Some(&popover) && !button.is_ancestor(&popover) {
                popover.popdown();
            }
        }
    }
    button.popup();
}

/// The popovers shown in `widget`'s tree.
pub(crate) fn open_popovers(widget: &gtk::Widget) -> Vec<gtk::Popover> {
    let mut open = Vec::new();
    let mut pending = vec![widget.clone()];
    while let Some(widget) = pending.pop() {
        let mut child = widget.first_child();
        while let Some(next) = child {
            child = next.next_sibling();
            if let Some(popover) = next.downcast_ref::<gtk::Popover>() {
                // A closed popover shows nothing, nor the popovers in it.
                if !popover.is_visible() {
                    continue;
                }
                open.push(popover.clone());
            }
            pending.push(next);
        }
    }
    open
}

pub struct SplitButtonProps {
    pub id: &'static str,
    pub label: Option<Str>,
    pub icon: Option<&'static str>,
    /// A draft field, or engine state whose change runs a command.
    pub model: Option<crate::widgets::Model>,
    pub more: Option<Str>,
    pub shape: crate::widgets::Shape,
}

/// A toggle linked with a button that shows its children in a popover,
/// such as the usual settings of what the toggle turns on.
#[allow(non_snake_case)]
pub fn SplitButton(p: &Parent, ctx: &Ctx, props: SplitButtonProps, content: Build) {
    let Some(model) = props.model else { return };
    let group = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    group.add_css_class("linked");
    group.set_valign(gtk::Align::Center);
    let label = props.label.as_ref().map(|label| bound_text(ctx, label));
    let bound = Bound::model(ctx, model);
    let toggle = toggle_widget(
        label.clone(),
        bound.clone(),
        props.icon,
        props.icon.is_some(),
        ctx.in_tooltip(),
    );
    group.append(&toggle);
    let more = gtk::MenuButton::new();
    more.set_icon_name("pan-down-symbolic");
    let more_label = match &props.more {
        Some(more) => bound_text(ctx, more),
        None => Rc::new(|| crate::text::tr("bern.split.more")),
    };
    let named = more.clone();
    let in_tooltip = ctx.in_tooltip();
    effect(move || {
        let text = more_label();
        if !in_tooltip {
            crate::widgets::set_tooltip_text_gated(&named, Some(&text));
        }
        named.update_property(&[gtk::accessible::Property::Label(&text)]);
    });
    let (popover, column) = popover_content();
    content(
        &Parent::of_box(&column),
        &ctx.outside_toolbar().without_tooltip(),
    );
    more.set_popover(Some(&popover));
    group.append(&more);
    crate::widgets::shape(ctx, group.upcast_ref(), &props.shape);
    keeps_width(&group);
    place(p, &group);
    let opened = more.clone();
    controls::register(
        ctx,
        props.id,
        "split_button",
        label,
        None,
        Actions {
            activate: Some(Rc::new(move || present(&opened))),
            ..switch_actions(bound)
        },
    );
}

pub struct PopoverButtonProps {
    pub id: &'static str,
    pub label: Option<Str>,
    pub icon: Option<&'static str>,
    pub presented: Option<crate::widgets::Model>,
    pub window_theme: bool,
    pub style: Option<&'static StyleDef>,
    /// `prominence: plain`: no frame, as a plain `IconButton`.
    pub plain: bool,
    /// The size of the icon in points.
    pub font_size: Option<f64>,
    pub shape: crate::widgets::Shape,
    /// Preferred side (`above` / `below`) for the popover.
    pub placement: Option<&'static str>,
}

fn popover_look(
    popover: &gtk::Popover,
    window_theme: bool,
    appearance: Option<&'static str>,
    style: Option<&'static StyleDef>,
) {
    let forced_appearance = if window_theme { None } else { appearance };
    if !window_theme && forced_appearance.is_none() && style.is_none() {
        return;
    }
    if window_theme {
        popover.add_css_class("bern-appearance-window");
    } else if let Some(part) = forced_appearance {
        crate::theme::use_part(part == "dark");
        popover.add_css_class(&format!("bern-appearance-{part}"));
    }
    let weak = popover.downgrade();
    let applied_theme: RefCell<Option<&'static str>> = RefCell::new(None);
    let applied_style: RefCell<Option<String>> = RefCell::new(None);
    effect(move || {
        crate::theme::track();
        let Some(popover) = weak.upgrade() else {
            return;
        };
        let dark = if window_theme {
            crate::theme::is_dark()
        } else if let Some(part) = forced_appearance {
            part == "dark"
        } else {
            crate::theme::part_of(popover.upcast_ref()).unwrap_or_else(crate::theme::is_dark)
        };
        if window_theme || forced_appearance.is_some() {
            let next_theme = crate::theme::use_popover_appearance(dark);
            let mut current = applied_theme.borrow_mut();
            if *current != Some(next_theme) {
                if let Some(prev) = current.replace(next_theme) {
                    popover.remove_css_class(prev);
                }
                popover.add_css_class(next_theme);
            }
        }
        if let Some(style) = style {
            let mut colors = String::new();
            if let Some(color) = style.base.background {
                colors.push_str(&format!(
                    "background-color: {}; ",
                    crate::theme::css(&color, Some(dark))
                ));
            }
            if let Some(color) = style.base.foreground {
                colors.push_str(&format!(
                    "color: {}; ",
                    crate::theme::css(&color, Some(dark))
                ));
            }
            let mut rules = format!("& > contents {{ {colors} }}");
            if let Some(color) = style.base.background {
                rules.push_str(&format!(
                    "\n& > arrow {{ background-color: {}; }}",
                    crate::theme::css(&color, Some(dark))
                ));
            }
            let next_style = crate::style::dynamic_class_with(&rules);
            let mut current = applied_style.borrow_mut();
            if current.as_deref() != Some(next_style.as_str()) {
                if let Some(prev) = current.replace(next_style.clone()) {
                    popover.remove_css_class(&prev);
                }
                popover.add_css_class(&next_style);
            }
        }
    });
}

/// A button that shows its children in a popover. The children mount
/// while the popover shows; `presented` follows it and opens or closes it.
#[allow(non_snake_case)]
pub fn PopoverButton(p: &Parent, ctx: &Ctx, props: PopoverButtonProps, content: Build) {
    let presented = props.presented.map(|model| Bound::model(ctx, model));
    let button = gtk::MenuButton::new();
    let label = props.label.as_ref().map(|label| bound_text(ctx, label));
    match (props.icon, label.clone()) {
        (Some(icon), _) => match props.font_size {
            Some(size) => {
                let image = gtk::Image::from_icon_name(icons::name(icon));
                image.set_pixel_size(size.round().max(1.0) as i32);
                button.set_child(Some(&image));
            }
            None => button.set_icon_name(icons::name(icon)),
        },
        (None, Some(label)) => {
            let shown = button.clone();
            effect(move || shown.set_label(&label()));
        }
        (None, None) => {}
    }
    if props.plain {
        button.set_has_frame(false);
    }
    if props.icon.is_some() && (props.shape.capsule || props.shape.height.is_some()) {
        button.add_css_class("circular");
        if let Some(height) = &props.shape.height {
            button.add_css_class("bern-sized-control");
            let sized = button.clone();
            crate::motion::bind_number(ctx, height, None, &button, move |value| {
                let side = value.round().max(0.0) as i32;
                sized.set_size_request(side, side);
            });
        }
    } else {
        crate::widgets::shape(ctx, button.upcast_ref(), &props.shape);
    }
    button.set_valign(gtk::Align::Center);
    if let Some(label) = label.clone() {
        let named = button.clone();
        let in_tooltip = ctx.in_tooltip();
        effect(move || {
            let text = label();
            if !in_tooltip {
                crate::widgets::set_tooltip_text_gated(&named, Some(&text));
            }
            named.update_property(&[gtk::accessible::Property::Label(&text)]);
        });
    }
    let (popover, column) = popover_content();
    match props.placement {
        Some("above") => popover.set_position(gtk::PositionType::Top),
        Some("below") => popover.set_position(gtk::PositionType::Bottom),
        _ => {}
    }
    button.set_popover(Some(&popover));
    popover_look(&popover, props.window_theme, ctx.appearance(), props.style);
    let open = crate::reactive::Cell::new(false);
    let owner: Rc<RefCell<Option<Scope>>> = Rc::new(RefCell::new(None));
    {
        let owner = Rc::clone(&owner);
        let at = ctx.outside_toolbar().without_tooltip();
        let column = column.clone();
        let open = open.clone();
        let presented = presented.clone();
        popover.connect_show(move |_| {
            if owner.borrow().is_some() {
                return;
            }
            let scope = Scope::detached();
            untrack(|| scope.run(|| content(&Parent::of_box(&column), &at)));
            *owner.borrow_mut() = Some(scope);
            open.set(true);
            if let Some(bound) = &presented {
                bound.set(Value::Bool(true));
            }
        });
    }
    {
        let owner = Rc::clone(&owner);
        let column = column.clone();
        let open = open.clone();
        let presented = presented.clone();
        popover.connect_closed(move |_| {
            let scope = owner.borrow_mut().take();
            if let Some(scope) = scope {
                scope.dispose();
            }
            while let Some(child) = column.first_child() {
                column.remove(&child);
            }
            open.set(false);
            if let Some(bound) = &presented {
                bound.set(Value::Bool(false));
            }
        });
    }
    if let Some(bound) = presented {
        let shown = button.clone();
        effect(move || {
            let want = bound.get() == Value::Bool(true);
            let shown = shown.clone();
            // Presented from the start: open once the button is on screen.
            glib::idle_add_local_once(move || {
                if want && shown.is_mapped() && !shown.is_active() {
                    present(&shown);
                } else if !want && shown.is_active() {
                    shown.popdown();
                }
            });
        });
    }
    {
        let owner = Rc::clone(&owner);
        let popover = popover.clone();
        on_cleanup(move || {
            popover.popdown();
            let scope = owner.borrow_mut().take();
            if let Some(scope) = scope {
                scope.dispose();
            }
        });
    }
    keeps_width(&button);
    place(p, &button);
    let opened = button.clone();
    controls::register(
        ctx,
        props.id,
        "popover_button",
        label,
        None,
        Actions {
            activate: Some(Rc::new(move || present(&opened))),
            value: Some(Rc::new(move || {
                Some(if open.peek() { "open" } else { "closed" }.to_string())
            })),
            ..Actions::default()
        },
    );
}

// MARK: - Notices

pub struct ToastProps {
    pub content: Str,
    pub icon: Option<&'static str>,
    pub key: Get,
    pub duration: Option<f64>,
}

/// A short notice, shown when it appears or its key changes and hidden
/// after `duration` seconds: libadwaita's toast at the bottom of the
/// window, read out by screen readers.
#[allow(non_snake_case)]
pub fn Toast(_p: &Parent, ctx: &Ctx, props: ToastProps) {
    let win = Rc::clone(ctx.win());
    let shown: Rc<RefCell<Option<adw::Toast>>> = Rc::new(RefCell::new(None));
    let at = ctx.clone();
    let current = Rc::clone(&shown);
    let seconds = props.duration.unwrap_or(3.0).round().max(1.0) as u32;
    let icon = props.icon;
    // The notice shows again only for a new key or text: the getters read
    // state that may change for other reasons too.
    let last: RefCell<Option<(Value, String)>> = RefCell::new(None);
    effect(move || {
        let key = (props.key)(&at);
        let text = (props.content)(&at);
        if last
            .borrow()
            .as_ref()
            .is_some_and(|(k, t)| *k == key && *t == text)
        {
            return;
        }
        *last.borrow_mut() = Some((key, text.clone()));
        untrack(|| {
            if let Some(previous) = current.borrow_mut().take() {
                previous.dismiss();
            }
            let toast = adw::Toast::new(&glib::markup_escape_text(&text));
            // An icon goes before the text in a title of its own.
            if let Some(icon) = icon {
                let title = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                title.append(&icons::image(icon));
                let label = gtk::Label::new(Some(&text));
                label.add_css_class("heading");
                // As libadwaita's own title: one line, cut short in a
                // narrow window.
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                title.append(&label);
                toast.set_custom_title(Some(&title));
            }
            toast.set_timeout(seconds);
            win.show_toast(&toast);
            *current.borrow_mut() = Some(toast);
        });
    });
    on_cleanup(move || {
        if let Some(toast) = shown.borrow_mut().take() {
            toast.dismiss();
        }
    });
}

// MARK: - Inspector

pub struct InspectorProps {
    pub presented: Field,
    pub width: Option<f64>,
}

/// The rest of a container, with a side panel at its trailing edge that
/// pushes the content aside while `presented`; on narrow windows the panel
/// lies over the content. libadwaita's overlay split view slides it.
#[allow(non_snake_case)]
pub fn Inspector(p: &Parent, ctx: &Ctx, props: InspectorProps, content: Build, panel: Build) {
    let split = adw::OverlaySplitView::new();
    split.set_sidebar_position(gtk::PackType::End);
    split.set_pin_sidebar(true);
    split.set_vexpand(true);
    split.set_hexpand(true);
    let width = props.width.unwrap_or(280.0);
    split.set_min_sidebar_width(width);
    split.set_max_sidebar_width(width);
    let main = gtk::Box::new(gtk::Orientation::Vertical, 0);
    main.set_vexpand(true);
    content(&Parent::of_box(&main), ctx);
    split.set_content(Some(&main));
    let column = gtk::Box::new(gtk::Orientation::Vertical, 12);
    column.set_margin_top(12);
    column.set_margin_bottom(12);
    column.set_margin_start(12);
    column.set_margin_end(12);
    panel(&Parent::of_box(&column), ctx);
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&column));
    scrolled.add_css_class("bern-inspector");
    split.set_sidebar(Some(&scrolled));
    let bound = Bound::new(ctx, props.presented);
    let updating = Rc::new(Cell::new(false));
    let guard = Rc::clone(&updating);
    let shown = split.clone();
    let read = bound.clone();
    effect(move || {
        let open = read.get() == Value::Bool(true);
        if shown.shows_sidebar() != open {
            guard.set(true);
            shown.set_show_sidebar(open);
            guard.set(false);
        }
    });
    split.connect_show_sidebar_notify(move |split| {
        if !updating.get() {
            bound.set(Value::Bool(split.shows_sidebar()));
        }
    });
    // Narrow windows lay the panel over the content.
    let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        640.0,
        adw::LengthUnit::Sp,
    ));
    breakpoint.add_setter(&split, "collapsed", Some(&true.to_value()));
    ctx.win().window.add_breakpoint(breakpoint);
    p.add(&split);
}

// MARK: - Drop areas

pub struct DropProps {
    pub id: &'static str,
    pub label: Option<Str>,
    pub field: Field,
    pub kinds: &'static str,
    pub over: Option<Field>,
    pub opens: bool,
}

/// Its content accepts a file dragged onto it: while an acceptable file is
/// over it `over` is true; dropping stores the file and runs the action.
/// Other files are refused.
#[allow(non_snake_case)]
pub fn Drop(p: &Parent, ctx: &Ctx, props: DropProps, action: Option<Act>, content: Build) {
    let area = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content(&Parent::of_box(&area), ctx);
    let label = props.label.as_ref().map(|label| bound_text(ctx, label));
    if let Some(label) = label.clone() {
        let named = area.clone();
        effect(move || named.update_property(&[gtk::accessible::Property::Label(&label())]));
    }
    let action = bound_action(ctx, &action);
    let give: Rc<dyn Fn(String)> = {
        let at = ctx.clone();
        let field = props.field;
        Rc::new(move |url| {
            write_file(&at, field, url);
            if let Some(action) = &action {
                action();
            }
        })
    };
    let over: Rc<dyn Fn(bool)> = {
        let at = ctx.clone();
        let field = props.over;
        Rc::new(move |on| {
            if let Some(field) = field
                && at.peek(field) != Value::Bool(on)
            {
                at.write(field, Value::Bool(on));
            }
        })
    };
    let kinds = props.kinds;
    let target = gtk::DropTarget::new(
        gtk::gdk::FileList::static_type(),
        gtk::gdk::DragAction::COPY,
    );
    target.set_preload(true);
    let acceptable = move |value: &glib::Value| -> Option<String> {
        let files = value.get::<gtk::gdk::FileList>().ok()?;
        files
            .files()
            .into_iter()
            .map(|file| file.uri().to_string())
            .find(|url| accepts(url, kinds))
    };
    {
        let over = Rc::clone(&over);
        target.connect_value_notify(move |target| match target.value() {
            Some(value) if acceptable(&value).is_some() => over(true),
            Some(_) => {
                over(false);
                target.reject();
            }
            None => {}
        });
    }
    {
        let over = Rc::clone(&over);
        target.connect_leave(move |_| over(false));
    }
    {
        let over = Rc::clone(&over);
        let give = Rc::clone(&give);
        target.connect_drop(move |_, value, _, _| {
            over(false);
            match acceptable(value) {
                Some(url) => {
                    give(url);
                    true
                }
                None => false,
            }
        });
    }
    area.add_controller(target);
    if props.opens {
        crate::host::add_opener(kinds, Rc::clone(&give));
    }
    let value = Bound::new(ctx, props.field);
    controls::register(
        ctx,
        props.id,
        "drop",
        label,
        None,
        Actions {
            set_file: Some(give),
            file_kinds: Some(kinds),
            value: Some(Rc::new(move || crate::media::url_of(&value.peek()))),
            ..Actions::default()
        },
    );
    place(p, &area);
}

/// Desktop GTK has no reversible per-host brightness override. Advertise
/// this API's availability, never change the user's global monitor settings
/// or overwrite the requested value, and never simulate brightness with paint.
#[allow(non_snake_case)]
pub fn ScreenBrightness(ctx: &Ctx, available: Field) {
    let available = Bound::new(ctx, available);
    available.set(Value::Bool(false));
    on_cleanup(move || available.set(Value::Bool(false)));
}

// MARK: - Gestures bound to values

pub struct GestureProps {
    pub id: &'static str,
    pub label: Option<Str>,
    pub field: Field,
    pub min: f64,
    pub max: f64,
    pub vertical: bool,
    pub distance: Option<f64>,
    pub track: bool,
    pub continuous: bool,
    pub active: Option<Field>,
    pub on_commit: Option<Act>,
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

fn register_gesture(
    ctx: &Ctx,
    props: &GestureProps,
    role: &'static str,
    commit: Option<Rc<dyn Fn()>>,
) {
    let bound = Bound::new(ctx, props.field);
    let set = bound.clone();
    let (min, max) = (props.min, props.max);
    controls::register(
        ctx,
        props.id,
        role,
        props.label.as_ref().map(|label| bound_text(ctx, label)),
        None,
        Actions {
            set_number: Some(Rc::new(move |value| {
                set.set(Value::Float(clamp(value, min, max)));
                if let Some(commit) = &commit {
                    commit();
                }
            })),
            value: Some(Rc::new(move || {
                Some(crate::value::number(crate::value::as_f64(&bound.peek())))
            })),
            ..Actions::default()
        },
    );
}

/// Pinching the content — two fingers on a touch screen or touchpad, or
/// the wheel with Control — scales the value within its range; the action
/// runs when the gesture ends.
#[allow(non_snake_case)]
pub fn Pinch(p: &Parent, ctx: &Ctx, props: GestureProps, commit: Option<Act>, content: Build) {
    let area = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content(&Parent::of_box(&area), ctx);
    let bound = Bound::new(ctx, props.field);
    let commit = bound_action(ctx, &commit);
    let (min, max) = (props.min, props.max);
    let zoom = gtk::GestureZoom::new();
    let start = Rc::new(Cell::new(0.0));
    {
        let start = Rc::clone(&start);
        let bound = bound.clone();
        zoom.connect_begin(move |_, _| start.set(crate::value::as_f64(&bound.peek())));
    }
    {
        let start = Rc::clone(&start);
        let bound = bound.clone();
        zoom.connect_scale_changed(move |_, scale| {
            bound.set(Value::Float(clamp(start.get() * scale, min, max)));
        });
    }
    {
        let commit = commit.clone();
        zoom.connect_end(move |_, _| {
            if let Some(commit) = &commit {
                commit();
            }
        });
    }
    area.add_controller(zoom);
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    let settle: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let bound = bound.clone();
        let commit = commit.clone();
        wheel.connect_scroll(move |controller, _, dy| {
            if !controller
                .current_event_state()
                .contains(gtk::gdk::ModifierType::CONTROL_MASK)
            {
                return glib::Propagation::Proceed;
            }
            let value = crate::value::as_f64(&bound.peek());
            bound.set(Value::Float(clamp(value * (-dy * 0.1).exp(), min, max)));
            if let Some(source) = settle.borrow_mut().take() {
                source.remove();
            }
            let commit = commit.clone();
            let done = Rc::clone(&settle);
            *settle.borrow_mut() = Some(glib::timeout_add_local_once(
                Duration::from_millis(200),
                move || {
                    done.borrow_mut().take();
                    if let Some(commit) = &commit {
                        commit();
                    }
                },
            ));
            glib::Propagation::Stop
        });
    }
    area.add_controller(wheel);
    register_gesture(ctx, &props, "pinch", commit);
    place(p, &area);
}

/// Dragging over the content along its axis moves the value through its
/// range over `distance` points (up and right increase it); the action
/// runs when the pointer lifts.
#[allow(non_snake_case)]
pub fn Swipe(p: &Parent, ctx: &Ctx, props: GestureProps, commit: Option<Act>, content: Build) {
    let area = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content(&Parent::of_box(&area), ctx);
    let run = bound_action(ctx, &commit);
    let on_commit = bound_action(ctx, &props.on_commit);
    crate::gestures::swipe(&area, ctx, &props, run.clone(), on_commit.clone());
    // External/accessible value changes are immediate, complete edits.
    let complete: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(run) = &run {
            run();
        }
        if let Some(commit) = &on_commit {
            commit();
        }
    });
    register_gesture(ctx, &props, "swipe", Some(complete));
    place(p, &area);
}

// MARK: - Rails

pub struct RailProps {
    pub vertical: bool,
    /// `start`, `center` or `end`.
    pub anchor: Option<&'static str>,
    /// How far the scale runs past each end.
    pub overhang: Option<Num>,
}

/// A strip that places each child at a fraction of its length or between
/// two.
#[allow(non_snake_case)]
pub fn Rail(p: &Parent, ctx: &Ctx, props: RailProps, children: Build) {
    let anchor = match props.anchor {
        Some("start") => 0.0,
        Some("end") => 1.0,
        _ => 0.5,
    };
    let rail = RailBox::new(props.vertical, anchor);
    rail.set_can_target(true);
    if let Some(overhang) = &props.overhang {
        let target = rail.downgrade();
        crate::motion::bind_number(ctx, overhang, None, &rail, move |value| {
            if let Some(rail) = target.upgrade() {
                rail.set_overhang(value);
            }
        });
    }
    children(&Parent::of_rail(&rail), ctx);
    place(p, &rail);
}

pub struct PlaceProps {
    pub at: Option<Num>,
    pub from: Option<Num>,
    pub to: Option<Num>,
    pub motion: Option<Curve>,
}

/// Places the element `build` makes on the rail it stands in; with
/// `motion` it springs to a new place.
#[allow(non_snake_case)]
pub fn Place(p: &Parent, ctx: &Ctx, props: PlaceProps, build: Build) {
    let (capture, made) = Parent::capture(p);
    build(&capture, ctx);
    let made: Vec<gtk::Widget> = made.borrow().clone();
    let Some(rail) = p.rail().cloned() else {
        for widget in made {
            p.add(&widget);
        }
        return;
    };
    for widget in made {
        let placement = Rc::new(Placement::default());
        let relayout = {
            let rail = rail.downgrade();
            move || {
                if let Some(rail) = rail.upgrade() {
                    rail.queue_allocate();
                }
            }
        };
        match &props.at {
            Some(at) => {
                let placement = Rc::clone(&placement);
                let relayout = relayout.clone();
                bind_number(ctx, at, props.motion, &widget, move |value| {
                    placement.at.set(Some(value));
                    relayout();
                });
            }
            None => {
                if let Some(from) = &props.from {
                    let placement = Rc::clone(&placement);
                    let relayout = relayout.clone();
                    bind_number(ctx, from, props.motion, &widget, move |value| {
                        placement.from.set(value);
                        relayout();
                    });
                }
                if let Some(to) = &props.to {
                    let placement = Rc::clone(&placement);
                    bind_number(ctx, to, props.motion, &widget, move |value| {
                        placement.to.set(value);
                        relayout();
                    });
                }
            }
        }
        rail.place(&widget, placement);
        p.add(&widget);
    }
}

// MARK: - Scroll views

/// Builds the row of a key in a lazy list near the view, for a scroll
/// view's `position`, and gives it.
pub(crate) type Reveal = Rc<dyn Fn(&Value) -> Option<gtk::Widget>>;

/// A scroll view and the rows of the lists inside it, by key.
pub struct ScrollScope {
    pub(crate) view: gtk::ScrolledWindow,
    items: RefCell<Vec<(Value, glib::WeakRef<gtk::Widget>)>>,
    changed: crate::reactive::Version,
    /// Grids inside that build only the rows near the view: each builds
    /// the row of a key there and gives its first widget, or none.
    reveal: RefCell<Vec<Reveal>>,
    /// Set while such a grid moves the view to a row it builds: not a
    /// scroll by hand, so the view does not rest on another item then.
    pub(crate) by_code: std::cell::Cell<bool>,
    /// Whether `arrival: nudge` is enabled on this scroll view, so item rows
    /// ensure a `MotionBox` for the arrival nudge.
    pub(crate) arrival_nudge: bool,
}

impl ScrollScope {
    /// A row of a list inside the view, until the current scope ends.
    pub(crate) fn add_item(self: &Rc<Self>, key: Value, widget: &gtk::Widget) {
        self.items.borrow_mut().push((key, widget.downgrade()));
        self.changed.bump();
        let scope = Rc::downgrade(self);
        let gone = widget.downgrade();
        on_cleanup(move || {
            if let Some(scope) = scope.upgrade() {
                scope.items.borrow_mut().retain(|(_, widget)| {
                    widget
                        .upgrade()
                        .is_some_and(|kept| Some(kept) != gone.upgrade())
                });
                scope.changed.bump();
            }
        });
    }

    /// A grid inside that builds only the rows near the view, until the
    /// current scope ends.
    pub(crate) fn add_reveal(self: &Rc<Self>, reveal: Reveal) {
        self.reveal.borrow_mut().push(Rc::clone(&reveal));
        let scope = Rc::downgrade(self);
        on_cleanup(move || {
            if let Some(scope) = scope.upgrade() {
                scope
                    .reveal
                    .borrow_mut()
                    .retain(|kept| !Rc::ptr_eq(kept, &reveal));
            }
        });
    }

    /// The row of `key` in a grid that builds only the rows near the view,
    /// built there.
    fn revealed(&self, key: &Value) -> Option<gtk::Widget> {
        let reveal: Vec<_> = self.reveal.borrow().clone();
        reveal.iter().find_map(|reveal| reveal(key))
    }

    fn items(&self) -> Vec<(Value, gtk::Widget)> {
        self.items
            .borrow()
            .iter()
            .filter_map(|(key, widget)| Some((key.clone(), widget.upgrade()?)))
            .collect()
    }
}

pub struct ScrollProps {
    pub axis: Option<&'static str>,
    /// `start` or `center`.
    pub snap: Option<&'static str>,
    pub position: Option<Field>,
    pub arrival_nudge: bool,
    /// Scroll without showing the scroll bar.
    pub hide_indicators: bool,
    /// Show the scroll bar only for a mouse.
    pub mouse_indicators: bool,
    pub nudge_motion: Curve,
    pub smooth: Curve,
    /// Where it opens: the point at this fraction of the content at the
    /// same fraction of the view.
    pub open_at: Option<f64>,
    /// Where it opens centered: the point at this fraction of the content
    /// in the middle of the view, or as near it as the content reaches.
    pub open_center: Option<Num>,
    /// `anchor`: the item of `position` stands this fraction of the way
    /// along the view (and the item), rather than at its start.
    pub anchor: Option<f64>,
    /// `browsing`: set while the person scrolls the view, until it rests.
    pub browsing: Option<Field>,
    /// `page`: an integer session field whose increments or decrements page
    /// forward or backward across laid-out items in the viewport.
    pub page: Option<Field>,
    /// `wheel: cross`: map vertical mouse wheel turns to horizontal scrolling.
    pub cross_wheel: bool,
    /// `drag_scroll`: let desktop left-button pointer dragging scroll content.
    pub drag_scroll: Option<Get>,
    /// `restore_key`: persist and restore the scroll offset along the scroll axis.
    pub restore_key: Option<Str>,
    /// `scroll_to`: the key of the item scrolled to whenever `scroll_key` changes.
    pub scroll_to: Option<Get>,
    /// `scroll_key`: trigger token whose changes after mount scroll to `scroll_to`.
    pub scroll_key: Option<Get>,
    /// `clip`: explicitly clip overflowing content to the scroll view's bounds.
    pub clip: Option<Get>,
}

#[allow(non_snake_case)]
pub fn ScrollView(p: &Parent, ctx: &Ctx, props: ScrollProps, children: Build) {
    let horizontal = props.axis == Some("horizontal");
    let view = gtk::ScrolledWindow::new();
    // `External` still scrolls, without a scroll bar.
    let scrolling = if props.hide_indicators {
        gtk::PolicyType::External
    } else {
        gtk::PolicyType::Automatic
    };
    view.set_policy(
        if horizontal {
            scrolling
        } else {
            gtk::PolicyType::Never
        },
        if horizontal {
            gtk::PolicyType::Never
        } else {
            scrolling
        },
    );
    if props.mouse_indicators {
        mouse_indicators(&view, horizontal);
    }
    if let Some(read_clip) = props.clip.clone() {
        let clip_view = view.clone();
        let at = ctx.clone();
        effect(move || {
            let overflow = if crate::value::truthy(&read_clip(&at)) {
                gtk::Overflow::Hidden
            } else {
                gtk::Overflow::Visible
            };
            clip_view.set_overflow(overflow);
        });
    }
    view.set_vexpand(!horizontal);
    view.set_hexpand(true);
    // Across its axis a scroll view is as large as its content; in a
    // modal as tall as its content, along it too until the modal is
    // too short.
    if horizontal || ctx.fits() {
        view.set_propagate_natural_height(true);
    }
    let content = gtk::Box::new(
        if horizontal {
            gtk::Orientation::Horizontal
        } else {
            gtk::Orientation::Vertical
        },
        8,
    );
    view.set_child(Some(&content));
    natural_scrolling(&view, horizontal);
    let scope = Rc::new(ScrollScope {
        view: view.clone(),
        items: RefCell::new(Vec::new()),
        changed: crate::reactive::Version::new(),
        reveal: RefCell::new(Vec::new()),
        by_code: std::cell::Cell::new(false),
        arrival_nudge: props.arrival_nudge,
    });
    children(
        &Parent::of_box(&content),
        &ctx.with_scroll(Rc::clone(&scope)),
    );
    place(p, &view);
    let has_saved_restore = props
        .restore_key
        .as_ref()
        .is_some_and(|key| restore_scroll(&view, &scope, ctx, horizontal, Rc::clone(key)));
    if !has_saved_restore {
        if let Some(at) = props.open_at {
            open_at(&view, horizontal, at);
        }
        if let Some(at) = &props.open_center {
            open_center(&view, horizontal, at.peek(ctx));
        }
    }
    if props.snap.is_some()
        || props.position.is_some()
        || props.page.is_some()
        || props.browsing.is_some()
        || (horizontal && props.cross_wheel)
        || props.drag_scroll.is_some()
        || (props.scroll_to.is_some() && props.scroll_key.is_some())
    {
        snapping(ctx, &scope, &content, horizontal, &props);
    }
}

/// Content scrolls at its natural length, not its least: a picture whose
/// height follows its width keeps its height in a scroll view. Across, it
/// takes the view's size.
pub(crate) fn natural_scrolling(view: &gtk::ScrolledWindow, horizontal: bool) {
    if let Some(viewport) = view.child().and_downcast::<gtk::Viewport>() {
        if horizontal {
            viewport.set_hscroll_policy(gtk::ScrollablePolicy::Natural);
        } else {
            viewport.set_vscroll_policy(gtk::ScrollablePolicy::Natural);
        }
    }
}

/// The scroll bar follows the device in use: a mouse brings it back as it
/// moves over the view, a touchscreen or pen leaves it scrolling without
/// one.
fn mouse_indicators(view: &gtk::ScrolledWindow, horizontal: bool) {
    use gtk::gdk::{EventType, InputSource};
    let events = gtk::EventControllerLegacy::new();
    events.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = view.downgrade();
    events.connect_event(move |_, event| {
        if !matches!(
            event.event_type(),
            EventType::MotionNotify
                | EventType::ButtonPress
                | EventType::Scroll
                | EventType::TouchBegin
        ) {
            return glib::Propagation::Proceed;
        }
        let policy = match event.device().map(|device| device.source()) {
            Some(InputSource::Mouse | InputSource::Trackpoint) => gtk::PolicyType::Automatic,
            Some(InputSource::Touchscreen | InputSource::Pen) => gtk::PolicyType::External,
            _ => return glib::Propagation::Proceed,
        };
        if let Some(view) = weak.upgrade() {
            let (h, v) = view.policy();
            if horizontal && h != policy {
                view.set_policy(policy, v);
            } else if !horizontal && v != policy {
                view.set_policy(h, policy);
            }
        }
        glib::Propagation::Proceed
    });
    view.add_controller(events);
}

/// Once the scroll view first knows how far it scrolls, stand at `at` of
/// that: the point at that fraction of the content at the same fraction
/// of the view.
fn open_at(view: &gtk::ScrolledWindow, horizontal: bool, at: f64) {
    let adjustment = if horizontal {
        view.hadjustment()
    } else {
        view.vadjustment()
    };
    let handler: Rc<RefCell<Option<glib::SignalHandlerId>>> = Rc::new(RefCell::new(None));
    let held = Rc::clone(&handler);
    let id = adjustment.connect_changed(move |adjustment| {
        let room = adjustment.upper() - adjustment.page_size();
        if room <= 0.0 {
            return;
        }
        adjustment.set_value(adjustment.lower() + at.clamp(0.0, 1.0) * room);
        if let Some(id) = held.borrow_mut().take() {
            adjustment.disconnect(id);
        }
    });
    handler.replace(Some(id));
}

/// Once the scroll view first knows how far it scrolls, stand with the
/// point at `at` of the content in the middle of the view, or as near the
/// middle as the content reaches.
fn open_center(view: &gtk::ScrolledWindow, horizontal: bool, at: f64) {
    let adjustment = if horizontal {
        view.hadjustment()
    } else {
        view.vadjustment()
    };
    let handler: Rc<RefCell<Option<glib::SignalHandlerId>>> = Rc::new(RefCell::new(None));
    let held = Rc::clone(&handler);
    let id = adjustment.connect_changed(move |adjustment| {
        let length = adjustment.upper() - adjustment.lower();
        let room = length - adjustment.page_size();
        if room <= 0.0 {
            return;
        }
        let middle = at.clamp(0.0, 1.0) * length - adjustment.page_size() / 2.0;
        adjustment.set_value(adjustment.lower() + middle.clamp(0.0, room));
        if let Some(id) = held.borrow_mut().take() {
            adjustment.disconnect(id);
        }
    });
    handler.replace(Some(id));
}

/// Persist and restore the scroll offset along the scroll axis for non-empty
/// keys within the enclosing window. Returns `true` when the initial key
/// already has a saved offset.
fn restore_scroll(
    view: &gtk::ScrolledWindow,
    scope: &Rc<ScrollScope>,
    ctx: &Ctx,
    horizontal: bool,
    restore_key: Str,
) -> bool {
    let adjustment = if horizontal {
        view.hadjustment()
    } else {
        view.vadjustment()
    };
    let initial_key = untrack(|| restore_key(ctx));
    let has_initial_saved = !initial_key.is_empty() && ctx.scroll_offset(&initial_key).is_some();

    #[derive(Default)]
    struct RestoreState {
        active_key: String,
        initialized: bool,
        pending_target: Option<f64>,
        last_applied: Option<f64>,
        user_interacted: bool,
        live: bool,
    }

    let state = Rc::new(RefCell::new(RestoreState {
        live: true,
        ..RestoreState::default()
    }));
    let applying = Rc::new(Cell::new(false));

    let apply_pending: Rc<dyn Fn(&gtk::Adjustment)> = {
        let state = Rc::clone(&state);
        let applying = Rc::clone(&applying);
        let scope = Rc::clone(scope);
        Rc::new(move |adj: &gtk::Adjustment| {
            let target = {
                let st = state.borrow();
                if !st.live || st.user_interacted {
                    return;
                }
                match st.pending_target {
                    Some(target) => target,
                    None => return,
                }
            };
            let lower = adj.lower();
            let page = adj.page_size();
            let room = (adj.upper() - lower - page).max(0.0);
            if target <= 0.0 {
                applying.set(true);
                scope.by_code.set(true);
                adj.set_value(lower);
                applying.set(false);
                scope.by_code.set(false);
                let mut st = state.borrow_mut();
                st.pending_target = None;
                st.last_applied = None;
                return;
            }
            if room <= 0.0 {
                return;
            }
            let clamped = target.min(room);
            {
                let mut st = state.borrow_mut();
                st.last_applied = Some(clamped);
            }
            applying.set(true);
            scope.by_code.set(true);
            adj.set_value(lower + clamped);
            applying.set(false);
            scope.by_code.set(false);
            if room >= target - 0.5 {
                let mut st = state.borrow_mut();
                st.pending_target = None;
                st.last_applied = None;
            }
        })
    };

    let changed_id: Rc<RefCell<Option<glib::SignalHandlerId>>> = Rc::new(RefCell::new(None));
    {
        let apply = Rc::clone(&apply_pending);
        let id = adjustment.connect_changed(move |adj| {
            apply(adj);
        });
        changed_id.replace(Some(id));
    }

    let value_id: Rc<RefCell<Option<glib::SignalHandlerId>>> = Rc::new(RefCell::new(None));
    {
        let state = Rc::clone(&state);
        let applying = Rc::clone(&applying);
        let scope = Rc::clone(scope);
        let ctx = ctx.clone();
        let id = adjustment.connect_value_changed(move |adj| {
            if applying.get() {
                return;
            }
            let logical = (adj.value() - adj.lower()).max(0.0);
            let save_key = {
                let mut st = state.borrow_mut();
                if !st.live || st.active_key.is_empty() {
                    return;
                }
                if st.pending_target.is_some() {
                    let diverged = st.last_applied.is_some_and(|applied| {
                        (logical - applied).abs() > 2.0 && (logical > 1.0 || applied > 2.0)
                    });
                    if st.user_interacted || (!scope.by_code.get() && diverged) {
                        st.user_interacted = true;
                        st.pending_target = None;
                        st.last_applied = None;
                        st.active_key.clone()
                    } else {
                        return;
                    }
                } else {
                    st.active_key.clone()
                }
            };
            ctx.set_scroll_offset(save_key, logical);
        });
        value_id.replace(Some(id));
    }

    // Wheel/trackpad input immediately cancels pending restoration.
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let state = Rc::clone(&state);
        wheel.connect_scroll(move |_, _, _| {
            let mut st = state.borrow_mut();
            if st.live && st.pending_target.is_some() {
                st.user_interacted = true;
                st.pending_target = None;
                st.last_applied = None;
            }
            glib::Propagation::Proceed
        });
    }
    view.add_controller(wheel);

    {
        let ctx = ctx.clone();
        let state = Rc::clone(&state);
        let adjustment = adjustment.clone();
        let apply = Rc::clone(&apply_pending);
        effect(move || {
            let next_key = restore_key(&ctx);
            untrack(|| {
                let flush = {
                    let mut st = state.borrow_mut();
                    if !st.live || (st.initialized && st.active_key == next_key) {
                        return;
                    }
                    let prev_flush = if st.initialized
                        && !st.active_key.is_empty()
                        && st.pending_target.is_none()
                    {
                        Some((
                            st.active_key.clone(),
                            (adjustment.value() - adjustment.lower()).max(0.0),
                        ))
                    } else {
                        None
                    };
                    let had_key = st.initialized && !st.active_key.is_empty();
                    st.initialized = true;
                    st.active_key = next_key.clone();
                    st.user_interacted = false;
                    st.last_applied = None;
                    if !next_key.is_empty() {
                        if let Some(saved) = ctx.scroll_offset(&next_key) {
                            st.pending_target = Some(saved.max(0.0));
                        } else if had_key {
                            st.pending_target = Some(0.0);
                        } else {
                            st.pending_target = None;
                        }
                    } else {
                        st.pending_target = None;
                    }
                    prev_flush
                };
                if let Some((old_key, old_offset)) = flush {
                    ctx.set_scroll_offset(old_key, old_offset);
                }
                apply(&adjustment);
            });
        });
    }

    {
        let ctx = ctx.clone();
        let state = Rc::clone(&state);
        let adjustment = adjustment.clone();
        on_cleanup(move || {
            let flush = {
                let mut st = state.borrow_mut();
                let flush = if st.live && !st.active_key.is_empty() && st.pending_target.is_none() {
                    Some((
                        st.active_key.clone(),
                        (adjustment.value() - adjustment.lower()).max(0.0),
                    ))
                } else {
                    None
                };
                st.live = false;
                flush
            };
            if let Some((old_key, old_offset)) = flush {
                ctx.set_scroll_offset(old_key, old_offset);
            }
            if let Some(id) = changed_id.borrow_mut().take() {
                adjustment.disconnect(id);
            }
            if let Some(id) = value_id.borrow_mut().take() {
                adjustment.disconnect(id);
            }
        });
    }

    has_initial_saved
}

/// Scrolling comes to rest with an item at the anchor; `position` follows
/// the item there and scrolls to the item it is set to.
fn snapping(
    ctx: &Ctx,
    scope: &Rc<ScrollScope>,
    content: &gtk::Box,
    horizontal: bool,
    props: &ScrollProps,
) {
    let view = scope.view.clone();
    let center = props.snap == Some("center");
    let snap = props.snap.is_some();
    // Where along an item and the view they meet.
    let fraction = if center {
        0.5
    } else {
        props.anchor.unwrap_or(0.0)
    };
    let scroll_to_fraction = if center {
        0.5
    } else {
        props.anchor.unwrap_or(0.5)
    };
    let adjustment = if horizontal {
        view.hadjustment()
    } else {
        view.vadjustment()
    };
    // The scroll offset that puts `item` at the given anchor fraction.
    // Measured in the content, which the scroll offset does not move, and
    // past the content's margins.
    let offset_of_at = {
        let content = content.clone();
        let adjustment = adjustment.clone();
        Rc::new(move |item: &gtk::Widget, at_fraction: f64| -> Option<f64> {
            let rect = item.compute_bounds(&content)?;
            let (start, size) = if horizontal {
                (
                    (rect.x() + content.margin_start() as f32) as f64,
                    rect.width() as f64,
                )
            } else {
                (
                    (rect.y() + content.margin_top() as f32) as f64,
                    rect.height() as f64,
                )
            };
            Some(start - (adjustment.page_size() - size) * at_fraction)
        })
    };
    let offset_of = {
        let offset_of_at = Rc::clone(&offset_of_at);
        Rc::new(move |item: &gtk::Widget| -> Option<f64> { offset_of_at(item, fraction) })
    };
    // Room before the first and after the last item, so they can come to
    // the center too.
    let margins: Option<Rc<dyn Fn() -> bool>> = snap.then(|| {
        let content = content.clone();
        let held = Rc::clone(scope);
        let offset_of = Rc::clone(&offset_of);
        Rc::new(move || {
            let page = if horizontal {
                held.view.width()
            } else {
                held.view.height()
            };
            if page <= 0 {
                return false;
            }
            let largest = held
                .items()
                .iter()
                .map(|(_, item)| {
                    if horizontal {
                        item.width()
                    } else {
                        item.height()
                    }
                })
                .max()
                .unwrap_or(0);
            let room = if center {
                ((page - largest) / 2).max(0)
            } else {
                0
            };
            let tail = if center {
                room
            } else {
                held.items()
                    .into_iter()
                    .filter_map(|(_, item)| {
                        Some((
                            offset_of(&item)?,
                            if horizontal {
                                item.width()
                            } else {
                                item.height()
                            },
                        ))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, size)| (page - size).max(0))
                    .unwrap_or(0)
            };
            let current = if horizontal {
                (content.margin_start(), content.margin_end())
            } else {
                (content.margin_top(), content.margin_bottom())
            };
            if current == (room, tail) {
                return false;
            }
            if horizontal {
                content.set_margin_start(room);
                content.set_margin_end(tail);
            } else {
                content.set_margin_top(room);
                content.set_margin_bottom(tail);
            }
            true
        }) as Rc<dyn Fn() -> bool>
    });
    let animation: Rc<RefCell<Option<Spring>>> = Rc::new(RefCell::new(None));
    let moving_by_us = Rc::new(Cell::new(false));
    let scroll_to = {
        let adjustment = adjustment.clone();
        let animation = Rc::clone(&animation);
        let moving_by_us = Rc::clone(&moving_by_us);
        let view = view.clone();
        let smooth = props.smooth;
        Rc::new(
            move |offset: f64, animated: bool, done: Option<Box<dyn FnOnce()>>| {
                let upper = (adjustment.upper() - adjustment.page_size()).max(0.0);
                let target = offset.clamp(adjustment.lower(), upper);
                let spring = animation
                    .borrow_mut()
                    .get_or_insert_with(|| {
                        let adjustment = adjustment.clone();
                        let moving = Rc::clone(&moving_by_us);
                        Spring::new(adjustment.value(), &view, move |value| {
                            moving.set(true);
                            adjustment.set_value(value);
                            moving.set(false);
                        })
                    })
                    .clone();
                if animated && !motion::reduced() {
                    spring.set(adjustment.value());
                    spring.to(target, Some(smooth), done);
                } else {
                    spring.set(target);
                    if let Some(done) = done {
                        done();
                    }
                }
            },
        )
    };
    let position = props.position;
    let at = ctx.clone();
    let rest_offset = Rc::new(Cell::new(adjustment.value()));
    let placed = Rc::new(Cell::new(!snap && position.is_none()));
    let dragging = Rc::new(Cell::new(false));
    let pending_page_target: Rc<Cell<Option<f64>>> = Rc::new(Cell::new(None));
    let page_seq: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    let wheel_target: Rc<Cell<Option<f64>>> = Rc::new(Cell::new(None));
    let wheel_seq: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    let scroll_to_seq: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    let scroll_to_active: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let scroll_to_reveal: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let stop_spring: Rc<dyn Fn()> = {
        let animation = Rc::clone(&animation);
        let adjustment = adjustment.clone();
        let wheel_target = Rc::clone(&wheel_target);
        Rc::new(move || {
            wheel_target.set(None);
            if let Some(spring) = animation.borrow().as_ref() {
                spring.set_quietly(adjustment.value());
            }
        })
    };
    let cancel_scroll_to: Rc<dyn Fn()> = {
        let scroll_to_seq = Rc::clone(&scroll_to_seq);
        let scroll_to_active = Rc::clone(&scroll_to_active);
        let scroll_to_reveal = Rc::clone(&scroll_to_reveal);
        let stop_spring = Rc::clone(&stop_spring);
        Rc::new(move || {
            let had_reveal = if let Some(source) = scroll_to_reveal.borrow_mut().take() {
                source.remove();
                true
            } else {
                false
            };
            let was_active = scroll_to_active.replace(false);
            if was_active || had_reveal {
                scroll_to_seq.set(scroll_to_seq.get().wrapping_add(1));
                if was_active {
                    stop_spring();
                }
            }
        })
    };
    let nearest = {
        let scope = Rc::clone(scope);
        let offset_of = Rc::clone(&offset_of);
        let adjustment = adjustment.clone();
        let rest_offset = Rc::clone(&rest_offset);
        Rc::new(
            move |follow_motion: bool| -> Option<(Value, gtk::Widget, f64)> {
                let current = adjustment.value();
                let mut items: Vec<(Value, gtk::Widget, f64)> = scope
                    .items()
                    .into_iter()
                    .filter_map(|(key, item)| Some((key, item.clone(), offset_of(&item)?)))
                    .collect();
                items.sort_by(|a, b| a.2.total_cmp(&b.2));
                let best = items
                    .iter()
                    .min_by(|a, b| (a.2 - current).abs().total_cmp(&(b.2 - current).abs()))?
                    .clone();
                // A short scroll still moves on: past a few points from where it
                // rested, the next item that way wins over the one behind.
                let moved = current - rest_offset.get();
                if follow_motion && moved.abs() > 24.0 && (best.2 - current) * moved < 0.0 {
                    let ahead = if moved > 0.0 {
                        items.iter().find(|item| item.2 > current)
                    } else {
                        items.iter().rev().find(|item| item.2 < current)
                    };
                    if let Some(ahead) = ahead {
                        return Some(ahead.clone());
                    }
                }
                Some(best)
            },
        )
    };
    let resting: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let telling = Rc::new(Cell::new(false));
    let write_position = {
        let telling = Rc::clone(&telling);
        let at = at.clone();
        Rc::new(move |key: Value| {
            let Some(field) = position else { return };
            if at.peek(field) == key {
                return;
            }
            struct Reset(Rc<Cell<bool>>);
            impl Drop for Reset {
                fn drop(&mut self) {
                    self.0.set(false);
                }
            }
            telling.set(true);
            let _reset = Reset(Rc::clone(&telling));
            at.write(field, key);
        })
    };
    let settle_rest: Rc<dyn Fn(bool)> = {
        let nearest = Rc::clone(&nearest);
        let scroll_to = Rc::clone(&scroll_to);
        let rest_offset = Rc::clone(&rest_offset);
        let at = at.clone();
        let adjustment = adjustment.clone();
        let write_position = Rc::clone(&write_position);
        let browsing = props.browsing;
        Rc::new(move |allow_snap| {
            if let Some(field) = browsing
                && crate::value::truthy(&at.peek(field))
            {
                at.write(field, Value::Bool(false));
            }
            if !snap && position.is_none() {
                rest_offset.set(adjustment.value());
                return;
            }
            let do_snap = snap && allow_snap;
            let Some((key, _, offset)) = nearest(do_snap) else {
                rest_offset.set(adjustment.value());
                return;
            };
            let settle = {
                let rest_offset = Rc::clone(&rest_offset);
                let adjustment = adjustment.clone();
                Box::new(move || rest_offset.set(adjustment.value())) as Box<dyn FnOnce()>
            };
            if do_snap && (offset - adjustment.value()).abs() > 0.5 {
                scroll_to(offset, true, Some(settle));
            } else {
                settle();
            }
            write_position(key);
        })
    };
    {
        let nearest = Rc::clone(&nearest);
        let placed = Rc::clone(&placed);
        let moving_by_us = Rc::clone(&moving_by_us);
        let dragging = Rc::clone(&dragging);
        let pending_page_target = Rc::clone(&pending_page_target);
        let wheel_target = Rc::clone(&wheel_target);
        let at = at.clone();
        let resting = Rc::clone(&resting);
        let browsing = props.browsing;
        let moved_by_grid = Rc::downgrade(scope);
        let write_position = Rc::clone(&write_position);
        let settle_rest = Rc::clone(&settle_rest);
        let cancel_scroll_to = Rc::clone(&cancel_scroll_to);
        adjustment.connect_value_changed(move |_| {
            if moving_by_us.get()
                || moved_by_grid
                    .upgrade()
                    .is_some_and(|scope| scope.by_code.get())
            {
                return;
            }
            cancel_scroll_to();
            if !placed.get() {
                return;
            }
            pending_page_target.set(None);
            wheel_target.set(None);
            // Scrolled by hand, until it rests.
            if let Some(field) = browsing
                && !crate::value::truthy(&at.peek(field))
            {
                at.write(field, Value::Bool(true));
            }
            if !snap
                && position.is_some()
                && let Some((key, _, _)) = nearest(false)
            {
                write_position(key);
            }
            if let Some(source) = resting.borrow_mut().take() {
                source.remove();
            }
            if dragging.get() {
                return;
            }
            let done = Rc::clone(&resting);
            let settle_rest = Rc::clone(&settle_rest);
            *resting.borrow_mut() = Some(glib::timeout_add_local_once(
                Duration::from_millis(160),
                move || {
                    done.borrow_mut().take();
                    settle_rest(true);
                },
            ));
        });
    }
    // Setting the field scrolls to its item, and nudges it on arrival.
    if let Some(field) = position {
        let at = at.clone();
        let scope = Rc::clone(scope);
        let offset_of = Rc::clone(&offset_of);
        let scroll_to = Rc::clone(&scroll_to);
        let placed = Rc::clone(&placed);
        let telling = Rc::clone(&telling);
        let adjustment = adjustment.clone();
        let rest_offset = Rc::clone(&rest_offset);
        let arrival_nudge = props.arrival_nudge;
        let nudge_motion = props.nudge_motion;
        effect(move || {
            let key = at.read(field);
            scope.changed.track();
            untrack(|| {
                if !placed.get() || telling.get() {
                    return;
                }
                let Some((_, item)) = scope
                    .items()
                    .into_iter()
                    .find(|(candidate, _)| *candidate == key)
                else {
                    // A row of a grid not built yet: built near the view,
                    // then scrolled to once it is laid out.
                    if let Some(item) = scope.revealed(&key) {
                        let (offset_of, scroll_to) = (Rc::clone(&offset_of), Rc::clone(&scroll_to));
                        let item = item.downgrade();
                        glib::timeout_add_local_once(
                            std::time::Duration::from_millis(40),
                            move || {
                                if let Some(offset) =
                                    item.upgrade().and_then(|item| offset_of(&item))
                                {
                                    scroll_to(offset, true, None);
                                }
                            },
                        );
                    }
                    return;
                };
                let Some(offset) = offset_of(&item) else {
                    return;
                };
                if (offset - adjustment.value()).abs() < 1.0 {
                    return;
                }
                let arrived = item.clone();
                let rest_offset = Rc::clone(&rest_offset);
                let settled = adjustment.clone();
                scroll_to(
                    offset,
                    true,
                    Some(Box::new(move || {
                        rest_offset.set(settled.value());
                        if arrival_nudge {
                            motion::nudge_widget(&arrived, nudge_motion);
                        }
                    })),
                );
            });
        });
    }
    // On-demand scrolling triggered only when `scroll_key` changes after mount.
    if let (Some(scroll_to_get), Some(scroll_key_get)) =
        (props.scroll_to.clone(), props.scroll_key.clone())
    {
        let wheel_cancel =
            gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        wheel_cancel.set_propagation_phase(gtk::PropagationPhase::Capture);
        {
            let cancel_scroll_to = Rc::clone(&cancel_scroll_to);
            wheel_cancel.connect_scroll(move |_, _, _| {
                cancel_scroll_to();
                glib::Propagation::Proceed
            });
        }
        view.add_controller(wheel_cancel);
        {
            let cancel_scroll_to = Rc::clone(&cancel_scroll_to);
            on_cleanup(move || cancel_scroll_to());
        }
        let go_to_item: Rc<dyn Fn(gtk::Widget, u64)> = {
            let offset_of_at = Rc::clone(&offset_of_at);
            let scroll_to = Rc::clone(&scroll_to);
            let adjustment = adjustment.clone();
            let rest_offset = Rc::clone(&rest_offset);
            let scroll_to_seq = Rc::clone(&scroll_to_seq);
            let scroll_to_active = Rc::clone(&scroll_to_active);
            let arrival_nudge = props.arrival_nudge;
            let nudge_motion = props.nudge_motion;
            Rc::new(move |item: gtk::Widget, my_seq: u64| {
                if scroll_to_seq.get() != my_seq {
                    return;
                }
                let Some(offset) = offset_of_at(&item, scroll_to_fraction) else {
                    scroll_to_active.set(false);
                    return;
                };
                let upper = (adjustment.upper() - adjustment.page_size()).max(0.0);
                let clamped = offset.clamp(adjustment.lower(), upper);
                if (clamped - adjustment.value()).abs() < 1.0 {
                    scroll_to_active.set(false);
                    rest_offset.set(adjustment.value());
                    if arrival_nudge {
                        motion::nudge_widget(&item, nudge_motion);
                    }
                    return;
                }
                let arrived = item.clone();
                let rest_offset = Rc::clone(&rest_offset);
                let settled = adjustment.clone();
                let done_seq = Rc::clone(&scroll_to_seq);
                let done_active = Rc::clone(&scroll_to_active);
                scroll_to(
                    offset,
                    true,
                    Some(Box::new(move || {
                        if done_seq.get() != my_seq {
                            return;
                        }
                        done_active.set(false);
                        rest_offset.set(settled.value());
                        if arrival_nudge {
                            motion::nudge_widget(&arrived, nudge_motion);
                        }
                    })),
                );
            })
        };
        let last_key: Rc<RefCell<Option<Value>>> = Rc::new(RefCell::new(None));
        let at = at.clone();
        let scope = Rc::clone(scope);
        let pending_page_target = Rc::clone(&pending_page_target);
        let wheel_target = Rc::clone(&wheel_target);
        let resting = Rc::clone(&resting);
        let scroll_to_seq = Rc::clone(&scroll_to_seq);
        let scroll_to_active = Rc::clone(&scroll_to_active);
        let scroll_to_reveal = Rc::clone(&scroll_to_reveal);
        effect(move || {
            let next_key = scroll_key_get(&at);
            untrack(|| {
                {
                    let mut prev = last_key.borrow_mut();
                    match prev.as_ref() {
                        None => {
                            *prev = Some(next_key);
                            return;
                        }
                        Some(existing) if *existing == next_key => return,
                        Some(_) => {
                            *prev = Some(next_key);
                        }
                    }
                }
                if let Some(source) = scroll_to_reveal.borrow_mut().take() {
                    source.remove();
                }
                if let Some(source) = resting.borrow_mut().take() {
                    source.remove();
                }
                pending_page_target.set(None);
                wheel_target.set(None);
                let my_seq = scroll_to_seq.get().wrapping_add(1);
                scroll_to_seq.set(my_seq);
                scroll_to_active.set(true);
                let target = scroll_to_get(&at);
                if let Some((_, item)) = scope
                    .items()
                    .into_iter()
                    .find(|(candidate, _)| *candidate == target)
                {
                    go_to_item(item, my_seq);
                } else if let Some(item) = scope.revealed(&target) {
                    let weak_item = item.downgrade();
                    let go = Rc::clone(&go_to_item);
                    let seq = Rc::clone(&scroll_to_seq);
                    let active = Rc::clone(&scroll_to_active);
                    let slot = Rc::clone(&scroll_to_reveal);
                    *scroll_to_reveal.borrow_mut() = Some(glib::timeout_add_local_once(
                        Duration::from_millis(40),
                        move || {
                            slot.borrow_mut().take();
                            if seq.get() != my_seq {
                                return;
                            }
                            let Some(item) = weak_item.upgrade() else {
                                active.set(false);
                                return;
                            };
                            go(item, my_seq);
                        },
                    ));
                } else {
                    scroll_to_active.set(false);
                }
            });
        });
    }
    // Paging through laid-out items when `page` increments or decrements.
    if let Some(page_field) = props.page {
        let last_page: Rc<Cell<Option<i64>>> = Rc::new(Cell::new(None));
        let at = at.clone();
        let scope = Rc::clone(scope);
        let content = content.clone();
        let adjustment = adjustment.clone();
        let scroll_to = Rc::clone(&scroll_to);
        let rest_offset = Rc::clone(&rest_offset);
        let pending_target = Rc::clone(&pending_page_target);
        let page_seq = Rc::clone(&page_seq);
        let wheel_target = Rc::clone(&wheel_target);
        let write_position = Rc::clone(&write_position);
        let resting = Rc::clone(&resting);
        effect(move || {
            let value = at.read(page_field);
            let next = match value {
                Value::Int(n) => n,
                other => crate::value::as_f64(&other).round() as i64,
            };
            untrack(|| {
                let Some(prev) = last_page.replace(Some(next)) else {
                    return;
                };
                let delta = next.saturating_sub(prev);
                if delta == 0 {
                    return;
                }
                let viewport = adjustment.page_size();
                let max_offset = (adjustment.upper() - viewport).max(0.0);
                if viewport <= 0.0 || max_offset <= 0.0 {
                    return;
                }
                let mut spans: Vec<(f64, f64, Value)> = scope
                    .items()
                    .into_iter()
                    .filter_map(|(key, item)| {
                        let rect = item.compute_bounds(&content)?;
                        let (start, size) = if horizontal {
                            (
                                (rect.x() + content.margin_start() as f32) as f64,
                                rect.width() as f64,
                            )
                        } else {
                            (
                                (rect.y() + content.margin_top() as f32) as f64,
                                rect.height() as f64,
                            )
                        };
                        (size > 0.0).then_some((start, start + size, key))
                    })
                    .collect();
                spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                let origin = pending_target.get().unwrap_or_else(|| adjustment.value());
                let forward = delta > 0;
                let steps = delta.unsigned_abs();
                let mut target = origin;
                let mut target_key = None;
                for _ in 0..steps {
                    let Some((step_target, key)) =
                        scroll_page_target(&spans, target, viewport, max_offset, forward)
                    else {
                        break;
                    };
                    target = step_target;
                    target_key = key;
                }
                if (target - adjustment.value()).abs() <= 0.5 && pending_target.get().is_none() {
                    return;
                }
                wheel_target.set(None);
                if let Some(source) = resting.borrow_mut().take() {
                    source.remove();
                }
                let my_seq = page_seq.get().wrapping_add(1);
                page_seq.set(my_seq);
                pending_target.set(Some(target));
                let done_pending = Rc::clone(&pending_target);
                let done_seq = Rc::clone(&page_seq);
                let done_rest = Rc::clone(&rest_offset);
                let done_adj = adjustment.clone();
                scroll_to(
                    target,
                    true,
                    Some(Box::new(move || {
                        if done_seq.get() == my_seq {
                            done_pending.set(None);
                            done_rest.set(done_adj.value());
                        }
                    })),
                );
                if let Some(key) = target_key {
                    write_position(key);
                }
            });
        });
    }
    // `wheel: cross`: map vertical mouse wheel turns to horizontal scrolling
    // while preserving Control/Shift modifiers and native touchpad gestures.
    if horizontal && props.cross_wheel {
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let adjustment = adjustment.clone();
        let scroll_to = Rc::clone(&scroll_to);
        let pending_target = Rc::clone(&pending_page_target);
        let wheel_target = Rc::clone(&wheel_target);
        let wheel_seq = Rc::clone(&wheel_seq);
        let resting = Rc::clone(&resting);
        let settle_rest = Rc::clone(&settle_rest);
        let at = at.clone();
        let browsing = props.browsing;
        wheel.connect_scroll(move |controller, _dx, dy| {
            if dy == 0.0 {
                return glib::Propagation::Proceed;
            }
            let mods = controller.current_event_state();
            if mods.contains(gtk::gdk::ModifierType::CONTROL_MASK)
                || mods.contains(gtk::gdk::ModifierType::SHIFT_MASK)
            {
                return glib::Propagation::Proceed;
            }
            if controller
                .current_event()
                .and_then(|event| event.device())
                .is_some_and(|device| device.source() == gtk::gdk::InputSource::Touchpad)
            {
                return glib::Propagation::Proceed;
            }
            let upper = (adjustment.upper() - adjustment.page_size()).max(0.0);
            if upper <= 0.0 {
                return glib::Propagation::Proceed;
            }
            let step = match controller.unit() {
                gtk::gdk::ScrollUnit::Surface => dy,
                _ => dy * 96.0,
            };
            pending_target.set(None);
            if let Some(source) = resting.borrow_mut().take() {
                source.remove();
            }
            let from = wheel_target.get().unwrap_or_else(|| adjustment.value());
            let target = (from + step).clamp(adjustment.lower(), upper);
            let my_seq = wheel_seq.get().wrapping_add(1);
            wheel_seq.set(my_seq);
            wheel_target.set(Some(target));
            if let Some(field) = browsing
                && !crate::value::truthy(&at.peek(field))
            {
                at.write(field, Value::Bool(true));
            }
            let done_target = Rc::clone(&wheel_target);
            let done_seq = Rc::clone(&wheel_seq);
            let done_settle = Rc::clone(&settle_rest);
            scroll_to(
                target,
                true,
                Some(Box::new(move || {
                    if done_seq.get() == my_seq {
                        done_target.set(None);
                        done_settle(false);
                    }
                })),
            );
            glib::Propagation::Stop
        });
        view.add_controller(wheel);
    }
    // `drag_scroll`: let left-button pointer dragging scroll content like touch.
    if let Some(drag_enabled) = props.drag_scroll.clone() {
        #[derive(Default)]
        struct DragScrollState {
            down: bool,
            dragging: bool,
            start_offset: f64,
            pressed_button: Option<glib::WeakRef<gtk::Button>>,
        }
        let state = Rc::new(RefCell::new(DragScrollState::default()));
        let live = Rc::new(Cell::new(true));
        let gesture = gtk::GestureDrag::new();
        gesture.set_button(1);
        gesture.set_propagation_phase(gtk::PropagationPhase::Capture);
        let cancel: Rc<dyn Fn()> = {
            let state = Rc::clone(&state);
            let dragging = Rc::clone(&dragging);
            let settle_rest = Rc::clone(&settle_rest);
            Rc::new(move || {
                let was_dragging = {
                    let mut s = state.borrow_mut();
                    let was = s.dragging;
                    s.down = false;
                    s.dragging = false;
                    s.pressed_button = None;
                    was
                };
                if was_dragging {
                    dragging.set(false);
                    settle_rest(true);
                }
            })
        };
        {
            let state = Rc::clone(&state);
            let live = Rc::clone(&live);
            let weak_view = view.downgrade();
            let adjustment = adjustment.clone();
            let at = at.clone();
            gesture.connect_drag_begin(move |gesture, start_x, start_y| {
                if !live.get() {
                    return;
                }
                if !untrack(|| crate::value::truthy(&drag_enabled(&at))) {
                    return;
                }
                if gesture
                    .current_event()
                    .and_then(|event| event.device())
                    .is_some_and(|device| device.source() == gtk::gdk::InputSource::Touchscreen)
                {
                    return;
                }
                let Some(view) = weak_view.upgrade() else {
                    return;
                };
                let upper = (adjustment.upper() - adjustment.page_size()).max(0.0);
                if upper <= 0.0 {
                    return;
                }
                let mut button: Option<glib::WeakRef<gtk::Button>> = None;
                let mut current = view.pick(start_x, start_y, gtk::PickFlags::DEFAULT);
                while let Some(node) = current {
                    if node.is::<gtk::Scrollbar>()
                        || node.is::<gtk::Editable>()
                        || node.is::<gtk::TextView>()
                    {
                        return;
                    }
                    if button.is_none()
                        && let Some(btn) = node.downcast_ref::<gtk::Button>()
                    {
                        button = Some(btn.downgrade());
                    }
                    if node == *view.upcast_ref::<gtk::Widget>() {
                        break;
                    }
                    current = node.parent();
                }
                let mut s = state.borrow_mut();
                s.down = true;
                s.dragging = false;
                s.start_offset = adjustment.value();
                s.pressed_button = button;
            });
        }
        {
            let state = Rc::clone(&state);
            let live = Rc::clone(&live);
            let weak_view = view.downgrade();
            let adjustment = adjustment.clone();
            let dragging = Rc::clone(&dragging);
            let stop_spring = Rc::clone(&stop_spring);
            let cancel_scroll_to = Rc::clone(&cancel_scroll_to);
            let pending_target = Rc::clone(&pending_page_target);
            let resting = Rc::clone(&resting);
            let at = at.clone();
            let browsing = props.browsing;
            gesture.connect_drag_update(move |gesture, offset_x, offset_y| {
                if !live.get() {
                    return;
                }
                let (primary, cross) = if horizontal {
                    (offset_x, offset_y)
                } else {
                    (offset_y, offset_x)
                };
                let (should_claim, start_offset, pressed_button) = {
                    let mut s = state.borrow_mut();
                    if !s.down {
                        return;
                    }
                    if !s.dragging {
                        if primary.abs() <= 5.0 && cross.abs() <= 5.0 {
                            return;
                        }
                        if primary.abs() <= cross.abs() {
                            s.down = false;
                            s.pressed_button = None;
                            return;
                        }
                        (true, s.start_offset, s.pressed_button.clone())
                    } else {
                        (false, s.start_offset, None)
                    }
                };
                if should_claim {
                    if !gesture.set_state(gtk::EventSequenceState::Claimed) {
                        let mut s = state.borrow_mut();
                        s.down = false;
                        s.pressed_button = None;
                        return;
                    }
                    state.borrow_mut().dragging = true;
                    dragging.set(true);
                    cancel_scroll_to();
                    stop_spring();
                    pending_target.set(None);
                    if let Some(source) = resting.borrow_mut().take() {
                        source.remove();
                    }
                    if let Some(button) = pressed_button.and_then(|b| b.upgrade()) {
                        crate::gestures::deny_button(&button);
                    }
                    if let Some(view) = weak_view.upgrade() {
                        let mut parent = view.parent();
                        while let Some(widget) = parent {
                            if let Some(button) = widget.downcast_ref::<gtk::Button>() {
                                crate::gestures::deny_button(button);
                            }
                            parent = widget.parent();
                        }
                    }
                    if let Some(field) = browsing
                        && !crate::value::truthy(&at.peek(field))
                    {
                        at.write(field, Value::Bool(true));
                    }
                }
                let upper = (adjustment.upper() - adjustment.page_size()).max(0.0);
                let next = (start_offset - primary).clamp(adjustment.lower(), upper);
                adjustment.set_value(next);
            });
        }
        {
            let state = Rc::clone(&state);
            let live = Rc::clone(&live);
            let adjustment = adjustment.clone();
            let dragging = Rc::clone(&dragging);
            let settle_rest = Rc::clone(&settle_rest);
            gesture.connect_drag_end(move |_, offset_x, offset_y| {
                let (was_dragging, start_offset) = {
                    let mut s = state.borrow_mut();
                    let was = s.dragging;
                    let start = s.start_offset;
                    s.down = false;
                    s.dragging = false;
                    s.pressed_button = None;
                    (was, start)
                };
                if !was_dragging {
                    return;
                }
                if live.get() {
                    let primary = if horizontal { offset_x } else { offset_y };
                    let upper = (adjustment.upper() - adjustment.page_size()).max(0.0);
                    let next = (start_offset - primary).clamp(adjustment.lower(), upper);
                    adjustment.set_value(next);
                }
                dragging.set(false);
                if live.get() {
                    settle_rest(true);
                }
            });
        }
        {
            let cancel = Rc::clone(&cancel);
            gesture.connect_cancel(move |_, _| cancel());
        }
        {
            let cancel = Rc::clone(&cancel);
            gesture.connect_sequence_state_changed(move |_, _, seq_state| {
                if seq_state == gtk::EventSequenceState::Denied {
                    cancel();
                }
            });
        }
        view.add_controller(gesture);
        {
            let cancel = Rc::clone(&cancel);
            view.connect_unmap(move |_| cancel());
        }
        on_cleanup(move || {
            live.set(false);
            cancel();
        });
    }
    // The first display starts at the field's item, without a nudge, and
    // the item stays at the center when the margins change. Both wait for
    // the layout: each time the scroll range changes, the margins are
    // checked first, and the item is placed once they hold.
    let at_item: Rc<dyn Fn()> = {
        let scope = Rc::clone(scope);
        let offset_of = Rc::clone(&offset_of);
        let scroll_to = Rc::clone(&scroll_to);
        let first = ctx.clone();
        let rest_offset = Rc::clone(&rest_offset);
        let adjustment = adjustment.clone();
        Rc::new(move || {
            let Some(field) = position else { return };
            let key = first.peek(field);
            if let Some(offset) = scope
                .items()
                .into_iter()
                .find(|(candidate, _)| *candidate == key)
                .and_then(|(_, item)| offset_of(&item))
            {
                scroll_to(offset, false, None);
                rest_offset.set(adjustment.value());
            } else if let Some(item) = scope.revealed(&key) {
                // A row of a grid not built yet, once it is laid out.
                let (offset_of, scroll_to, rest_offset, adjustment) = (
                    Rc::clone(&offset_of),
                    Rc::clone(&scroll_to),
                    Rc::clone(&rest_offset),
                    adjustment.clone(),
                );
                let item = item.downgrade();
                glib::timeout_add_local_once(std::time::Duration::from_millis(40), move || {
                    if let Some(offset) = item.upgrade().and_then(|item| offset_of(&item)) {
                        scroll_to(offset, false, None);
                        rest_offset.set(adjustment.value());
                    }
                });
            }
        })
    };
    let moved_margins = Rc::new(Cell::new(false));
    let settle: Rc<dyn Fn()> = Rc::new(move || {
        if adjustment.page_size() <= 0.0 {
            return;
        }
        if let Some(margins) = &margins
            && margins()
        {
            moved_margins.set(true);
            return;
        }
        if !placed.get() {
            at_item();
            placed.set(true);
        } else if moved_margins.replace(false) {
            at_item();
        }
    });
    let changed = Rc::clone(&settle);
    view_adjustment(&view, horizontal).connect_changed(move |_| {
        let changed = Rc::clone(&changed);
        glib::idle_add_local_once(move || changed());
    });
    let items = Rc::clone(&settle);
    let watched = Rc::clone(scope);
    effect(move || {
        watched.changed.track();
        let items = Rc::clone(&items);
        glib::idle_add_local_once(move || items());
    });
    let mapped = Rc::clone(&settle);
    view.connect_map(move |_| {
        let mapped = Rc::clone(&mapped);
        glib::idle_add_local_once(move || mapped());
    });
}

fn view_adjustment(view: &gtk::ScrolledWindow, horizontal: bool) -> gtk::Adjustment {
    if horizontal {
        view.hadjustment()
    } else {
        view.vadjustment()
    }
}

/// Target scroll offset and item key for one page step forward (`forward == true`)
/// or backward (`forward == false`) from `origin_offset` within `viewport`.
fn scroll_page_target(
    items: &[(f64, f64, Value)],
    origin_offset: f64,
    viewport: f64,
    max_offset: f64,
    forward: bool,
) -> Option<(f64, Option<Value>)> {
    const EPS: f64 = 2.0;
    if viewport <= 0.0 || max_offset <= 0.0 {
        return None;
    }
    if items.is_empty() {
        let target = if forward {
            (origin_offset + viewport).min(max_offset)
        } else {
            (origin_offset - viewport).max(0.0)
        };
        return Some((target, None));
    }
    if forward {
        let Some(i) = items
            .iter()
            .position(|(_, end, _)| *end - origin_offset > viewport + EPS)
        else {
            return Some((max_offset, Some(items.last()?.2.clone())));
        };
        let target = if items[i].0 - origin_offset <= EPS && i + 1 < items.len() {
            i + 1
        } else {
            i
        };
        let mut next = items[target].0.clamp(0.0, max_offset);
        if next <= origin_offset + EPS && origin_offset < max_offset - EPS {
            next = (origin_offset + viewport).min(max_offset);
        }
        Some((next, Some(items[target].2.clone())))
    } else {
        if origin_offset <= EPS {
            return Some((0.0, Some(items[0].2.clone())));
        }
        let cur = items
            .iter()
            .position(|(start, _, _)| *start - origin_offset >= -EPS)
            .unwrap_or(items.len());
        if cur == 0 {
            return Some((0.0, Some(items[0].2.clone())));
        }
        let anchor_right = cur - 1;
        let mut k = anchor_right;
        for cand in (0..=anchor_right).rev() {
            let left = if cand == 0 { 0.0 } else { items[cand].0 };
            if items[anchor_right].1 - left <= viewport + EPS {
                k = cand;
            } else {
                break;
            }
        }
        let mut next = if k == 0 {
            0.0
        } else {
            items[k].0.clamp(0.0, max_offset)
        };
        if next >= origin_offset - EPS && origin_offset > EPS {
            next = (origin_offset - viewport).max(0.0);
        }
        Some((next, Some(items[k].2.clone())))
    }
}

// MARK: - Pictures from state

/// Hard upper bound on either decoded pixel dimension (1× physical pixel cap).
const MAX_DECODE_SIDE_PX: f64 = 1920.0;
/// Maximum concurrent off-thread image decodes.
const MAX_CONCURRENT_DECODES: usize = 4;
/// Delay before releasing a `RuntimeImage`'s decoded `Paintable` after unmap.
const UNMAP_RELEASE_DELAY_MS: u64 = 180;

/// The pixels a picture from state is decoded at: 1× the physical pixels its
/// frame covers at the display's scale (strict downsample-only, capped at
/// `1920 px` per side), each side `None` when it follows the picture.
#[derive(Clone, Copy, PartialEq)]
struct DecodeBox {
    width: Option<f64>,
    height: Option<f64>,
    cover: bool,
}

impl DecodeBox {
    fn pixels_for_side(points: Option<f64>, decode_max: Option<f64>, scale: f64) -> Option<f64> {
        let capped = match (points.filter(|p| *p > 0.0), decode_max.filter(|m| *m > 0.0)) {
            (Some(s), Some(m)) => Some(s.min(m)),
            (Some(s), None) => Some(s),
            (None, Some(m)) => Some(m),
            (None, None) => None,
        };
        capped.map(|points| {
            (points * scale.max(1.0))
                .ceil()
                .clamp(1.0, MAX_DECODE_SIDE_PX)
        })
    }

    fn new(
        ctx: &Ctx,
        width: &Option<Num>,
        height: &Option<Num>,
        animated: bool,
        decode_max: Option<f64>,
        fit: gtk::ContentFit,
    ) -> Self {
        let scale = gtk::gdk::Display::default()
            .map(|display| {
                let monitors = display.monitors();
                (0..monitors.n_items())
                    .filter_map(|index| monitors.item(index).and_downcast::<gtk::gdk::Monitor>())
                    .map(|monitor| monitor.scale())
                    .fold(1.0, f64::max)
            })
            .unwrap_or(1.0);
        let pixels = |side: &Option<Num>| {
            let base = match side {
                Some(Num::Fixed(points)) if *points > 0.0 => Some(*points),
                Some(num) if !animated => Some(num.peek(ctx)).filter(|points| *points > 0.0),
                _ => None,
            };
            Self::pixels_for_side(base, decode_max, scale)
        };
        Self {
            width: pixels(width),
            height: pixels(height),
            cover: fit != gtk::ContentFit::Contain && fit != gtk::ContentFit::ScaleDown,
        }
    }

    /// The size to decode a picture of `width` × `height` at: strict
    /// downsample-only (never larger than source) and hard-capped at `1920 px`
    /// on either edge even when no explicit display box was declared.
    fn size_for(self, width: i32, height: i32) -> Option<(i32, i32)> {
        let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let cap_scale = (MAX_DECODE_SIDE_PX / w).min(MAX_DECODE_SIDE_PX / h);
        let box_scale = match (self.width, self.height) {
            (Some(bw), Some(bh)) if self.cover => Some((bw / w).max(bh / h)),
            (Some(bw), Some(bh)) => Some((bw / w).min(bh / h)),
            (Some(bw), None) => Some(bw / w),
            (None, Some(bh)) => Some(bh / h),
            (None, None) => None,
        };
        let scale = match box_scale {
            Some(s) => s.min(cap_scale),
            None => cap_scale,
        };
        (scale < 1.0).then(|| {
            (
                (w * scale).round().clamp(1.0, MAX_DECODE_SIDE_PX) as i32,
                (h * scale).round().clamp(1.0, MAX_DECODE_SIDE_PX) as i32,
            )
        })
    }

    fn max_side(self) -> Option<i32> {
        let side = match (self.width, self.height) {
            (Some(w), Some(h)) => w.max(h),
            (Some(w), None) => w,
            (None, Some(h)) => h,
            (None, None) => MAX_DECODE_SIDE_PX,
        };
        if side.is_finite() && side >= 1.0 {
            Some(side.ceil().min(MAX_DECODE_SIDE_PX) as i32)
        } else {
            Some(MAX_DECODE_SIDE_PX as i32)
        }
    }

    fn key(self) -> (u32, u32, bool) {
        let side = |pixels: Option<f64>| pixels.map_or(0, |pixels| pixels as u32);
        (side(self.width), side(self.height), self.cover)
    }
}

/// Pictures from state already decoded, by URL, decoding size and
/// quantized static blur, the most recently shown last; at most
/// `TEXTURE_CACHE_BYTES` of pixels.
type TextureKey = (String, (u32, u32, bool), u32);

fn texture_key(url: &str, wanted: DecodeBox, blur: f64) -> TextureKey {
    let quantized = if blur >= 0.2 && blur.is_finite() {
        (blur * 10.0).round() as u32
    } else {
        0
    };
    (url.to_string(), wanted.key(), quantized)
}

struct DecodeLimiter {
    active: usize,
    next_waiter_id: u64,
    waiters: std::collections::VecDeque<(u64, std::task::Waker)>,
}

impl DecodeLimiter {
    const fn new() -> Self {
        Self {
            active: 0,
            next_waiter_id: 1,
            waiters: std::collections::VecDeque::new(),
        }
    }

    fn try_acquire(&mut self, waiter_id: &mut Option<u64>, waker: &std::task::Waker) -> bool {
        if self.active < MAX_CONCURRENT_DECODES {
            if let Some(id) = waiter_id.take() {
                self.remove_waiter(id);
            }
            self.active += 1;
            return true;
        }
        if let Some(id) = *waiter_id {
            if let Some((_, existing)) = self.waiters.iter_mut().find(|(wid, _)| *wid == id) {
                if !existing.will_wake(waker) {
                    *existing = waker.clone();
                }
                return false;
            }
            // Waiter was woken earlier but another task grabbed the slot first;
            // re-queue with the same id at the front to preserve fairness.
            self.waiters.push_front((id, waker.clone()));
            return false;
        }
        let id = self.next_waiter_id;
        self.next_waiter_id = self.next_waiter_id.wrapping_add(1).max(1);
        *waiter_id = Some(id);
        self.waiters.push_back((id, waker.clone()));
        false
    }

    fn release_one(&mut self) -> Option<std::task::Waker> {
        self.active = self.active.saturating_sub(1);
        self.waiters.pop_front().map(|(_, w)| w)
    }

    fn cancel_waiter(&mut self, id: u64) -> Option<std::task::Waker> {
        self.remove_waiter(id);
        // If this waiter had already been woken by `release_one` and was
        // dropped before re-polling, hand the open permit slot to the next
        // live waiter so the queue can never stall.
        if self.active < MAX_CONCURRENT_DECODES {
            self.waiters.pop_front().map(|(_, w)| w)
        } else {
            None
        }
    }

    fn remove_waiter(&mut self, id: u64) {
        if let Some(pos) = self.waiters.iter().position(|(wid, _)| *wid == id) {
            self.waiters.remove(pos);
        }
    }
}

struct DecodePermit;

impl Drop for DecodePermit {
    fn drop(&mut self) {
        let next = DECODE_LIMITER.with(|lim| lim.borrow_mut().release_one());
        if let Some(waker) = next {
            waker.wake();
        }
    }
}

struct AcquireDecodePermit {
    waiter_id: Option<u64>,
}

impl std::future::Future for AcquireDecodePermit {
    type Output = DecodePermit;

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let acquired = DECODE_LIMITER.with(|lim| {
            lim.borrow_mut()
                .try_acquire(&mut self.waiter_id, cx.waker())
        });
        if acquired {
            std::task::Poll::Ready(DecodePermit)
        } else {
            std::task::Poll::Pending
        }
    }
}

impl Drop for AcquireDecodePermit {
    fn drop(&mut self) {
        if let Some(id) = self.waiter_id.take() {
            let next = DECODE_LIMITER.with(|lim| lim.borrow_mut().cancel_waiter(id));
            if let Some(waker) = next {
                waker.wake();
            }
        }
    }
}

fn acquire_decode_permit() -> AcquireDecodePermit {
    AcquireDecodePermit { waiter_id: None }
}

thread_local! {
    static TEXTURES: RefCell<std::collections::VecDeque<(TextureKey, gtk::gdk::Texture, usize)>> =
        const { RefCell::new(std::collections::VecDeque::new()) };
    static DECODE_LIMITER: RefCell<DecodeLimiter> = const { RefCell::new(DecodeLimiter::new()) };
}

const TEXTURE_CACHE_BYTES: usize = 12 << 20;
const TEXTURE_CACHE_IDLE_BYTES: usize = 4 << 20;

fn cached_texture(key: &TextureKey) -> Option<gtk::gdk::Texture> {
    TEXTURES.with(|cache| {
        let mut cache = cache.borrow_mut();
        let index = cache.iter().position(|(known, ..)| known == key)?;
        let entry = cache.remove(index)?;
        let texture = entry.1.clone();
        cache.push_back(entry);
        Some(texture)
    })
}

fn cache_texture(key: TextureKey, texture: &gtk::gdk::Texture) {
    let bytes = texture.width().max(0) as usize * texture.height().max(0) as usize * 4;
    if bytes > TEXTURE_CACHE_BYTES {
        return;
    }
    TEXTURES.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.retain(|(known, ..)| *known != key);
        cache.push_back((key, texture.clone(), bytes));
        let mut total: usize = cache.iter().map(|(.., bytes)| bytes).sum();
        while total > TEXTURE_CACHE_BYTES && cache.len() > 1 {
            if let Some((.., bytes)) = cache.pop_front() {
                total -= bytes;
            }
        }
    });
}

/// Shrink the decoded texture LRU to the idle budget (4 MiB).
pub(crate) fn trim_texture_cache_idle() {
    TEXTURES.with(|cache| {
        let mut cache = cache.borrow_mut();
        let mut total: usize = cache.iter().map(|(.., bytes)| bytes).sum();
        while total > TEXTURE_CACHE_IDLE_BYTES {
            let Some((.., bytes)) = cache.pop_front() else {
                break;
            };
            total = total.saturating_sub(bytes);
        }
    });
}

/// 3-pass separable box blur approximating a Gaussian of `sigma` pixels
/// over premultiplied RGBA `pixels`, clamping at image edges.
fn blur_premultiplied_rgba(pixels: &mut [u8], width: usize, height: usize, sigma: f32) {
    if sigma < 0.2 || width == 0 || height == 0 || pixels.len() != width * height * 4 {
        return;
    }
    let mut lower = (4.0 * sigma * sigma + 1.0).sqrt().floor() as i64;
    if lower % 2 == 0 {
        lower -= 1;
    }
    let lower = lower.max(1) as usize;
    let upper = lower + 2;
    let lf = lower as f32;
    let m = ((12.0 * sigma * sigma - 3.0 * lf * lf - 12.0 * lf - 9.0) / (-4.0 * lf - 4.0)).round()
        as i64;
    let boxes = [0i64, 1, 2].map(|i| if i < m { lower } else { upper });

    let mut a: Vec<[f32; 4]> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            [
                f32::from(p[0]),
                f32::from(p[1]),
                f32::from(p[2]),
                f32::from(p[3]),
            ]
        })
        .collect();
    let mut b = vec![[0.0f32; 4]; a.len()];
    let pass = |from: &[[f32; 4]],
                to: &mut [[f32; 4]],
                lines: usize,
                len: usize,
                along: usize,
                across: usize,
                bw: usize| {
        let r = bw / 2;
        let scale = 1.0 / bw as f32;
        for line in 0..lines {
            let base = line * across;
            let mut sum = [0.0f32; 4];
            for d in -(r as isize)..=(r as isize) {
                let p = from[base + d.clamp(0, len as isize - 1) as usize * along];
                for k in 0..4 {
                    sum[k] += p[k];
                }
            }
            for i in 0..len {
                to[base + i * along] = sum.map(|v| v * scale);
                let enter = from[base + (i + r + 1).min(len - 1) * along];
                let leave = from[base + i.saturating_sub(r) * along];
                for k in 0..4 {
                    sum[k] += enter[k] - leave[k];
                }
            }
        }
    };
    for bw in boxes {
        if bw <= 1 {
            continue;
        }
        pass(&a, &mut b, height, width, 1, width, bw);
        pass(&b, &mut a, width, height, width, 1, bw);
    }
    for (src, dst) in a.iter().zip(pixels.as_chunks_mut::<4>().0) {
        for k in 0..4 {
            dst[k] = src[k].round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Convert a declared point blur radius to pixel sigma for a decoded
/// `width` × `height` bitmap.
pub(crate) fn blur_sigma(
    blur: f64,
    width: i32,
    height: i32,
    display_w: Option<f64>,
    display_h: Option<f64>,
) -> f32 {
    if !blur.is_finite() || blur < 0.2 || width <= 0 || height <= 0 {
        return 0.0;
    }
    let scale = match (display_w, display_h) {
        (Some(dw), Some(dh)) if dw > 0.0 && dh > 0.0 => {
            (f64::from(width) / dw).max(f64::from(height) / dh)
        }
        (Some(dw), _) if dw > 0.0 => f64::from(width) / dw,
        (_, Some(dh)) if dh > 0.0 => f64::from(height) / dh,
        _ => {
            let longer = f64::from(width.max(height));
            return (blur * (longer / 960.0)).clamp(1.0, (longer * 0.25).max(1.0)) as f32;
        }
    };
    (blur * scale) as f32
}

/// Decode `bytes` at the size `wanted` asks for, upright, into a texture
/// of premultiplied RGBA (optionally blurred). Runs off the interface thread.
fn decode_texture(
    bytes: &glib::Bytes,
    wanted: DecodeBox,
    blur: f64,
    display: (Option<f64>, Option<f64>),
) -> Option<gtk::gdk::Texture> {
    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.connect_size_prepared(move |loader, width, height| {
        if let Some((w, h)) = wanted.size_for(width, height) {
            loader.set_size(w, h);
        }
    });
    let written = loader.write_bytes(bytes);
    let closed = loader.close();
    written.and(closed).ok()?;
    let pixbuf = loader.pixbuf()?;
    let upright = pixbuf.apply_embedded_orientation().unwrap_or(pixbuf);
    let sigma = blur_sigma(
        blur,
        upright.width(),
        upright.height(),
        display.0,
        display.1,
    );
    premultiplied_texture_blurred(&upright, sigma)
}

/// The picture of `pixbuf` as a texture of premultiplied RGBA, which the
/// renderer uploads as it is. A texture made from the pixbuf itself keeps
/// its three-byte RGB (gdk-pixbuf's JPEG), which GTK converts pixel by
/// pixel on the interface thread when it uploads it.
pub(crate) fn premultiplied_texture(pixbuf: &gtk::gdk_pixbuf::Pixbuf) -> Option<gtk::gdk::Texture> {
    premultiplied_texture_blurred(pixbuf, 0.0)
}

pub(crate) fn premultiplied_texture_blurred(
    pixbuf: &gtk::gdk_pixbuf::Pixbuf,
    sigma: f32,
) -> Option<gtk::gdk::Texture> {
    let (width, height) = (pixbuf.width(), pixbuf.height());
    let (channels, stride) = (pixbuf.n_channels() as usize, pixbuf.rowstride() as usize);
    let alpha = pixbuf.has_alpha();
    let source = pixbuf.read_pixel_bytes();
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for row in 0..height as usize {
        let line = source.get(row * stride..)?;
        for pixel in line.chunks(channels).take(width as usize) {
            if alpha && pixel.len() >= 4 {
                let a = u16::from(pixel[3]);
                let times = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
                pixels.extend_from_slice(&[
                    times(pixel[0]),
                    times(pixel[1]),
                    times(pixel[2]),
                    pixel[3],
                ]);
            } else if pixel.len() >= 3 {
                pixels.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
        }
    }
    if pixels.len() != width as usize * height as usize * 4 {
        return None;
    }
    if sigma >= 0.2 {
        blur_premultiplied_rgba(&mut pixels, width as usize, height as usize, sigma);
    }
    Some(
        gtk::gdk::MemoryTexture::new(
            width,
            height,
            gtk::gdk::MemoryFormat::R8g8b8a8Premultiplied,
            &glib::Bytes::from_owned(pixels),
            width as usize * 4,
        )
        .upcast(),
    )
}

/// A texture read from a `file://` or http(s) URL and decoded in the
/// background at the size `wanted` asks for, once it comes.
pub(crate) async fn load_avatar_texture(url: &str, size: f64) -> Option<gtk::gdk::Texture> {
    load_texture(
        url,
        DecodeBox {
            width: Some(size),
            height: Some(size),
            cover: true,
        },
        0.0,
        (None, None),
        crate::pictures::Priority::Normal,
    )
    .await
}

async fn load_texture(
    url: &str,
    wanted: DecodeBox,
    blur: f64,
    display: (Option<f64>, Option<f64>),
    priority: crate::pictures::Priority,
) -> Option<gtk::gdk::Texture> {
    let key = texture_key(url, wanted, blur);
    if let Some(texture) = cached_texture(&key) {
        return Some(texture);
    }
    let texture = crate::pictures::picture_with_priority(url, priority, async |bytes| {
        let _permit = acquire_decode_permit().await;
        gio::spawn_blocking(move || decode_texture(&bytes, wanted, blur, display))
            .await
            .ok()
            .flatten()
    })
    .await?;
    cache_texture(key, &texture);
    Some(texture)
}

const MAX_ANIMATED_FRAMES: usize = 160;
const MAX_ANIMATED_BYTES: usize = 32 << 20;

/// Counts image descriptor frames in a GIF87a/GIF89a stream (capped at
/// `MAX_ANIMATED_FRAMES`). Returns 0 for non-GIF or malformed data.
fn count_gif_frames(bytes: &[u8]) -> usize {
    if bytes.len() < 14 || (&bytes[..6] != b"GIF87a" && &bytes[..6] != b"GIF89a") {
        return 0;
    }
    let mut pos = 13usize;
    if bytes[10] & 0x80 != 0 {
        let gct = 3usize << ((bytes[10] & 0x07) + 1);
        pos = pos.saturating_add(gct);
        if pos > bytes.len() {
            return 0;
        }
    }
    let mut frames = 0usize;
    while pos < bytes.len() {
        let intro = bytes[pos];
        pos += 1;
        match intro {
            0x3B => break,
            0x21 => {
                if pos >= bytes.len() {
                    break;
                }
                pos += 1;
                while pos < bytes.len() {
                    let len = usize::from(bytes[pos]);
                    pos += 1;
                    if len == 0 {
                        break;
                    }
                    if pos.saturating_add(len) > bytes.len() {
                        return frames;
                    }
                    pos += len;
                }
            }
            0x2C => {
                frames += 1;
                if frames >= MAX_ANIMATED_FRAMES {
                    return frames;
                }
                if pos + 9 > bytes.len() {
                    break;
                }
                let packed = bytes[pos + 8];
                pos += 9;
                if packed & 0x80 != 0 {
                    let lct = 3usize << ((packed & 0x07) + 1);
                    if pos.saturating_add(lct) > bytes.len() {
                        break;
                    }
                    pos += lct;
                }
                if pos >= bytes.len() {
                    break;
                }
                pos += 1;
                while pos < bytes.len() {
                    let len = usize::from(bytes[pos]);
                    pos += 1;
                    if len == 0 {
                        break;
                    }
                    if pos.saturating_add(len) > bytes.len() {
                        return frames;
                    }
                    pos += len;
                }
            }
            _ => break,
        }
    }
    frames
}

/// Decodes a multi-frame GIF into premultiplied RGBA textures with per-frame
/// delays in milliseconds. Returns `None` for single-frame or non-GIF data.
fn decode_animated_gif_frames(
    bytes: &glib::Bytes,
    wanted: DecodeBox,
) -> Option<Vec<(gtk::gdk::Texture, u32)>> {
    let frame_count = count_gif_frames(bytes.as_ref());
    if frame_count <= 1 {
        return None;
    }
    let target_frames = frame_count.min(MAX_ANIMATED_FRAMES);
    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.connect_size_prepared(move |loader, width, height| {
        let (mut w, mut h) = wanted.size_for(width, height).unwrap_or((width, height));
        let per_frame = (w.max(1) as usize)
            .saturating_mul(h.max(1) as usize)
            .saturating_mul(4);
        let est_total = per_frame.saturating_mul(target_frames);
        if est_total > MAX_ANIMATED_BYTES {
            let scale = (MAX_ANIMATED_BYTES as f64 / est_total as f64).sqrt();
            w = (f64::from(w) * scale).floor().max(1.0) as i32;
            h = (f64::from(h) * scale).floor().max(1.0) as i32;
            loader.set_size(w, h);
        } else if (w, h) != (width, height) {
            loader.set_size(w, h);
        }
    });
    let written = loader.write_bytes(bytes);
    let closed = loader.close();
    written.and(closed).ok()?;
    let anim = loader.animation()?;
    if anim.is_static_image() {
        return None;
    }
    let mut cursor = std::time::SystemTime::UNIX_EPOCH;
    let iter = anim.iter(Some(cursor));
    let mut frames = Vec::with_capacity(target_frames);
    let mut total_bytes = 0usize;
    for idx in 0..target_frames {
        let pixbuf = iter.pixbuf();
        let texture = premultiplied_texture(&pixbuf)?;
        let raw_delay = iter.delay_time();
        let delay_ms = match raw_delay {
            Some(d) => {
                let ms = d.as_millis().min(u128::from(u32::MAX)) as u32;
                if ms < 11 { 100 } else { ms }
            }
            None => 100,
        };
        let frame_bytes = (texture.width().max(1) as usize)
            .saturating_mul(texture.height().max(1) as usize)
            .saturating_mul(4);
        if !frames.is_empty() && total_bytes.saturating_add(frame_bytes) > MAX_ANIMATED_BYTES {
            break;
        }
        total_bytes = total_bytes.saturating_add(frame_bytes);
        frames.push((texture, delay_ms));
        let Some(step) = raw_delay else {
            break;
        };
        if idx + 1 < target_frames {
            cursor += step.max(Duration::from_millis(1));
            iter.advance(cursor);
        }
    }
    (frames.len() > 1).then_some(frames)
}

/// Decodes a multi-frame WebP into premultiplied RGBA textures with per-frame
/// delays in milliseconds. Returns `None` for single-frame or non-WebP data.
fn decode_animated_webp_frames(
    bytes: &[u8],
    max_pixels: Option<i32>,
) -> Option<Vec<(gtk::gdk::Texture, u32)>> {
    let max_side = max_pixels
        .and_then(|p| u32::try_from(p).ok())
        .filter(|&p| p > 0);
    let animated = bern_image::decode_animated_webp(
        bytes,
        max_side,
        MAX_ANIMATED_FRAMES,
        MAX_ANIMATED_BYTES,
        bern_image::PixelFormat::RgbaPremul,
    )?;
    let width = i32::try_from(animated.width).ok()?;
    let height = i32::try_from(animated.height).ok()?;
    let stride = (animated.width as usize).checked_mul(4)?;
    let expected_len = stride.checked_mul(animated.height as usize)?;
    let mut frames = Vec::with_capacity(animated.frames.len());
    for frame in animated.frames {
        if frame.pixels.len() != expected_len {
            return None;
        }
        let texture: gtk::gdk::Texture = gtk::gdk::MemoryTexture::new(
            width,
            height,
            gtk::gdk::MemoryFormat::R8g8b8a8Premultiplied,
            &glib::Bytes::from_owned(frame.pixels),
            stride,
        )
        .upcast();
        frames.push((texture, frame.delay_ms));
    }
    (frames.len() > 1).then_some(frames)
}

mod animated_paintable {
    use gtk::gdk;
    use gtk::gdk::subclass::prelude::*;
    use gtk::glib;
    use gtk::prelude::*;
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    #[derive(Default)]
    pub struct AnimatedPaintable {
        pub frames: RefCell<Vec<(gdk::Texture, u32)>>,
        pub index: Cell<usize>,
        pub timer: RefCell<Option<glib::SourceId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AnimatedPaintable {
        const NAME: &'static str = "BernAnimatedPaintable";
        type Type = super::AnimatedPaintable;
        type ParentType = glib::Object;
        type Interfaces = (gdk::Paintable,);
    }

    impl ObjectImpl for AnimatedPaintable {
        fn dispose(&self) {
            if let Some(source) = self.timer.borrow_mut().take() {
                source.remove();
            }
        }
    }

    impl PaintableImpl for AnimatedPaintable {
        fn current_image(&self) -> gdk::Paintable {
            let frames = self.frames.borrow();
            let idx = self.index.get().min(frames.len().saturating_sub(1));
            if let Some((tex, _)) = frames.get(idx) {
                return tex.clone().upcast();
            }
            gdk::Paintable::new_empty(0, 0)
        }

        fn flags(&self) -> gdk::PaintableFlags {
            gdk::PaintableFlags::STATIC_SIZE
        }

        fn intrinsic_width(&self) -> i32 {
            self.frames
                .borrow()
                .first()
                .map(|(tex, _)| tex.width())
                .unwrap_or(0)
        }

        fn intrinsic_height(&self) -> i32 {
            self.frames
                .borrow()
                .first()
                .map(|(tex, _)| tex.height())
                .unwrap_or(0)
        }

        fn intrinsic_aspect_ratio(&self) -> f64 {
            let frames = self.frames.borrow();
            let Some((tex, _)) = frames.first() else {
                return 0.0;
            };
            let (w, h) = (tex.width(), tex.height());
            if w > 0 && h > 0 {
                f64::from(w) / f64::from(h)
            } else {
                0.0
            }
        }

        fn snapshot(&self, snapshot: &gdk::Snapshot, width: f64, height: f64) {
            let frames = self.frames.borrow();
            let idx = self.index.get().min(frames.len().saturating_sub(1));
            if let Some((tex, _)) = frames.get(idx) {
                tex.snapshot(snapshot, width, height);
            }
        }
    }

    pub fn schedule_next(paintable: &super::AnimatedPaintable) {
        if crate::motion::reduced() {
            return;
        }
        let delay_ms = {
            let imp = paintable.imp();
            let frames = imp.frames.borrow();
            if frames.len() <= 1 {
                return;
            }
            let idx = imp.index.get().min(frames.len() - 1);
            frames[idx].1.max(11)
        };
        let weak = paintable.downgrade();
        let id =
            glib::timeout_add_local_once(Duration::from_millis(u64::from(delay_ms)), move || {
                let Some(this) = weak.upgrade() else {
                    return;
                };
                let imp = this.imp();
                imp.timer.borrow_mut().take();
                let count = imp.frames.borrow().len();
                if count <= 1 || crate::motion::reduced() {
                    return;
                }
                imp.index.set((imp.index.get() + 1) % count);
                this.invalidate_contents();
                schedule_next(&this);
            });
        if let Some(old) = paintable.imp().timer.borrow_mut().replace(id) {
            old.remove();
        }
    }
}

glib::wrapper! {
    pub struct AnimatedPaintable(ObjectSubclass<animated_paintable::AnimatedPaintable>)
        @implements gtk::gdk::Paintable;
}

impl AnimatedPaintable {
    pub(crate) fn new(frames: Vec<(gtk::gdk::Texture, u32)>) -> Self {
        use gtk::subclass::prelude::ObjectSubclassIsExt;
        let obj: Self = glib::Object::new();
        *obj.imp().frames.borrow_mut() = frames;
        animated_paintable::schedule_next(&obj);
        obj
    }
}

/// Reads a declared multi-frame GIF or animated WebP file into an
/// `AnimatedPaintable`. Returns `None` immediately for static or unsupported
/// files.
pub(crate) fn read_animated_gif_file(
    path: &std::path::Path,
    pixels: Option<i32>,
) -> Option<gtk::gdk::Paintable> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; 32];
    let mut read = 0usize;
    while read < header.len() {
        match file.read(&mut header[read..]) {
            Ok(0) => break,
            Ok(n) => read += n,
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    let prefix = &header[..read];
    let is_gif = prefix.len() >= 6 && (&prefix[..6] == b"GIF87a" || &prefix[..6] == b"GIF89a");
    let is_webp = bern_image::is_animated_webp(prefix);
    if !is_gif && !is_webp {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let frames = if is_gif {
        if count_gif_frames(&data) <= 1 {
            return None;
        }
        let wanted = DecodeBox {
            width: pixels.map(f64::from),
            height: pixels.map(f64::from),
            cover: false,
        };
        decode_animated_gif_frames(&glib::Bytes::from_owned(data), wanted)?
    } else {
        decode_animated_webp_frames(&data, pixels)?
    };
    Some(AnimatedPaintable::new(frames).upcast())
}

enum DecodedPicture {
    Static(gtk::gdk::Texture),
    Animated(Vec<(gtk::gdk::Texture, u32)>),
}

async fn load_paintable(
    url: &str,
    wanted: DecodeBox,
    blur: f64,
    display: (Option<f64>, Option<f64>),
    priority: crate::pictures::Priority,
) -> Option<gtk::gdk::Paintable> {
    let key = texture_key(url, wanted, blur);
    if let Some(texture) = cached_texture(&key) {
        return Some(texture.upcast());
    }
    let decoded = crate::pictures::picture_with_priority(url, priority, async |bytes| {
        let _permit = acquire_decode_permit().await;
        gio::spawn_blocking(move || {
            if blur < 0.2 {
                if let Some(frames) = decode_animated_gif_frames(&bytes, wanted) {
                    return Some(DecodedPicture::Animated(frames));
                }
                if let Some(frames) = decode_animated_webp_frames(bytes.as_ref(), wanted.max_side())
                {
                    return Some(DecodedPicture::Animated(frames));
                }
            }
            decode_texture(&bytes, wanted, blur, display).map(DecodedPicture::Static)
        })
        .await
        .ok()
        .flatten()
    })
    .await?;
    match decoded {
        DecodedPicture::Static(texture) => {
            cache_texture(key, &texture);
            Some(texture.upcast())
        }
        DecodedPicture::Animated(frames) => Some(AnimatedPaintable::new(frames).upcast()),
    }
}

/// Shows a paintable read in the background, or none.
type ShowPaintable = Rc<dyn Fn(Option<&gtk::gdk::Paintable>)>;

pub struct RuntimeImageProps {
    pub url: Get,
    pub label: Option<Str>,
    pub width: Option<Num>,
    pub height: Option<Num>,
    pub fit: Option<&'static str>,
    pub animate: Option<Curve>,
    pub corner: Option<Num>,
    pub template: bool,
    pub aspect: Option<f64>,
    pub decode_max: Option<f64>,
    pub saturation: Option<Num>,
    pub placeholder: Option<Build>,
    pub blur: f64,
}

/// A picture from a `MediaSource` in state: a file the user chose or an
/// http(s) URL, read in the background; nothing while the state has none.
/// With one side given, the other follows the picture.
#[allow(non_snake_case)]
pub fn RuntimeImage(p: &Parent, ctx: &Ctx, props: RuntimeImageProps) {
    let fit = crate::widgets::content_fit(props.fit);
    let decoded_at = DecodeBox::new(
        ctx,
        &props.width,
        &props.height,
        props.animate.is_some(),
        props.decode_max,
        fit,
    );
    // What shows the picture: a picture, or a template drawn in the
    // foreground color.
    let (picture, show): (gtk::Widget, ShowPaintable) = if props.template {
        let template = crate::picture::Template::new(fit);
        let shown = template.clone();
        (
            template.upcast(),
            Rc::new(move |paintable| shown.set_paintable(paintable)),
        )
    } else {
        let picture = gtk::Picture::new();
        picture.set_can_shrink(true);
        picture.set_content_fit(fit);
        let shown = picture.clone();
        (
            picture.upcast(),
            Rc::new(move |paintable| shown.set_paintable(paintable)),
        )
    };
    let covers = props.width.is_none() && props.height.is_none() && props.aspect.is_none();
    let fixed_width = (props.animate.is_none())
        .then(|| {
            props
                .width
                .as_ref()
                .map(|w| w.peek(ctx))
                .filter(|w| *w > 0.0)
        })
        .flatten();
    let fixed_height = (props.animate.is_none())
        .then(|| {
            props
                .height
                .as_ref()
                .map(|h| h.peek(ctx))
                .filter(|h| *h > 0.0)
        })
        .flatten();
    let display_box = (fixed_width, fixed_height);
    let priority = if covers || fixed_width.is_some_and(|w| w >= 180.0) {
        crate::pictures::Priority::High
    } else {
        crate::pictures::Priority::Normal
    };
    let placeholder: Option<gtk::Widget> = if let Some(build) = &props.placeholder {
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        holder.set_can_target(false);
        build(&Parent::of_box(&holder), ctx);
        if let Some(first) = holder.first_child() {
            if !first.compute_expand(gtk::Orientation::Horizontal) {
                holder.set_halign(gtk::Align::Center);
            }
            if !first.compute_expand(gtk::Orientation::Vertical) {
                holder.set_valign(gtk::Align::Center);
            }
        }
        holder.set_visible(false);
        Some(holder.upcast())
    } else if !covers {
        let ph = crate::skeleton::SkeletonWidget::media_placeholder();
        ph.set_visible(false);
        Some(ph.upcast())
    } else {
        None
    };
    let display: gtk::Widget = if let Some(ph) = &placeholder {
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&picture));
        overlay.add_overlay(ph);
        overlay.upcast()
    } else {
        picture.clone()
    };
    let ratio = Rc::new(Cell::new(props.aspect.unwrap_or(1.0)));
    let (outer, _, resize) = crate::widgets::framed(
        ctx,
        &display,
        crate::widgets::Sizing {
            width: &props.width,
            height: &props.height,
            animate: props.animate,
            corner: &props.corner,
            aspect: props.aspect,
            saturation: &props.saturation,
        },
        Rc::clone(&ratio),
    );
    match &props.label {
        Some(label) => {
            let text = bound_text(ctx, label);
            let described = picture.clone();
            effect(move || match described.downcast_ref::<gtk::Picture>() {
                Some(picture) => picture.set_alternative_text(Some(&text())),
                None => described.update_property(&[gtk::accessible::Property::Label(&text())]),
            });
        }
        None => picture.update_state(&[gtk::accessible::State::Hidden(true)]),
    }
    let has_custom_placeholder = props.placeholder.is_some();
    let fixed_ratio = props.aspect.is_some();
    // Shows what came, and tells whether anything is still to come.
    let shown = Rc::new(Cell::new(false));
    let loaded_url: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let generation = Rc::new(Cell::new(0u64));
    let present = {
        let shown = Rc::clone(&shown);
        Rc::new(move |paintable: Option<gtk::gdk::Paintable>| {
            if !fixed_ratio
                && let Some(paintable) = &paintable
                && paintable.intrinsic_width() > 0
                && paintable.intrinsic_height() > 0
            {
                ratio.set(
                    f64::from(paintable.intrinsic_width())
                        / f64::from(paintable.intrinsic_height()),
                );
            }
            shown.set(paintable.is_some());
            show(paintable.as_ref());
            resize();
        })
    };
    let fade_tick: Rc<RefCell<Option<gtk::TickCallbackId>>> = Rc::default();
    let cancel_fade = {
        let fade_tick = Rc::clone(&fade_tick);
        let picture = picture.clone();
        move || {
            if let Some(id) = fade_tick.borrow_mut().take() {
                id.remove();
            }
            picture.set_opacity(1.0);
        }
    };
    let current: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let loading: Rc<RefCell<Option<glib::JoinHandle<()>>>> = Rc::default();
    let stop = {
        let loading = Rc::clone(&loading);
        let placeholder = placeholder.clone();
        let cancel_fade = cancel_fade.clone();
        move || {
            if let Some(load) = loading.take() {
                load.abort();
            }
            cancel_fade();
            if let Some(ph) = &placeholder {
                ph.set_visible(false);
            }
        }
    };
    let blur = props.blur;
    let start = {
        let loading = Rc::clone(&loading);
        let stop = stop.clone();
        let present = Rc::clone(&present);
        let placeholder = placeholder.clone();
        let picture = picture.clone();
        let fade_tick = Rc::clone(&fade_tick);
        let shown = Rc::clone(&shown);
        let loaded_url = Rc::clone(&loaded_url);
        let generation = Rc::clone(&generation);
        move |url: String| {
            stop();
            let had_picture = shown.get();
            let expected_gen = generation.get().wrapping_add(1);
            generation.set(expected_gen);
            if !had_picture && let Some(ph) = &placeholder {
                ph.set_visible(true);
            }
            let present = Rc::clone(&present);
            let finished = Rc::clone(&loading);
            let placeholder = placeholder.clone();
            let picture = picture.clone();
            let fade_tick = Rc::clone(&fade_tick);
            let loaded_url = Rc::clone(&loaded_url);
            let generation = Rc::clone(&generation);
            let load = glib::spawn_future_local(async move {
                let paintable = load_paintable(&url, decoded_at, blur, display_box, priority).await;
                if generation.get() != expected_gen {
                    return;
                }
                finished.take();
                if let Some(ph) = &placeholder {
                    ph.set_visible(false);
                }
                if let Some(id) = fade_tick.borrow_mut().take() {
                    id.remove();
                }
                if let Some(paintable) = paintable {
                    *loaded_url.borrow_mut() = Some(url);
                    if had_picture || crate::motion::reduced() {
                        picture.set_opacity(1.0);
                        present(Some(paintable));
                    } else {
                        picture.set_opacity(0.0);
                        present(Some(paintable));
                        let started = Cell::new(None::<i64>);
                        let tick_slot = Rc::clone(&fade_tick);
                        let id = picture.add_tick_callback(move |w, clock| {
                            if crate::motion::reduced() {
                                w.set_opacity(1.0);
                                *tick_slot.borrow_mut() = None;
                                return glib::ControlFlow::Break;
                            }
                            let now = clock.frame_time();
                            let start = match started.get() {
                                Some(s) => s,
                                None => {
                                    started.set(Some(now));
                                    now
                                }
                            };
                            let t = (((now - start).max(0) as f64) * 1e-6 / 0.25).clamp(0.0, 1.0);
                            let eased = 1.0 - (1.0 - t).powi(3);
                            w.set_opacity(eased);
                            if t >= 1.0 {
                                *tick_slot.borrow_mut() = None;
                                glib::ControlFlow::Break
                            } else {
                                glib::ControlFlow::Continue
                            }
                        });
                        *fade_tick.borrow_mut() = Some(id);
                    }
                } else {
                    *loaded_url.borrow_mut() = None;
                    picture.set_opacity(1.0);
                    present(None);
                    if has_custom_placeholder && let Some(ph) = &placeholder {
                        ph.set_visible(true);
                    }
                }
            });
            *loading.borrow_mut() = Some(load);
        }
    };
    let at = ctx.clone();
    let hidden = outer.clone();
    let wanted = Rc::clone(&current);
    let begin = start.clone();
    let end = stop.clone();
    let loaded_on_change = Rc::clone(&loaded_url);
    let gen_on_change = Rc::clone(&generation);
    let present_on_change = Rc::clone(&present);
    let cancel_fade_on_change = cancel_fade.clone();
    effect(move || {
        let url = crate::media::url_of(&(props.url)(&at));
        untrack(|| {
            if *wanted.borrow() == url {
                return;
            }
            *wanted.borrow_mut() = url.clone();
            gen_on_change.set(gen_on_change.get().wrapping_add(1));
            hidden.set_visible(url.is_some());
            end();
            let Some(url) = url else {
                *loaded_on_change.borrow_mut() = None;
                present_on_change(None);
                return;
            };
            // Keep any previously shown texture visible while the new URL loads
            // (stale-while-revalidate) so switching sources never flashes blank.
            match cached_texture(&texture_key(&url, decoded_at, blur)) {
                Some(texture) => {
                    cancel_fade_on_change();
                    *loaded_on_change.borrow_mut() = Some(url);
                    present_on_change(Some(texture.upcast()));
                }
                None => begin(url),
            }
        });
    });
    // A view that leaves stops trying and releases its Paintable after a short
    // grace window so hidden/off-screen pages do not pin GPU/RAM textures; when
    // mapped again it restores immediately from the texture LRU or reloads.
    let release_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    let cancel_release = {
        let release_timer = Rc::clone(&release_timer);
        move || {
            if let Some(source) = release_timer.borrow_mut().take() {
                source.remove();
            }
        }
    };
    let release_surface = {
        let stop = stop.clone();
        let loaded_url = Rc::clone(&loaded_url);
        let present = Rc::clone(&present);
        let generation = Rc::clone(&generation);
        move || {
            generation.set(generation.get().wrapping_add(1));
            stop();
            if loaded_url.borrow_mut().take().is_some() {
                present(None);
            }
        }
    };
    let restore_surface = {
        let loaded_url = Rc::clone(&loaded_url);
        let current = Rc::clone(&current);
        let loading = Rc::clone(&loading);
        let cancel_fade = cancel_fade.clone();
        let present = Rc::clone(&present);
        let start = start.clone();
        move || {
            if *loaded_url.borrow() != *current.borrow()
                && loading.borrow().is_none()
                && let Some(url) = current.borrow().clone()
            {
                match cached_texture(&texture_key(&url, decoded_at, blur)) {
                    Some(texture) => {
                        cancel_fade();
                        *loaded_url.borrow_mut() = Some(url);
                        present(Some(texture.upcast()));
                    }
                    None => start(url),
                }
            }
        }
    };
    if let Some(page_scope) = ctx.page_scope() {
        let cancel_rel = cancel_release.clone();
        let release_now = release_surface.clone();
        let restore_now = restore_surface.clone();
        let weak_outer = outer.downgrade();
        page_scope.on_trim(move |trim| {
            cancel_rel();
            if trim {
                release_now();
            } else if weak_outer.upgrade().is_some_and(|w| w.is_mapped()) {
                restore_now();
            }
        });
    }
    let left = stop.clone();
    let gen_on_unmap = Rc::clone(&generation);
    let cancel_rel_unmap = cancel_release.clone();
    let release_timer_unmap = Rc::clone(&release_timer);
    let release_on_unmap = release_surface.clone();
    let weak_outer_unmap = outer.downgrade();
    let cancel_rel_map = cancel_release.clone();
    let restore_on_map = restore_surface.clone();
    let handlers = [
        outer.connect_unmap(move |_| {
            gen_on_unmap.set(gen_on_unmap.get().wrapping_add(1));
            left();
            cancel_rel_unmap();
            let weak_outer = weak_outer_unmap.clone();
            let release = release_on_unmap.clone();
            let timer_slot = Rc::clone(&release_timer_unmap);
            *release_timer_unmap.borrow_mut() = Some(glib::timeout_add_local_once(
                std::time::Duration::from_millis(UNMAP_RELEASE_DELAY_MS),
                move || {
                    timer_slot.borrow_mut().take();
                    if weak_outer.upgrade().is_some_and(|w| !w.is_mapped()) {
                        release();
                        crate::lazy::schedule_idle_memory_trim();
                    }
                },
            ));
        }),
        outer.connect_map(move |_| {
            cancel_rel_map();
            restore_on_map();
        }),
    ];
    let watched = outer.clone();
    on_cleanup(move || {
        cancel_release();
        release_surface();
        for handler in handlers {
            watched.disconnect(handler);
        }
    });
    place(p, &outer);
}

// MARK: - Rounded corners

/// Round the corners of `widget` with a bound radius, springing with
/// `animate`; returns the clip to place.
pub(crate) fn rounded(
    ctx: &Ctx,
    widget: &impl IsA<gtk::Widget>,
    corner: &Num,
    animate: Option<Curve>,
) -> Clip {
    let clip = Clip::new(widget);
    let shown = clip.clone();
    bind_number(ctx, corner, animate, &clip, move |radius| {
        shown.set_radius(radius)
    });
    clip
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::tests::{app, start};

    #[test]
    fn pictures_decode_at_twice_their_frame_and_never_larger() {
        let poster = DecodeBox {
            width: Some(176.0),
            height: Some(264.0),
            cover: true,
        };
        // A 600 × 900 poster covers 176 × 264 at 0.293 of its size.
        assert_eq!(poster.size_for(600, 900), Some((176, 264)));
        // Covering a frame of another shape keeps the longer overflow.
        assert_eq!(poster.size_for(1000, 500), Some((528, 264)));
        // Fitting inside it takes the smaller scale.
        let fitted = DecodeBox {
            cover: false,
            ..poster
        };
        assert_eq!(fitted.size_for(1000, 500), Some((176, 88)));
        // A picture already small enough is decoded as it is.
        assert_eq!(poster.size_for(100, 150), None);
        // One side given: that side decides.
        let wide = DecodeBox {
            width: Some(200.0),
            height: None,
            cover: true,
        };
        assert_eq!(wide.size_for(800, 400), Some((200, 100)));
        // No side given: small images decode as-is, oversized ones cap at 1920 px.
        let free = DecodeBox {
            width: None,
            height: None,
            cover: true,
        };
        assert_eq!(free.size_for(800, 400), None);
        assert_eq!(free.size_for(3840, 2160), Some((1920, 1080)));
        assert_eq!(free.size_for(2160, 3840), Some((1080, 1920)));
        // 1× physical pixel calculation (no 2× oversampling) with 1920 px hard cap.
        assert_eq!(
            DecodeBox::pixels_for_side(Some(200.0), None, 1.0),
            Some(200.0)
        );
        assert_eq!(
            DecodeBox::pixels_for_side(Some(200.0), None, 2.0),
            Some(400.0)
        );
        assert_eq!(
            DecodeBox::pixels_for_side(Some(1500.0), None, 2.0),
            Some(1920.0)
        );
        assert_eq!(TEXTURE_CACHE_BYTES, 12 << 20);
        assert_eq!(TEXTURE_CACHE_IDLE_BYTES, 4 << 20);
        assert_eq!(MAX_CONCURRENT_DECODES, 4);
        assert_ne!(poster.key(), fitted.key());
    }

    #[test]
    fn extensions_come_from_the_last_path_segment() {
        assert_eq!(extension_of("file:///home/me/Movie.MP4"), "mp4");
        assert_eq!(
            extension_of("https://example.com/a/b.tar.gz?download=1#top"),
            "gz"
        );
        assert_eq!(extension_of("file:///home/me.d/README"), "");
        assert_eq!(extension_of("file:///home/me/notes."), "");
    }

    #[test]
    fn files_are_taken_by_kind_or_extension() {
        let mut def = app();
        def.file_kinds = &[("video", &["mp4", "mkv"]), ("subtitles", &["srt", "vtt"])];
        start(def);
        assert!(accepts("file:///a/Film.MKV", "video"));
        assert!(accepts("file:///a/film.vtt", "video, subtitles"));
        assert!(accepts("file:///a/film.vtt", "video subtitles"));
        assert!(accepts("file:///a/notes.txt", ".md .txt"));
        assert!(accepts("file:///a/anything", "any"));
        assert!(!accepts("file:///a/film.avi", "video subtitles"));
        assert!(!accepts("file:///a/film.mp4", "audio"));
        assert!(!accepts("file:///a/photos", "folder"));
        assert!(!accepts("file:///a/film.mp4", ""));
        // A folder that is there is taken only as a folder.
        let folder = gio::File::for_path(std::env::temp_dir()).uri();
        assert!(accepts(&folder, "folder"));
        assert!(accepts(&folder, "audio folder"));
        assert!(!accepts(&folder, "video subtitles"));
    }

    #[test]
    fn media_sources_hold_their_url() {
        let source = media_source("file:///a/film.mp4".into());
        assert_eq!(
            crate::media::url_of(&source).as_deref(),
            Some("file:///a/film.mp4")
        );
    }

    #[test]
    fn preblur_smooths_step_keeps_uniform_and_keys_by_blur() {
        let (w, h) = (32usize, 32usize);
        let mut uniform = vec![0u8; w * h * 4];
        for p in uniform.as_chunks_mut::<4>().0 {
            p.copy_from_slice(&[180, 90, 40, 255]);
        }
        blur_premultiplied_rgba(&mut uniform, w, h, 4.0);
        for p in uniform.as_chunks::<4>().0 {
            assert_eq!(p, &[180, 90, 40, 255]);
        }

        let mut step = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let v = if x < w / 2 { 0 } else { 240 };
                let idx = (y * w + x) * 4;
                step[idx..idx + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        blur_premultiplied_rgba(&mut step, w, h, 3.0);
        let left_edge = step[0];
        let mid_left = step[((h / 2) * w + (w / 2 - 2)) * 4];
        let mid_right = step[((h / 2) * w + (w / 2 + 1)) * 4];
        let right_edge = step[(w - 1) * 4];
        assert!(left_edge < mid_left && mid_left < mid_right && mid_right < right_edge);

        let box_spec = DecodeBox {
            width: Some(128.0),
            height: Some(128.0),
            cover: true,
        };
        assert_eq!(texture_key("u", box_spec, 0.0).2, 0);
        assert_eq!(texture_key("u", box_spec, 12.34).2, 123);
        assert_ne!(
            texture_key("u", box_spec, 4.0),
            texture_key("u", box_spec, 12.0)
        );
    }

    #[test]
    fn scroll_page_target_pages_forward_and_back_across_items() {
        let items = vec![
            (12.0, 192.0, Value::Int(0)),
            (204.0, 384.0, Value::Int(1)),
            (396.0, 576.0, Value::Int(2)),
            (588.0, 768.0, Value::Int(3)),
            (780.0, 960.0, Value::Int(4)),
        ];
        // Viewport 500, max_offset 460:
        // From 0, item 2 ends at 576 (> 502), so page forward lands on item 2's start (396).
        assert_eq!(
            scroll_page_target(&items, 0.0, 500.0, 460.0, true),
            Some((396.0, Some(Value::Int(2))))
        );
        // Next page forward lands on item 4, clamped to max_offset (460).
        assert_eq!(
            scroll_page_target(&items, 396.0, 500.0, 460.0, true),
            Some((460.0, Some(Value::Int(4))))
        );
        // Page back from 460: cur = 3 (588 >= 458), anchor_right = 2 (end 576).
        // k = 1 has 576 - 204 = 372 <= 502; k = 0 has 576 - 0 = 576 > 502 => k = 1 (204).
        assert_eq!(
            scroll_page_target(&items, 460.0, 500.0, 460.0, false),
            Some((204.0, Some(Value::Int(1))))
        );
        // Page back from 204 returns to item 0 and resets to 0.0 (not 12.0).
        assert_eq!(
            scroll_page_target(&items, 204.0, 500.0, 460.0, false),
            Some((0.0, Some(Value::Int(0))))
        );
        // Wide item at start still advances to the next item.
        let wide = vec![(0.0, 620.0, Value::Int(0)), (632.0, 812.0, Value::Int(1))];
        assert_eq!(
            scroll_page_target(&wide, 0.0, 500.0, 312.0, true),
            Some((312.0, Some(Value::Int(1))))
        );
    }

    #[test]
    fn decode_limiter_cancellation_never_stalls_live_waiters() {
        use std::future::Future;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::task::{Context, Poll, Wake, Waker};

        struct CountingWake(AtomicUsize);
        impl Wake for CountingWake {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }

        // Fill all concurrent permits.
        let w0 = Arc::new(CountingWake(AtomicUsize::new(0)));
        let waker0 = Waker::from(Arc::clone(&w0));
        let mut cx0 = Context::from_waker(&waker0);
        let mut permits = Vec::new();
        for _ in 0..MAX_CONCURRENT_DECODES {
            let mut fut = Box::pin(acquire_decode_permit());
            match fut.as_mut().poll(&mut cx0) {
                Poll::Ready(p) => permits.push(p),
                Poll::Pending => panic!("expected immediate permit"),
            }
        }

        // Queue waiter A (will be cancelled while queued) and waiter B (live).
        let wake_a = Arc::new(CountingWake(AtomicUsize::new(0)));
        let wake_b = Arc::new(CountingWake(AtomicUsize::new(0)));
        let waker_a = Waker::from(Arc::clone(&wake_a));
        let waker_b = Waker::from(Arc::clone(&wake_b));
        let mut cx_a = Context::from_waker(&waker_a);
        let mut cx_b = Context::from_waker(&waker_b);
        let mut fut_a = Box::pin(acquire_decode_permit());
        let mut fut_b = Box::pin(acquire_decode_permit());
        assert!(matches!(fut_a.as_mut().poll(&mut cx_a), Poll::Pending));
        // Repeated polls must not duplicate waiters.
        assert!(matches!(fut_a.as_mut().poll(&mut cx_a), Poll::Pending));
        assert!(matches!(fut_b.as_mut().poll(&mut cx_b), Poll::Pending));
        assert_eq!(DECODE_LIMITER.with(|l| l.borrow().waiters.len()), 2);

        // Case 1: Drop A while queued, then release one permit -> B must wake.
        drop(fut_a);
        assert_eq!(DECODE_LIMITER.with(|l| l.borrow().waiters.len()), 1);
        permits.pop();
        assert_eq!(wake_b.0.load(Ordering::SeqCst), 1);
        let permit_b = match fut_b.as_mut().poll(&mut cx_b) {
            Poll::Ready(p) => p,
            Poll::Pending => panic!("live waiter B should acquire after A cancelled"),
        };
        permits.push(permit_b);

        // Case 2: Queue waiter C and waiter D; release a permit waking C, then
        // drop C BEFORE polling C -> Drop must pass wakeup to D so D never stalls.
        let wake_c = Arc::new(CountingWake(AtomicUsize::new(0)));
        let wake_d = Arc::new(CountingWake(AtomicUsize::new(0)));
        let waker_c = Waker::from(Arc::clone(&wake_c));
        let waker_d = Waker::from(Arc::clone(&wake_d));
        let mut cx_c = Context::from_waker(&waker_c);
        let mut cx_d = Context::from_waker(&waker_d);
        let mut fut_c = Box::pin(acquire_decode_permit());
        let mut fut_d = Box::pin(acquire_decode_permit());
        assert!(matches!(fut_c.as_mut().poll(&mut cx_c), Poll::Pending));
        assert!(matches!(fut_d.as_mut().poll(&mut cx_d), Poll::Pending));

        permits.pop();
        assert_eq!(wake_c.0.load(Ordering::SeqCst), 1);
        assert_eq!(wake_d.0.load(Ordering::SeqCst), 0);
        drop(fut_c);
        assert_eq!(wake_d.0.load(Ordering::SeqCst), 1);
        let permit_d = match fut_d.as_mut().poll(&mut cx_d) {
            Poll::Ready(p) => p,
            Poll::Pending => panic!("live waiter D must acquire when woken waiter C drops"),
        };
        drop(permit_d);
        permits.clear();
        assert_eq!(DECODE_LIMITER.with(|l| l.borrow().active), 0);
        assert!(DECODE_LIMITER.with(|l| l.borrow().waiters.is_empty()));
    }
}
