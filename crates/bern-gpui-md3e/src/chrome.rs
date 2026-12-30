//! Material 3 Expressive custom window chrome helpers for Windows and Linux.
//!
//! Strictly preserves Bern's window drag regions, double-click zoom, caption button
//! safe insets, Windows `WindowControlArea` hit-testing, close-button danger hover,
//! and fullscreen restoration contracts.

use bern_gpui::Ctx;
use bern_gpui::host_kit::chrome::Frame;
#[cfg(not(target_os = "macos"))]
use bern_gpui::host_kit::chrome::drag;
#[cfg(not(target_os = "macos"))]
use bern_gpui::host_kit::px;
#[cfg(not(target_os = "macos"))]
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Div, IntoElement, Window, WindowButtonLayout};
#[cfg(not(target_os = "macos"))]
use gpui::{InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div};
#[cfg(not(target_os = "macos"))]
use gpui_kit_material::color::ColorRole;
#[cfg(not(target_os = "macos"))]
use gpui_kit_material::theme::color as mat_color;
#[cfg(not(target_os = "macos"))]
use gpui_kit_material::tokens::state;

#[cfg(target_os = "macos")]
pub(crate) fn platform_bar_md3e(
    _c: &Ctx,
    _frame: Frame,
    bar: Div,
    _title: &str,
    _hidden: bool,
    _layout: Option<WindowButtonLayout>,
    _window: &Window,
) -> AnyElement {
    bar.into_any_element()
}

/// Material 3 Expressive Windows caption bar preserving `WindowControlArea::{Drag,Min,Max,Close}`.
#[cfg(target_os = "windows")]
pub(crate) fn platform_bar_md3e(
    _c: &Ctx,
    frame: Frame,
    bar: Div,
    _title: &str,
    hidden: bool,
    _layout: Option<WindowButtonLayout>,
    window: &Window,
) -> AnyElement {
    use gpui::WindowControlArea;

    const CAPTION_WIDTH: f32 = 46.0;
    let active = window.is_window_active();
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let glyph = if active {
        on_surface
    } else {
        mat_color(ColorRole::ON_SURFACE_VARIANT)
    };
    let hover = on_surface.opacity(state::HOVER);
    let pressed = on_surface.opacity(state::PRESS);
    let danger_bg = mat_color(ColorRole::ERROR);
    let danger_fg = mat_color(ColorRole::ON_ERROR);
    let font = bern_gpui::host_kit::chrome::caption_font(window);

    let button = |id: &'static str, symbol: char, area: WindowControlArea| {
        div()
            .id(id)
            .w(px(CAPTION_WIDTH))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .font_family(font)
            .text_size(px(10.0))
            .text_color(glyph)
            .window_control_area(area)
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(area == WindowControlArea::Close, |close| {
                close
                    .hover(move |style| style.bg(danger_bg).text_color(danger_fg))
                    .active(move |style| style.bg(danger_bg.opacity(0.9)).text_color(danger_fg))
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

/// Material 3 Expressive Linux client-side title bar preserving drag, double-click zoom,
/// desktop button layout order, and circular tonal caption buttons with danger close hover.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(crate) fn platform_bar_md3e(
    c: &Ctx,
    frame: Frame,
    bar: Div,
    title: &str,
    hidden: bool,
    layout: Option<WindowButtonLayout>,
    window: &Window,
) -> AnyElement {
    use gpui::{FontWeight, MouseButton, WindowButton};

    let layout = layout.unwrap_or_else(WindowButtonLayout::linux_default);
    let controls = window.window_controls();
    let shown = |button: &WindowButton| match button {
        WindowButton::Minimize => controls.minimize,
        WindowButton::Maximize => controls.maximize,
        WindowButton::Close => true,
    };
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    let glyph = if window.is_window_active() {
        on_surface
    } else {
        on_surface_variant
    };
    let rest = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let hover = mat_color(ColorRole::SURFACE_CONTAINER_HIGHEST);
    let pressed = on_surface.opacity(state::PRESS);
    let danger_bg = mat_color(ColorRole::ERROR);
    let danger_fg = mat_color(ColorRole::ON_ERROR);
    let maximized = window.is_maximized();
    let window_id = c.win().id.to_string();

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
                        let window_id = window_id.clone();
                        let is_close = button == WindowButton::Close;
                        let icon_name = match button {
                            WindowButton::Minimize => "minus",
                            WindowButton::Maximize if maximized => {
                                "arrow.down.right.and.arrow.up.left"
                            }
                            WindowButton::Maximize => "square",
                            WindowButton::Close => "xmark",
                        };
                        div()
                            .id(match button {
                                WindowButton::Minimize => "bern-minimize",
                                WindowButton::Maximize => "bern-maximize",
                                WindowButton::Close => "bern-close",
                            })
                            .when(is_close, |el| el.group("bern-close"))
                            .size(px(24.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(rest)
                            .text_color(glyph)
                            .when(is_close, |el| {
                                el.hover(move |s| s.bg(danger_bg).text_color(danger_fg))
                                    .active(move |s| {
                                        s.bg(danger_bg.opacity(0.9)).text_color(danger_fg)
                                    })
                            })
                            .when(!is_close, |el| {
                                el.hover(move |s| s.bg(hover))
                                    .active(move |s| s.bg(pressed))
                            })
                            .child(crate::icons::render_icon_grouped(
                                icon_name,
                                12.0,
                                glyph,
                                is_close.then_some(("bern-close", danger_fg)),
                            ))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                match button {
                                    WindowButton::Minimize => window.minimize_window(),
                                    WindowButton::Maximize => window.zoom_window(),
                                    WindowButton::Close => {
                                        bern_gpui::host_kit::host::window_command_request_close_id(
                                            window_id.clone(),
                                        )
                                    }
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
                .when(frame.titled, |center| {
                    center
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(glyph)
                        .truncate()
                        .child(title.to_string())
                }),
        )
        .child(side(&layout.right))
        .into_any_element()
}
