//! The application's `MenuBar` as a native GTK 4 `gtk::PopoverMenuBar`
//! backed by `gio::Menu` and `gio::SimpleActionGroup`.
//!
//! Each `CommandMenu` becomes a top-level menu in the bar (role menus resolve
//! to the built-in localized titles and merge `about` into `help`), nested
//! `CommandMenu`s become submenus, `Divider`s split sections, `CommandItem`s
//! become stateless or stateful (checked) `gio::SimpleAction`s with enabled
//! state, keyboard accelerators, and `pick`/`paste` support.

use crate::ctx::{Ctx, Field};
use crate::features::Pick;
use crate::host::host;
use crate::reactive::{effect, on_cleanup};
use crate::text::tr;
use crate::windows::{Win, primary_window};
use crate::{Act, Thunk};
use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Generated function that populates a window's menu bar from current state.
pub type MenuBarFn = fn(&Ctx, &mut MenuBarBuilder);

type ShortcutHandler = Rc<dyn Fn()>;
type ShortcutEntry = (String, ShortcutHandler);

struct MenuEntry {
    kind: MenuEntryKind,
}

enum MenuEntryKind {
    Item {
        id: &'static str,
        label: String,
        shortcut: Option<String>,
        enabled: bool,
        checked: Option<bool>,
        run: Option<Thunk>,
    },
    Sub {
        label: String,
        entries: Vec<MenuEntry>,
    },
    Divider,
}

/// Items of a single menu or submenu while it is being built.
pub struct MenuBarMenu {
    entries: Vec<MenuEntry>,
}

impl MenuBarMenu {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn item(
        &mut self,
        ctx: &Ctx,
        id: &'static str,
        label: String,
        shortcut: Option<String>,
        enabled: bool,
        checked: Option<bool>,
        pick: Option<Pick>,
        paste: Option<Field>,
        action: Option<Act>,
    ) {
        let base = action.map(|act| {
            let ctx = ctx.clone();
            Rc::new(move || act(&ctx)) as Thunk
        });
        let (run, _) = crate::features::picking(ctx, pick, base);
        let run = crate::features::pasting(ctx, paste, run);
        self.entries.push(MenuEntry {
            kind: MenuEntryKind::Item {
                id,
                label,
                shortcut: shortcut.filter(|s| !s.trim().is_empty()),
                enabled,
                checked,
                run,
            },
        });
    }

    pub fn sub(&mut self, label: String, fill: impl FnOnce(&mut MenuBarMenu)) {
        let mut child = MenuBarMenu::new();
        fill(&mut child);
        if !child.entries.is_empty() {
            self.entries.push(MenuEntry {
                kind: MenuEntryKind::Sub {
                    label,
                    entries: child.entries,
                },
            });
        }
    }

    pub fn divider(&mut self) {
        self.entries.push(MenuEntry {
            kind: MenuEntryKind::Divider,
        });
    }
}

struct TopMenu {
    bucket: Option<&'static str>,
    title: String,
    entries: Vec<MenuEntry>,
}

/// Top-level builder passed to generated `menu_bar(c, m)`.
pub struct MenuBarBuilder {
    menus: Vec<TopMenu>,
}

impl MenuBarBuilder {
    fn new() -> Self {
        Self { menus: Vec::new() }
    }

    pub fn menu(
        &mut self,
        role: Option<&'static str>,
        label: String,
        fill: impl FnOnce(&mut MenuBarMenu),
    ) {
        let mut built = MenuBarMenu::new();
        fill(&mut built);
        if built.entries.is_empty() {
            return;
        }
        if let Some(role) = role {
            let (bucket, title) = role_bucket(role);
            if let Some(existing) = self
                .menus
                .iter_mut()
                .find(|menu| menu.bucket == Some(bucket))
            {
                existing.entries.push(MenuEntry {
                    kind: MenuEntryKind::Divider,
                });
                existing.entries.extend(built.entries);
                return;
            }
            self.menus.push(TopMenu {
                bucket: Some(bucket),
                title,
                entries: built.entries,
            });
        } else {
            self.menus.push(TopMenu {
                bucket: None,
                title: label,
                entries: built.entries,
            });
        }
    }
}

fn role_bucket(role: &str) -> (&'static str, String) {
    match role {
        "file" => ("file", tr("bern.menu.file")),
        "edit" => ("edit", tr("bern.menu.edit")),
        "view" => ("view", tr("bern.menu.view")),
        "window" => ("window", tr("bern.window.switcher")),
        "help" | "about" => ("help", tr("bern.menu.help")),
        "app" => ("app", tr(host().def.name)),
        _ => ("other", role.to_string()),
    }
}

/// Convert a Bern shortcut (`"cmd+shift+o"`, `"cmd+,"`, `"space"`) into a GTK
/// accelerator string (`"<Control><Shift>o"`, `"<Control>comma"`, `"space"`).
pub(crate) fn gtk_accel(shortcut: &str) -> Option<String> {
    let parts: Vec<String> = shortcut
        .split('+')
        .map(|part| part.trim().to_ascii_lowercase())
        .filter(|part| !part.is_empty())
        .collect();
    let (key_part, mod_parts) = parts.split_last()?;
    let mut out = String::new();
    let mut has_ctrl = false;
    let mut has_alt = false;
    let mut has_shift = false;
    for modifier in mod_parts {
        match modifier.as_str() {
            "cmd" | "ctrl" if !has_ctrl => {
                has_ctrl = true;
                out.push_str("<Control>");
            }
            "alt" if !has_alt => {
                has_alt = true;
                out.push_str("<Alt>");
            }
            "shift" if !has_shift => {
                has_shift = true;
                out.push_str("<Shift>");
            }
            "cmd" | "ctrl" | "alt" | "shift" => {}
            _ => return None,
        }
    }
    let key = match key_part.as_str() {
        "return" | "enter" => "Return",
        "escape" | "esc" => "Escape",
        "tab" => "Tab",
        "space" => "space",
        "delete" | "backspace" => "BackSpace",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        "home" => "Home",
        "end" => "End",
        "pageup" => "Page_Up",
        "pagedown" => "Page_Down",
        "," => "comma",
        "." => "period",
        "/" => "slash",
        "?" => "question",
        "-" => "minus",
        "=" => "equal",
        "+" => "plus",
        "[" => "bracketleft",
        "]" => "bracketright",
        "\\" => "backslash",
        ";" => "semicolon",
        "'" => "apostrophe",
        "`" => "grave",
        other => other,
    };
    out.push_str(key);
    Some(out)
}

const PENDING_SWAP_POLL: Duration = Duration::from_millis(50);

/// Exact structural key of the `gio::Menu` built for a menu bar.
///
/// Only fields that actually live in `gio::Menu` / `gio::MenuItem` belong here:
/// top-level menu titles, non-empty sections (divided by effective `Divider`s),
/// submenu nesting, action names, item labels, and resolved GTK accelerators.
/// Action-only properties (`enabled`, `checked`, callbacks) live on
/// `gio::SimpleActionGroup` and do not require swapping the `gio::MenuModel`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TopMenuKey {
    title: String,
    sections: Vec<Vec<MenuKeyItem>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MenuKeyItem {
    Sub {
        label: String,
        sections: Vec<Vec<MenuKeyItem>>,
    },
    Item {
        action_name: String,
        label: String,
        accel: Option<String>,
    },
}

#[derive(Debug, PartialEq, Eq)]
enum ApplyAction {
    /// Menu structure is unchanged; update actions/accels only and keep the
    /// existing `gio::MenuModel` untouched.
    ActionsOnly { cancel_pending: bool },
    /// Menu structure changed and no popover is open; swap model + actions now.
    ApplyNow { cancel_pending: bool },
    /// Menu structure changed while a popover is open; defer model + actions
    /// atomically until all popovers close.
    Defer,
}

fn decide_menu_update(
    applied_key: Option<&[TopMenuKey]>,
    new_key: &[TopMenuKey],
    has_pending: bool,
    popover_open: bool,
) -> ApplyAction {
    if applied_key == Some(new_key) {
        ApplyAction::ActionsOnly {
            cancel_pending: has_pending,
        }
    } else if !popover_open {
        ApplyAction::ApplyNow {
            cancel_pending: has_pending,
        }
    } else {
        ApplyAction::Defer
    }
}

struct MenuUpdate {
    key: Vec<TopMenuKey>,
    model: gio::Menu,
    group: gio::SimpleActionGroup,
    accels: Vec<(String, String)>,
    shortcuts: Vec<ShortcutEntry>,
}

#[derive(Default)]
struct MenuBarState {
    applied_key: Option<Vec<TopMenuKey>>,
    applied_accels: Vec<(String, String)>,
    pending: Option<MenuUpdate>,
    timer: Option<glib::SourceId>,
    disposed: bool,
    win: Option<std::rc::Weak<Win>>,
}

fn populate_menu(
    entries: Vec<MenuEntry>,
    group: &gio::SimpleActionGroup,
    next_id: &mut usize,
    accels: &mut Vec<(String, String)>,
    shortcuts: &mut Vec<ShortcutEntry>,
) -> (gio::Menu, Vec<Vec<MenuKeyItem>>) {
    let menu = gio::Menu::new();
    let mut section = gio::Menu::new();
    let mut section_keys = Vec::new();
    let mut sections = Vec::new();

    for entry in entries {
        match entry.kind {
            MenuEntryKind::Divider => {
                if !section_keys.is_empty() {
                    menu.append_section(None, &section);
                    section = gio::Menu::new();
                    sections.push(std::mem::take(&mut section_keys));
                }
            }
            MenuEntryKind::Sub { label, entries } => {
                let (sub, sub_sections) = populate_menu(entries, group, next_id, accels, shortcuts);
                section.append_submenu(Some(&label), &sub);
                section_keys.push(MenuKeyItem::Sub {
                    label,
                    sections: sub_sections,
                });
            }
            MenuEntryKind::Item {
                id,
                label,
                shortcut,
                enabled,
                checked,
                run,
            } => {
                let idx = *next_id;
                *next_id += 1;
                let action_name = format!("i{idx}_{id}");
                let action = match checked {
                    Some(val) => {
                        gio::SimpleAction::new_stateful(&action_name, None, &val.to_variant())
                    }
                    None => gio::SimpleAction::new(&action_name, None),
                };
                action.set_enabled(enabled);
                if let Some(ref run_cb) = run {
                    let run_cb = Rc::clone(run_cb);
                    action.connect_activate(move |_, _| run_cb());
                }
                group.add_action(&action);
                let detailed = format!("menubar.{action_name}");
                let item = gio::MenuItem::new(Some(&label), Some(&detailed));
                let accel = shortcut.as_deref().and_then(gtk_accel);
                if let Some(ref accel) = accel {
                    item.set_attribute_value("accel", Some(&accel.to_variant()));
                    // Keep modified accelerators registered on the application;
                    // plain keys (such as `space`) run through the window's
                    // capture controller so focused buttons cannot swallow them
                    // and text editors keep plain input.
                    let has_mod = accel.contains("<Control>") || accel.contains("<Alt>");
                    if has_mod {
                        accels.push((detailed, accel.clone()));
                    }
                }
                if enabled
                    && let (Some(keys), Some(run_cb)) = (shortcut.as_deref(), run)
                    && !keys.trim().is_empty()
                {
                    shortcuts.push((keys.to_string(), run_cb));
                }
                section.append_item(&item);
                section_keys.push(MenuKeyItem::Item {
                    action_name,
                    label,
                    accel,
                });
            }
        }
    }
    if !section_keys.is_empty() {
        menu.append_section(None, &section);
        sections.push(section_keys);
    }
    (menu, sections)
}

fn build_menu_update(menus: Vec<TopMenu>) -> MenuUpdate {
    let group = gio::SimpleActionGroup::new();
    let root = gio::Menu::new();
    let mut next_id = 0usize;
    let mut accels = Vec::new();
    let mut shortcuts = Vec::new();
    let mut key = Vec::with_capacity(menus.len());
    for top in menus {
        let (sub, sections) = populate_menu(
            top.entries,
            &group,
            &mut next_id,
            &mut accels,
            &mut shortcuts,
        );
        root.append_submenu(Some(&top.title), &sub);
        key.push(TopMenuKey {
            title: top.title,
            sections,
        });
    }
    MenuUpdate {
        key,
        model: root,
        group,
        accels,
        shortcuts,
    }
}

pub(crate) fn is_popover_open(bar: &gtk::PopoverMenuBar) -> bool {
    menu_popover_open(bar)
}

/// Whether any popover descending from `bar` is currently visible or mapped.
///
/// Inside `GtkPopoverMenuBar`, each `GtkPopoverMenuBarItem` parents its
/// `GtkLabel` first and appends its `GtkPopoverMenu` as a sibling, so a full
/// descendant walk (both `first_child` and `next_sibling`) is required.
fn menu_popover_open(bar: &gtk::PopoverMenuBar) -> bool {
    let mut stack = Vec::new();
    let mut child = bar.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        stack.push(widget);
        child = next;
    }
    while let Some(widget) = stack.pop() {
        if let Some(popover) = widget.downcast_ref::<gtk::Popover>()
            && (popover.is_visible() || popover.is_mapped())
        {
            return true;
        }
        let mut sub = widget.first_child();
        while let Some(child) = sub {
            let next = child.next_sibling();
            stack.push(child);
            sub = next;
        }
    }
    false
}

fn commit_accels(
    state: &RefCell<MenuBarState>,
    app: Option<&adw::Application>,
    new_accels: Vec<(String, String)>,
) {
    let old = {
        let mut s = state.borrow_mut();
        if s.applied_accels == new_accels {
            return;
        }
        std::mem::replace(&mut s.applied_accels, new_accels.clone())
    };
    if let Some(app) = app {
        for (detailed, _) in old {
            app.set_accels_for_action(&detailed, &[]);
        }
        for (detailed, accel) in &new_accels {
            app.set_accels_for_action(detailed, &[accel.as_str()]);
        }
    }
}

fn cleanup_menu_bar_state(state: &RefCell<MenuBarState>, app: Option<&adw::Application>) {
    let (timer, accels, win) = {
        let mut s = state.borrow_mut();
        s.disposed = true;
        s.pending = None;
        (
            s.timer.take(),
            std::mem::take(&mut s.applied_accels),
            s.win.take(),
        )
    };
    if let Some(win) = win.and_then(|w| w.upgrade()) {
        win.set_menu_bar_shortcuts(Vec::new());
    }
    if let Some(source_id) = timer {
        source_id.remove();
    }
    if let Some(app) = app {
        for (detailed, _) in accels {
            app.set_accels_for_action(&detailed, &[]);
        }
    }
}

/// Applies `update` immediately when safe, or parks model, action group, and
/// accelerators together until every menu popover has closed so GTK never swaps
/// the menubar model underneath a mapped popover.
fn apply_menu_update(
    target: &gtk::Widget,
    bar: &gtk::PopoverMenuBar,
    app: Option<&adw::Application>,
    state: &Rc<RefCell<MenuBarState>>,
    update: MenuUpdate,
) {
    let popover_open = menu_popover_open(bar);
    let (action, timer_to_cancel) = {
        let mut s = state.borrow_mut();
        if s.disposed {
            return;
        }
        let action = decide_menu_update(
            s.applied_key.as_deref(),
            &update.key,
            s.pending.is_some(),
            popover_open,
        );
        match action {
            ApplyAction::ActionsOnly { cancel_pending } => {
                let timer = if cancel_pending {
                    s.pending = None;
                    s.timer.take()
                } else {
                    None
                };
                (action, timer)
            }
            ApplyAction::ApplyNow { cancel_pending } => {
                let timer = if cancel_pending {
                    s.pending = None;
                    s.timer.take()
                } else {
                    None
                };
                s.applied_key = Some(update.key.clone());
                (action, timer)
            }
            ApplyAction::Defer => {
                s.pending = Some(update);
                if s.timer.is_none() {
                    let bar_weak = bar.downgrade();
                    let target_weak = target.downgrade();
                    let app_weak = app.map(glib::object::ObjectExt::downgrade);
                    let state_poll = Rc::clone(state);
                    let source_id = glib::timeout_add_local(PENDING_SWAP_POLL, move || {
                        let disposed = state_poll.borrow().disposed;
                        if disposed {
                            let mut s = state_poll.borrow_mut();
                            s.pending = None;
                            s.timer = None;
                            return glib::ControlFlow::Break;
                        }
                        let (Some(bar), Some(target)) = (bar_weak.upgrade(), target_weak.upgrade())
                        else {
                            let mut s = state_poll.borrow_mut();
                            s.pending = None;
                            s.timer = None;
                            return glib::ControlFlow::Break;
                        };
                        if bar.root().is_none() {
                            let mut s = state_poll.borrow_mut();
                            s.pending = None;
                            s.timer = None;
                            return glib::ControlFlow::Break;
                        }
                        if menu_popover_open(&bar) {
                            return glib::ControlFlow::Continue;
                        }
                        let pending = {
                            let mut s = state_poll.borrow_mut();
                            let pending = s.pending.take();
                            if let Some(ref next) = pending {
                                s.applied_key = Some(next.key.clone());
                            }
                            s.timer = None;
                            pending
                        };
                        if let Some(next) = pending {
                            target.insert_action_group("menubar", Some(&next.group));
                            bar.set_menu_model(Some(&next.model));
                            let app = app_weak.as_ref().and_then(glib::WeakRef::upgrade);
                            commit_accels(&state_poll, app.as_ref(), next.accels);
                            let win = state_poll
                                .borrow()
                                .win
                                .as_ref()
                                .and_then(std::rc::Weak::upgrade);
                            if let Some(win) = win {
                                win.set_menu_bar_shortcuts(next.shortcuts);
                            }
                        }
                        glib::ControlFlow::Break
                    });
                    s.timer = Some(source_id);
                }
                return;
            }
        }
    };

    if let Some(source_id) = timer_to_cancel {
        source_id.remove();
    }

    let win = state.borrow().win.as_ref().and_then(std::rc::Weak::upgrade);
    match action {
        ApplyAction::ActionsOnly { .. } => {
            target.insert_action_group("menubar", Some(&update.group));
            commit_accels(state, app, update.accels);
            if let Some(win) = win {
                win.set_menu_bar_shortcuts(update.shortcuts);
            }
        }
        ApplyAction::ApplyNow { .. } => {
            target.insert_action_group("menubar", Some(&update.group));
            bar.set_menu_model(Some(&update.model));
            commit_accels(state, app, update.accels);
            if let Some(win) = win {
                win.set_menu_bar_shortcuts(update.shortcuts);
            }
        }
        ApplyAction::Defer => unreachable!(),
    }
}

/// Mount `AppDef::menu_bar` into `bar` for `win`, reactively rebuilding the
/// native `gio::Menu` and `gio::SimpleActionGroup` when state or language
/// changes.
pub(crate) fn mount(win: &Rc<Win>, bar: &gtk::PopoverMenuBar) {
    let Some(build) = host().def.menu_bar else {
        return;
    };
    let win = Rc::clone(win);
    let bar = bar.clone();
    // The menu model is rebuilt whenever the effect reruns. GTK's
    // `gtk_popover_menu_bar_set_menu_model` unparents every menubar item and
    // builds new ones without clearing `bar->active_item`, so replacing the
    // model while a menu popover is mapped leaves a dangling pointer that
    // crashes the next time the bar is touched. Two guards: skip
    // `set_menu_model` when the menu structure did not change, and defer
    // structural swaps atomically (model + action group + accelerators) until
    // every popover has closed.
    win.set_menu_bar(&bar);
    let state = Rc::new(RefCell::new(MenuBarState {
        win: Some(Rc::downgrade(&win)),
        ..MenuBarState::default()
    }));
    let cleanup_state = Rc::clone(&state);
    on_cleanup(move || {
        cleanup_menu_bar_state(&cleanup_state, host().application.get());
    });
    effect(move || {
        // Track language changes.
        let _ = tr(host().def.name);
        let target_win = primary_window().unwrap_or_else(|| Rc::clone(&win));
        let ctx = Ctx::detached("menu_bar", Some(target_win));
        let mut builder = MenuBarBuilder::new();
        build(&ctx, &mut builder);

        let update = build_menu_update(builder.menus);
        apply_menu_update(
            win.window.upcast_ref(),
            &bar,
            host().application.get(),
            &state,
            update,
        );
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::Instant;

    fn item_entry(
        id: &'static str,
        label: &str,
        shortcut: Option<&str>,
        enabled: bool,
        checked: Option<bool>,
        run: Option<Thunk>,
    ) -> MenuEntry {
        MenuEntry {
            kind: MenuEntryKind::Item {
                id,
                label: label.to_string(),
                shortcut: shortcut.map(str::to_string),
                enabled,
                checked,
                run,
            },
        }
    }

    fn sub_entry(label: &str, entries: Vec<MenuEntry>) -> MenuEntry {
        MenuEntry {
            kind: MenuEntryKind::Sub {
                label: label.to_string(),
                entries,
            },
        }
    }

    fn divider_entry() -> MenuEntry {
        MenuEntry {
            kind: MenuEntryKind::Divider,
        }
    }

    fn top_menu(title: &str, entries: Vec<MenuEntry>) -> TopMenu {
        TopMenu {
            bucket: None,
            title: title.to_string(),
            entries,
        }
    }

    #[test]
    fn converts_bern_shortcuts_to_gtk_accelerators() {
        assert_eq!(gtk_accel("cmd+o").as_deref(), Some("<Control>o"));
        assert_eq!(
            gtk_accel("cmd+shift+s").as_deref(),
            Some("<Control><Shift>s")
        );
        assert_eq!(gtk_accel("cmd+,").as_deref(), Some("<Control>comma"));
        assert_eq!(gtk_accel("cmd+?").as_deref(), Some("<Control>question"));
        assert_eq!(gtk_accel("space").as_deref(), Some("space"));
        assert_eq!(gtk_accel("alt+return").as_deref(), Some("<Alt>Return"));
        assert_eq!(gtk_accel("").as_deref(), None);
    }

    #[test]
    fn model_key_tracks_dividers_nesting_and_ignores_action_only_state() {
        let base = build_menu_update(vec![top_menu(
            "File",
            vec![
                item_entry("open", "Open", Some("cmd+o"), true, None, None),
                item_entry("check", "Auto", None, true, Some(false), None),
            ],
        )]);
        let action_only = build_menu_update(vec![top_menu(
            "File",
            vec![
                item_entry("open", "Open", Some("ctrl+o"), false, None, None),
                item_entry("check", "Auto", None, false, Some(true), None),
            ],
        )]);
        assert_eq!(
            base.key, action_only.key,
            "enabled/checked and equivalent shortcuts must not force a model swap"
        );

        let with_divider = build_menu_update(vec![top_menu(
            "File",
            vec![
                item_entry("open", "Open", Some("cmd+o"), true, None, None),
                divider_entry(),
                item_entry("check", "Auto", None, true, Some(false), None),
            ],
        )]);
        assert_ne!(
            base.key, with_divider.key,
            "inserting a divider must change the model key"
        );

        let redundant_dividers = build_menu_update(vec![top_menu(
            "File",
            vec![
                divider_entry(),
                item_entry("open", "Open", Some("cmd+o"), true, None, None),
                divider_entry(),
                divider_entry(),
                item_entry("check", "Auto", None, true, Some(false), None),
                divider_entry(),
            ],
        )]);
        assert_eq!(
            with_divider.key, redundant_dividers.key,
            "leading/trailing/duplicate dividers produce the same gio::Menu sections"
        );

        let nested = build_menu_update(vec![top_menu(
            "View",
            vec![sub_entry(
                "Zoom",
                vec![
                    item_entry("in", "Zoom In", None, true, None, None),
                    item_entry("out", "Zoom Out", None, true, None, None),
                ],
            )],
        )]);
        let flattened = build_menu_update(vec![top_menu(
            "View",
            vec![
                sub_entry(
                    "Zoom",
                    vec![item_entry("in", "Zoom In", None, true, None, None)],
                ),
                item_entry("out", "Zoom Out", None, true, None, None),
            ],
        )]);
        assert_ne!(
            nested.key, flattened.key,
            "moving an item out of a submenu must change the model key"
        );
    }

    #[test]
    fn update_decision_prevents_stale_pending_and_skips_unchanged_swaps() {
        let key_a = build_menu_update(vec![top_menu(
            "File",
            vec![item_entry("open", "Open", None, true, None, None)],
        )])
        .key;
        let key_b = build_menu_update(vec![top_menu(
            "File",
            vec![item_entry("close", "Close", None, true, None, None)],
        )])
        .key;
        let key_c = build_menu_update(vec![top_menu(
            "File",
            vec![item_entry("save", "Save", None, true, None, None)],
        )])
        .key;

        assert_eq!(
            decide_menu_update(None, &key_a, false, false),
            ApplyAction::ApplyNow {
                cancel_pending: false
            }
        );
        assert_eq!(
            decide_menu_update(Some(&key_a), &key_a, false, true),
            ApplyAction::ActionsOnly {
                cancel_pending: false
            }
        );
        assert_eq!(
            decide_menu_update(Some(&key_a), &key_b, false, true),
            ApplyAction::Defer
        );
        assert_eq!(
            decide_menu_update(Some(&key_a), &key_a, true, true),
            ApplyAction::ActionsOnly {
                cancel_pending: true
            }
        );
        assert_eq!(
            decide_menu_update(Some(&key_a), &key_c, true, false),
            ApplyAction::ApplyNow {
                cancel_pending: true
            }
        );
    }

    fn pump_for(duration: Duration) {
        let context = glib::MainContext::default();
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            while context.iteration(false) {}
            std::thread::sleep(Duration::from_millis(5));
        }
        while context.iteration(false) {}
    }

    fn pump_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
        let context = glib::MainContext::default();
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            while context.iteration(false) {}
            if pred() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        while context.iteration(false) {}
        pred()
    }

    fn find_first_popover(bar: &gtk::PopoverMenuBar) -> Option<gtk::Popover> {
        let mut stack = Vec::new();
        let mut child = bar.first_child();
        while let Some(widget) = child {
            let next = widget.next_sibling();
            stack.push(widget);
            child = next;
        }
        while let Some(widget) = stack.pop() {
            if let Ok(popover) = widget.clone().downcast::<gtk::Popover>() {
                return Some(popover);
            }
            let mut sub = widget.first_child();
            while let Some(child) = sub {
                let next = child.next_sibling();
                stack.push(child);
                sub = next;
            }
        }
        None
    }

    pub(crate) fn popover_open_detection_and_deferred_model_swap() {
        let window = gtk::Window::builder()
            .default_width(320)
            .default_height(200)
            .build();
        let bar = gtk::PopoverMenuBar::from_model(None::<&gio::MenuModel>);
        window.set_child(Some(&bar));
        window.present();
        assert!(
            pump_until(Duration::from_secs(2), || bar.is_mapped()),
            "PopoverMenuBar failed to map on display"
        );

        let state = Rc::new(RefCell::new(MenuBarState::default()));
        let target: gtk::Widget = window.clone().upcast();

        // 1. Initial mount applies model A immediately.
        let hits_a = Rc::new(Cell::new(0usize));
        let hits_a_cb = Rc::clone(&hits_a);
        let update_a = build_menu_update(vec![top_menu(
            "File",
            vec![
                item_entry(
                    "open",
                    "Open",
                    Some("cmd+o"),
                    true,
                    None,
                    Some(Rc::new(move || hits_a_cb.set(hits_a_cb.get() + 1))),
                ),
                item_entry("check", "Auto", None, true, Some(false), None),
            ],
        )]);
        let model_a = update_a.model.clone();
        apply_menu_update(&target, &bar, None, &state, update_a);
        pump_for(Duration::from_millis(30));

        assert_eq!(
            bar.menu_model().as_ref(),
            Some(model_a.upcast_ref::<gio::MenuModel>()),
            "initial model A should be installed immediately"
        );
        assert!(!menu_popover_open(&bar));

        // 2. Open the top-level menu popover and verify `menu_popover_open` detects it.
        let popover = find_first_popover(&bar).expect("PopoverMenuBar should contain a GtkPopover");
        popover.popup();
        assert!(
            pump_until(Duration::from_secs(2), || popover.is_mapped()),
            "menu popover failed to map"
        );
        assert!(
            menu_popover_open(&bar),
            "menu_popover_open must detect an open GtkPopoverMenuBarItem popover"
        );

        // 3. Action-only change while open refreshes actions without swapping the model.
        let hits_a2 = Rc::new(Cell::new(0usize));
        let hits_a2_cb = Rc::clone(&hits_a2);
        let update_a_actions = build_menu_update(vec![top_menu(
            "File",
            vec![
                item_entry(
                    "open",
                    "Open",
                    Some("cmd+o"),
                    true,
                    None,
                    Some(Rc::new(move || hits_a2_cb.set(hits_a2_cb.get() + 1))),
                ),
                item_entry("check", "Auto", None, true, Some(true), None),
            ],
        )]);
        apply_menu_update(&target, &bar, None, &state, update_a_actions);
        assert_eq!(
            bar.menu_model().as_ref(),
            Some(model_a.upcast_ref::<gio::MenuModel>()),
            "action-only update must not replace the menu model"
        );
        assert!(state.borrow().pending.is_none());
        assert!(target.activate_action("menubar.i0_open", None).is_ok());
        assert_eq!(hits_a2.get(), 1);
        assert_eq!(hits_a.get(), 0);

        // 4. Repeated structural changes while open are deferred without crashing or
        //    breaking the currently open menu's action group.
        let hits_c = Rc::new(Cell::new(0usize));
        let mut latest_model = None;
        for round in 0..20usize {
            let hits_c_cb = Rc::clone(&hits_c);
            let label = format!("Save {round}");
            let update = build_menu_update(vec![top_menu(
                "File",
                vec![
                    item_entry("extra", "Extra", None, true, None, None),
                    item_entry(
                        "save",
                        &label,
                        None,
                        true,
                        None,
                        Some(Rc::new(move || hits_c_cb.set(hits_c_cb.get() + 1))),
                    ),
                ],
            )]);
            latest_model = Some(update.model.clone());
            apply_menu_update(&target, &bar, None, &state, update);
        }
        let model_c = latest_model.expect("latest deferred model");
        assert_eq!(
            bar.menu_model().as_ref(),
            Some(model_a.upcast_ref::<gio::MenuModel>()),
            "structural swap must remain deferred while popover is open"
        );
        assert!(state.borrow().pending.is_some());
        assert!(state.borrow().timer.is_some());
        // The open menu's action group is still A2, so its items remain active.
        assert!(target.activate_action("menubar.i0_open", None).is_ok());
        assert_eq!(hits_a2.get(), 2);

        // 5. Closing the popover applies the latest deferred model + action group atomically.
        popover.popdown();
        assert!(
            pump_until(Duration::from_secs(2), || {
                !menu_popover_open(&bar)
                    && bar.menu_model().as_ref() == Some(model_c.upcast_ref::<gio::MenuModel>())
            }),
            "closing popover must flush the latest deferred menu model"
        );
        assert!(state.borrow().pending.is_none());
        assert!(state.borrow().timer.is_none());
        assert!(target.activate_action("menubar.i1_save", None).is_ok());
        assert_eq!(hits_c.get(), 1);

        // 6. Synchronous swap after close must cancel stale pending rather than letting
        //    the old timer overwrite the newer model.
        let popover2 = find_first_popover(&bar).expect("new popover after swap");
        popover2.popup();
        assert!(pump_until(Duration::from_secs(2), || popover2.is_mapped()));
        let update_d = build_menu_update(vec![top_menu(
            "File",
            vec![item_entry("stale", "Stale D", None, true, None, None)],
        )]);
        apply_menu_update(&target, &bar, None, &state, update_d);
        assert!(state.borrow().pending.is_some());
        assert!(state.borrow().timer.is_some());

        popover2.popdown();
        assert!(pump_until(Duration::from_secs(2), || !menu_popover_open(
            &bar
        )));
        let update_e = build_menu_update(vec![top_menu(
            "File",
            vec![item_entry("fresh", "Fresh E", None, true, None, None)],
        )]);
        let model_e = update_e.model.clone();
        apply_menu_update(&target, &bar, None, &state, update_e);
        pump_for(Duration::from_millis(120));
        assert_eq!(
            bar.menu_model().as_ref(),
            Some(model_e.upcast_ref::<gio::MenuModel>()),
            "stale pending model D must not overwrite newer synchronous model E"
        );

        // 7. Cleanup cancels pending model and active timer cleanly.
        let popover3 = find_first_popover(&bar).expect("popover before cleanup");
        popover3.popup();
        assert!(pump_until(Duration::from_secs(2), || popover3.is_mapped()));
        let update_f = build_menu_update(vec![top_menu(
            "File",
            vec![item_entry("after_cleanup", "F", None, true, None, None)],
        )]);
        apply_menu_update(&target, &bar, None, &state, update_f);
        cleanup_menu_bar_state(&state, None);
        assert!(state.borrow().disposed);
        assert!(state.borrow().pending.is_none());
        assert!(state.borrow().timer.is_none());
        popover3.popdown();
        pump_for(Duration::from_millis(120));
        assert_eq!(
            bar.menu_model().as_ref(),
            Some(model_e.upcast_ref::<gio::MenuModel>()),
            "cleaned-up menu bar must not apply deferred updates"
        );

        window.close();
        pump_for(Duration::from_millis(30));
    }
}
