//! System status area / tray icon (`StatusItem`) on macOS, Windows and Linux:
//! - macOS: `NSStatusBar::systemStatusBar()` + dynamic `NSMenu`.
//! - Windows: `Shell_NotifyIconW` hidden window + `TrackPopupMenuEx`.
//! - Linux: `org.kde.StatusNotifierItem` + `com.canonical.dbusmenu` over session D-Bus (`zbus`).

use crate::ctx::{Act, Ctx};
use crate::host::host;
use crate::protocol::Value;
use crate::{AppDef, windows};
use gpui::App;
use std::cell::{Cell, RefCell};

/// The `StatusItem` of the declaration: tooltip, menu builder, login-item toggle,
/// visibility predicate, optional custom monochrome PNG icon sizes, and optional
/// dynamic `source`, `template`, `title`, and anchored `panel` window.
pub struct StatusItemDef {
    pub label: fn(&Ctx) -> String,
    pub menu: fn(&Ctx, &mut StatusMenu),
    pub login_item: bool,
    pub shown: Option<fn(&Ctx) -> bool>,
    /// `StatusItem(image:)`: black-on-transparent PNGs at `[16, 22, 24, 32, 48, 64]`.
    pub image: &'static [(i32, &'static [u8])],
    /// `StatusItem(source:)`: runtime `MediaSource` URL or declared image resource
    /// path; empty falls back to `image:` or the application icon.
    pub source: Option<fn(&Ctx) -> String>,
    /// `StatusItem(template:)`: when true, tint `source:` in the status bar's colour.
    pub template: Option<fn(&Ctx) -> bool>,
    /// `StatusItem(title:)`: compact text beside the icon on macOS, or appended
    /// to the tooltip on Windows and Linux.
    pub title: Option<fn(&Ctx) -> String>,
    /// `StatusItem(panel:)`: window kind id toggled anchored near the status item
    /// on primary click while right-click keeps showing the menu.
    pub panel: Option<&'static str>,
}

/// Screen-space anchor geometry used to place a `StatusItem(panel:)` window
/// beside the status icon without overflowing the display work area.
///
/// On Windows this stores raw physical virtual-screen pixel coordinates and the
/// tray monitor's effective DPI so placement stays accurate across mixed-DPI
/// multi-monitor setups; on other platforms it stores logical top-left screen
/// coordinates.
#[cfg(target_os = "windows")]
#[derive(Clone, Copy, Debug)]
pub(crate) struct StatusAnchor {
    pub icon_left: i32,
    pub icon_top: i32,
    pub icon_right: i32,
    pub icon_bottom: i32,
    pub work_left: i32,
    pub work_top: i32,
    pub work_right: i32,
    pub work_bottom: i32,
    pub mon_dpi: u32,
}

#[cfg(target_os = "windows")]
impl StatusAnchor {
    /// Compute the clamped top-left physical virtual-screen pixel origin for a
    /// panel of `(win_w_px, win_h_px)` anchored beside this status icon.
    pub(crate) fn place_physical(self, win_w_px: i32, win_h_px: i32) -> (i32, i32) {
        let scale = f64::from(self.mon_dpi.max(96)) / 96.0;
        let margin = (8.0 * scale).round() as i32;
        let gap = (6.0 * scale).round() as i32;
        let icon_w = (self.icon_right - self.icon_left).max(1);
        let icon_h = (self.icon_bottom - self.icon_top).max(1);

        let anchor_cx = f64::from(self.icon_left) + f64::from(icon_w) * 0.5;
        let min_x = self.work_left.saturating_add(margin);
        let max_x = self
            .work_right
            .saturating_sub(win_w_px)
            .saturating_sub(margin)
            .max(min_x);
        let x = ((anchor_cx - f64::from(win_w_px) * 0.5).round() as i32).clamp(min_x, max_x);

        let anchor_cy = f64::from(self.icon_top) + f64::from(icon_h) * 0.5;
        let work_cy = f64::from(self.work_top) + f64::from(self.work_bottom - self.work_top) * 0.5;
        let raw_y = if anchor_cy < work_cy {
            self.icon_bottom.saturating_add(gap)
        } else {
            self.icon_top.saturating_sub(win_h_px).saturating_sub(gap)
        };
        let min_y = self.work_top.saturating_add(margin);
        let max_y = self
            .work_bottom
            .saturating_sub(win_h_px)
            .saturating_sub(margin)
            .max(min_y);
        let y = raw_y.clamp(min_y, max_y);
        (x, y)
    }
}

#[cfg(not(target_os = "windows"))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct StatusAnchor {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub screen_x: f64,
    pub screen_y: f64,
    pub screen_w: f64,
    pub screen_h: f64,
}

#[cfg(not(target_os = "windows"))]
impl StatusAnchor {
    /// Compute the clamped top-left logical screen origin for a panel of
    /// `(win_w, win_h)` anchored beside this status icon.
    pub(crate) fn place(self, win_w: f64, win_h: f64) -> (f64, f64) {
        const MARGIN: f64 = 8.0;
        const GAP: f64 = 6.0;
        let anchor_cx = self.x + self.width * 0.5;
        let min_x = self.screen_x + MARGIN;
        let max_x = (self.screen_x + self.screen_w - win_w - MARGIN).max(min_x);
        let x = (anchor_cx - win_w * 0.5).clamp(min_x, max_x);

        let anchor_cy = self.y + self.height * 0.5;
        let screen_cy = self.screen_y + self.screen_h * 0.5;
        let raw_y = if anchor_cy < screen_cy {
            self.y + self.height + GAP
        } else {
            self.y - win_h - GAP
        };
        let min_y = self.screen_y + MARGIN;
        let max_y = (self.screen_y + self.screen_h - win_h - MARGIN).max(min_y);
        let y = raw_y.clamp(min_y, max_y);
        (x, y)
    }
}

#[allow(dead_code)]
fn compose_tooltip(label: &str, title: &str) -> String {
    if title.is_empty() {
        label.to_string()
    } else if label.is_empty() {
        title.to_string()
    } else {
        format!("{label} · {title}")
    }
}

/// Read raw image bytes for `StatusItem(source:)` from an engine-served URL,
/// a `file://` URL, an absolute path, or a declared resource under `resources_dir()`.
fn read_source_bytes(raw: &str) -> Option<Vec<u8>> {
    if raw.is_empty() {
        return None;
    }
    if bern_ffi::files::served(raw) {
        return bern_ffi::files::read_served(raw);
    }
    if raw.starts_with("file://") {
        if let Ok(parsed) = url::Url::parse(raw)
            && let Ok(path) = parsed.to_file_path()
        {
            return std::fs::read(path).ok();
        }
        return std::fs::read(raw.trim_start_matches("file://")).ok();
    }
    let path = std::path::Path::new(raw);
    if path.is_absolute() {
        return std::fs::read(path).ok();
    }
    let res_dir = crate::host::resources_dir();
    if !res_dir.is_empty() {
        let candidate = std::path::Path::new(&res_dir).join(raw);
        if let Ok(bytes) = std::fs::read(&candidate) {
            return Some(bytes);
        }
    }
    std::fs::read(path).ok()
}

#[derive(Clone)]
pub(crate) enum EntryKind {
    ReopenPrimary,
    LoginToggle(bool),
    Quit,
    User(Act, Box<Ctx>),
    None,
}

pub(crate) struct MenuEntry {
    pub(crate) label: String,
    pub(crate) enabled: bool,
    pub(crate) checked: Option<bool>,
    pub(crate) separator: bool,
    pub(crate) children: Vec<MenuEntry>,
    pub(crate) action: EntryKind,
}

/// Builder passed to the generated `status_menu` function.
#[derive(Default)]
pub struct StatusMenu {
    entries: Vec<MenuEntry>,
    divider: bool,
}

impl StatusMenu {
    pub fn item(
        &mut self,
        c: &Ctx,
        label: String,
        enabled: bool,
        checked: Option<bool>,
        act: Option<Act>,
    ) {
        self.separate();
        self.entries.push(MenuEntry {
            label,
            enabled,
            checked,
            separator: false,
            children: Vec::new(),
            action: match act {
                Some(act) => EntryKind::User(act, Box::new(c.clone())),
                None => EntryKind::None,
            },
        });
    }

    pub fn divider(&mut self) {
        self.divider = true;
    }

    pub fn sub(&mut self, label: String, fill: impl FnOnce(&mut StatusMenu)) {
        let mut sub = StatusMenu::default();
        fill(&mut sub);
        if sub.entries.is_empty() {
            return;
        }
        self.separate();
        self.entries.push(MenuEntry {
            label,
            enabled: true,
            checked: None,
            separator: false,
            children: sub.entries,
            action: EntryKind::None,
        });
    }

    fn separate(&mut self) {
        if std::mem::take(&mut self.divider) && !self.entries.is_empty() {
            self.entries.push(MenuEntry {
                label: String::new(),
                enabled: true,
                checked: None,
                separator: true,
                children: Vec::new(),
                action: EntryKind::None,
            });
        }
    }
}

thread_local! {
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    static ACTIONS: RefCell<Vec<EntryKind>> = const { RefCell::new(Vec::new()) };
}

/// True while a declared `StatusItem` is visible and keeps the app alive with 0 windows.
pub(crate) fn keeps_running() -> bool {
    host().def.status_item.is_some() && SHOWN.get()
}

/// The window kind id declared as `StatusItem(panel:)`, if any.
pub(crate) fn panel_kind() -> Option<&'static str> {
    host().def.status_item.as_ref().and_then(|item| item.panel)
}

/// Present the native status context menu after any visible `StatusItem(panel:)`
/// window has been dismissed on GPUI's main thread.
pub(crate) fn show_context_menu(x: i32, y: i32) {
    platform::show_context_menu(x, y);
}

/// Build the full status menu entries (Open primary, app items, Open at Login, Quit)
/// and store their executable actions indexed by 1-based action IDs.
fn build_full_menu(def: &'static StatusItemDef) -> Vec<MenuEntry> {
    let app = host().def;
    let c = Ctx::detached("status_item");
    let primary_title = app
        .windows
        .iter()
        .find(|w| w.id == app.primary)
        .map(|w| crate::text::tr(w.title))
        .unwrap_or_else(|| crate::text::tr(app.name));
    let mut menu = StatusMenu::default();
    menu.entries.push(MenuEntry {
        label: crate::text::fmt(
            "bern.window.reopen",
            &[("title", crate::text::arg(&Value::Text(primary_title), None))],
        ),
        enabled: true,
        checked: None,
        separator: false,
        children: Vec::new(),
        action: EntryKind::ReopenPrimary,
    });
    menu.divider();
    (def.menu)(&c, &mut menu);
    menu.divider();
    if def.login_item {
        let on = crate::login_item::enabled();
        menu.separate();
        menu.entries.push(MenuEntry {
            label: crate::text::tr("bern.app.open_at_login"),
            enabled: true,
            checked: Some(on),
            separator: false,
            children: Vec::new(),
            action: EntryKind::LoginToggle(!on),
        });
    }
    menu.separate();
    menu.entries.push(MenuEntry {
        label: crate::text::tr("bern.app.quit"),
        enabled: true,
        checked: None,
        separator: false,
        children: Vec::new(),
        action: EntryKind::Quit,
    });
    menu.entries
}

/// Execute a queued status-menu action on GPUI's main thread.
pub(crate) fn invoke_action(id: usize, cx: &mut App) {
    let action = ACTIONS.with(|actions| {
        id.checked_sub(1)
            .and_then(|idx| actions.borrow().get(idx).cloned())
    });
    let Some(action) = action else {
        return;
    };
    match action {
        EntryKind::ReopenPrimary => {
            cx.activate(true);
            windows::reopen_primary(cx);
        }
        EntryKind::LoginToggle(next) => {
            crate::login_item::set(next);
            sync(cx);
        }
        EntryKind::Quit => windows::request_quit(cx),
        EntryKind::User(act, ctx) => {
            act(&ctx);
            sync(cx);
        }
        EntryKind::None => {}
    }
}

/// Initialize the native status item if declared on `def`.
pub(crate) fn init(def: &'static AppDef, cx: &mut App) {
    if def.status_item.is_some() {
        sync(cx);
    }
}

/// Refresh visibility, tooltip, icon, title, and menu state of the native status item.
pub(crate) fn sync(_cx: &mut App) {
    let Some(def) = host().def.status_item.as_ref() else {
        SHOWN.set(false);
        return;
    };
    let c = Ctx::detached("status_item");
    let visible = def.shown.is_none_or(|pred| pred(&c));
    SHOWN.set(visible);
    let label = (def.label)(&c);
    let title = def.title.map(|f| f(&c)).unwrap_or_default();
    let source = def.source.map(|f| f(&c)).unwrap_or_default();
    let template = def.template.is_some_and(|f| f(&c));
    platform::sync(def, visible, &label, &title, &source, template);
}

/// Tear down the native status item before the process exits.
pub(crate) fn remove() {
    SHOWN.set(false);
    platform::remove();
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{
        ACTIONS, EntryKind, MenuEntry, StatusAnchor, StatusItemDef, build_full_menu,
        read_source_bytes,
    };
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSEventMask, NSEventModifierFlags, NSEventType, NSImage, NSMenu, NSMenuItem,
        NSScreen, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
    };
    use objc2_foundation::{NSData, NSSize, NSString};
    use std::cell::RefCell;

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements and `MenuTarget` has no Drop.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "BernGpuiStatusMenuTarget"]
        struct MenuTarget;

        impl MenuTarget {
            #[unsafe(method(menuNeedsUpdate:))]
            fn menu_needs_update(&self, menu: &NSMenu) {
                populate_menu(menu, self);
            }

            #[unsafe(method(bernStatusItemAction:))]
            fn action(&self, sender: &NSMenuItem) {
                let tag = sender.tag();
                if tag > 0 {
                    crate::host::send_status_action(tag as usize);
                }
            }

            #[unsafe(method(bernStatusButtonClicked:))]
            fn button_clicked(&self, _sender: &AnyObject) {
                handle_button_click();
            }

            #[unsafe(method(bernAppDidResignActive:))]
            fn app_did_resign_active(&self, _notification: &AnyObject) {
                let has_panel = STATE.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .is_some_and(|s| s.panel.is_some())
                });
                if has_panel {
                    crate::host::send_status_app_deactivated();
                }
            }
        }
    );

    struct State {
        item: Option<Retained<NSStatusItem>>,
        menu: Option<Retained<NSMenu>>,
        target: Retained<MenuTarget>,
        panel: Option<&'static str>,
        showing_menu: bool,
        resign_observer_installed: bool,
        has_image: bool,
        last_tooltip: String,
        last_title: String,
        last_source: String,
        last_source_bytes: Option<Vec<u8>>,
        last_template: bool,
    }

    impl Drop for State {
        fn drop(&mut self) {
            if self.resign_observer_installed {
                remove_resign_observer(&self.target);
                self.resign_observer_installed = false;
            }
        }
    }

    fn install_resign_observer(target: &MenuTarget) {
        let target_ptr: *const AnyObject = (target as *const MenuTarget).cast::<AnyObject>();
        let name = NSString::from_str("NSApplicationDidResignActiveNotification");
        let nil: *const AnyObject = std::ptr::null();
        // SAFETY: standard Foundation notification observer registration; `State`
        // unregisters `target` before dropping.
        unsafe {
            let center: *mut AnyObject =
                msg_send![objc2::class!(NSNotificationCenter), defaultCenter];
            if !center.is_null() {
                let _: () = msg_send![
                    center,
                    addObserver: target_ptr,
                    selector: sel!(bernAppDidResignActive:),
                    name: &*name,
                    object: nil
                ];
            }
        }
    }

    fn remove_resign_observer(target: &MenuTarget) {
        let target_ptr: *const AnyObject = (target as *const MenuTarget).cast::<AnyObject>();
        // SAFETY: paired with `install_resign_observer`.
        unsafe {
            let center: *mut AnyObject =
                msg_send![objc2::class!(NSNotificationCenter), defaultCenter];
            if !center.is_null() {
                let _: () = msg_send![center, removeObserver: target_ptr];
            }
        }
    }

    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }

    fn new_target(mtm: MainThreadMarker) -> Retained<MenuTarget> {
        let this = MenuTarget::alloc(mtm).set_ivars(());
        // SAFETY: standard `NSObject.init`.
        unsafe { msg_send![super(this), init] }
    }

    fn primary_screen_height(mtm: MainThreadMarker) -> f64 {
        NSScreen::screens(mtm)
            .firstObject()
            .map(|screen| screen.frame().size.height)
            .unwrap_or(0.0)
    }

    fn anchor_for_item(item: &NSStatusItem, mtm: MainThreadMarker) -> Option<StatusAnchor> {
        let button = item.button(mtm)?;
        let win = button.window()?;
        let frame = win.frame();
        let primary_h = primary_screen_height(mtm);
        if primary_h <= 0.0 {
            return None;
        }
        let vis = win
            .screen()
            .or_else(|| NSScreen::mainScreen(mtm))
            .map(|screen| screen.visibleFrame())
            .unwrap_or_else(|| {
                objc2_foundation::NSRect::new(
                    objc2_foundation::NSPoint::new(0.0, 0.0),
                    NSSize::new(1440.0, primary_h),
                )
            });
        Some(StatusAnchor {
            x: frame.origin.x,
            y: primary_h - (frame.origin.y + frame.size.height),
            width: frame.size.width,
            height: frame.size.height,
            screen_x: vis.origin.x,
            screen_y: primary_h - (vis.origin.y + vis.size.height),
            screen_w: vis.size.width,
            screen_h: vis.size.height,
        })
    }

    fn handle_button_click() {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        let is_right_click = app.currentEvent().is_some_and(|event| {
            let ty = event.r#type();
            ty == NSEventType::RightMouseUp
                || ty == NSEventType::RightMouseDown
                || event
                    .modifierFlags()
                    .contains(NSEventModifierFlags::Control)
        });
        let snapshot = STATE.with(|slot| {
            slot.borrow()
                .as_ref()
                .filter(|s| !s.showing_menu)
                .map(|s| (s.item.clone(), s.menu.clone(), s.panel))
        });
        let Some((Some(item), menu, panel)) = snapshot else {
            return;
        };
        if is_right_click || panel.is_none() {
            if let Some(panel_id) = panel {
                crate::host::send_status_context_menu(panel_id, 0, 0);
                return;
            }
            if let Some(menu) = menu {
                item.setMenu(Some(&menu));
                if let Some(button) = item.button(mtm) {
                    // SAFETY: standard AppKit pattern to pop up the menu from a status button.
                    unsafe {
                        button.performClick(None);
                    }
                }
            }
            return;
        }
        if let Some(panel_id) = panel {
            let anchor = anchor_for_item(&item, mtm);
            crate::host::send_status_toggle_panel(panel_id, anchor);
        }
    }

    pub(super) fn show_context_menu(_x: i32, _y: i32) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let snapshot = STATE.with(|slot| {
            let mut slot = slot.borrow_mut();
            let state = slot.as_mut()?;
            if state.showing_menu {
                return None;
            }
            let item = state.item.clone()?;
            let menu = state.menu.clone()?;
            state.showing_menu = true;
            Some((item, menu, state.panel.is_some()))
        });
        let Some((item, menu, has_panel)) = snapshot else {
            return;
        };
        item.setMenu(Some(&menu));
        if let Some(button) = item.button(mtm) {
            // SAFETY: standard AppKit pattern to pop up the menu from a status button.
            unsafe {
                button.performClick(None);
            }
        }
        if has_panel {
            item.setMenu(None);
        }
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().as_mut() {
                state.showing_menu = false;
            }
        });
    }

    fn populate_menu(menu: &NSMenu, target: &MenuTarget) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(def) = crate::host::host().def.status_item.as_ref() else {
            return;
        };
        let entries = build_full_menu(def);
        let mut table = Vec::new();
        menu.removeAllItems();
        fill_ns_menu(mtm, menu, &entries, target, &mut table);
        ACTIONS.with(|actions| *actions.borrow_mut() = table);
    }

    fn fill_ns_menu(
        mtm: MainThreadMarker,
        menu: &NSMenu,
        entries: &[MenuEntry],
        target: &MenuTarget,
        table: &mut Vec<EntryKind>,
    ) {
        for entry in entries {
            if entry.separator {
                menu.addItem(&NSMenuItem::separatorItem(mtm));
                continue;
            }
            let title = NSString::from_str(&entry.label);
            let empty = NSString::from_str("");
            if !entry.children.is_empty() {
                let item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &title,
                        None,
                        &empty,
                    )
                };
                let sub = NSMenu::initWithTitle(NSMenu::alloc(mtm), &title);
                sub.setAutoenablesItems(false);
                fill_ns_menu(mtm, &sub, &entry.children, target, table);
                item.setSubmenu(Some(&sub));
                menu.addItem(&item);
                continue;
            }
            table.push(entry.action.clone());
            let tag = table.len() as isize;
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &title,
                    Some(sel!(bernStatusItemAction:)),
                    &empty,
                )
            };
            unsafe {
                item.setTarget(Some(target));
            }
            item.setTag(tag);
            item.setEnabled(entry.enabled);
            if let Some(checked) = entry.checked {
                item.setState(if checked { 1 } else { 0 });
            }
            menu.addItem(&item);
        }
    }

    fn source_image(bytes: &[u8], template: bool) -> Option<Retained<NSImage>> {
        let data = NSData::with_bytes(bytes);
        let img = NSImage::initWithData(NSImage::alloc(), &data)?;
        let orig = img.size();
        let h = 18.0;
        let w = if orig.height > 0.0 && orig.width > 0.0 {
            (orig.width * h / orig.height).clamp(1.0, 64.0)
        } else {
            18.0
        };
        img.setSize(NSSize::new(w, h));
        img.setTemplate(template);
        Some(img)
    }

    fn status_image(def: &'static StatusItemDef) -> Option<Retained<NSImage>> {
        if let Some((_, bytes)) = def
            .image
            .iter()
            .find(|(side, _)| *side == 32)
            .or_else(|| def.image.last())
        {
            let data = NSData::with_bytes(bytes);
            if let Some(img) = NSImage::initWithData(NSImage::alloc(), &data) {
                img.setSize(NSSize::new(18.0, 18.0));
                img.setTemplate(true);
                return Some(img);
            }
        }
        let mtm = MainThreadMarker::new()?;
        let app = NSApplication::sharedApplication(mtm);
        let icon: Option<Retained<NSImage>> = unsafe { msg_send![&app, applicationIconImage] };
        if let Some(icon) = icon {
            let copy: Option<Retained<NSImage>> = unsafe { msg_send![&icon, copy] };
            if let Some(img) = copy {
                img.setSize(NSSize::new(18.0, 18.0));
                return Some(img);
            }
        }
        None
    }

    pub(super) fn sync(
        def: &'static StatusItemDef,
        visible: bool,
        label: &str,
        title: &str,
        source: &str,
        template: bool,
    ) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        STATE.with(|slot| {
            let mut slot = slot.borrow_mut();
            let state = slot.get_or_insert_with(|| State {
                item: None,
                menu: None,
                target: new_target(mtm),
                panel: def.panel,
                showing_menu: false,
                resign_observer_installed: false,
                has_image: false,
                last_tooltip: String::new(),
                last_title: String::new(),
                last_source: String::new(),
                last_source_bytes: None,
                last_template: false,
            });
            state.panel = def.panel;
            if !visible {
                if state.resign_observer_installed {
                    remove_resign_observer(&state.target);
                    state.resign_observer_installed = false;
                }
                if let Some(item) = state.item.take() {
                    NSStatusBar::systemStatusBar().removeStatusItem(&item);
                }
                state.menu = None;
                return;
            }
            let want_observer = def.panel.is_some();
            if want_observer && !state.resign_observer_installed {
                install_resign_observer(&state.target);
                state.resign_observer_installed = true;
            } else if !want_observer && state.resign_observer_installed {
                remove_resign_observer(&state.target);
                state.resign_observer_installed = false;
            }
            let mut created = false;
            if state.item.is_none() {
                created = true;
                let item =
                    NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
                let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(""));
                menu.setAutoenablesItems(false);
                // SAFETY: `MenuTarget` implements `menuNeedsUpdate:`.
                let delegate_ptr: *const AnyObject =
                    (&*state.target as *const MenuTarget).cast::<AnyObject>();
                unsafe {
                    let _: () = msg_send![&menu, setDelegate: delegate_ptr];
                }
                if def.panel.is_some() {
                    if let Some(button) = item.button(mtm) {
                        unsafe {
                            button.setTarget(Some(&state.target));
                            button.setAction(Some(sel!(bernStatusButtonClicked:)));
                        }
                        let _ = button
                            .sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
                    }
                } else {
                    item.setMenu(Some(&menu));
                }
                state.menu = Some(menu);
                state.item = Some(item);
                state.last_tooltip.clear();
                state.last_title.clear();
            }

            let is_served = !source.is_empty() && bern_ffi::files::served(source);
            let served_bytes = if is_served {
                read_source_bytes(source)
            } else {
                None
            };
            let source_changed = state.last_source != source
                || (is_served && state.last_source_bytes != served_bytes);
            let icon_needs_update = created || source_changed || state.last_template != template;
            if icon_needs_update {
                let bytes = if source.is_empty() {
                    None
                } else if is_served {
                    served_bytes
                } else if source_changed || created {
                    read_source_bytes(source)
                } else {
                    state.last_source_bytes.clone()
                };
                state.last_source = source.to_string();
                state.last_source_bytes = bytes;
                state.last_template = template;
                if let Some(item) = &state.item
                    && let Some(button) = item.button(mtm)
                {
                    let img = state
                        .last_source_bytes
                        .as_deref()
                        .and_then(|raw| source_image(raw, template))
                        .or_else(|| status_image(def));
                    if let Some(img) = img {
                        button.setImage(Some(&img));
                        state.has_image = true;
                    } else {
                        button.setImage(None);
                        state.has_image = false;
                    }
                }
            }

            if (created || icon_needs_update || state.last_title != title)
                && let Some(item) = &state.item
                && let Some(button) = item.button(mtm)
            {
                let shown_title = if !title.is_empty() {
                    title.to_string()
                } else if state.has_image {
                    String::new()
                } else {
                    crate::text::tr(crate::host::host().def.name)
                };
                button.setTitle(&NSString::from_str(&shown_title));
                state.last_title = title.to_string();
            }

            if (created || state.last_tooltip != label)
                && let Some(item) = &state.item
                && let Some(button) = item.button(mtm)
            {
                let tip = NSString::from_str(label);
                button.setToolTip(Some(&tip));
                state.last_tooltip = label.to_string();
            }
        });
    }

    pub(super) fn remove() {
        STATE.with(|slot| {
            if let Some(mut state) = slot.borrow_mut().take()
                && let Some(item) = state.item.take()
            {
                NSStatusBar::systemStatusBar().removeStatusItem(&item);
            }
        });
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{
        ACTIONS, EntryKind, MenuEntry, StatusAnchor, StatusItemDef, build_full_menu,
        compose_tooltip, read_source_bytes,
    };
    use std::cell::RefCell;
    use std::ffi::c_void;
    use win32::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use win32::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
        DeleteObject, GetDC, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromRect, ReleaseDC,
    };
    use win32::Win32::System::LibraryLoader::GetModuleHandleW;
    use win32::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use win32::Win32::UI::HiDpi::{
        GetDpiForMonitor, GetDpiForSystem, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI,
    };
    use win32::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NIM_SETVERSION, NIN_SELECT, NOTIFY_ICON_DATA_FLAGS, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
        NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
    };
    use win32::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, GetMenuItemCount, GetSystemMetrics, HICON, HMENU,
        ICONINFO, IMAGE_ICON, LR_SHARED, LoadImageW, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR,
        MF_STRING, PostMessageW, RegisterClassW, RegisterWindowMessageW, SM_CXSMICON,
        SM_MENUDROPALIGNMENT, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY,
        TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_APP, WM_CONTEXTMENU,
        WM_NULL, WM_SETTINGCHANGE, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
    };
    use win32::core::{GUID, PCWSTR};

    const ICON_ID: u32 = 1;
    const CALLBACK_MSG: u32 = WM_APP + 1;
    // `NIN_KEYSELECT` (`WM_USER + 1`) is `NIN_SELECT + 1` in ShellAPI.h.
    const NIN_KEYSELECT: u32 = NIN_SELECT + 1;

    struct State {
        hwnd: HWND,
        taskbar_created: u32,
        shown: bool,
        tooltip: String,
        custom_icon: Option<HICON>,
        last_source: String,
        last_source_bytes: Option<Vec<u8>>,
        last_template: bool,
        panel: Option<&'static str>,
    }

    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn system_uses_light_theme() -> bool {
        let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let val = wide("SystemUsesLightTheme");
        let mut light: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(val.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut light as *mut u32 as *mut c_void),
                Some(&mut size),
            )
        };
        status.is_ok() && light != 0
    }

    fn hicon_from_png(png: &[u8], tint: Option<(u8, u8, u8)>, side: u32) -> Option<HICON> {
        let resized = image::load_from_memory(png)
            .ok()?
            .resize(side, side, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        let (rw, rh) = resized.dimensions();
        let ox = (side.saturating_sub(rw)) / 2;
        let oy = (side.saturating_sub(rh)) / 2;
        let mut canvas = vec![0u8; (side * side * 4) as usize];
        let src_raw = resized.as_raw();
        for y in 0..rh {
            for x in 0..rw {
                let si = ((y * rw + x) * 4) as usize;
                let di = (((y + oy) * side + (x + ox)) * 4) as usize;
                canvas[di..di + 4].copy_from_slice(&src_raw[si..si + 4]);
            }
        }
        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = side as i32;
        bmi.bmiHeader.biHeight = -(side as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;
        let mut bits: *mut c_void = std::ptr::null_mut();
        unsafe {
            let dc = GetDC(None);
            let color_bmp =
                CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let _ = ReleaseDC(None, dc);
            if bits.is_null() {
                let _ = DeleteObject(color_bmp.into());
                return None;
            }
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (side * side * 4) as usize);
            for (src, out) in canvas
                .as_chunks::<4>()
                .0
                .iter()
                .zip(dst.as_chunks_mut::<4>().0.iter_mut())
            {
                let a = src[3];
                if let Some((tr, tg, tb)) = tint {
                    out[0] = tb;
                    out[1] = tg;
                    out[2] = tr;
                } else {
                    out[0] = src[2];
                    out[1] = src[1];
                    out[2] = src[0];
                }
                out[3] = a;
            }
            let mask_stride = (side as usize).div_ceil(16) * 2;
            let mut mask = vec![0u8; mask_stride * side as usize];
            for y in 0..side as usize {
                for x in 0..side as usize {
                    if canvas[(y * side as usize + x) * 4 + 3] == 0 {
                        mask[y * mask_stride + (x / 8)] |= 0x80u8 >> (x & 7);
                    }
                }
            }
            let mask_bmp = CreateBitmap(
                side as i32,
                side as i32,
                1,
                1,
                Some(mask.as_ptr().cast::<c_void>()),
            );
            let info = ICONINFO {
                fIcon: true.into(),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask_bmp,
                hbmColor: color_bmp,
            };
            let icon = CreateIconIndirect(&info).ok();
            let _ = DeleteObject(color_bmp.into());
            let _ = DeleteObject(mask_bmp.into());
            icon
        }
    }

    fn resolve_icon(
        def: &'static StatusItemDef,
        source_bytes: Option<&[u8]>,
        template: bool,
        prev: &mut Option<HICON>,
    ) -> HICON {
        let side = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) }.max(16) as u32;
        if let Some(png) = source_bytes {
            let tint = template.then(|| {
                if system_uses_light_theme() {
                    (0, 0, 0)
                } else {
                    (255, 255, 255)
                }
            });
            if let Some(icon) = hicon_from_png(png, tint, side) {
                if let Some(old) = prev.replace(icon) {
                    unsafe {
                        let _ = DestroyIcon(old);
                    }
                }
                return icon;
            }
        }
        if !def.image.is_empty() {
            let best = def
                .image
                .iter()
                .min_by_key(|(s, _)| (*s - side as i32).abs())
                .map(|(_, bytes)| *bytes);
            if let Some(png) = best {
                let tint = if system_uses_light_theme() {
                    (0, 0, 0)
                } else {
                    (255, 255, 255)
                };
                if let Some(icon) = hicon_from_png(png, Some(tint), side) {
                    if let Some(old) = prev.replace(icon) {
                        unsafe {
                            let _ = DestroyIcon(old);
                        }
                    }
                    return icon;
                }
            }
        }
        if let Some(old) = prev.take() {
            unsafe {
                let _ = DestroyIcon(old);
            }
        }
        unsafe {
            let inst = GetModuleHandleW(None).unwrap_or_default();
            // `MAKEINTRESOURCEW(1)` encodes integer resource ID 1 in the low 16 bits.
            #[allow(clippy::manual_dangling_ptr)]
            let res_id = PCWSTR(1usize as *const u16);
            LoadImageW(
                Some(inst.into()),
                res_id,
                IMAGE_ICON,
                side as i32,
                side as i32,
                LR_SHARED,
            )
            .map(|h| HICON(h.0))
            .unwrap_or_default()
        }
    }

    fn monitor_dpi(monitor: HMONITOR) -> u32 {
        if !monitor.0.is_null() {
            let mut dpi_x = 0u32;
            let mut dpi_y = 0u32;
            if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
                .is_ok()
                && dpi_x > 0
            {
                return dpi_x.max(96);
            }
        }
        unsafe { GetDpiForSystem() }.max(96)
    }

    fn anchor_for_icon(hwnd: HWND) -> Option<StatusAnchor> {
        let ident = NOTIFYICONIDENTIFIER {
            cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: hwnd,
            uID: ICON_ID,
            guidItem: GUID::zeroed(),
        };
        let rect: RECT = unsafe { Shell_NotifyIconGetRect(&ident) }.ok()?;
        let monitor = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let work = if unsafe { GetMonitorInfoW(monitor, &mut info).as_bool() } {
            info.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            }
        };
        let mon_dpi = monitor_dpi(monitor);
        Some(StatusAnchor {
            icon_left: rect.left,
            icon_top: rect.top,
            icon_right: rect.right,
            icon_bottom: rect.bottom,
            work_left: work.left,
            work_top: work.top,
            work_right: work.right,
            work_bottom: work.bottom,
            mon_dpi,
        })
    }

    fn notify_data(hwnd: HWND, flags: NOTIFY_ICON_DATA_FLAGS) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ICON_ID,
            uFlags: flags,
            ..Default::default()
        }
    }

    fn set_tip(data: &mut NOTIFYICONDATAW, tooltip: &str) {
        let w = wide(tooltip);
        let len = w.len().min(data.szTip.len().saturating_sub(1));
        data.szTip[..len].copy_from_slice(&w[..len]);
        data.szTip[len] = 0;
    }

    fn add_icon(state: &mut State, def: &'static StatusItemDef) {
        let mut data = notify_data(state.hwnd, NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP);
        data.uCallbackMessage = CALLBACK_MSG;
        data.hIcon = resolve_icon(
            def,
            state.last_source_bytes.as_deref(),
            state.last_template,
            &mut state.custom_icon,
        );
        set_tip(&mut data, &state.tooltip);
        unsafe {
            if Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            }
        }
    }

    fn fill_hmenu(hmenu: HMENU, entries: &[MenuEntry], table: &mut Vec<EntryKind>) {
        for entry in entries {
            if entry.separator {
                unsafe {
                    if GetMenuItemCount(Some(hmenu)) > 0 {
                        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
                    }
                }
                continue;
            }
            let label = wide(&entry.label);
            if !entry.children.is_empty() {
                let Ok(sub) = (unsafe { CreatePopupMenu() }) else {
                    continue;
                };
                fill_hmenu(sub, &entry.children, table);
                unsafe {
                    if GetMenuItemCount(Some(sub)) == 0 {
                        let _ = DestroyMenu(sub);
                    } else {
                        let _ =
                            AppendMenuW(hmenu, MF_POPUP, sub.0 as usize, PCWSTR(label.as_ptr()));
                    }
                }
                continue;
            }
            table.push(entry.action.clone());
            let id = table.len();
            let mut flags = MF_STRING;
            if !entry.enabled {
                flags |= MF_GRAYED;
            }
            if entry.checked == Some(true) {
                flags |= MF_CHECKED;
            }
            unsafe {
                let _ = AppendMenuW(hmenu, flags, id, PCWSTR(label.as_ptr()));
            }
        }
    }

    fn popup_menu(hwnd: HWND, x: i32, y: i32) {
        let Some(def) = crate::host::host().def.status_item.as_ref() else {
            return;
        };
        let entries = build_full_menu(def);
        let Ok(hmenu) = (unsafe { CreatePopupMenu() }) else {
            return;
        };
        let mut table = Vec::new();
        fill_hmenu(hmenu, &entries, &mut table);
        ACTIONS.with(|actions| *actions.borrow_mut() = table);
        unsafe {
            let _ = SetForegroundWindow(hwnd);
            let align = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 {
                TPM_RIGHTALIGN
            } else {
                TPM_LEFTALIGN
            };
            let chosen = TrackPopupMenuEx(
                hmenu,
                (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | align).0,
                x,
                y,
                hwnd,
                None,
            );
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(hmenu);
            if chosen.0 > 0 {
                crate::host::send_status_action(chosen.0 as usize);
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == CALLBACK_MSG {
            let ev = (lparam.0 & 0xffff) as u32;
            if ev == NIN_SELECT || ev == NIN_KEYSELECT {
                let panel = STATE.with(|slot| slot.borrow().as_ref().and_then(|s| s.panel));
                if let Some(panel_id) = panel {
                    let anchor = anchor_for_icon(hwnd);
                    crate::host::send_status_toggle_panel(panel_id, anchor);
                } else {
                    crate::host::send_status_reopen();
                }
            } else if ev == WM_CONTEXTMENU {
                let x = (wparam.0 & 0xffff) as i16 as i32;
                let y = ((wparam.0 >> 16) & 0xffff) as i16 as i32;
                let panel = STATE.with(|slot| slot.borrow().as_ref().and_then(|s| s.panel));
                if let Some(panel_id) = panel {
                    crate::host::send_status_context_menu(panel_id, x, y);
                } else {
                    popup_menu(hwnd, x, y);
                }
            }
            return LRESULT(0);
        }
        let mut handled = false;
        STATE.with(|slot| {
            let mut slot = slot.borrow_mut();
            let Some(state) = slot.as_mut() else {
                return;
            };
            if state.taskbar_created != 0 && msg == state.taskbar_created {
                if state.shown
                    && let Some(def) = crate::host::host().def.status_item.as_ref()
                {
                    add_icon(state, def);
                }
                handled = true;
            } else if msg == WM_SETTINGCHANGE
                && state.shown
                && let Some(def) = crate::host::host().def.status_item.as_ref()
                && (!def.image.is_empty()
                    || (state.last_template && state.last_source_bytes.is_some()))
            {
                let mut data = notify_data(hwnd, NIF_ICON);
                data.hIcon = resolve_icon(
                    def,
                    state.last_source_bytes.as_deref(),
                    state.last_template,
                    &mut state.custom_icon,
                );
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
                }
            }
        });
        if handled {
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    pub(super) fn sync(
        def: &'static StatusItemDef,
        visible: bool,
        label: &str,
        title: &str,
        source: &str,
        template: bool,
    ) {
        let tooltip = compose_tooltip(label, title);
        STATE.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                let class_name = wide("BernGpuiStatusArea");
                let empty = wide("");
                let inst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: inst.into(),
                    lpszClassName: PCWSTR(class_name.as_ptr()),
                    ..Default::default()
                };
                unsafe {
                    let _ = RegisterClassW(&wc);
                }
                let Ok(hwnd) = (unsafe {
                    CreateWindowExW(
                        WS_EX_TOOLWINDOW,
                        PCWSTR(class_name.as_ptr()),
                        PCWSTR(empty.as_ptr()),
                        WS_POPUP,
                        0,
                        0,
                        0,
                        0,
                        None,
                        None,
                        Some(inst.into()),
                        None,
                    )
                }) else {
                    return;
                };
                let tb = wide("TaskbarCreated");
                let taskbar_created = unsafe { RegisterWindowMessageW(PCWSTR(tb.as_ptr())) };
                *slot = Some(State {
                    hwnd,
                    taskbar_created,
                    shown: false,
                    tooltip: String::new(),
                    custom_icon: None,
                    last_source: String::new(),
                    last_source_bytes: None,
                    last_template: false,
                    panel: def.panel,
                });
            }
            let Some(state) = slot.as_mut() else {
                return;
            };
            state.panel = def.panel;
            let tip_changed = state.tooltip != tooltip;
            state.tooltip = tooltip;

            let is_served = !source.is_empty() && bern_ffi::files::served(source);
            let served_bytes = if is_served {
                read_source_bytes(source)
            } else {
                None
            };
            let source_changed = state.last_source != source
                || (is_served && state.last_source_bytes != served_bytes);
            let icon_changed = source_changed || state.last_template != template;
            if icon_changed {
                let bytes = if source.is_empty() {
                    None
                } else if is_served {
                    served_bytes
                } else if source_changed {
                    read_source_bytes(source)
                } else {
                    state.last_source_bytes.clone()
                };
                state.last_source = source.to_string();
                state.last_source_bytes = bytes;
                state.last_template = template;
            }

            if visible && !state.shown {
                state.shown = true;
                add_icon(state, def);
            } else if !visible && state.shown {
                state.shown = false;
                let data = notify_data(state.hwnd, NOTIFY_ICON_DATA_FLAGS(0));
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &data);
                }
            } else if visible && (tip_changed || icon_changed) {
                let mut flags = NOTIFY_ICON_DATA_FLAGS(0);
                if tip_changed {
                    flags |= NIF_TIP | NIF_SHOWTIP;
                }
                if icon_changed {
                    flags |= NIF_ICON;
                }
                let mut data = notify_data(state.hwnd, flags);
                if tip_changed {
                    set_tip(&mut data, &state.tooltip);
                }
                if icon_changed {
                    data.hIcon = resolve_icon(
                        def,
                        state.last_source_bytes.as_deref(),
                        state.last_template,
                        &mut state.custom_icon,
                    );
                }
                unsafe {
                    if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
                        add_icon(state, def);
                    }
                }
            }
        });
    }

    pub(super) fn show_context_menu(x: i32, y: i32) {
        let hwnd = STATE.with(|slot| slot.borrow().as_ref().map(|s| s.hwnd));
        if let Some(hwnd) = hwnd {
            popup_menu(hwnd, x, y);
        }
    }

    pub(super) fn remove() {
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().take() {
                if state.shown {
                    let data = notify_data(state.hwnd, NOTIFY_ICON_DATA_FLAGS(0));
                    unsafe {
                        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
                    }
                }
                if let Some(icon) = state.custom_icon {
                    unsafe {
                        let _ = DestroyIcon(icon);
                    }
                }
                unsafe {
                    let _ = DestroyWindow(state.hwnd);
                }
            }
        });
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod platform {
    use super::{
        ACTIONS, EntryKind, MenuEntry, StatusItemDef, build_full_menu, compose_tooltip,
        read_source_bytes,
    };
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use zbus::interface;
    use zbus::object_server::SignalEmitter;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    #[derive(Clone)]
    struct DbusEntry {
        id: i32,
        label: String,
        enabled: bool,
        checked: Option<bool>,
        separator: bool,
        children: Vec<DbusEntry>,
    }

    #[derive(Clone)]
    struct Snapshot {
        id: String,
        title: String,
        shown: bool,
        pixmaps: Vec<(i32, i32, Vec<u8>)>,
        icon_rev: u64,
        menu: Vec<DbusEntry>,
        revision: u32,
        dark: bool,
        source_bytes: Option<Vec<u8>>,
        template: bool,
        def_image: &'static [(i32, &'static [u8])],
        app_icon_bytes: Option<Vec<u8>>,
    }

    type MenuLayout = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

    fn entry_props(entry: &DbusEntry) -> HashMap<String, OwnedValue> {
        let mut props = HashMap::new();
        if entry.separator {
            let _ = props.insert(
                "type".to_string(),
                Value::from("separator").try_into().unwrap(),
            );
            return props;
        }
        let _ = props.insert(
            "label".to_string(),
            Value::from(entry.label.clone()).try_into().unwrap(),
        );
        let _ = props.insert(
            "enabled".to_string(),
            Value::from(entry.enabled).try_into().unwrap(),
        );
        if let Some(checked) = entry.checked {
            let _ = props.insert(
                "toggle-type".to_string(),
                Value::from("checkmark").try_into().unwrap(),
            );
            let _ = props.insert(
                "toggle-state".to_string(),
                Value::from(if checked { 1i32 } else { 0i32 })
                    .try_into()
                    .unwrap(),
            );
        }
        if !entry.children.is_empty() {
            let _ = props.insert(
                "children-display".to_string(),
                Value::from("submenu").try_into().unwrap(),
            );
        }
        props
    }

    fn build_layout(entry: &DbusEntry, depth: i32) -> MenuLayout {
        let props = entry_props(entry);
        let children = if depth == 0 {
            Vec::new()
        } else {
            let next = if depth > 0 { depth - 1 } else { -1 };
            entry
                .children
                .iter()
                .filter_map(|child| {
                    let sub = build_layout(child, next);
                    OwnedValue::try_from(Value::from(sub)).ok()
                })
                .collect()
        };
        (entry.id, props, children)
    }

    fn find_entry(entries: &[DbusEntry], id: i32) -> Option<&DbusEntry> {
        for e in entries {
            if e.id == id {
                return Some(e);
            }
            if let Some(found) = find_entry(&e.children, id) {
                return Some(found);
            }
        }
        None
    }

    type SniPixmap = (i32, i32, Vec<u8>);
    type SniToolTip = (String, Vec<SniPixmap>, String, String);

    struct SniService {
        state: Arc<Mutex<Snapshot>>,
        panel: Option<&'static str>,
    }

    #[interface(name = "org.kde.StatusNotifierItem")]
    impl SniService {
        fn activate(&self, _x: i32, _y: i32) {
            if let Some(panel_id) = self.panel {
                crate::host::send_status_toggle_panel(panel_id, None);
            } else {
                crate::host::send_status_reopen();
            }
        }
        fn secondary_activate(&self, _x: i32, _y: i32) {
            crate::host::send_status_reopen();
        }
        fn context_menu(&self, _x: i32, _y: i32) {
            if let Some(panel_id) = self.panel {
                crate::host::send_status_dismiss_panel(panel_id);
            }
        }
        fn scroll(&self, _delta: i32, _orientation: &str) {}
        fn provide_xdg_activation_token(&self, _token: &str) {}

        #[zbus(property)]
        fn category(&self) -> String {
            "ApplicationStatus".into()
        }
        #[zbus(property)]
        fn id(&self) -> String {
            self.state.lock().map(|s| s.id.clone()).unwrap_or_default()
        }
        #[zbus(property)]
        fn title(&self) -> String {
            self.state
                .lock()
                .map(|s| s.title.clone())
                .unwrap_or_default()
        }
        #[zbus(property)]
        fn status(&self) -> String {
            let shown = self.state.lock().map(|s| s.shown).unwrap_or(false);
            if shown { "Active" } else { "Passive" }.into()
        }
        #[zbus(property)]
        fn window_id(&self) -> i32 {
            0
        }
        #[zbus(property)]
        fn icon_name(&self) -> String {
            String::new()
        }
        #[zbus(property)]
        fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
            self.state
                .lock()
                .map(|s| s.pixmaps.clone())
                .unwrap_or_default()
        }
        #[zbus(property)]
        fn overlay_icon_name(&self) -> String {
            String::new()
        }
        #[zbus(property)]
        fn overlay_icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
            Vec::new()
        }
        #[zbus(property)]
        fn attention_icon_name(&self) -> String {
            String::new()
        }
        #[zbus(property)]
        fn attention_icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
            Vec::new()
        }
        #[zbus(property)]
        fn attention_movie_name(&self) -> String {
            String::new()
        }
        #[zbus(property)]
        fn tool_tip(&self) -> SniToolTip {
            let title = self
                .state
                .lock()
                .map(|s| s.title.clone())
                .unwrap_or_default();
            (String::new(), Vec::new(), title, String::new())
        }
        #[zbus(property)]
        fn item_is_menu(&self) -> bool {
            false
        }
        #[zbus(property)]
        fn menu(&self) -> OwnedObjectPath {
            OwnedObjectPath::try_from("/MenuBar").expect("valid object path")
        }

        #[zbus(signal)]
        async fn new_title(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
        #[zbus(signal)]
        async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
        #[zbus(signal)]
        async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
        #[zbus(signal)]
        async fn new_status(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;
    }

    struct DbusMenuService {
        state: Arc<Mutex<Snapshot>>,
        panel: Option<&'static str>,
    }

    #[interface(name = "com.canonical.dbusmenu")]
    impl DbusMenuService {
        fn get_layout(
            &self,
            parent_id: i32,
            recursion_depth: i32,
            _property_names: Vec<String>,
        ) -> (u32, MenuLayout) {
            let Ok(snap) = self.state.lock() else {
                return (1, (0, HashMap::new(), Vec::new()));
            };
            let root = DbusEntry {
                id: 0,
                label: String::new(),
                enabled: true,
                checked: None,
                separator: false,
                children: snap.menu.clone(),
            };
            let target = if parent_id == 0 {
                &root
            } else {
                find_entry(&snap.menu, parent_id).unwrap_or(&root)
            };
            (snap.revision, build_layout(target, recursion_depth))
        }

        fn get_group_properties(
            &self,
            ids: Vec<i32>,
            _property_names: Vec<String>,
        ) -> Vec<(i32, HashMap<String, OwnedValue>)> {
            let Ok(snap) = self.state.lock() else {
                return Vec::new();
            };
            ids.into_iter()
                .filter_map(|id| find_entry(&snap.menu, id).map(|e| (id, entry_props(e))))
                .collect()
        }

        fn get_property(&self, id: i32, name: &str) -> OwnedValue {
            self.state
                .lock()
                .ok()
                .and_then(|snap| {
                    find_entry(&snap.menu, id).and_then(|e| entry_props(e).remove(name))
                })
                .unwrap_or_else(|| Value::from("").try_into().unwrap())
        }

        fn event(&self, id: i32, event_id: &str, _data: OwnedValue, _timestamp: u32) {
            if event_id == "clicked" && id > 0 {
                crate::host::send_status_action(id as usize);
            }
        }

        fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
            for (id, ev, _, _) in events {
                if ev == "clicked" && id > 0 {
                    crate::host::send_status_action(id as usize);
                }
            }
            Vec::new()
        }

        fn about_to_show(&self, _id: i32) -> bool {
            if let Some(panel_id) = self.panel {
                crate::host::send_status_dismiss_panel(panel_id);
            }
            false
        }

        fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
            if let Some(panel_id) = self.panel {
                crate::host::send_status_dismiss_panel(panel_id);
            }
            (Vec::new(), Vec::new())
        }

        #[zbus(property)]
        fn version(&self) -> u32 {
            3
        }
        #[zbus(property)]
        fn text_direction(&self) -> String {
            "ltr".into()
        }
        #[zbus(property)]
        fn status(&self) -> String {
            "normal".into()
        }
        #[zbus(property)]
        fn icon_theme_path(&self) -> Vec<String> {
            Vec::new()
        }

        #[zbus(signal)]
        async fn layout_updated(
            emitter: &SignalEmitter<'_>,
            revision: u32,
            parent: i32,
        ) -> zbus::Result<()>;
    }

    fn bar_is_dark(scheme: u32) -> bool {
        let gnome = std::env::var("XDG_CURRENT_DESKTOP")
            .map(|desktop| {
                desktop
                    .split(':')
                    .any(|part| part.eq_ignore_ascii_case("GNOME"))
            })
            .unwrap_or(false);
        gnome || scheme == 1
    }

    fn rgba_to_argb_pixmap(img: &image::RgbaImage, tint: Option<u8>) -> (i32, i32, Vec<u8>) {
        let (w, h) = img.dimensions();
        let mut argb = Vec::with_capacity((w * h * 4) as usize);
        for px in img.as_raw().as_chunks::<4>().0 {
            let (r, g, b, a) = match tint {
                Some(shade) => (shade, shade, shade, px[3]),
                None => (px[0], px[1], px[2], px[3]),
            };
            argb.extend_from_slice(&[a, r, g, b]);
        }
        (w as i32, h as i32, argb)
    }

    fn png_to_argb_pixmap(bytes: &[u8], tint: Option<u8>) -> Option<(i32, i32, Vec<u8>)> {
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        Some(rgba_to_argb_pixmap(&img, tint))
    }

    fn decode_source_pixmaps(bytes: &[u8], template: bool, dark: bool) -> Vec<(i32, i32, Vec<u8>)> {
        let Ok(base) = image::load_from_memory(bytes) else {
            return Vec::new();
        };
        let tint = template.then_some(if dark { 255u8 } else { 0u8 });
        [22u32, 32, 48]
            .into_iter()
            .map(|side| {
                let scaled = base
                    .resize(side, side, image::imageops::FilterType::Lanczos3)
                    .to_rgba8();
                rgba_to_argb_pixmap(&scaled, tint)
            })
            .collect()
    }

    fn build_pixmaps_from_parts(
        def_image: &'static [(i32, &'static [u8])],
        app_icon_bytes: Option<&[u8]>,
        source_bytes: Option<&[u8]>,
        template: bool,
        dark: bool,
    ) -> Vec<(i32, i32, Vec<u8>)> {
        if let Some(bytes) = source_bytes {
            let decoded = decode_source_pixmaps(bytes, template, dark);
            if !decoded.is_empty() {
                return decoded;
            }
        }
        if !def_image.is_empty() {
            let shade = if dark { 255u8 } else { 0u8 };
            return def_image
                .iter()
                .filter_map(|(_, bytes)| png_to_argb_pixmap(bytes, Some(shade)))
                .collect();
        }
        if let Some(bytes) = app_icon_bytes
            && let Some(px) = png_to_argb_pixmap(bytes, None)
        {
            return vec![px];
        }
        Vec::new()
    }

    fn to_dbus_entries(entries: &[MenuEntry], table: &mut Vec<EntryKind>) -> Vec<DbusEntry> {
        let mut out = Vec::with_capacity(entries.len());
        for entry in entries {
            if entry.separator {
                out.push(DbusEntry {
                    id: -((table.len() as i32) + 10000),
                    label: String::new(),
                    enabled: true,
                    checked: None,
                    separator: true,
                    children: Vec::new(),
                });
                continue;
            }
            if !entry.children.is_empty() {
                let sub = to_dbus_entries(&entry.children, table);
                out.push(DbusEntry {
                    id: -((table.len() as i32) + 20000),
                    label: entry.label.clone(),
                    enabled: true,
                    checked: None,
                    separator: false,
                    children: sub,
                });
                continue;
            }
            table.push(entry.action.clone());
            out.push(DbusEntry {
                id: table.len() as i32,
                label: entry.label.clone(),
                enabled: entry.enabled,
                checked: entry.checked,
                separator: false,
                children: Vec::new(),
            });
        }
        out
    }

    struct Handle {
        state: Arc<Mutex<Snapshot>>,
        notify: futures::channel::mpsc::UnboundedSender<bool>,
        last_source: String,
        last_source_bytes: Option<Vec<u8>>,
        last_template: bool,
    }

    thread_local! {
        static HANDLE: RefCell<Option<Handle>> = const { RefCell::new(None) };
    }

    fn unpack_u32_variant(val: &Value<'_>) -> Option<u32> {
        match val {
            Value::U32(n) => Some(*n),
            Value::Value(inner) => unpack_u32_variant(inner),
            _ => None,
        }
    }

    fn start_dbus(initial: Snapshot, panel: Option<&'static str>) -> Handle {
        let initial_source_bytes = initial.source_bytes.clone();
        let initial_template = initial.template;
        let state = Arc::new(Mutex::new(initial));
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<bool>();
        let shared = Arc::clone(&state);
        std::thread::spawn(move || {
            let _ = futures::executor::block_on(async move {
                use futures::StreamExt;
                let bus_name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
                let conn = zbus::connection::Builder::session()
                    .ok()?
                    .name(bus_name.as_str())
                    .ok()?
                    .serve_at(
                        "/StatusNotifierItem",
                        SniService {
                            state: Arc::clone(&shared),
                            panel,
                        },
                    )
                    .ok()?
                    .serve_at(
                        "/MenuBar",
                        DbusMenuService {
                            state: Arc::clone(&shared),
                            panel,
                        },
                    )
                    .ok()?
                    .build()
                    .await
                    .ok()?;
                let _ = conn
                    .call_method(
                        Some("org.kde.StatusNotifierWatcher"),
                        "/StatusNotifierWatcher",
                        Some("org.kde.StatusNotifierWatcher"),
                        "RegisterStatusNotifierItem",
                        &(bus_name.as_str(),),
                    )
                    .await;
                let mut last_icon_rev = shared.lock().map(|s| s.icon_rev).unwrap_or(0);
                // Read desktop colour scheme from portal so monochrome icons follow light/dark bar.
                if let Ok(reply) = conn
                    .call_method(
                        Some("org.freedesktop.portal.Desktop"),
                        "/org/freedesktop/portal/desktop",
                        Some("org.freedesktop.portal.Settings"),
                        "Read",
                        &("org.freedesktop.appearance", "color-scheme"),
                    )
                    .await
                    && let Ok(val) = reply.body().deserialize::<OwnedValue>()
                    && let Some(scheme) = unpack_u32_variant(&Value::from(val))
                {
                    let dark = bar_is_dark(scheme);
                    let icon_changed = if let Ok(mut snap) = shared.lock() {
                        if snap.dark != dark {
                            snap.dark = dark;
                            let next = build_pixmaps_from_parts(
                                snap.def_image,
                                snap.app_icon_bytes.as_deref(),
                                snap.source_bytes.as_deref(),
                                snap.template,
                                dark,
                            );
                            if snap.pixmaps != next {
                                snap.pixmaps = next;
                                snap.icon_rev = snap.icon_rev.wrapping_add(1);
                                last_icon_rev = snap.icon_rev;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if icon_changed
                        && let Ok(iface) = conn
                            .object_server()
                            .interface::<_, SniService>("/StatusNotifierItem")
                            .await
                    {
                        let _ = SniService::new_icon(iface.signal_emitter()).await;
                    }
                }
                while let Some(keep) = rx.next().await {
                    if !keep {
                        break;
                    }
                    let (shown, rev, icon_rev) = shared
                        .lock()
                        .map(|s| (s.shown, s.revision, s.icon_rev))
                        .unwrap_or((false, 1, last_icon_rev));
                    if let Ok(iface) = conn
                        .object_server()
                        .interface::<_, SniService>("/StatusNotifierItem")
                        .await
                    {
                        let emitter = iface.signal_emitter();
                        let _ = SniService::new_title(emitter).await;
                        let _ = SniService::new_tool_tip(emitter).await;
                        if icon_rev != last_icon_rev {
                            last_icon_rev = icon_rev;
                            let _ = SniService::new_icon(emitter).await;
                        }
                        let _ = SniService::new_status(
                            emitter,
                            if shown { "Active" } else { "Passive" },
                        )
                        .await;
                    }
                    if let Ok(iface) = conn
                        .object_server()
                        .interface::<_, DbusMenuService>("/MenuBar")
                        .await
                    {
                        let _ =
                            DbusMenuService::layout_updated(iface.signal_emitter(), rev, 0).await;
                    }
                }
                Some(())
            });
        });
        Handle {
            state,
            notify: tx,
            last_source: String::new(),
            last_source_bytes: initial_source_bytes,
            last_template: initial_template,
        }
    }

    pub(super) fn sync(
        def: &'static StatusItemDef,
        visible: bool,
        label: &str,
        title: &str,
        source: &str,
        template: bool,
    ) {
        let tooltip = compose_tooltip(label, title);
        let entries = build_full_menu(def);
        let mut table = Vec::new();
        let dbus_entries = to_dbus_entries(&entries, &mut table);
        ACTIONS.with(|actions| *actions.borrow_mut() = table);
        HANDLE.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                let dark = bar_is_dark(1);
                let app_icon_bytes = crate::host::host().def.app_icon.and_then(|rel| {
                    let path = std::path::Path::new(&crate::host::resources_dir()).join(rel);
                    std::fs::read(&path).ok()
                });
                let source_bytes = read_source_bytes(source);
                let pixmaps = build_pixmaps_from_parts(
                    def.image,
                    app_icon_bytes.as_deref(),
                    source_bytes.as_deref(),
                    template,
                    dark,
                );
                let snap = Snapshot {
                    id: crate::host::host().def.bundle_id.to_string(),
                    title: tooltip,
                    shown: visible,
                    pixmaps,
                    icon_rev: 1,
                    menu: dbus_entries,
                    revision: 1,
                    dark,
                    source_bytes,
                    template,
                    def_image: def.image,
                    app_icon_bytes,
                };
                let mut handle = start_dbus(snap, def.panel);
                handle.last_source = source.to_string();
                *slot = Some(handle);
                return;
            }
            if let Some(handle) = slot.as_mut() {
                let is_served = !source.is_empty() && bern_ffi::files::served(source);
                let served_bytes = if is_served {
                    read_source_bytes(source)
                } else {
                    None
                };
                let source_changed = handle.last_source != source
                    || (is_served && handle.last_source_bytes != served_bytes);
                let icon_needs_update = source_changed || handle.last_template != template;
                if icon_needs_update {
                    let bytes = if source.is_empty() {
                        None
                    } else if is_served {
                        served_bytes
                    } else if source_changed {
                        read_source_bytes(source)
                    } else {
                        handle.last_source_bytes.clone()
                    };
                    handle.last_source = source.to_string();
                    handle.last_source_bytes = bytes;
                    handle.last_template = template;
                }
                if let Ok(mut snap) = handle.state.lock() {
                    snap.title = tooltip;
                    snap.shown = visible;
                    snap.menu = dbus_entries;
                    snap.revision = snap.revision.wrapping_add(1).max(1);
                    if icon_needs_update {
                        snap.source_bytes = handle.last_source_bytes.clone();
                        snap.template = template;
                        let next = build_pixmaps_from_parts(
                            snap.def_image,
                            snap.app_icon_bytes.as_deref(),
                            snap.source_bytes.as_deref(),
                            snap.template,
                            snap.dark,
                        );
                        if snap.pixmaps != next {
                            snap.pixmaps = next;
                            snap.icon_rev = snap.icon_rev.wrapping_add(1);
                        }
                    }
                    let _ = handle.notify.unbounded_send(true);
                }
            }
        });
    }

    pub(super) fn show_context_menu(_x: i32, _y: i32) {}

    pub(super) fn remove() {
        HANDLE.with(|slot| {
            if let Some(handle) = slot.borrow_mut().take() {
                let _ = handle.notify.unbounded_send(false);
            }
        });
    }
}
