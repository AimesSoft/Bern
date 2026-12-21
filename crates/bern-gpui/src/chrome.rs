//! The window frame where the system leaves it to the application.
//!
//! macOS draws the title bar and its buttons itself, also over content
//! that runs under a transparent title bar (`chrome: unified`).
//!
//! On Windows such a window has no system title bar. Its caption buttons
//! are drawn here in the system's shape and colors and marked as the
//! system's own areas, so Windows hit-tests them: the snap layouts flyout,
//! the window menu, dragging and double clicks behave as in any window.
//!
//! On Linux a desktop that leaves decorations to applications (GNOME on
//! Wayland), and every desktop for a unified window, which asks to draw
//! its own, gets the whole frame from here: a title bar with the buttons
//! the desktop's button layout lists, and the title for a standard window;
//! rounded corners and a shadow; edges that resize the window.
//!
//! A floating window draws its own shadow and 1px outline in a transparent
//! padding around the content, and the edges that resize it lie in that
//! padding. A maximized, tiled or full screen window is square: no padding,
//! shadow, outline or resize edges. The platform layer reports the content
//! without the padding to the compositor as the window geometry, so the
//! compositor's own focus ring, tiling layout and snapping follow the
//! content rather than the shadow.

use crate::Ctx;
use crate::units::px;
#[cfg(not(target_os = "macos"))]
use gpui::ParentElement;
#[cfg(not(target_os = "macos"))]
use gpui::StatefulInteractiveElement;
#[cfg(not(target_os = "macos"))]
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Div, InteractiveElement, IntoElement, Stateful, Styled, Window, WindowButtonLayout,
    div,
};

/// What the frame takes from a window this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// The title bar's height: content starts below it, or runs under it.
    pub top: f32,
    /// The shadow around the content, where the edges resize (Linux).
    pub inset: f32,
    /// The corners of the content (Linux).
    pub corner: f32,
    /// The title bar is drawn here: its buttons, and the title of a
    /// standard window.
    pub drawn: bool,
    pub titled: bool,
    /// A toolbar stands in the title bar's row: the bar is the row's
    /// height, and the toolbar's free room moves the window.
    pub toolbar: bool,
    /// A desktop horizontal menu bar stands inline in the unified title
    /// bar's row, whose free room moves the window while caption buttons
    /// stay on top at the leading/trailing edges.
    pub inline_menu: bool,
}

/// macOS's title bar, which a unified window's content runs under.
#[cfg(target_os = "macos")]
const MAC_TITLE_BAR: f32 = 28.0;

/// Windows' caption buttons, in points.
#[cfg(target_os = "windows")]
const CAPTION: (f32, f32) = (46.0, 32.0);

/// The title bar of a unified window and of a standard one, the shadow
/// around a floating window and its corners, in points (Adwaita's).
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
const LINUX_BAR: (f32, f32) = (36.0, 46.0);
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
const SHADOW: f32 = 44.0;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
const CORNER: f32 = 12.0;
/// How close to the content edge the pointer resizes the window. The rest of
/// the transparent shadow padding does not turn the pointer into a resize
/// handle.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
const RESIZE_EDGE: f32 = 10.0;

/// The title bar's height when a toolbar stands in its row: the toolbar's
/// own on macOS, whose window buttons move to its middle line as AppKit
/// puts them beside a toolbar; Windows' tall caption buttons, which
/// Windows gives a title bar with controls in it; Adwaita's header bar.
#[cfg(target_os = "macos")]
pub const TOOLBAR_ROW: f32 = 52.0;
#[cfg(target_os = "windows")]
pub const TOOLBAR_ROW: f32 = 48.0;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub const TOOLBAR_ROW: f32 = 46.0;

/// The decorations a window asks the system for: Linux draws a unified
/// or borderless window's own (or none at all for borderless).
pub(crate) fn decorations(unified: bool, borderless: bool) -> Option<gpui::WindowDecorations> {
    if cfg!(any(target_os = "linux", target_os = "freebsd")) && (unified || borderless) {
        Some(gpui::WindowDecorations::Client)
    } else {
        None
    }
}

/// The frame of `window` as it is now: full screen, maximized or tiled
/// windows have no shadow, borderless windows have no title bar or frame,
/// and full screen no title bar of its own.
/// `toolbar`: a toolbar stood in the title bar's row the last time the
/// window drew.
#[allow(unused_variables)]
pub(crate) fn frame(window: &Window, unified: bool, borderless: bool, toolbar: bool) -> Frame {
    if borderless {
        return Frame::default();
    }
    #[cfg(target_os = "macos")]
    {
        Frame {
            top: match (unified, toolbar) {
                (false, _) => 0.0,
                (true, true) => TOOLBAR_ROW,
                (true, false) => MAC_TITLE_BAR,
            },
            toolbar: unified && toolbar,
            ..Frame::default()
        }
    }
    #[cfg(target_os = "windows")]
    {
        if unified && !window.is_fullscreen() {
            Frame {
                top: if toolbar { TOOLBAR_ROW } else { CAPTION.1 },
                drawn: true,
                toolbar,
                ..Frame::default()
            }
        } else {
            Frame::default()
        }
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        let gpui::Decorations::Client { tiling } = window.window_decorations() else {
            return Frame::default();
        };
        if window.is_fullscreen() {
            return Frame::default();
        }
        let square =
            uncapped_frame_pacing()
            || window.is_maximized() || tiling.top || tiling.bottom || tiling.left || tiling.right;
        linux_frame(square, unified, toolbar)
    }
}

/// The frame a client-decorated Linux window draws: a floating one has a
/// shadow padding where its edges resize and rounded corners; a `square`
/// one (maximized or tiled on any side) has neither.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn linux_frame(square: bool, unified: bool, toolbar: bool) -> Frame {
    Frame {
        top: match (toolbar, unified) {
            (true, _) => TOOLBAR_ROW,
            (false, true) => LINUX_BAR.0,
            (false, false) => LINUX_BAR.1,
        },
        inset: if square { 0.0 } else { SHADOW },
        corner: if square { 0.0 } else { CORNER },
        drawn: true,
        titled: !unified,
        toolbar,
        inline_menu: false,
    }
}

/// macOS: the window buttons move to the middle line of a toolbar in the
/// title bar's row, as far from the leading edge as from the top, where
/// AppKit puts them beside a toolbar; else back where AppKit put them.
#[cfg(target_os = "macos")]
pub(crate) fn place_lights(window: &Window, win: &crate::ctx::Win, frame: Frame) {
    if win.lights.get().is_none() {
        let lights = crate::native::lights(window);
        win.lights.set(lights);
        win.lights_at
            .set(lights.map(|lights| (lights.x, lights.top)));
    }
    let Some(lights) = win.lights.get() else {
        return;
    };
    let at = if frame.toolbar {
        let inset = (frame.top - lights.height) / 2.0;
        (inset, inset)
    } else {
        (lights.x, lights.top)
    };
    if win.lights_at.get() != Some(at) {
        window.set_traffic_light_position(gpui::point(gpui::px(at.0), gpui::px(at.1)));
        win.lights_at.set(Some(at));
    }
}

/// The room the window buttons take at the leading and the trailing end
/// of a toolbar in the title bar's row, with the space between them and
/// the toolbar's items; none where there are no buttons beside it or they
/// are hidden.
#[allow(unused_variables)]
pub(crate) fn caption_room(
    frame: Frame,
    hidden: bool,
    layout: Option<WindowButtonLayout>,
    window: &Window,
    win: &crate::ctx::Win,
) -> (f32, f32) {
    #[cfg(target_os = "macos")]
    {
        match win.lights.get() {
            Some(lights) if frame.toolbar => {
                let inset = (frame.top - lights.height) / 2.0;
                (inset + lights.width + 12.0, 0.0)
            }
            Some(lights) if frame.top > 0.0 => (lights.x + lights.width + 12.0, 0.0),
            _ => (0.0, 0.0),
        }
    }
    #[cfg(not(target_os = "macos"))]
    if !frame.drawn || hidden {
        return (0.0, 0.0);
    }
    // The toolbar's items keep its gap from the caption buttons.
    #[cfg(target_os = "windows")]
    {
        (0.0, 3.0 * CAPTION.0 + 8.0)
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        let controls = window.window_controls();
        let layout = layout.unwrap_or_else(WindowButtonLayout::linux_default);
        let width = |buttons: &[Option<gpui::WindowButton>]| {
            let count = buttons
                .iter()
                .flatten()
                .filter(|button| match button {
                    gpui::WindowButton::Minimize => controls.minimize,
                    gpui::WindowButton::Maximize => controls.maximize,
                    gpui::WindowButton::Close => true,
                })
                .count() as f32;
            if count == 0.0 {
                0.0
            } else {
                count * 24.0 + (count - 1.0) * 12.0 + 20.0
            }
        };
        (width(&layout.left), width(&layout.right))
    }
}

/// macOS: perform the system-configured title bar double-click action
/// (`AppleActionOnDoubleClick`: zoom/fill/minimize/none), ignoring double
/// clicks while in full screen or while an overlay / search palette is open.
#[cfg(target_os = "macos")]
pub(crate) fn titlebar_double_click(window: &Window) {
    if window.is_fullscreen()
        || !crate::native::allows_titlebar_double_click(window)
        || crate::overlay::any_open()
        || crate::search::is_open()
    {
        return;
    }
    window.titlebar_double_click();
}

/// Free room in the title bar's row, which moves the window: Windows
/// hit-tests it as the caption; on Linux pressing it starts a move,
/// double-clicking maximizes and restores, and the secondary button opens
/// the window menu; on macOS AppKit drags the transparent title bar while
/// GPUI forwards double-clicks to the system title bar double-click action.
pub fn drag(area: Div) -> Div {
    #[cfg(target_os = "windows")]
    {
        area.window_control_area(gpui::WindowControlArea::Drag)
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        use gpui::MouseButton;
        area.on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |event, window, _| {
            window.show_window_menu(event.position)
        })
    }
    #[cfg(target_os = "macos")]
    {
        use gpui::MouseButton;
        area.on_mouse_down(MouseButton::Left, |event, window, cx| {
            if event.click_count == 2 {
                cx.stop_propagation();
                titlebar_double_click(window);
            }
        })
    }
}

/// The title bar drawn over the top of the content, when the frame draws
/// one; `hidden` leaves out its buttons (an immersive window at rest).
/// `layout` is the desktop's order of the buttons (Linux).
pub(crate) fn title_bar(
    c: &Ctx,
    frame: Frame,
    title: &str,
    hidden: bool,
    layout: Option<WindowButtonLayout>,
    window: &Window,
) -> Option<AnyElement> {
    if !frame.drawn {
        return None;
    }
    let bar = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(frame.top))
        .flex()
        .flex_row()
        .items_center();
    // Over everything, also over dialogs and toasts, as the system's own
    // title bar buttons are.
    Some(
        gpui::deferred(
            crate::kit::active().platform_bar(c, frame, bar, title, hidden, layout, window),
        )
        .with_priority(10)
        .into_any_element(),
    )
}

#[cfg(target_os = "macos")]
pub(crate) fn default_platform_bar(
    _: &Ctx,
    _: Frame,
    bar: Div,
    _: &str,
    _: bool,
    _: Option<WindowButtonLayout>,
    _: &Window,
) -> AnyElement {
    bar.into_any_element()
}

/// Windows: a drag area the width of the bar, then minimize, maximize or
/// restore, and close, as the system draws them: Segoe Fluent Icons
/// glyphs (Segoe MDL2 Assets before Windows 11) on 46 points by the bar's
/// height, the close button red under the pointer. Beside a toolbar in
/// the row the toolbar's free room drags instead, so its items take
/// their clicks.
#[cfg(target_os = "windows")]
pub(crate) fn default_platform_bar(
    c: &Ctx,
    frame: Frame,
    bar: Div,
    title: &str,
    hidden: bool,
    layout: Option<WindowButtonLayout>,
    window: &Window,
) -> AnyElement {
    let _ = (title, layout);
    use gpui::WindowControlArea;
    let active = window.is_window_active();
    let glyph = if active {
        c.color("text.primary")
    } else {
        c.color("text.secondary")
    };
    let font = caption_font(window);
    let hover = c.color("hover.overlay");
    let pressed = c.color("pressed.overlay");
    let button = |id: &'static str, symbol: char, area: WindowControlArea| {
        div()
            .id(id)
            .w(px(CAPTION.0))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .font_family(font)
            .text_size(px(10.0))
            .text_color(glyph)
            .window_control_area(area)
            .when(area == WindowControlArea::Close, |close| {
                let red = gpui::rgb(0xc42b1c);
                close
                    .hover(move |style| style.bg(red).text_color(gpui::white()))
                    .active(move |style| {
                        style
                            .bg(gpui::Rgba { a: 0.9, ..red })
                            .text_color(gpui::white())
                    })
            })
            .when(area != WindowControlArea::Close, |other| {
                other
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(pressed))
            })
            .child(symbol.to_string())
    };
    let free = div().flex_1().h_full();
    let bar = bar.child(if frame.toolbar || frame.inline_menu {
        free
    } else {
        drag(free)
    });
    if hidden {
        return bar.into_any_element();
    }
    let restore = window.is_maximized();
    bar.child(button("bern-minimize", '\u{e921}', WindowControlArea::Min))
        .child(button(
            "bern-maximize",
            if restore { '\u{e923}' } else { '\u{e922}' },
            WindowControlArea::Max,
        ))
        .child(button("bern-close", '\u{e8bb}', WindowControlArea::Close))
        .into_any_element()
}

/// The font of the caption glyphs this system has.
#[cfg(target_os = "windows")]
pub fn caption_font(window: &Window) -> &'static str {
    thread_local! {
        static FONT: std::cell::OnceCell<&'static str> = const { std::cell::OnceCell::new() };
    }
    FONT.with(|font| {
        *font.get_or_init(|| {
            let fluent = "Segoe Fluent Icons";
            if window
                .text_system()
                .all_font_names()
                .iter()
                .any(|name| name == fluent)
            {
                fluent
            } else {
                "Segoe MDL2 Assets"
            }
        })
    })
}

/// Linux: the bar drags the window, double-clicking it maximizes and
/// restores, the secondary button opens the window menu, unless a toolbar
/// stands in its row, whose free room does; the buttons stand where the
/// desktop's layout puts them, as Adwaita draws them: round, 24 points,
/// tinted under the pointer.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(crate) fn default_platform_bar(
    c: &Ctx,
    frame: Frame,
    bar: Div,
    title: &str,
    hidden: bool,
    layout: Option<WindowButtonLayout>,
    window: &Window,
) -> AnyElement {
    {
        use gpui::{MouseButton, WindowButton};
        let layout = layout.unwrap_or_else(WindowButtonLayout::linux_default);
        let controls = window.window_controls();
        let shown = |button: &WindowButton| match button {
            WindowButton::Minimize => controls.minimize,
            WindowButton::Maximize => controls.maximize,
            WindowButton::Close => true,
        };
        let glyph = if window.is_window_active() {
            c.color("text.primary")
        } else {
            c.color("text.secondary")
        };
        let rest = gpui::Rgba {
            a: 0.1,
            ..c.color("text.primary")
        };
        let hover = gpui::Rgba {
            a: 0.15,
            ..c.color("text.primary")
        };
        let pressed = gpui::Rgba {
            a: 0.3,
            ..c.color("text.primary")
        };
        let maximized = window.is_maximized();
        let side = |buttons: &[Option<WindowButton>]| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .px(px(10.0))
                .children(
                    buttons
                        .iter()
                        .flatten()
                        .filter(|button| !hidden && shown(button))
                        .map(|&button| {
                            let symbol = match button {
                                WindowButton::Minimize => Symbol::Minimize,
                                WindowButton::Maximize if maximized => Symbol::Restore,
                                WindowButton::Maximize => Symbol::Maximize,
                                WindowButton::Close => Symbol::Close,
                            };
                            div()
                                .id(match button {
                                    WindowButton::Minimize => "bern-minimize",
                                    WindowButton::Maximize => "bern-maximize",
                                    WindowButton::Close => "bern-close",
                                })
                                .size(px(24.0))
                                .rounded_full()
                                .bg(rest)
                                .hover(move |style| style.bg(hover))
                                .active(move |style| style.bg(pressed))
                                .child(symbol_canvas(symbol, glyph))
                                // The bar under the button does not start a move.
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    match button {
                                        WindowButton::Minimize => window.minimize_window(),
                                        WindowButton::Maximize => window.zoom_window(),
                                        WindowButton::Close => window.remove_window(),
                                    }
                                })
                        }),
                )
        };
        let bar = if frame.toolbar || frame.inline_menu {
            bar
        } else {
            drag(bar)
        };
        bar.child(side(&layout.left))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(0.0))
                    .when(frame.titled, |middle| {
                        middle.child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(glyph)
                                .truncate()
                                .child(title.to_string()),
                        )
                    }),
            )
            .child(side(&layout.right))
            .into_any_element()
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Symbol {
    Minimize,
    Maximize,
    Restore,
    Close,
}

#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct SymbolPathKey {
    symbol: Symbol,
    origin_x: u32,
    origin_y: u32,
    width: u32,
}

#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
thread_local! {
    static SYMBOL_PATHS: std::cell::RefCell<crate::canvas::BoundedPathCache<SymbolPathKey, gpui::Path>> =
        std::cell::RefCell::new(crate::canvas::BoundedPathCache::new(64));
}

#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
fn cached_symbol_path(symbol: Symbol, bounds: gpui::Bounds<gpui::Pixels>) -> Option<gpui::Path> {
    let key = SymbolPathKey {
        symbol,
        origin_x: f32::from(bounds.origin.x).to_bits(),
        origin_y: f32::from(bounds.origin.y).to_bits(),
        width: f32::from(bounds.size.width).to_bits(),
    };
    if let Some(hit) = SYMBOL_PATHS.with(|cache| cache.borrow_mut().get(&key)) {
        return Some(hit);
    }
    let unit = f32::from(bounds.size.width) / 16.0;
    let at = |x: f32, y: f32| {
        gpui::point(
            bounds.origin.x + gpui::px(x * unit),
            bounds.origin.y + gpui::px(y * unit),
        )
    };
    let mut path = gpui::PathBuilder::stroke(gpui::px(1.5 * unit));
    match symbol {
        Symbol::Minimize => {
            path.move_to(at(4.5, 11.0));
            path.line_to(at(11.5, 11.0));
        }
        Symbol::Maximize => {
            path.move_to(at(4.5, 4.5));
            path.line_to(at(11.5, 4.5));
            path.line_to(at(11.5, 11.5));
            path.line_to(at(4.5, 11.5));
            path.close();
        }
        Symbol::Restore => {
            path.move_to(at(4.5, 6.5));
            path.line_to(at(9.5, 6.5));
            path.line_to(at(9.5, 11.5));
            path.line_to(at(4.5, 11.5));
            path.close();
            path.move_to(at(6.5, 4.5));
            path.line_to(at(11.5, 4.5));
            path.line_to(at(11.5, 9.5));
        }
        Symbol::Close => {
            path.move_to(at(5.0, 5.0));
            path.line_to(at(11.0, 11.0));
            path.move_to(at(11.0, 5.0));
            path.line_to(at(5.0, 11.0));
        }
    }
    let built = path.build().ok()?;
    SYMBOL_PATHS.with(|cache| cache.borrow_mut().insert(key, built.clone()));
    Some(built)
}

/// A window button's symbol, 16 points, drawn in `color` like Adwaita's
/// symbolic icons. Paths are cached by `(symbol, bounds)` to avoid per-frame
/// tessellation.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn symbol_canvas(symbol: Symbol, color: gpui::Rgba) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if let Some(path) = cached_symbol_path(symbol, bounds) {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .top(px(4.0))
    .left(px(4.0))
    .size(px(16.0))
}

/// The shadow layers behind a floating Linux window: a soft ambient shadow,
/// a slight downward contact shadow, and a faint 1px contour. The focused
/// window spreads its shadow farther outward; an inactive one stays tighter
/// and lighter. Every layer's painted tail (`blur_radius * 3`) plus its
/// offset and spread stays inside `inset`, so the transparent window padding
/// clips none of the shadow into a hard edge.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn window_shadows(inset: f32, dark: bool, active: bool) -> Vec<gpui::BoxShadow> {
    let layer = |offset_y: f32, blur: f32, spread: f32, alpha: f32| gpui::BoxShadow {
        color: gpui::hsla(0.0, 0.0, 0.0, alpha),
        offset: gpui::point(gpui::px(0.0), gpui::px(offset_y)),
        blur_radius: gpui::px(blur),
        spread_radius: gpui::px(spread),
        inset: false,
    };
    let room = |offset: f32, spread: f32| ((inset - offset - spread) / 3.0).max(0.0);
    let ambient_blur = room(0.0, 0.0).min(if active { 12.0 } else { 10.0 });
    let contact_offset = inset.min(if active { 2.0 } else { 1.0 });
    let contact_blur = room(contact_offset, 0.0).min(if active { 14.0 } else { 11.0 });
    let contour = inset.min(1.0);
    let (ambient_alpha, contact_alpha, contour_alpha) = match (dark, active) {
        (true, true) => (0.24, 0.44, 0.14),
        (true, false) => (0.14, 0.24, 0.12),
        (false, true) => (0.14, 0.26, 0.08),
        (false, false) => (0.07, 0.14, 0.06),
    };
    vec![
        layer(0.0, ambient_blur, 0.0, ambient_alpha),
        layer(contact_offset, contact_blur, 0.0, contact_alpha),
        layer(0.0, 0.0, contour, contour_alpha),
    ]
}

/// The window's content inside its frame: on Linux, with corners, a
/// shadow and edges that resize; elsewhere the content itself.
#[allow(unused_variables)]
pub(crate) fn around(c: &Ctx, frame: Frame, active: bool, content: Stateful<Div>) -> AnyElement {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    if frame.drawn {
        use gpui::MouseButton;
        let inset = frame.inset;
        let dark = c.theme().dark;
        let content = content
            .rounded(px(frame.corner))
            .overflow_hidden()
            .when(inset > 0.0, |content| {
                content.shadow(window_shadows(inset, dark, active))
            });
        return div()
            .id("bern-frame")
            .size_full()
            .p(px(inset))
            .when(inset > 0.0, |frame| {
                frame.child(edges(inset)).on_mouse_down(
                    MouseButton::Left,
                    move |event, window, _| {
                        if let Some(edge) = edge(event.position, inset, window) {
                            window.start_window_resize(edge);
                        }
                    },
                )
            })
            .child(content)
            .into_any_element();
    }
    content.into_any_element()
}

/// The edge of the window under `position`, within `inset` of it.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn edge(
    position: gpui::Point<gpui::Pixels>,
    inset: f32,
    window: &Window,
) -> Option<gpui::ResizeEdge> {
    let size = window.viewport_size();
    edge_at(
        f32::from(position.x),
        f32::from(position.y),
        f32::from(size.width),
        f32::from(size.height),
        inset,
    )
}

/// The resize edge for a pointer at `(x, y)` in a `width` by `height`
/// window surface whose content sits `inset` inside it: the resize band runs
/// `inset.min(RESIZE_EDGE)` outside the content, and none without padding (a
/// square window). Corners extend the same distance inward along the edges.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn edge_at(x: f32, y: f32, width: f32, height: f32, inset: f32) -> Option<gpui::ResizeEdge> {
    use gpui::ResizeEdge;
    if inset <= 0.0 {
        return None;
    }
    let edge = inset.min(RESIZE_EDGE);
    let outer = inset - edge;
    if x < outer || x > width - outer || y < outer || y > height - outer {
        return None;
    }
    let left = x < inset;
    let right = x > width - inset;
    let top = y < inset;
    let bottom = y > height - inset;
    let near_left = x < inset + edge;
    let near_right = x > width - inset - edge;
    let near_top = y < inset + edge;
    let near_bottom = y > height - inset - edge;
    Some(match () {
        _ if (top && near_left) || (left && near_top) => ResizeEdge::TopLeft,
        _ if (top && near_right) || (right && near_top) => ResizeEdge::TopRight,
        _ if (bottom && near_left) || (left && near_bottom) => ResizeEdge::BottomLeft,
        _ if (bottom && near_right) || (right && near_bottom) => ResizeEdge::BottomRight,
        _ if top => ResizeEdge::Top,
        _ if bottom => ResizeEdge::Bottom,
        _ if left => ResizeEdge::Left,
        _ if right => ResizeEdge::Right,
        _ => return None,
    })
}

/// The resize pointer over the edges.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn edges(inset: f32) -> impl IntoElement {
    use gpui::{CursorStyle, ResizeEdge};
    gpui::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let Some(edge) = edge(window.mouse_position(), inset, window) else {
                return;
            };
            let cursor = match edge {
                ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
                ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
                ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
                ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
            };
            window.set_cursor_style(cursor, &hitbox);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(all(test, any(target_os = "linux", target_os = "freebsd")))]
mod frame_edge_tests {
    use super::{CORNER, RESIZE_EDGE, SHADOW, edge_at, linux_frame, window_shadows};
    use gpui::ResizeEdge;

    const WIDTH: f32 = 1000.0;
    const HEIGHT: f32 = 600.0;

    #[test]
    fn floating_frame_has_shadow_padding_and_corners() {
        for (unified, toolbar) in [(false, false), (true, false), (false, true), (true, true)] {
            let frame = linux_frame(false, unified, toolbar);
            assert_eq!(frame.inset, SHADOW);
            assert_eq!(frame.corner, CORNER);
            assert!(frame.drawn);
        }
    }

    #[test]
    fn window_shadow_layers_fit_within_the_padding() {
        for dark in [false, true] {
            for active in [false, true] {
                let shadows = window_shadows(SHADOW, dark, active);
                assert_eq!(shadows.len(), 3);
                for shadow in shadows {
                    assert!(!shadow.inset);
                    let extent = f32::from(shadow.offset.x)
                        .abs()
                        .max(f32::from(shadow.offset.y).abs())
                        + f32::from(shadow.spread_radius)
                        + f32::from(shadow.blur_radius) * 3.0;
                    assert!(
                        extent <= SHADOW,
                        "shadow layer extent {extent} exceeds {SHADOW}px padding"
                    );
                }
            }
        }
    }

    #[test]
    fn active_window_spreads_its_shadow_farther() {
        let extent = |active| {
            window_shadows(SHADOW, true, active)
                .iter()
                .map(|shadow| {
                    f32::from(shadow.offset.y).abs()
                        + f32::from(shadow.spread_radius)
                        + f32::from(shadow.blur_radius) * 3.0
                })
                .fold(0.0, f32::max)
        };
        assert!(extent(true) > extent(false));
    }

    #[test]
    fn square_frame_has_no_padding_corners_or_edges() {
        for (unified, toolbar) in [(false, false), (true, false), (false, true), (true, true)] {
            let frame = linux_frame(true, unified, toolbar);
            assert_eq!(frame.inset, 0.0);
            assert_eq!(frame.corner, 0.0);
            assert!(frame.drawn);
            for (x, y) in [
                (0.0, 0.0),
                (2.0, 300.0),
                (500.0, 0.0),
                (500.0, 2.0),
                (WIDTH - 1.0, HEIGHT - 1.0),
                (500.0, 300.0),
            ] {
                assert_eq!(edge_at(x, y, WIDTH, HEIGHT, frame.inset), None);
            }
        }
    }

    #[test]
    fn zero_inset_yields_no_edge_anywhere() {
        for x in [0.0, 1.0, 5.0, 11.0, 500.0, WIDTH - 1.0, WIDTH] {
            for y in [0.0, 1.0, 5.0, 11.0, 300.0, HEIGHT - 1.0, HEIGHT] {
                assert_eq!(edge_at(x, y, WIDTH, HEIGHT, 0.0), None);
            }
        }
    }

    #[test]
    fn resize_handles_lie_beside_the_content_in_the_shadow_padding() {
        let inset = SHADOW;
        let near = RESIZE_EDGE - 4.0;
        let inside = RESIZE_EDGE - 6.0;
        let cases = [
            (inset - near, 300.0, ResizeEdge::Left),
            (WIDTH - inset + near, 300.0, ResizeEdge::Right),
            (500.0, inset - near, ResizeEdge::Top),
            (500.0, HEIGHT - inset + near, ResizeEdge::Bottom),
            (inset - near, inset - near, ResizeEdge::TopLeft),
            (inset + inside, inset - near, ResizeEdge::TopLeft),
            (inset - near, inset + inside, ResizeEdge::TopLeft),
            (WIDTH - inset + near, inset - near, ResizeEdge::TopRight),
            (inset - near, HEIGHT - inset + near, ResizeEdge::BottomLeft),
            (
                WIDTH - inset + near,
                HEIGHT - inset + near,
                ResizeEdge::BottomRight,
            ),
        ];
        for (x, y, expected) in cases {
            assert_eq!(edge_at(x, y, WIDTH, HEIGHT, inset), Some(expected));
        }
    }

    #[test]
    fn far_shadow_padding_does_not_resize() {
        let inset = SHADOW;
        let far = inset - RESIZE_EDGE - 4.0;
        let band = inset - (RESIZE_EDGE - 4.0);
        for (x, y) in [
            (far, 300.0),
            (WIDTH - far, 300.0),
            (500.0, far),
            (500.0, HEIGHT - far),
            (far, far),
            (far, band),
            (band, far),
            (WIDTH - far, band),
            (WIDTH - band, far),
            (far, HEIGHT - band),
            (band, HEIGHT - far),
            (WIDTH - far, HEIGHT - band),
            (WIDTH - band, HEIGHT - far),
        ] {
            assert_eq!(edge_at(x, y, WIDTH, HEIGHT, inset), None);
        }
    }

    #[test]
    fn content_inside_the_padding_does_not_resize() {
        let inset = SHADOW;
        for (x, y) in [
            (inset, inset),
            (inset + 1.0, 300.0),
            (500.0, inset + 1.0),
            (WIDTH - inset, HEIGHT - inset),
            (500.0, 300.0),
        ] {
            assert_eq!(edge_at(x, y, WIDTH, HEIGHT, inset), None);
        }
    }
}

#[cfg(test)]
mod symbol_cache_tests {
    use super::*;

    #[test]
    fn caption_symbol_paths_cache_all_four_variants() {
        let bounds = gpui::Bounds::new(
            gpui::point(gpui::px(4.0), gpui::px(4.0)),
            gpui::size(gpui::px(16.0), gpui::px(16.0)),
        );
        for sym in [
            Symbol::Minimize,
            Symbol::Maximize,
            Symbol::Restore,
            Symbol::Close,
        ] {
            assert!(cached_symbol_path(sym, bounds).is_some());
        }
        let len_after_first = SYMBOL_PATHS.with(|c| c.borrow().len());
        assert!(len_after_first >= 4);
        for sym in [
            Symbol::Minimize,
            Symbol::Maximize,
            Symbol::Restore,
            Symbol::Close,
        ] {
            assert!(cached_symbol_path(sym, bounds).is_some());
        }
        assert_eq!(SYMBOL_PATHS.with(|c| c.borrow().len()), len_after_first);
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(crate) fn uncapped_frame_pacing() -> bool {
    static UNCAPPED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *UNCAPPED.get_or_init(|| {
        if let Ok(value) = std::env::var("BERN_GPUI_UNCAPPED") {
            let value = value.trim().to_ascii_lowercase();
            return !matches!(value.as_str(), "" | "0" | "false" | "off" | "no");
        }
        std::env::var_os("NIRI_SOCKET").is_some()
            || std::env::var("XDG_CURRENT_DESKTOP")
                .map(|desktop| desktop.to_ascii_lowercase().contains("niri"))
                .unwrap_or(false)
    })
}
