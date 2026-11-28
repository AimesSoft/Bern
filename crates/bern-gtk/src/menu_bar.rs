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

/// Generated function that populates a window's menu bar from current state.
pub type MenuBarFn = fn(&Ctx, &mut MenuBarBuilder);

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

fn populate_menu(
    entries: Vec<MenuEntry>,
    group: &gio::SimpleActionGroup,
    next_id: &mut usize,
    accels: &mut Vec<(String, String)>,
) -> gio::Menu {
    let menu = gio::Menu::new();
    let mut section = gio::Menu::new();
    let mut has_in_section = false;

    for entry in entries {
        match entry.kind {
            MenuEntryKind::Divider => {
                if has_in_section {
                    menu.append_section(None, &section);
                    section = gio::Menu::new();
                    has_in_section = false;
                }
            }
            MenuEntryKind::Sub { label, entries } => {
                let sub = populate_menu(entries, group, next_id, accels);
                section.append_submenu(Some(&label), &sub);
                has_in_section = true;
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
                if let Some(run) = run {
                    action.connect_activate(move |_, _| run());
                }
                group.add_action(&action);
                let detailed = format!("menubar.{action_name}");
                let item = gio::MenuItem::new(Some(&label), Some(&detailed));
                if let Some(accel) = shortcut.as_deref().and_then(gtk_accel) {
                    item.set_attribute_value("accel", Some(&accel.to_variant()));
                    accels.push((detailed, accel));
                }
                section.append_item(&item);
                has_in_section = true;
            }
        }
    }
    if has_in_section {
        menu.append_section(None, &section);
    }
    menu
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
    let prev_accels: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let cleanup_accels = Rc::clone(&prev_accels);
    on_cleanup(move || {
        if let Some(app) = host().application.get() {
            for detailed in cleanup_accels.borrow_mut().drain(..) {
                app.set_accels_for_action(&detailed, &[]);
            }
        }
    });
    effect(move || {
        // Track language changes.
        let _ = tr(host().def.name);
        let target_win = primary_window().unwrap_or_else(|| Rc::clone(&win));
        let ctx = Ctx::detached("menu_bar", Some(target_win));
        let mut builder = MenuBarBuilder::new();
        build(&ctx, &mut builder);

        let group = gio::SimpleActionGroup::new();
        let root = gio::Menu::new();
        let mut next_id = 0usize;
        let mut accels = Vec::new();
        for top in builder.menus {
            let sub = populate_menu(top.entries, &group, &mut next_id, &mut accels);
            root.append_submenu(Some(&top.title), &sub);
        }
        win.window.insert_action_group("menubar", Some(&group));
        bar.set_menu_model(Some(&root));

        if let Some(app) = host().application.get() {
            let mut prev = prev_accels.borrow_mut();
            for old in prev.drain(..) {
                app.set_accels_for_action(&old, &[]);
            }
            for (detailed, accel) in accels {
                app.set_accels_for_action(&detailed, &[accel.as_str()]);
                prev.push(detailed);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::gtk_accel;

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
}
