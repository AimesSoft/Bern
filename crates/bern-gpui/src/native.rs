//! What GPUI leaves to the platform: the application's icon, hiding the
//! pointer, whether motion is reduced, the about panel, the window
//! commands of the menu bar, platform window geometry/state facts,
//! window presentation commands and window screenshots.

use std::cell::RefCell;

/// Platform window facts reported to `bern_window_facts`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowFacts {
    /// 0 = Visible, 1 = Minimized, 2 = Hidden.
    pub(crate) visibility: u8,
    /// 0 = Normal, 1 = Maximized, 2 = FullScreen.
    pub(crate) size: u8,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) focused: bool,
    /// Bitmask of `WindowAction::ALL`:
    /// 0 Activate, 1 Close, 2 Minimize, 3 Restore, 4 Maximize, 5 Move, 6 Resize.
    pub(crate) actions: u32,
}

pub(crate) const ACTION_ACTIVATE: u32 = 1 << 0;
pub(crate) const ACTION_CLOSE: u32 = 1 << 1;
pub(crate) const ACTION_MINIMIZE: u32 = 1 << 2;
pub(crate) const ACTION_RESTORE: u32 = 1 << 3;
pub(crate) const ACTION_MAXIMIZE: u32 = 1 << 4;
pub(crate) const ACTION_MOVE: u32 = 1 << 5;
pub(crate) const ACTION_RESIZE: u32 = 1 << 6;

/// Direct touch input, not a trackpad. GPUI has no capability query, so
/// inspect the host's device inventory without opening or seizing devices.
/// Recheck on later renders so a cached answer does not survive hot-plugging.
pub(crate) fn touchscreen() -> bool {
    use std::time::{Duration, Instant};
    thread_local! {
        static TOUCH: RefCell<Option<(Instant, bool)>> = const { RefCell::new(None) };
    }
    TOUCH.with(|cached| {
        if let Some((at, value)) = *cached.borrow()
            && at.elapsed() < Duration::from_secs(1)
        {
            return value;
        }
        let found = touchscreen_query();
        if found.is_none() {
            static REPORTED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !REPORTED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!(
                    "bern: direct touchscreen inventory is unavailable; window.touch defaults to false (not a device capability determination)"
                );
            }
        }
        let value = found.unwrap_or(false);
        *cached.borrow_mut() = Some((Instant::now(), value));
        value
    })
}

#[cfg(target_os = "macos")]
fn touchscreen_query() -> Option<bool> {
    mac::touchscreen()
}

#[cfg(target_os = "windows")]
fn touchscreen_query() -> Option<bool> {
    use win32::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_DIGITIZER};
    // NID_READY and NID_INTEGRATED_TOUCH | NID_EXTERNAL_TOUCH. Pen-only
    // digitizers and indirect precision touchpads do not satisfy this mask.
    let capabilities = unsafe { GetSystemMetrics(SM_DIGITIZER) };
    Some(capabilities & 0x80 != 0 && capabilities & 0x03 != 0)
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn touchscreen_query() -> Option<bool> {
    let devices = std::fs::read_dir("/sys/class/input").ok()?;
    let mut unknown = false;
    for device in devices.flatten() {
        if !device.file_name().to_string_lossy().starts_with("event") {
            continue;
        }
        let properties = std::fs::read_to_string(device.path().join("dev"))
            .ok()
            .and_then(|dev| {
                std::fs::read_to_string(format!("/run/udev/data/c{}", dev.trim())).ok()
            });
        match properties {
            Some(properties) if direct_touch_properties(&properties) => return Some(true),
            Some(_) => {}
            None => unknown = true,
        }
    }
    (!unknown).then_some(false)
}

#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
fn direct_touch_properties(properties: &str) -> bool {
    properties
        .lines()
        .any(|line| line == "E:ID_INPUT_TOUCHSCREEN=1")
        && !properties
            .lines()
            .any(|line| line == "E:ID_INPUT_TOUCHPAD=1")
}

thread_local! {
    /// The picture the application shows as its icon.
    static ICON: RefCell<Option<&'static str>> = const { RefCell::new(None) };
}

/// Show the picture `name` among the resources (`icons/<name>.png`) as the
/// application's icon; none keeps the system's. In an app bundle the icons
/// are the bundle's own, by asset name (`AppIcon-<name>`), which the
/// system draws in its shape, as the SwiftUI target shows them; the
/// application's own icon is the bundle's.
pub(crate) fn show_icon(name: Option<&'static str>) {
    let name = name.filter(|name| {
        let def = crate::host::host().def;
        !(crate::host::bundled()
            && (Some(*name) == def.app_icon || Some(*name) == def.app_icon_dark))
    });
    let changed = ICON.with(|icon| icon.replace(name) != name);
    #[cfg(target_os = "macos")]
    if changed {
        mac::set_icon(name.map(|name| {
            let asset = std::path::Path::new(name)
                .file_stem()
                .filter(|_| crate::host::bundled())
                .map(|stem| format!("AppIcon-{}", stem.to_string_lossy()));
            (
                asset,
                std::path::Path::new(&crate::host::resources_dir()).join(name),
            )
        }));
    }
    #[cfg(target_os = "windows")]
    if changed {
        windows_os::set_icon(
            name.map(|name| std::path::Path::new(&crate::host::resources_dir()).join(name)),
        );
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = changed;
}

/// Apply the current icon to a newly created Windows window when an alternate
/// icon is active.
#[allow(unused_variables)]
pub(crate) fn apply_window_icon(window: &gpui::Window) {
    #[cfg(target_os = "windows")]
    windows_os::apply_window_icon(window);
}

/// Hide the pointer until it moves.
pub(crate) fn hide_pointer() {
    #[cfg(target_os = "macos")]
    mac::hide_pointer();
    // The next move sets the pointer of what is under it again.
    #[cfg(target_os = "windows")]
    // SAFETY: on the thread of the window under the pointer.
    unsafe {
        win32::Win32::UI::WindowsAndMessaging::SetCursor(None);
    }
}

/// Persistently hide or restore the pointer cursor on macOS (`cursor_hidden`).
#[cfg(target_os = "macos")]
pub(crate) fn set_cursor_hidden(hidden: bool) {
    mac::set_cursor_hidden(hidden);
}

/// Read plain text from the system clipboard (`paste:` on controls).
pub(crate) fn clipboard_text(cx: &mut gpui::App) -> Option<String> {
    cx.read_from_clipboard()
        .and_then(|item| item.text().map(|text| text.to_string()))
}

/// Move a window just opened outside every display (`BERN_WINDOW_OFFSCREEN`),
/// where Windows does not open it; macOS opens it there, and Linux
/// desktops place windows themselves.
#[allow(unused_variables)]
pub(crate) fn move_offscreen(window: &gpui::Window) {
    #[cfg(target_os = "windows")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use win32::Win32::UI::WindowsAndMessaging::{
            SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
        };
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        let hwnd = win32::Win32::Foundation::HWND(handle.hwnd.get() as *mut _);
        // SAFETY: the window is open; nothing else is changed.
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                None,
                -10000,
                -10000,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }
}

/// Inspect the platform facts of `window` for `bern_window_facts`.
pub(crate) fn window_facts(window: &gpui::Window, resizable: bool) -> WindowFacts {
    #[cfg(target_os = "macos")]
    {
        if let Some(facts) = mac::window_facts(window, resizable) {
            return facts;
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(facts) = windows_os::window_facts(window, resizable) {
            return facts;
        }
    }
    let bounds = window.bounds();
    let size_state = if window.is_fullscreen() {
        2
    } else if window.is_maximized() {
        1
    } else {
        0
    };
    let mut actions = ACTION_ACTIVATE | ACTION_CLOSE | ACTION_MINIMIZE | ACTION_RESTORE;
    if resizable {
        actions |= ACTION_MAXIMIZE | ACTION_RESIZE;
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    if linux::is_x11(window) {
        actions |= ACTION_MOVE;
    }
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    {
        actions |= ACTION_MOVE;
    }
    WindowFacts {
        visibility: 0,
        size: size_state,
        x: f64::from(f32::from(bounds.origin.x)),
        y: f64::from(f32::from(bounds.origin.y)),
        width: f64::from(f32::from(bounds.size.width)),
        height: f64::from(f32::from(bounds.size.height)),
        focused: window.is_window_active(),
        actions,
    }
}

pub(crate) fn minimize_window(window: &mut gpui::Window) -> Result<(), crate::Failure> {
    window.minimize_window();
    Ok(())
}

pub(crate) fn maximize_window(window: &mut gpui::Window) -> Result<(), crate::Failure> {
    #[cfg(target_os = "macos")]
    {
        if mac::maximize(window) {
            return Ok(());
        }
    }
    #[cfg(target_os = "windows")]
    {
        if windows_os::maximize(window) {
            return Ok(());
        }
    }
    if !window.is_maximized() {
        window.zoom_window();
    }
    Ok(())
}

pub(crate) fn restore_window(window: &mut gpui::Window) -> Result<(), crate::Failure> {
    if window.is_fullscreen() {
        window.toggle_fullscreen();
    }
    #[cfg(target_os = "macos")]
    {
        if mac::restore(window) {
            return Ok(());
        }
    }
    #[cfg(target_os = "windows")]
    {
        if windows_os::restore(window) {
            return Ok(());
        }
    }
    if window.is_maximized() {
        window.zoom_window();
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EdgeSnapOutcome {
    Snapped(i32, i32),
    Defer,
    Skip,
}

/// Compute a magnetically snapped `(x, y)` origin for a window rectangle
/// `(x, y, w, h)` against `work = (left, top, right, bottom)` and
/// `full = (left, top, right, bottom)` within `threshold` units.
/// Returns `Some((nx, ny))` only when at least one axis changed.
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

#[allow(unused_variables)]
pub(crate) fn current_window_origin(window: &gpui::Window) -> Option<(i32, i32)> {
    #[cfg(target_os = "macos")]
    {
        mac::current_window_origin(window)
    }
    #[cfg(target_os = "windows")]
    {
        windows_os::current_window_origin(window)
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        linux::current_window_origin(window)
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "windows",
        target_os = "linux",
        target_os = "freebsd"
    )))]
    {
        None
    }
}

#[allow(unused_variables)]
pub(crate) fn snap_window_to_edges(window: &gpui::Window) -> EdgeSnapOutcome {
    #[cfg(target_os = "macos")]
    {
        mac::snap_window_to_edges(window)
    }
    #[cfg(target_os = "windows")]
    {
        windows_os::snap_window_to_edges(window)
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        linux::snap_window_to_edges(window)
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "windows",
        target_os = "linux",
        target_os = "freebsd"
    )))]
    {
        EdgeSnapOutcome::Skip
    }
}

#[allow(unused_variables)]
pub(crate) fn move_window(window: &mut gpui::Window, x: f64, y: f64) -> Result<(), crate::Failure> {
    if !x.is_finite() || !y.is_finite() {
        return Err(crate::Failure::new(
            "invalid_params",
            "window coordinates must be finite",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        mac::move_window(window, x, y)
    }
    #[cfg(target_os = "windows")]
    {
        windows_os::move_window(window, x, y)
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        linux::move_window(window, x, y)
    }
}

/// Place a `StatusItem(panel:)` window anchored beside the system status icon.
///
/// On Windows this computes and applies physical virtual-screen pixel
/// coordinates directly via `SetWindowPos` (followed by a post-move
/// `GetWindowRect` re-clamp in case crossing onto a different-DPI monitor
/// triggers `WM_DPICHANGED`), avoiding mixed-DPI coordinate mismatch. On macOS
/// and Linux this delegates to logical-coordinate `StatusAnchor::place` and
/// `move_window`.
pub(crate) fn place_status_panel(
    window: &mut gpui::Window,
    anchor: crate::status::StatusAnchor,
    logical_w: f64,
    logical_h: f64,
) -> Result<(), crate::Failure> {
    #[cfg(target_os = "windows")]
    {
        windows_os::place_status_panel(window, anchor, logical_w, logical_h)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let (x, y) = anchor.place(logical_w, logical_h);
        move_window(window, x, y)
    }
}

pub(crate) fn resize_window(
    window: &mut gpui::Window,
    width: f64,
    height: f64,
) -> Result<(), crate::Failure> {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(crate::Failure::new(
            "invalid_params",
            "window dimensions must be positive finite numbers",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        mac::resize_window(window, width, height);
    }
    #[cfg(target_os = "windows")]
    {
        windows_os::resize_window(window, width, height);
    }
    window.resize(gpui::size(gpui::px(width as f32), gpui::px(height as f32)));
    Ok(())
}

/// Capture `window` as PNG bytes, returning `(pixel_width, pixel_height, scale, png_bytes)`.
pub(crate) fn capture_window_png(
    window: &gpui::Window,
) -> Result<(i64, i64, f64, Vec<u8>), crate::Failure> {
    #[cfg(target_os = "macos")]
    {
        mac::capture_window_png(window)
    }
    #[cfg(target_os = "windows")]
    {
        windows_os::capture_window_png(window)
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        linux::capture_window_png(window)
    }
}

/// Whether motion is reduced: by the system, or by `BERN_MOTION=reduce`
/// for repeatable screenshots.
pub(crate) fn reduce_motion() -> bool {
    if std::env::var("BERN_MOTION").as_deref() == Ok("reduce") {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        mac::reduce_motion()
    }
    // "Animation effects" off in the accessibility settings.
    #[cfg(target_os = "windows")]
    {
        use win32::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        };
        let mut animate = win32::core::BOOL(1);
        // SAFETY: the value is a BOOL, as the parameter asks.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(&mut animate as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        read.is_ok() && !animate.as_bool()
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        linux::reduce_motion()
    }
}

/// Where AppKit put a window's three buttons, in points from the window's
/// top leading corner: the close button's leading and top inset, the
/// buttons' height and the width the three take.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lights {
    pub(crate) x: f32,
    pub(crate) top: f32,
    pub(crate) height: f32,
    pub(crate) width: f32,
}

/// Whether `window` is a standard (non-fullscreen, non-utility/panel) window
/// eligible for macOS title bar double-click actions.
#[cfg(target_os = "macos")]
pub(crate) fn allows_titlebar_double_click(window: &gpui::Window) -> bool {
    mac::allows_titlebar_double_click(window)
}

/// Start a native window drag for the current primary mouse-down event.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn start_window_drag(window: &gpui::Window) {
    #[cfg(target_os = "macos")]
    mac::start_window_drag(window);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Apply platform-native `hidesOnDeactivate` when supported (macOS `NSWindow`).
/// Returns `true` if the platform manages hiding and restoring on application
/// deactivation itself.
#[allow(unused_variables)]
pub(crate) fn set_hides_on_deactivate(window: &gpui::Window, hide: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        mac::set_hides_on_deactivate(window, hide)
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Hide or show a window without destroying it or stealing keyboard focus
/// (Windows `ShowWindow` with `SW_HIDE` / `SW_SHOWNOACTIVATE`).
#[allow(unused_variables)]
pub(crate) fn set_window_visible_no_activate(window: &gpui::Window, visible: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_os::set_window_visible_no_activate(window, visible)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Enable or disable system display-idle inhibition for `win_id`.
///
/// On Linux Wayland this first uses `zwp_idle_inhibit_manager_v1` bound to the
/// window surface; on X11 or compositors without that protocol it falls back to
/// `org.freedesktop.ScreenSaver` / `org.freedesktop.portal.Inhibit` over D-Bus.
#[allow(unused_variables)]
pub(crate) fn set_keep_screen_on(win_id: &str, window: Option<&gpui::Window>, enabled: bool) {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        if window.is_some_and(|w| w.set_keep_screen_on(enabled)) {
            linux::set_keep_screen_on_fallback(win_id, false);
            return;
        }
        linux::set_keep_screen_on_fallback(win_id, enabled);
    }
    #[cfg(target_os = "macos")]
    {
        mac::set_keep_screen_on(win_id, enabled);
    }
    #[cfg(target_os = "windows")]
    {
        windows_os::set_keep_screen_on(win_id, enabled);
    }
}

/// The window buttons of `window` where they are now.
#[cfg(target_os = "macos")]
pub(crate) fn lights(window: &gpui::Window) -> Option<Lights> {
    mac::lights(window)
}

/// Show the system's about panel for the application `name` at `version`,
/// with the icon the application shows.
pub(crate) fn about(name: &str, version: &str) {
    #[cfg(target_os = "macos")]
    mac::about(name, version);
    #[cfg(not(target_os = "macos"))]
    let _ = (name, version);
}

/// A command of the Window menu, on the window in front.
#[derive(Clone, Copy, Debug)]
pub(crate) enum WindowCommand {
    Close,
    Minimize,
    Zoom,
    BringAllToFront,
}

/// Run `command` as the system's own window command, so closing asks the
/// window as its close button does.
pub(crate) fn window_command(command: WindowCommand) {
    #[cfg(target_os = "macos")]
    mac::window_command(command);
    #[cfg(not(target_os = "macos"))]
    let _ = command;
}

/// Tell the system which menus of the menu bar are the Window and Help
/// menus, by title, so it adds its own items to them. The Window menu's
/// Minimize, Zoom and Bring All to Front (`standard`, by title) become the
/// system's own commands, which it places its items around.
pub(crate) fn designate_menus(windows: &str, standard: [String; 3], help: Option<&str>) {
    #[cfg(target_os = "macos")]
    mac::designate_menus(windows, standard, help);
    #[cfg(not(target_os = "macos"))]
    let _ = (windows, standard, help);
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{
        ACTION_ACTIVATE, ACTION_CLOSE, ACTION_MAXIMIZE, ACTION_MINIMIZE, ACTION_MOVE,
        ACTION_RESIZE, ACTION_RESTORE, WindowFacts,
    };
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{
        NSAboutPanelOptionApplicationName, NSAboutPanelOptionApplicationVersion, NSApplication,
        NSBitmapImageFileType, NSBitmapImageRep, NSCursor, NSEvent, NSEventModifierFlags,
        NSEventType, NSImage, NSScreen, NSView, NSWindow, NSWindowButton, NSWindowStyleMask,
        NSWorkspace,
    };
    use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

    fn ns_window(window: &gpui::Window) -> Option<Retained<NSWindow>> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        // SAFETY: GPUI's view, alive while its window is open.
        let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        view.window()
    }

    fn primary_screen_height(main: MainThreadMarker) -> f64 {
        let screens = NSScreen::screens(main);
        screens
            .firstObject()
            .map(|screen| screen.frame().size.height)
            .unwrap_or(0.0)
    }

    pub(super) fn window_facts(window: &gpui::Window, resizable: bool) -> Option<WindowFacts> {
        let main = MainThreadMarker::new()?;
        let ns = ns_window(window)?;
        let frame = ns.frame();
        let screen_h = primary_screen_height(main);
        let y = if screen_h > 0.0 {
            screen_h - (frame.origin.y + frame.size.height)
        } else {
            frame.origin.y
        };
        let visibility = if ns.isMiniaturized() {
            1
        } else if ns.isVisible() {
            0
        } else {
            2
        };
        let fullscreen = ns.styleMask().contains(NSWindowStyleMask::FullScreen);
        let size = if fullscreen {
            2
        } else if ns.isZoomed() {
            1
        } else {
            0
        };
        let mut actions =
            ACTION_ACTIVATE | ACTION_CLOSE | ACTION_MINIMIZE | ACTION_RESTORE | ACTION_MOVE;
        if resizable {
            actions |= ACTION_MAXIMIZE | ACTION_RESIZE;
        }
        Some(WindowFacts {
            visibility,
            size,
            x: frame.origin.x,
            y,
            width: frame.size.width,
            height: frame.size.height,
            focused: ns.isKeyWindow(),
            actions,
        })
    }

    pub(super) fn maximize(window: &gpui::Window) -> bool {
        let Some(ns) = ns_window(window) else {
            return false;
        };
        if !ns.isZoomed() {
            ns.zoom(None);
        }
        true
    }

    pub(super) fn restore(window: &gpui::Window) -> bool {
        let Some(ns) = ns_window(window) else {
            return false;
        };
        if ns.isMiniaturized() {
            ns.deminiaturize(None);
        }
        if ns.isZoomed() {
            ns.zoom(None);
        }
        true
    }

    pub(super) fn move_window(window: &gpui::Window, x: f64, y: f64) -> Result<(), crate::Failure> {
        let Some(main) = MainThreadMarker::new() else {
            return Err(crate::Failure::new("ui_failed", "not on the main thread"));
        };
        let Some(ns) = ns_window(window) else {
            return Err(crate::Failure::new(
                "target_unavailable",
                "window has no NSWindow",
            ));
        };
        let screen_h = primary_screen_height(main);
        let top_y = if screen_h > 0.0 { screen_h - y } else { y };
        ns.setFrameTopLeftPoint(NSPoint::new(x, top_y));
        Ok(())
    }

    pub(super) fn resize_window(window: &gpui::Window, width: f64, height: f64) {
        let Some(ns) = ns_window(window) else {
            return;
        };
        let mut frame = ns.frame();
        let top = frame.origin.y + frame.size.height;
        frame.size = NSSize::new(width, height);
        frame.origin.y = top - height;
        ns.setFrame_display(NSRect::new(frame.origin, frame.size), true);
    }

    pub(super) fn capture_window_png(
        window: &gpui::Window,
    ) -> Result<(i64, i64, f64, Vec<u8>), crate::Failure> {
        use objc2_core_graphics::{CGImage, CGWindowImageOption, CGWindowListOption};
        use std::ffi::{c_char, c_void};
        let Some(ns) = ns_window(window) else {
            return Err(crate::Failure::new(
                "capture_failed",
                "window has no NSWindow",
            ));
        };
        let scale = ns.backingScaleFactor().max(1.0);
        let win_num = ns.windowNumber();
        // Prefer compositing our own window directly via CoreGraphics so
        // Metal layers and title bars appear accurately (same approach as SwiftUI).
        if win_num > 0 {
            unsafe extern "C" {
                fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
            }
            #[link(name = "CoreFoundation", kind = "framework")]
            unsafe extern "C" {
                fn CFRelease(value: *const c_void);
            }
            type WindowImageFn = unsafe extern "C" fn(
                NSRect,
                CGWindowListOption,
                u32,
                CGWindowImageOption,
            ) -> *const CGImage;
            // RTLD_DEFAULT on macOS is (-2isize) as *mut c_void.
            let sym = unsafe {
                dlsym(
                    (-2isize) as *mut c_void,
                    c"CGWindowListCreateImage".as_ptr(),
                )
            };
            if !sym.is_null() {
                // SAFETY: matches CoreGraphics's CGWindowListCreateImage signature.
                let capture: WindowImageFn = unsafe { std::mem::transmute(sym) };
                // CGRectNull = { origin: (inf, inf), size: (0, 0) }
                let null_rect = NSRect::new(
                    NSPoint::new(f64::INFINITY, f64::INFINITY),
                    NSSize::new(0.0, 0.0),
                );
                let options =
                    CGWindowImageOption::BoundsIgnoreFraming | CGWindowImageOption::BestResolution;
                let cg_ptr = unsafe {
                    capture(
                        null_rect,
                        CGWindowListOption::OptionIncludingWindow,
                        win_num as u32,
                        options,
                    )
                };
                if !cg_ptr.is_null() {
                    // SAFETY: cg_ptr is a live owned CGImage until CFRelease below.
                    let cg_ref: &CGImage = unsafe { &*cg_ptr };
                    let w = CGImage::width(Some(cg_ref)) as i64;
                    let h = CGImage::height(Some(cg_ref)) as i64;
                    let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), cg_ref);
                    unsafe { CFRelease(cg_ptr.cast()) };
                    let empty = NSDictionary::new();
                    // SAFETY: valid empty properties dictionary for PNG representation.
                    let data = unsafe {
                        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &empty)
                    };
                    if let Some(data) = data {
                        return Ok((w, h, scale, data.to_vec()));
                    }
                }
            }
        }
        // Fallback: NSView display caching.
        let view = ns
            .contentView()
            .and_then(|v| unsafe { v.superview() }.or(Some(v)))
            .ok_or_else(|| {
                crate::Failure::new("capture_failed", "window has no view to capture")
            })?;
        view.layoutSubtreeIfNeeded();
        let bounds = view.bounds();
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return Err(crate::Failure::new(
                "capture_failed",
                "window has empty bounds",
            ));
        }
        let rep = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .ok_or_else(|| crate::Failure::new("capture_failed", "cannot allocate bitmap"))?;
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
        let empty = NSDictionary::new();
        // SAFETY: valid empty properties dictionary for PNG representation.
        let data =
            unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &empty) }
                .ok_or_else(|| crate::Failure::new("capture_failed", "cannot encode PNG"))?;
        let w = rep.pixelsWide() as i64;
        let h = rep.pixelsHigh() as i64;
        Ok((w, h, scale, data.to_vec()))
    }

    pub(super) fn touchscreen() -> Option<bool> {
        use objc2_foundation::NSNumber;
        use std::ffi::c_void;
        #[link(name = "IOKit", kind = "framework")]
        unsafe extern "C" {
            fn IOHIDManagerCreate(allocator: *const c_void, options: u32) -> *const c_void;
            fn IOHIDManagerSetDeviceMatching(manager: *const c_void, matching: *const c_void);
            fn IOHIDManagerCopyDevices(manager: *const c_void) -> *const c_void;
        }
        #[link(name = "CoreFoundation", kind = "framework")]
        unsafe extern "C" {
            fn CFSetGetCount(set: *const c_void) -> isize;
            fn CFRelease(value: *const c_void);
        }
        let page = NSString::from_str("DeviceUsagePage");
        let usage = NSString::from_str("DeviceUsage");
        // HID Digitizer (0x0d), Touch Screen (0x04), NOT Touch Pad (0x05).
        let matching = NSDictionary::from_retained_objects(
            &[&*page, &*usage],
            &[NSNumber::numberWithInt(0x0d), NSNumber::numberWithInt(0x04)],
        );
        // SAFETY: NSDictionary/CFDictionary are toll-free bridged. Matching
        // enumerates devices synchronously; no open, event tap or capture is
        // needed. Both Create/Copy results are released exactly once.
        unsafe {
            let manager = IOHIDManagerCreate(std::ptr::null(), 0);
            if manager.is_null() {
                return None;
            }
            IOHIDManagerSetDeviceMatching(
                manager,
                (&*matching as *const NSDictionary<NSString, NSNumber>).cast(),
            );
            let devices = IOHIDManagerCopyDevices(manager);
            let found = !devices.is_null() && CFSetGetCount(devices) > 0;
            if !devices.is_null() {
                CFRelease(devices);
            }
            CFRelease(manager);
            Some(found)
        }
    }

    /// The icon by its asset name in the bundle, else from its picture.
    pub(super) fn set_icon(icon: Option<(Option<String>, std::path::PathBuf)>) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let image = icon.and_then(|(asset, path)| {
            asset
                .and_then(|asset| NSImage::imageNamed(&NSString::from_str(&asset)))
                .or_else(|| {
                    let path = NSString::from_str(&path.to_string_lossy());
                    NSImage::initWithContentsOfFile(NSImage::alloc(), &path)
                })
        });
        // SAFETY: on the main thread, with an image or none.
        unsafe { app.setApplicationIconImage(image.as_deref()) };
    }

    pub(super) fn hide_pointer() {
        NSCursor::setHiddenUntilMouseMoves(true);
    }

    pub(super) fn set_cursor_hidden(hidden: bool) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static HIDDEN: AtomicBool = AtomicBool::new(false);
        if MainThreadMarker::new().is_none() {
            return;
        }
        if HIDDEN.swap(hidden, Ordering::Relaxed) == hidden {
            return;
        }
        if hidden {
            NSCursor::hide();
        } else {
            NSCursor::unhide();
        }
    }

    pub(super) fn reduce_motion() -> bool {
        NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }

    pub(super) fn about(name: &str, version: &str) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let mut keys: Vec<&NSString> = Vec::new();
        let mut values: Vec<Retained<AnyObject>> = Vec::new();
        // SAFETY: the option keys are AppKit's constants.
        unsafe {
            keys.push(NSAboutPanelOptionApplicationName);
            values.push(Retained::into_super(Retained::into_super(
                NSString::from_str(name),
            )));
            keys.push(NSAboutPanelOptionApplicationVersion);
            values.push(Retained::into_super(Retained::into_super(
                NSString::from_str(version),
            )));
        }
        let options = NSDictionary::from_retained_objects(&keys, &values);
        // SAFETY: on the main thread, with option keys AppKit defines.
        unsafe { app.orderFrontStandardAboutPanelWithOptions(&options) };
        app.activate();
    }

    pub(super) fn designate_menus(windows: &str, standard: [String; 3], help: Option<&str>) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let Some(bar) = app.mainMenu() else {
            return;
        };
        let find = |title: &str| {
            bar.itemArray()
                .iter()
                .filter_map(|item| item.submenu())
                .find(|menu| menu.title().to_string() == title)
        };
        if let Some(menu) = find(windows) {
            let commands = [
                objc2::sel!(performMiniaturize:),
                objc2::sel!(performZoom:),
                objc2::sel!(arrangeInFront:),
            ];
            for item in menu.itemArray().iter() {
                let title = item.title().to_string();
                if let Some(command) = standard
                    .iter()
                    .position(|name| *name == title)
                    .map(|index| commands[index])
                {
                    // SAFETY: the system's own selectors, sent to the
                    // responder chain.
                    unsafe {
                        item.setTarget(None);
                        item.setAction(Some(command));
                    }
                }
            }
            app.setWindowsMenu(Some(&menu));
        }
        if let Some(menu) = help.and_then(find) {
            app.setHelpMenu(Some(&menu));
        }
    }

    pub(super) fn window_command(command: super::WindowCommand) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        if let super::WindowCommand::BringAllToFront = command {
            app.arrangeInFront(None);
            return;
        }
        let Some(window) = app.keyWindow().or_else(|| app.mainWindow()) else {
            return;
        };
        match command {
            super::WindowCommand::Close => window.performClose(None),
            super::WindowCommand::Minimize => window.performMiniaturize(None),
            super::WindowCommand::Zoom => window.performZoom(None),
            super::WindowCommand::BringAllToFront => {}
        }
    }

    pub(super) fn current_window_origin(window: &gpui::Window) -> Option<(i32, i32)> {
        let ns = ns_window(window)?;
        let frame = ns.frame();
        Some((frame.origin.x.round() as i32, frame.origin.y.round() as i32))
    }

    pub(super) fn snap_window_to_edges(window: &gpui::Window) -> super::EdgeSnapOutcome {
        let Some(main) = MainThreadMarker::new() else {
            return super::EdgeSnapOutcome::Skip;
        };
        let Some(ns) = ns_window(window) else {
            return super::EdgeSnapOutcome::Skip;
        };
        if ns.styleMask().contains(NSWindowStyleMask::FullScreen) {
            return super::EdgeSnapOutcome::Skip;
        }
        if NSEvent::pressedMouseButtons() & 1 != 0 {
            return super::EdgeSnapOutcome::Defer;
        }
        if NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Option) {
            return super::EdgeSnapOutcome::Skip;
        }
        let frame = ns.frame();
        let w = frame.size.width.round() as i32;
        let h = frame.size.height.round() as i32;
        let x = frame.origin.x.round() as i32;
        let y = frame.origin.y.round() as i32;
        let cx = frame.origin.x + frame.size.width * 0.5;
        let cy = frame.origin.y + frame.size.height * 0.5;
        let screens = NSScreen::screens(main);
        let screen = screens
            .iter()
            .find(|candidate| {
                let r = candidate.frame();
                cx >= r.origin.x
                    && cx <= r.origin.x + r.size.width
                    && cy >= r.origin.y
                    && cy <= r.origin.y + r.size.height
            })
            .or_else(|| ns.screen())
            .or_else(|| NSScreen::mainScreen(main));
        let Some(screen) = screen else {
            return super::EdgeSnapOutcome::Skip;
        };
        let vis = screen.visibleFrame();
        let full = screen.frame();
        let work_rect = (
            vis.origin.x.round() as i32,
            vis.origin.y.round() as i32,
            (vis.origin.x + vis.size.width).round() as i32,
            (vis.origin.y + vis.size.height).round() as i32,
        );
        let full_rect = (
            full.origin.x.round() as i32,
            full.origin.y.round() as i32,
            (full.origin.x + full.size.width).round() as i32,
            (full.origin.y + full.size.height).round() as i32,
        );
        if let Some((nx, ny)) = super::compute_snapped_origin(x, y, w, h, work_rect, full_rect, 14)
        {
            ns.setFrameOrigin(NSPoint::new(f64::from(nx), f64::from(ny)));
            return super::EdgeSnapOutcome::Snapped(nx, ny);
        }
        super::EdgeSnapOutcome::Skip
    }

    pub(super) fn allows_titlebar_double_click(window: &gpui::Window) -> bool {
        let Some(ns_window) = ns_window(window) else {
            return true;
        };
        let mask = ns_window.styleMask();
        !mask.intersects(
            NSWindowStyleMask::FullScreen
                | NSWindowStyleMask::UtilityWindow
                | NSWindowStyleMask::NonactivatingPanel,
        )
    }

    pub(super) fn start_window_drag(window: &gpui::Window) {
        let Some(ns_window) = ns_window(window) else {
            return;
        };
        if ns_window
            .styleMask()
            .contains(NSWindowStyleMask::FullScreen)
        {
            return;
        }
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let current = app.currentEvent();
        let window_number = ns_window.windowNumber();
        if let Some(event) = current.as_ref()
            && event.r#type() == NSEventType::LeftMouseDown
            && event.windowNumber() == window_number
        {
            ns_window.performWindowDragWithEvent(event);
            return;
        }
        if NSEvent::pressedMouseButtons() & 1 == 0 {
            return;
        }
        let matching_mouse = current.as_ref().filter(|e| {
            matches!(
                e.r#type(),
                NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged
            ) && e.windowNumber() == window_number
        });
        let location = matching_mouse
            .map(|e| e.locationInWindow())
            .unwrap_or_else(|| ns_window.mouseLocationOutsideOfEventStream());
        let flags = current
            .as_ref()
            .map(|e| e.modifierFlags())
            .unwrap_or_else(NSEvent::modifierFlags_class);
        let timestamp = current.as_ref().map(|e| e.timestamp()).unwrap_or(0.0);
        let event_number = matching_mouse.map(|e| e.eventNumber()).unwrap_or(0);
        let pressure = matching_mouse.map(|e| e.pressure()).unwrap_or(1.0);
        if let Some(drag_event) =
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                NSEventType::LeftMouseDown,
                location,
                flags,
                timestamp,
                window_number,
                None,
                event_number,
                1,
                pressure,
            )
        {
            ns_window.performWindowDragWithEvent(&drag_event);
        }
    }

    pub(super) fn set_hides_on_deactivate(window: &gpui::Window, hide: bool) -> bool {
        let Some(ns_window) = ns_window(window) else {
            return false;
        };
        ns_window.setHidesOnDeactivate(hide);
        true
    }

    pub(super) fn set_keep_screen_on(win_id: &str, enabled: bool) {
        use objc2::runtime::ProtocolObject;
        use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};
        use std::cell::RefCell;
        use std::collections::HashMap;

        thread_local! {
            static ACTIVITIES: RefCell<HashMap<String, Retained<ProtocolObject<dyn NSObjectProtocol>>>> =
                RefCell::new(HashMap::new());
        }

        ACTIVITIES.with(|map| {
            let mut map = map.borrow_mut();
            let info = NSProcessInfo::processInfo();
            if enabled {
                if !map.contains_key(win_id) {
                    let reason = NSString::from_str("Keeping screen awake");
                    let token = info.beginActivityWithOptions_reason(
                        NSActivityOptions::IdleDisplaySleepDisabled,
                        &reason,
                    );
                    map.insert(win_id.to_string(), token);
                }
            } else if let Some(token) = map.remove(win_id) {
                // SAFETY: `token` was returned by `beginActivityWithOptions_reason`
                // on `NSProcessInfo::processInfo()`.
                unsafe { info.endActivity(&token) };
            }
        });
    }

    pub(super) fn lights(window: &gpui::Window) -> Option<super::Lights> {
        let window = ns_window(window)?;
        let close = window.standardWindowButton(NSWindowButton::CloseButton)?;
        let zoom = window.standardWindowButton(NSWindowButton::ZoomButton)?;
        // In the window's coordinates, which start at its bottom.
        let close = close.convertRect_toView(close.bounds(), None);
        let zoom = zoom.convertRect_toView(zoom.bounds(), None);
        let height = window.frame().size.height;
        Some(super::Lights {
            x: close.origin.x as f32,
            top: (height - close.origin.y - close.size.height) as f32,
            height: close.size.height as f32,
            width: (zoom.origin.x + zoom.size.width - close.origin.x) as f32,
        })
    }
}

#[cfg(target_os = "windows")]
mod windows_os {
    use super::{
        ACTION_ACTIVATE, ACTION_CLOSE, ACTION_MAXIMIZE, ACTION_MINIMIZE, ACTION_MOVE,
        ACTION_RESIZE, ACTION_RESTORE, WindowFacts,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::cell::RefCell;
    use std::path::PathBuf;
    use win32::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use win32::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateCompatibleBitmap,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject,
    };
    use win32::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use win32::Win32::UI::HiDpi::GetDpiForWindow;
    use win32::Win32::UI::WindowsAndMessaging::{
        CreateIconIndirect, DestroyIcon, GetForegroundWindow, GetWindowRect, HICON, ICON_BIG,
        ICON_SMALL, ICONINFO, IsIconic, IsWindowVisible, IsZoomed, PW_RENDERFULLCONTENT, SW_HIDE,
        SW_MAXIMIZE, SW_RESTORE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, SendMessageW, SetWindowPos, ShowWindow, WM_SETICON,
    };

    thread_local! {
        static CURRENT_ICON: RefCell<Option<(HICON, HICON)>> = const { RefCell::new(None) };
        static HWNDS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn hwnd(window: &gpui::Window) -> Option<HWND> {
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return None;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        Some(HWND(handle.hwnd.get() as *mut _))
    }

    fn scale_for(hwnd: HWND) -> f64 {
        // SAFETY: valid live HWND.
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
    }

    pub(super) fn window_facts(window: &gpui::Window, resizable: bool) -> Option<WindowFacts> {
        let hwnd = hwnd(window)?;
        let mut rect = RECT::default();
        // SAFETY: valid live HWND and RECT pointer.
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
        let scale = scale_for(hwnd);
        let visibility = unsafe {
            if IsIconic(hwnd).as_bool() {
                1
            } else if IsWindowVisible(hwnd).as_bool() {
                0
            } else {
                2
            }
        };
        let size = if window.is_fullscreen() {
            2
        } else if unsafe { IsZoomed(hwnd).as_bool() } {
            1
        } else {
            0
        };
        let focused = unsafe { GetForegroundWindow() == hwnd };
        let mut actions =
            ACTION_ACTIVATE | ACTION_CLOSE | ACTION_MINIMIZE | ACTION_RESTORE | ACTION_MOVE;
        if resizable {
            actions |= ACTION_MAXIMIZE | ACTION_RESIZE;
        }
        Some(WindowFacts {
            visibility,
            size,
            x: f64::from(rect.left) / scale,
            y: f64::from(rect.top) / scale,
            width: f64::from(rect.right - rect.left) / scale,
            height: f64::from(rect.bottom - rect.top) / scale,
            focused,
            actions,
        })
    }

    pub(super) fn maximize(window: &gpui::Window) -> bool {
        let Some(hwnd) = hwnd(window) else {
            return false;
        };
        // SAFETY: valid live HWND.
        unsafe {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
        true
    }

    pub(super) fn restore(window: &gpui::Window) -> bool {
        let Some(hwnd) = hwnd(window) else {
            return false;
        };
        // SAFETY: valid live HWND.
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        true
    }

    pub(super) fn current_window_origin(window: &gpui::Window) -> Option<(i32, i32)> {
        let hwnd = hwnd(window)?;
        let mut rect = RECT::default();
        // SAFETY: valid live HWND and RECT pointer.
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
        Some((rect.left, rect.top))
    }

    pub(super) fn snap_window_to_edges(window: &gpui::Window) -> super::EdgeSnapOutcome {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetAsyncKeyState(vkey: i32) -> i16;
        }
        const VK_LBUTTON: i32 = 0x01;
        const VK_MENU: i32 = 0x12;

        let Some(hwnd) = hwnd(window) else {
            return super::EdgeSnapOutcome::Skip;
        };
        // SAFETY: querying current async key state from user32.
        unsafe {
            if (GetAsyncKeyState(VK_LBUTTON) as u16 & 0x8000) != 0 {
                return super::EdgeSnapOutcome::Defer;
            }
            if (GetAsyncKeyState(VK_MENU) as u16 & 0x8000) != 0 {
                return super::EdgeSnapOutcome::Skip;
            }
        }
        let mut rect = RECT::default();
        // SAFETY: valid live HWND and RECT pointer.
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return super::EdgeSnapOutcome::Skip;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w <= 0 || h <= 0 {
            return super::EdgeSnapOutcome::Skip;
        }
        use win32::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
        };
        use win32::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
        // SAFETY: valid RECT pointer.
        let mon = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) };
        if mon.is_invalid() {
            return super::EdgeSnapOutcome::Skip;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: valid HMONITOR and MONITORINFO pointer.
        if !unsafe { GetMonitorInfoW(mon, &mut mi) }.as_bool() {
            return super::EdgeSnapOutcome::Skip;
        }
        let mut dpi_x = 0u32;
        let mut dpi_y = 0u32;
        let scale = if unsafe { GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
            .is_ok()
            && dpi_x > 0
        {
            f64::from(dpi_x) / 96.0
        } else {
            scale_for(hwnd)
        };
        let threshold = ((14.0 * scale).round() as i32).max(8);
        let work = (
            mi.rcWork.left,
            mi.rcWork.top,
            mi.rcWork.right,
            mi.rcWork.bottom,
        );
        let full = (
            mi.rcMonitor.left,
            mi.rcMonitor.top,
            mi.rcMonitor.right,
            mi.rcMonitor.bottom,
        );
        if let Some((nx, ny)) =
            super::compute_snapped_origin(rect.left, rect.top, w, h, work, full, threshold)
        {
            // SAFETY: valid live HWND.
            if unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    nx,
                    ny,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            }
            .is_ok()
            {
                return super::EdgeSnapOutcome::Snapped(nx, ny);
            }
        }
        super::EdgeSnapOutcome::Skip
    }

    pub(super) fn move_window(window: &gpui::Window, x: f64, y: f64) -> Result<(), crate::Failure> {
        let Some(hwnd) = hwnd(window) else {
            return Err(crate::Failure::new(
                "target_unavailable",
                "window has no HWND",
            ));
        };
        let scale = scale_for(hwnd);
        let px_x = (x * scale).round() as i32;
        let px_y = (y * scale).round() as i32;
        // SAFETY: valid live HWND.
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                px_x,
                px_y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .map_err(|error| crate::Failure::new("window_failed", error.to_string()))
    }

    pub(super) fn place_status_panel(
        window: &gpui::Window,
        anchor: crate::status::StatusAnchor,
        logical_w: f64,
        logical_h: f64,
    ) -> Result<(), crate::Failure> {
        let Some(hwnd) = hwnd(window) else {
            return Err(crate::Failure::new(
                "target_unavailable",
                "window has no HWND",
            ));
        };
        let target_scale = f64::from(anchor.mon_dpi.max(96)) / 96.0;
        let mut rect = RECT::default();
        // SAFETY: valid live HWND and RECT pointer.
        let has_rect = unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok()
            && rect.right > rect.left
            && rect.bottom > rect.top;
        // SAFETY: valid live HWND.
        let cur_dpi = unsafe { GetDpiForWindow(hwnd) };
        let (est_w, est_h) = if has_rect && cur_dpi == anchor.mon_dpi {
            (rect.right - rect.left, rect.bottom - rect.top)
        } else if logical_w.is_finite()
            && logical_h.is_finite()
            && logical_w > 0.0
            && logical_h > 0.0
        {
            (
                (logical_w * target_scale).round().max(1.0) as i32,
                (logical_h * target_scale).round().max(1.0) as i32,
            )
        } else if has_rect && cur_dpi > 0 {
            let ratio = f64::from(anchor.mon_dpi.max(96)) / f64::from(cur_dpi);
            (
                (f64::from(rect.right - rect.left) * ratio).round().max(1.0) as i32,
                (f64::from(rect.bottom - rect.top) * ratio).round().max(1.0) as i32,
            )
        } else {
            (
                (300.0 * target_scale).round().max(1.0) as i32,
                (360.0 * target_scale).round().max(1.0) as i32,
            )
        };
        let (px_x, px_y) = anchor.place_physical(est_w, est_h);
        // SAFETY: valid live HWND.
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                px_x,
                px_y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .map_err(|error| crate::Failure::new("window_failed", error.to_string()))?;

        // Re-check physical bounds after the move: crossing onto a monitor with
        // a different DPI can trigger WM_DPICHANGED synchronously and resize or
        // reposition the window, so clamp again with the real physical size.
        let mut actual = RECT::default();
        // SAFETY: valid live HWND and RECT pointer.
        if unsafe { GetWindowRect(hwnd, &mut actual) }.is_ok() {
            let actual_w = actual.right - actual.left;
            let actual_h = actual.bottom - actual.top;
            if actual_w > 0 && actual_h > 0 {
                let (final_x, final_y) = anchor.place_physical(actual_w, actual_h);
                if actual.left != final_x || actual.top != final_y {
                    // SAFETY: valid live HWND.
                    unsafe {
                        SetWindowPos(
                            hwnd,
                            None,
                            final_x,
                            final_y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        )
                    }
                    .map_err(|error| crate::Failure::new("window_failed", error.to_string()))?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn resize_window(window: &gpui::Window, width: f64, height: f64) {
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        let scale = scale_for(hwnd);
        let px_w = (width * scale).round() as i32;
        let px_h = (height * scale).round() as i32;
        // SAFETY: valid live HWND.
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                px_w,
                px_h,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    pub(super) fn capture_window_png(
        window: &gpui::Window,
    ) -> Result<(i64, i64, f64, Vec<u8>), crate::Failure> {
        let Some(hwnd) = hwnd(window) else {
            return Err(crate::Failure::new("capture_failed", "window has no HWND"));
        };
        let mut rect = RECT::default();
        // SAFETY: valid live HWND.
        unsafe { GetWindowRect(hwnd, &mut rect) }
            .map_err(|error| crate::Failure::new("capture_failed", error.to_string()))?;
        let w = (rect.right - rect.left).max(0);
        let h = (rect.bottom - rect.top).max(0);
        if w <= 0 || h <= 0 {
            return Err(crate::Failure::new(
                "capture_failed",
                "window has empty bounds",
            ));
        }
        let scale = scale_for(hwnd);
        // SAFETY: GDI objects are created, checked, and released before returning.
        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let bmp = CreateCompatibleBitmap(screen_dc, w, h);
            let prev = SelectObject(mem_dc, bmp.into());
            let ok = PrintWindow(hwnd, mem_dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let lines = if ok {
                GetDIBits(
                    mem_dc,
                    bmp,
                    0,
                    h as u32,
                    Some(bgra.as_mut_ptr().cast()),
                    &mut info,
                    DIB_RGB_COLORS,
                )
            } else {
                0
            };
            SelectObject(mem_dc, prev);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            if !ok || lines == 0 {
                return Err(crate::Failure::new("capture_failed", "PrintWindow failed"));
            }
        }
        // Convert BGRA -> RGBA (force opaque alpha where DWM leaves 0).
        for pixel in bgra.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            if pixel[3] == 0 {
                pixel[3] = 255;
            }
        }
        use image::ImageEncoder as _;
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&bgra, w as u32, h as u32, image::ExtendedColorType::Rgba8)
            .map_err(|error| crate::Failure::new("capture_failed", error.to_string()))?;
        Ok((i64::from(w), i64::from(h), scale, png))
    }

    fn icon_from_image(path: &std::path::Path, size: u32) -> Option<HICON> {
        let img =
            image::open(path)
                .ok()?
                .resize_exact(size, size, image::imageops::FilterType::Lanczos3);
        let rgba = img.to_rgba8();
        let mut bgra = Vec::with_capacity((size * size * 4) as usize);
        for p in rgba.pixels() {
            bgra.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let bmi = BITMAPINFO {
            bmiHeader: header,
            ..Default::default()
        };
        unsafe {
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let color_bmp =
                CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            if !bits.is_null() {
                std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast::<u8>(), bgra.len());
            }
            let mask_bmp = CreateBitmap(size as i32, size as i32, 1, 1, None);
            let info = ICONINFO {
                fIcon: true.into(),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask_bmp,
                hbmColor: color_bmp,
            };
            let hicon = CreateIconIndirect(&info).ok();
            let _ = DeleteObject(color_bmp.into());
            let _ = DeleteObject(mask_bmp.into());
            hicon
        }
    }

    pub(super) fn set_icon(path: Option<PathBuf>) {
        let next = path.and_then(|path| {
            let big = icon_from_image(&path, 256)?;
            let small = icon_from_image(&path, 32).unwrap_or(big);
            Some((big, small))
        });
        CURRENT_ICON.with(|slot| {
            if let Some((old_big, old_small)) = slot.borrow_mut().replace_if_needed(next) {
                unsafe {
                    let _ = DestroyIcon(old_big);
                    if old_small != old_big {
                        let _ = DestroyIcon(old_small);
                    }
                }
            }
        });
        HWNDS.with(|list| {
            for &hwnd in list.borrow().iter() {
                apply_hwnd_icon(hwnd);
            }
        });
    }

    trait ReplaceHelper<T> {
        fn replace_if_needed(&mut self, value: Option<T>) -> Option<T>;
    }

    impl<T> ReplaceHelper<T> for Option<T> {
        fn replace_if_needed(&mut self, value: Option<T>) -> Option<T> {
            std::mem::replace(self, value)
        }
    }

    fn apply_hwnd_icon(hwnd: HWND) {
        CURRENT_ICON.with(|slot| {
            if let Some((big, small)) = *slot.borrow() {
                unsafe {
                    let _ = SendMessageW(
                        hwnd,
                        WM_SETICON,
                        Some(WPARAM(ICON_BIG as usize)),
                        Some(LPARAM(big.0 as isize)),
                    );
                    let _ = SendMessageW(
                        hwnd,
                        WM_SETICON,
                        Some(WPARAM(ICON_SMALL as usize)),
                        Some(LPARAM(small.0 as isize)),
                    );
                }
            }
        });
    }

    pub(super) fn apply_window_icon(window: &gpui::Window) {
        if let Some(hwnd) = hwnd(window) {
            HWNDS.with(|list| {
                let mut list = list.borrow_mut();
                if !list.contains(&hwnd) {
                    list.push(hwnd);
                }
            });
            apply_hwnd_icon(hwnd);
        }
    }

    pub(super) fn set_window_visible_no_activate(window: &gpui::Window, visible: bool) -> bool {
        let Some(hwnd) = hwnd(window) else {
            return false;
        };
        // SAFETY: valid live HWND.
        unsafe {
            let _ = ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        true
    }

    pub(super) fn set_keep_screen_on(win_id: &str, enabled: bool) {
        use std::collections::HashMap;
        use win32::Win32::Foundation::{CloseHandle, HANDLE};
        use win32::Win32::System::Power::{
            PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired, PowerSetRequest,
        };
        use win32::Win32::System::Threading::{
            POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
        };
        use win32::core::PWSTR;

        thread_local! {
            static REQUESTS: RefCell<HashMap<String, HANDLE>> = RefCell::new(HashMap::new());
        }

        REQUESTS.with(|map| {
            let mut map = map.borrow_mut();
            if enabled {
                if map.contains_key(win_id) {
                    return;
                }
                let mut reason: Vec<u16> = "Keeping screen awake"
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                let ctx = REASON_CONTEXT {
                    Version: 0, // POWER_REQUEST_CONTEXT_VERSION
                    Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
                    Reason: REASON_CONTEXT_0 {
                        SimpleReasonString: PWSTR::from_raw(reason.as_mut_ptr()),
                    },
                };
                // SAFETY: `ctx` points to the live NUL-terminated UTF-16 buffer for the duration of the call.
                if let Ok(handle) = unsafe { PowerCreateRequest(&ctx) } {
                    // SAFETY: `handle` is a valid power request handle created above.
                    if unsafe { PowerSetRequest(handle, PowerRequestDisplayRequired) }.is_ok() {
                        map.insert(win_id.to_string(), handle);
                    } else {
                        let _ = unsafe { CloseHandle(handle) };
                    }
                }
            } else if let Some(handle) = map.remove(win_id) {
                // SAFETY: `handle` was created by `PowerCreateRequest` and set with `PowerRequestDisplayRequired`.
                unsafe {
                    let _ = PowerClearRequest(handle, PowerRequestDisplayRequired);
                    let _ = CloseHandle(handle);
                }
            }
        });
    }
}

/// Linux: GNOME's animation setting, plus X11 window move and capture via
/// `dlopen("libX11.so.6")` without a hard link-time dependency.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux {
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};

    static REDUCED: AtomicBool = AtomicBool::new(false);
    static WATCHED: std::sync::Once = std::sync::Once::new();

    pub(super) fn is_x11(window: &gpui::Window) -> bool {
        HasWindowHandle::window_handle(window)
            .ok()
            .is_some_and(|h| {
                matches!(
                    h.as_raw(),
                    RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_)
                )
            })
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct XcbCookie {
        sequence: u32,
    }

    #[repr(C)]
    struct XcbScreen {
        root: u32,
        default_colormap: u32,
        white_pixel: u32,
        black_pixel: u32,
        current_input_masks: u32,
        width_in_pixels: u16,
        height_in_pixels: u16,
        width_in_millimeters: u16,
        height_in_millimeters: u16,
        min_installed_maps: u16,
        max_installed_maps: u16,
        root_visual: u32,
        backing_stores: u8,
        save_unders: u8,
        root_depth: u8,
        allowed_depths_len: u8,
    }

    #[repr(C)]
    struct XcbScreenIterator {
        data: *const XcbScreen,
        rem: libc::c_int,
        index: libc::c_int,
    }

    #[repr(C)]
    struct XcbGetGeometryReply {
        response_type: u8,
        depth: u8,
        sequence: u16,
        length: u32,
        root: u32,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        border_width: u16,
        pad0: [u8; 2],
    }

    #[repr(C)]
    struct XcbTranslateCoordinatesReply {
        response_type: u8,
        same_screen: u8,
        sequence: u16,
        length: u32,
        child: u32,
        dst_x: i16,
        dst_y: i16,
    }

    #[repr(C)]
    struct XcbQueryPointerReply {
        response_type: u8,
        same_screen: u8,
        sequence: u16,
        length: u32,
        root: u32,
        child: u32,
        root_x: i16,
        root_y: i16,
        win_x: i16,
        win_y: i16,
        mask: u16,
        pad0: [u8; 2],
    }

    #[repr(C)]
    struct XcbInternAtomReply {
        response_type: u8,
        pad0: u8,
        sequence: u16,
        length: u32,
        atom: u32,
    }

    #[repr(C)]
    struct XcbGetPropertyReply {
        response_type: u8,
        format: u8,
        sequence: u16,
        length: u32,
        type_: u32,
        bytes_after: u32,
        value_len: u32,
        pad0: [u8; 12],
    }

    #[repr(C)]
    struct XcbRandrMonitorInfo {
        name: u32,
        primary: u8,
        automatic: u8,
        n_output: u16,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        width_in_millimeters: u32,
        height_in_millimeters: u32,
    }

    #[repr(C)]
    struct XcbRandrMonitorInfoIterator {
        data: *const XcbRandrMonitorInfo,
        rem: libc::c_int,
        index: libc::c_int,
    }

    struct XcbReply<T>(*mut T);

    impl<T> XcbReply<T> {
        fn new(ptr: *mut T) -> Option<Self> {
            (!ptr.is_null()).then_some(Self(ptr))
        }

        fn as_ref(&self) -> &T {
            // SAFETY: non-null reply returned by libxcb, freed in Drop.
            unsafe { &*self.0 }
        }

        fn as_ptr(&self) -> *const T {
            self.0
        }
    }

    impl<T> Drop for XcbReply<T> {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: libxcb allocates reply buffers with C malloc.
                unsafe { libc::free(self.0.cast()) };
            }
        }
    }

    struct XcbFns {
        get_setup: unsafe extern "C" fn(*mut c_void) -> *const c_void,
        setup_roots_iterator: unsafe extern "C" fn(*const c_void) -> XcbScreenIterator,
        screen_next: unsafe extern "C" fn(*mut XcbScreenIterator),
        get_geometry: unsafe extern "C" fn(*mut c_void, u32) -> XcbCookie,
        get_geometry_reply: unsafe extern "C" fn(
            *mut c_void,
            XcbCookie,
            *mut *mut c_void,
        ) -> *mut XcbGetGeometryReply,
        translate_coordinates: unsafe extern "C" fn(*mut c_void, u32, u32, i16, i16) -> XcbCookie,
        translate_coordinates_reply: unsafe extern "C" fn(
            *mut c_void,
            XcbCookie,
            *mut *mut c_void,
        )
            -> *mut XcbTranslateCoordinatesReply,
        query_pointer: unsafe extern "C" fn(*mut c_void, u32) -> XcbCookie,
        query_pointer_reply: unsafe extern "C" fn(
            *mut c_void,
            XcbCookie,
            *mut *mut c_void,
        ) -> *mut XcbQueryPointerReply,
        intern_atom: unsafe extern "C" fn(*mut c_void, u8, u16, *const libc::c_char) -> XcbCookie,
        intern_atom_reply: unsafe extern "C" fn(
            *mut c_void,
            XcbCookie,
            *mut *mut c_void,
        ) -> *mut XcbInternAtomReply,
        get_property: unsafe extern "C" fn(*mut c_void, u8, u32, u32, u32, u32, u32) -> XcbCookie,
        get_property_reply: unsafe extern "C" fn(
            *mut c_void,
            XcbCookie,
            *mut *mut c_void,
        ) -> *mut XcbGetPropertyReply,
        get_property_value: unsafe extern "C" fn(*const XcbGetPropertyReply) -> *const c_void,
        get_property_value_length: unsafe extern "C" fn(*const XcbGetPropertyReply) -> libc::c_int,
        configure_window: unsafe extern "C" fn(*mut c_void, u32, u16, *const c_void) -> XcbCookie,
        flush: unsafe extern "C" fn(*mut c_void) -> libc::c_int,
    }

    struct XcbRandrFns {
        get_monitors: unsafe extern "C" fn(*mut c_void, u32, u8) -> XcbCookie,
        get_monitors_reply:
            unsafe extern "C" fn(*mut c_void, XcbCookie, *mut *mut c_void) -> *mut c_void,
        get_monitors_monitors_iterator:
            unsafe extern "C" fn(*const c_void) -> XcbRandrMonitorInfoIterator,
        monitor_info_next: unsafe extern "C" fn(*mut XcbRandrMonitorInfoIterator),
    }

    fn xcb_fns() -> Option<&'static XcbFns> {
        static FNS: std::sync::OnceLock<Option<XcbFns>> = std::sync::OnceLock::new();
        FNS.get_or_init(|| unsafe {
            let lib = libc::dlopen(c"libxcb.so.1".as_ptr(), libc::RTLD_LAZY);
            if lib.is_null() {
                return None;
            }
            let sym = |name: &std::ffi::CStr| {
                let ptr = libc::dlsym(lib, name.as_ptr());
                (!ptr.is_null()).then_some(ptr)
            };
            Some(XcbFns {
                get_setup: std::mem::transmute(sym(c"xcb_get_setup")?),
                setup_roots_iterator: std::mem::transmute(sym(c"xcb_setup_roots_iterator")?),
                screen_next: std::mem::transmute(sym(c"xcb_screen_next")?),
                get_geometry: std::mem::transmute(sym(c"xcb_get_geometry")?),
                get_geometry_reply: std::mem::transmute(sym(c"xcb_get_geometry_reply")?),
                translate_coordinates: std::mem::transmute(sym(c"xcb_translate_coordinates")?),
                translate_coordinates_reply: std::mem::transmute(sym(
                    c"xcb_translate_coordinates_reply",
                )?),
                query_pointer: std::mem::transmute(sym(c"xcb_query_pointer")?),
                query_pointer_reply: std::mem::transmute(sym(c"xcb_query_pointer_reply")?),
                intern_atom: std::mem::transmute(sym(c"xcb_intern_atom")?),
                intern_atom_reply: std::mem::transmute(sym(c"xcb_intern_atom_reply")?),
                get_property: std::mem::transmute(sym(c"xcb_get_property")?),
                get_property_reply: std::mem::transmute(sym(c"xcb_get_property_reply")?),
                get_property_value: std::mem::transmute(sym(c"xcb_get_property_value")?),
                get_property_value_length: std::mem::transmute(sym(
                    c"xcb_get_property_value_length",
                )?),
                configure_window: std::mem::transmute(sym(c"xcb_configure_window")?),
                flush: std::mem::transmute(sym(c"xcb_flush")?),
            })
        })
        .as_ref()
    }

    fn xcb_randr_fns() -> Option<&'static XcbRandrFns> {
        static FNS: std::sync::OnceLock<Option<XcbRandrFns>> = std::sync::OnceLock::new();
        FNS.get_or_init(|| unsafe {
            let lib = libc::dlopen(c"libxcb-randr.so.0".as_ptr(), libc::RTLD_LAZY);
            if lib.is_null() {
                return None;
            }
            let sym = |name: &std::ffi::CStr| {
                let ptr = libc::dlsym(lib, name.as_ptr());
                (!ptr.is_null()).then_some(ptr)
            };
            Some(XcbRandrFns {
                get_monitors: std::mem::transmute(sym(c"xcb_randr_get_monitors")?),
                get_monitors_reply: std::mem::transmute(sym(c"xcb_randr_get_monitors_reply")?),
                get_monitors_monitors_iterator: std::mem::transmute(sym(
                    c"xcb_randr_get_monitors_monitors_iterator",
                )?),
                monitor_info_next: std::mem::transmute(sym(c"xcb_randr_monitor_info_next")?),
            })
        })
        .as_ref()
    }

    fn xcb_handles(window: &gpui::Window) -> Option<(*mut c_void, u32, i32)> {
        let win_h = HasWindowHandle::window_handle(window).ok()?;
        let disp_h = HasDisplayHandle::display_handle(window).ok()?;
        let (RawWindowHandle::Xcb(w), RawDisplayHandle::Xcb(d)) = (win_h.as_raw(), disp_h.as_raw())
        else {
            return None;
        };
        let conn = d.connection?;
        Some((conn.as_ptr(), w.window.get(), d.screen))
    }

    unsafe fn xcb_screen_info(
        xcb: &XcbFns,
        conn: *mut c_void,
        screen_num: i32,
    ) -> Option<(u32, i32, i32)> {
        unsafe {
            let setup = (xcb.get_setup)(conn);
            if setup.is_null() {
                return None;
            }
            let mut iter = (xcb.setup_roots_iterator)(setup);
            let mut remaining = screen_num.max(0);
            while iter.rem > 0 && remaining > 0 {
                (xcb.screen_next)(&mut iter);
                remaining -= 1;
            }
            if iter.rem <= 0 || iter.data.is_null() {
                return None;
            }
            let screen = &*iter.data;
            Some((
                screen.root,
                i32::from(screen.width_in_pixels),
                i32::from(screen.height_in_pixels),
            ))
        }
    }

    pub(super) fn current_window_origin(window: &gpui::Window) -> Option<(i32, i32)> {
        let (conn, xwin, screen_num) = xcb_handles(window)?;
        let xcb = xcb_fns()?;
        unsafe {
            let (root, _, _) = xcb_screen_info(xcb, conn, screen_num)?;
            let cookie = (xcb.translate_coordinates)(conn, xwin, root, 0, 0);
            let reply = XcbReply::new((xcb.translate_coordinates_reply)(
                conn,
                cookie,
                std::ptr::null_mut(),
            ))?;
            Some((
                i32::from(reply.as_ref().dst_x),
                i32::from(reply.as_ref().dst_y),
            ))
        }
    }

    pub(super) fn snap_window_to_edges(window: &gpui::Window) -> super::EdgeSnapOutcome {
        let Some((conn, xwin, screen_num)) = xcb_handles(window) else {
            return super::EdgeSnapOutcome::Skip;
        };
        let Some(xcb) = xcb_fns() else {
            return super::EdgeSnapOutcome::Skip;
        };
        const XCB_BUTTON_MASK_1: u16 = 1 << 8;
        const XCB_MOD_MASK_1: u16 = 1 << 3;
        const XCB_ATOM_CARDINAL: u32 = 6;
        const XCB_CONFIG_WINDOW_XY: u16 = 0x0001 | 0x0002;

        unsafe {
            let Some((root, screen_w, screen_h)) = xcb_screen_info(xcb, conn, screen_num) else {
                return super::EdgeSnapOutcome::Skip;
            };
            let ptr_cookie = (xcb.query_pointer)(conn, root);
            if let Some(ptr_reply) = XcbReply::new((xcb.query_pointer_reply)(
                conn,
                ptr_cookie,
                std::ptr::null_mut(),
            )) {
                let mask = ptr_reply.as_ref().mask;
                if (mask & XCB_BUTTON_MASK_1) != 0 {
                    return super::EdgeSnapOutcome::Defer;
                }
                if (mask & XCB_MOD_MASK_1) != 0 {
                    return super::EdgeSnapOutcome::Skip;
                }
            }
            let geom_cookie = (xcb.get_geometry)(conn, xwin);
            let Some(geom_reply) = XcbReply::new((xcb.get_geometry_reply)(
                conn,
                geom_cookie,
                std::ptr::null_mut(),
            )) else {
                return super::EdgeSnapOutcome::Skip;
            };
            let win_w = i32::from(geom_reply.as_ref().width);
            let win_h = i32::from(geom_reply.as_ref().height);
            if win_w <= 0 || win_h <= 0 {
                return super::EdgeSnapOutcome::Skip;
            }
            let trans_cookie = (xcb.translate_coordinates)(conn, xwin, root, 0, 0);
            let Some(trans_reply) = XcbReply::new((xcb.translate_coordinates_reply)(
                conn,
                trans_cookie,
                std::ptr::null_mut(),
            )) else {
                return super::EdgeSnapOutcome::Skip;
            };
            let rx = i32::from(trans_reply.as_ref().dst_x);
            let ry = i32::from(trans_reply.as_ref().dst_y);
            if screen_w <= 0 || screen_h <= 0 {
                return super::EdgeSnapOutcome::Skip;
            }

            let mut full = (0, 0, screen_w, screen_h);
            let cx = rx + win_w / 2;
            let cy = ry + win_h / 2;
            if let Some(randr) = xcb_randr_fns() {
                let mon_cookie = (randr.get_monitors)(conn, root, 1);
                if let Some(mon_reply) = XcbReply::new((randr.get_monitors_reply)(
                    conn,
                    mon_cookie,
                    std::ptr::null_mut(),
                )) {
                    let mut iter = (randr.get_monitors_monitors_iterator)(mon_reply.as_ptr());
                    while iter.rem > 0 && !iter.data.is_null() {
                        let m = &*iter.data;
                        let mx0 = i32::from(m.x);
                        let my0 = i32::from(m.y);
                        let mx1 = mx0 + i32::from(m.width);
                        let my1 = my0 + i32::from(m.height);
                        if mx1 > mx0 && my1 > my0 && cx >= mx0 && cx < mx1 && cy >= my0 && cy < my1
                        {
                            full = (mx0, my0, mx1, my1);
                            break;
                        }
                        (randr.monitor_info_next)(&mut iter);
                    }
                }
            }

            let mut work = full;
            let atom_name = b"_NET_WORKAREA";
            let atom_cookie =
                (xcb.intern_atom)(conn, 1, atom_name.len() as u16, atom_name.as_ptr().cast());
            if let Some(atom_reply) = XcbReply::new((xcb.intern_atom_reply)(
                conn,
                atom_cookie,
                std::ptr::null_mut(),
            )) {
                let atom = atom_reply.as_ref().atom;
                if atom != 0 {
                    let prop_cookie =
                        (xcb.get_property)(conn, 0, root, atom, XCB_ATOM_CARDINAL, 0, 4);
                    if let Some(prop_reply) = XcbReply::new((xcb.get_property_reply)(
                        conn,
                        prop_cookie,
                        std::ptr::null_mut(),
                    )) {
                        let prop = prop_reply.as_ref();
                        let byte_len = (xcb.get_property_value_length)(prop_reply.as_ptr());
                        if prop.format == 32 && prop.value_len >= 4 && byte_len >= 16 {
                            let val_ptr = (xcb.get_property_value)(prop_reply.as_ptr());
                            if !val_ptr.is_null() {
                                let vals = std::slice::from_raw_parts(val_ptr.cast::<u32>(), 4);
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
                        }
                    }
                }
            }

            let scale = f64::from(window.scale_factor().max(1.0));
            let threshold = ((14.0 * scale).round() as i32).max(8);
            if let Some((nx, ny)) =
                super::compute_snapped_origin(rx, ry, win_w, win_h, work, full, threshold)
            {
                let values: [u32; 2] = [nx as u32, ny as u32];
                let _ = (xcb.configure_window)(
                    conn,
                    xwin,
                    XCB_CONFIG_WINDOW_XY,
                    values.as_ptr().cast(),
                );
                (xcb.flush)(conn);
                return super::EdgeSnapOutcome::Snapped(nx, ny);
            }
            super::EdgeSnapOutcome::Skip
        }
    }

    pub(super) fn move_window(window: &gpui::Window, x: f64, y: f64) -> Result<(), crate::Failure> {
        let Ok(win_h) = HasWindowHandle::window_handle(window) else {
            return Err(crate::Failure::new(
                "target_unavailable",
                "window handle unavailable",
            ));
        };
        let Ok(disp_h) = HasDisplayHandle::display_handle(window) else {
            return Err(crate::Failure::new(
                "target_unavailable",
                "display handle unavailable",
            ));
        };
        let (RawWindowHandle::Xlib(w), RawDisplayHandle::Xlib(d)) =
            (win_h.as_raw(), disp_h.as_raw())
        else {
            return Err(crate::Failure::new(
                "target_unavailable",
                "Wayland compositors position windows themselves",
            ));
        };
        let Some(display) = d.display else {
            return Err(crate::Failure::new(
                "target_unavailable",
                "X11 display missing",
            ));
        };
        type XMoveWindowFn = unsafe extern "C" fn(*mut c_void, u64, i32, i32) -> i32;
        type XFlushFn = unsafe extern "C" fn(*mut c_void) -> i32;
        unsafe {
            let lib = libc::dlopen(c"libX11.so.6".as_ptr(), libc::RTLD_LAZY);
            if lib.is_null() {
                return Err(crate::Failure::new(
                    "target_unavailable",
                    "libX11.so.6 not available",
                ));
            }
            let move_sym = libc::dlsym(lib, c"XMoveWindow".as_ptr());
            let flush_sym = libc::dlsym(lib, c"XFlush".as_ptr());
            if !move_sym.is_null() {
                let xmove: XMoveWindowFn = std::mem::transmute(move_sym);
                let scale = f64::from(window.scale_factor().max(1.0));
                xmove(
                    display.as_ptr(),
                    w.window,
                    (x * scale).round() as i32,
                    (y * scale).round() as i32,
                );
            }
            if !flush_sym.is_null() {
                let xflush: XFlushFn = std::mem::transmute(flush_sym);
                xflush(display.as_ptr());
            }
        }
        Ok(())
    }

    pub(super) fn capture_window_png(
        window: &gpui::Window,
    ) -> Result<(i64, i64, f64, Vec<u8>), crate::Failure> {
        let scale = f64::from(window.scale_factor().max(1.0));
        // Try X11 XGetImage when running on Xlib.
        if let (Ok(win_h), Ok(disp_h)) = (
            HasWindowHandle::window_handle(window),
            HasDisplayHandle::display_handle(window),
        ) && let (RawWindowHandle::Xlib(w), RawDisplayHandle::Xlib(d)) =
            (win_h.as_raw(), disp_h.as_raw())
            && let Some(display) = d.display
        {
            let bounds = window.viewport_size();
            let pw = ((f32::from(bounds.width) * scale as f32).round() as u32).max(1);
            let ph = ((f32::from(bounds.height) * scale as f32).round() as u32).max(1);
            #[repr(C)]
            struct XImage {
                width: i32,
                height: i32,
                xoffset: i32,
                format: i32,
                data: *mut u8,
                byte_order: i32,
                bitmap_unit: i32,
                bitmap_bit_order: i32,
                bitmap_pad: i32,
                depth: i32,
                bytes_per_line: i32,
                bits_per_pixel: i32,
                red_mask: u64,
                green_mask: u64,
                blue_mask: u64,
            }
            type XGetImageFn =
                unsafe extern "C" fn(*mut c_void, u64, i32, i32, u32, u32, u64, i32) -> *mut XImage;
            type XDestroyImageFn = unsafe extern "C" fn(*mut XImage) -> i32;
            unsafe {
                let lib = libc::dlopen(c"libX11.so.6".as_ptr(), libc::RTLD_LAZY);
                if !lib.is_null() {
                    let get_sym = libc::dlsym(lib, c"XGetImage".as_ptr());
                    let destroy_sym = libc::dlsym(lib, c"XDestroyImage".as_ptr());
                    if !get_sym.is_null() {
                        let xget: XGetImageFn = std::mem::transmute(get_sym);
                        // ZPixmap = 2, AllPlanes = !0u64
                        let img = xget(display.as_ptr(), w.window, 0, 0, pw, ph, !0u64, 2);
                        if !img.is_null() {
                            let xr = &*img;
                            let width = xr.width.max(1) as u32;
                            let height = xr.height.max(1) as u32;
                            let stride = xr.bytes_per_line.max(0) as usize;
                            let bpp = (xr.bits_per_pixel / 8).max(3) as usize;
                            let mut rgba = vec![0u8; (width as usize) * (height as usize) * 4];
                            for row in 0..height as usize {
                                for col in 0..width as usize {
                                    let src = xr.data.add(row * stride + col * bpp);
                                    let dst = (row * (width as usize) + col) * 4;
                                    rgba[dst] = *src.add(2);
                                    rgba[dst + 1] = *src.add(1);
                                    rgba[dst + 2] = *src;
                                    rgba[dst + 3] = 255;
                                }
                            }
                            if !destroy_sym.is_null() {
                                let xdestroy: XDestroyImageFn = std::mem::transmute(destroy_sym);
                                xdestroy(img);
                            }
                            use image::ImageEncoder as _;
                            let mut png = Vec::new();
                            if image::codecs::png::PngEncoder::new(&mut png)
                                .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
                                .is_ok()
                            {
                                return Ok((i64::from(width), i64::from(height), scale, png));
                            }
                        }
                    }
                }
            }
        }
        // Fallback: GNOME Shell Screenshot D-Bus or grim on Wayland.
        let tmp = std::env::temp_dir().join(format!("bern-gpui-shot-{}.png", std::process::id()));
        let ok = std::process::Command::new("grim")
            .arg(&tmp)
            .status()
            .is_ok_and(|s| s.success())
            || std::process::Command::new("gnome-screenshot")
                .args(["-w", "-f"])
                .arg(&tmp)
                .status()
                .is_ok_and(|s| s.success());
        if ok && let Ok(bytes) = std::fs::read(&tmp) {
            let _ = std::fs::remove_file(&tmp);
            if let Ok(img) = image::load_from_memory(&bytes) {
                return Ok((
                    i64::from(img.width()),
                    i64::from(img.height()),
                    scale,
                    bytes,
                ));
            }
        }
        let _ = std::fs::remove_file(&tmp);
        Err(crate::Failure::new(
            "capture_failed",
            "window screenshot requires X11 or a Wayland screenshot portal",
        ))
    }

    pub(super) fn reduce_motion() -> bool {
        WATCHED.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("Bern motion setting".into())
                .spawn(|| {
                    loop {
                        let output = std::process::Command::new("gsettings")
                            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
                            .output();
                        let Ok(output) = output else { return };
                        let value = String::from_utf8_lossy(&output.stdout);
                        REDUCED.store(value.trim() == "false", Ordering::Relaxed);
                        std::thread::sleep(std::time::Duration::from_secs(5));
                    }
                });
        });
        REDUCED.load(Ordering::Relaxed)
    }

    enum InhibitCmd {
        Set {
            win_id: String,
            app_name: String,
            enabled: bool,
        },
    }

    enum InhibitHandle {
        ScreenSaver(u32),
        Portal(String),
    }

    pub(super) fn set_keep_screen_on_fallback(win_id: &str, enabled: bool) {
        use std::collections::HashMap;
        use std::sync::{OnceLock, mpsc};

        static TX: OnceLock<mpsc::Sender<InhibitCmd>> = OnceLock::new();
        if !enabled && TX.get().is_none() {
            return;
        }
        let tx = TX.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<InhibitCmd>();
            let _ = std::thread::Builder::new()
                .name("Bern screen wake lock".into())
                .spawn(move || {
                    futures::executor::block_on(async move {
                        let mut conn: Option<zbus::Connection> = None;
                        let mut active: HashMap<String, InhibitHandle> = HashMap::new();
                        while let Ok(InhibitCmd::Set {
                            win_id,
                            app_name,
                            enabled,
                        }) = rx.recv()
                        {
                            if enabled {
                                if active.contains_key(&win_id) {
                                    continue;
                                }
                                if conn.is_none() {
                                    conn = zbus::Connection::session().await.ok();
                                }
                                let Some(bus) = conn.as_ref() else {
                                    continue;
                                };
                                // Try org.freedesktop.ScreenSaver first, then XDG Desktop Portal Inhibit (flag 8 = Idle).
                                let cookie = bus
                                    .call_method(
                                        Some("org.freedesktop.ScreenSaver"),
                                        "/org/freedesktop/ScreenSaver",
                                        Some("org.freedesktop.ScreenSaver"),
                                        "Inhibit",
                                        &(app_name.as_str(), "Keeping screen awake"),
                                    )
                                    .await
                                    .ok()
                                    .and_then(|reply| reply.body().deserialize::<u32>().ok())
                                    .filter(|c| *c != 0);
                                if let Some(cookie) = cookie {
                                    active.insert(win_id, InhibitHandle::ScreenSaver(cookie));
                                    continue;
                                }
                                let mut opts: HashMap<&str, zbus::zvariant::Value<'_>> =
                                    HashMap::new();
                                opts.insert(
                                    "reason",
                                    zbus::zvariant::Value::from("Keeping screen awake"),
                                );
                                let handle = bus
                                    .call_method(
                                        Some("org.freedesktop.portal.Desktop"),
                                        "/org/freedesktop/portal/desktop",
                                        Some("org.freedesktop.portal.Inhibit"),
                                        "Inhibit",
                                        &("", 8u32, opts),
                                    )
                                    .await
                                    .ok()
                                    .and_then(|reply| {
                                        reply
                                            .body()
                                            .deserialize::<zbus::zvariant::OwnedObjectPath>()
                                            .ok()
                                    })
                                    .map(|p| p.to_string())
                                    .filter(|p| !p.is_empty());
                                if let Some(path) = handle {
                                    active.insert(win_id, InhibitHandle::Portal(path));
                                }
                            } else if let Some(handle) = active.remove(&win_id)
                                && let Some(bus) = conn.as_ref()
                            {
                                match handle {
                                    InhibitHandle::ScreenSaver(cookie) => {
                                        let _ = bus
                                            .call_method(
                                                Some("org.freedesktop.ScreenSaver"),
                                                "/org/freedesktop/ScreenSaver",
                                                Some("org.freedesktop.ScreenSaver"),
                                                "UnInhibit",
                                                &(cookie,),
                                            )
                                            .await;
                                    }
                                    InhibitHandle::Portal(path) => {
                                        let _ = bus
                                            .call_method(
                                                Some("org.freedesktop.portal.Desktop"),
                                                path.as_str(),
                                                Some("org.freedesktop.portal.Request"),
                                                "Close",
                                                &(),
                                            )
                                            .await;
                                    }
                                }
                            }
                        }
                    });
                });
            tx
        });
        let app_name = crate::host::host().def.bundle_id.to_string();
        let _ = tx.send(InhibitCmd::Set {
            win_id: win_id.to_string(),
            app_name,
            enabled,
        });
    }
}

#[cfg(test)]
mod touch_tests {
    #[test]
    fn direct_touch_inventory_excludes_trackpads_and_pens() {
        use super::direct_touch_properties as direct;
        assert!(direct("E:ID_INPUT=1\nE:ID_INPUT_TOUCHSCREEN=1\n"));
        assert!(!direct("E:ID_INPUT_TOUCHPAD=1\n"));
        assert!(!direct("E:ID_INPUT_TABLET=1\n"));
        assert!(!direct("E:ID_INPUT_TOUCHSCREEN=1\nE:ID_INPUT_TOUCHPAD=1\n"));
        assert!(!direct("E:ID_INPUT_TOUCHSCREEN=0\n"));
    }

    #[test]
    fn compute_snapped_origin_snaps_to_work_area_and_screen_edges() {
        let work = (0, 28, 1920, 1040);
        let full = (0, 0, 1920, 1080);
        assert_eq!(
            super::compute_snapped_origin(10, 38, 400, 120, work, full, 14),
            Some((0, 28))
        );
        assert_eq!(
            super::compute_snapped_origin(1512, 912, 400, 120, work, full, 14),
            Some((1520, 920))
        );
        assert_eq!(
            super::compute_snapped_origin(400, 400, 400, 120, work, full, 14),
            None
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_can_enumerate_direct_touch_without_opening_a_window() {
        assert!(super::touchscreen_query().is_some());
    }
}
