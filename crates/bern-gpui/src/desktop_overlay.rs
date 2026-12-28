//! Linux native desktop overlay (`bern::overlay`) rendered through GPUI.
//!
//! Creates a transparent, always-on-top window per overlay id:
//! - On Wayland (`WAYLAND_DISPLAY` set, when the `linux` feature is enabled):
//!   prefers `WindowKind::LayerShell` (`Layer::Overlay`, `Anchor::BOTTOM`,
//!   `KeyboardInteractivity::None`) and falls back automatically to
//!   `WindowKind::Floating` + `WindowDecorations::Client` if the compositor
//!   does not advertise `zwlr_layer_shell_v1`.
//! - On X11: opens `WindowKind::Floating` + `WindowDecorations::Client`
//!   (`_NET_WM_STATE_ABOVE`, `_NET_WM_STATE_SKIP_TASKBAR`,
//!   `_NET_WM_STATE_SKIP_PAGER`).
//!
//! Hovering while unlocked reveals a translucent rounded plate and the full
//! button bar; while locked, only `Button::while_locked` buttons are shown on
//! hover and receive pointer input via `window.set_input_region(...)`, making
//! the rest of the overlay click-through on both Wayland and X11.

use bern_ffi::overlay::{FADED, Host, Line, Overlay, Place, Route, TextEffect, TextStyle};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{
    App, AppContext, AsyncApp, Bounds, ContentMask, Context, ElementId, FontWeight, Hsla,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, PathBuilder, Pixels, Point, Render, Rgba, SharedString,
    StatefulInteractiveElement, Styled, TextAlign, TextRun, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowHandle, WindowId, WindowKind, WindowOptions, canvas,
    div, point, px, size,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Mutex;

const PLATE_PAD: f32 = 12.0;
const BAR_GAP: f32 = 8.0;
const BUTTON_SIZE: f32 = 28.0;
const BUTTON_GAP: f32 = 8.0;
const LINE_GAP: f32 = 2.0;
const DEFAULT_BOTTOM_MARGIN: f32 = 48.0;
const MIN_OVERLAY_WIDTH: f32 = 320.0;
const MAX_OVERLAY_WIDTH: f32 = 960.0;
const RESIZE_HYSTERESIS: f32 = 4.0;

enum OverlayCmd {
    Show(String, Overlay, TextStyle),
    Lit(String, Overlay),
    Color(String, Overlay, TextStyle),
    Hide(String),
}

struct LinuxOverlayHost {
    tx: Mutex<UnboundedSender<OverlayCmd>>,
}

impl LinuxOverlayHost {
    fn send(&self, cmd: OverlayCmd) {
        if let Ok(tx) = self.tx.lock() {
            let _ = tx.unbounded_send(cmd);
        }
    }
}

impl Host for LinuxOverlayHost {
    fn show(&self, id: &str, overlay: &Overlay) {
        self.show_styled(id, overlay, TextStyle::default());
    }

    fn show_styled(&self, id: &str, overlay: &Overlay, style: TextStyle) {
        self.send(OverlayCmd::Show(id.to_string(), overlay.clone(), style));
    }

    fn lit(&self, id: &str, overlay: &Overlay) {
        self.send(OverlayCmd::Lit(id.to_string(), overlay.clone()));
    }

    fn color(&self, id: &str, overlay: &Overlay, style: TextStyle) {
        self.send(OverlayCmd::Color(id.to_string(), overlay.clone(), style));
    }

    fn hide(&self, id: &str) {
        self.send(OverlayCmd::Hide(id.to_string()));
    }
}

struct OverlayEntry {
    handle: WindowHandle<OverlayView>,
    window_id: WindowId,
}

thread_local! {
    static OVERLAYS: RefCell<HashMap<String, OverlayEntry>> = RefCell::new(HashMap::new());
}

/// Install the Linux GPUI desktop overlay host into `bern_ffi::overlay` so
/// `bern::overlay::supported()` returns `true` before the engine starts.
pub(crate) fn install_linux_host(cx: &mut App) {
    let (tx, mut rx) = unbounded();
    bern_ffi::overlay::install(LinuxOverlayHost { tx: Mutex::new(tx) });
    cx.spawn(async move |cx| {
        while let Some(cmd) = rx.next().await {
            handle_cmd(cmd, cx).await;
        }
    })
    .detach();
}

/// Returns true when `window_id` belongs to a desktop overlay window rather
/// than an application window declared in `WindowSet`.
pub(crate) fn is_overlay_window(window_id: WindowId) -> bool {
    OVERLAYS.with(|map| {
        map.borrow()
            .values()
            .any(|entry| entry.window_id == window_id)
    })
}

/// Drop bookkeeping when an overlay window is closed externally.
pub(crate) fn on_window_closed(window_id: WindowId) {
    let closed_id = OVERLAYS.with(|map| {
        let mut map = map.borrow_mut();
        let found = map
            .iter()
            .find(|(_, entry)| entry.window_id == window_id)
            .map(|(id, _)| id.clone());
        if let Some(id) = &found {
            map.remove(id);
        }
        found
    });
    if let Some(id) = closed_id {
        bern_ffi::overlay::update_rect(&id, None);
    }
}

fn has_visible_lines(overlay: &Overlay) -> bool {
    overlay.lines.iter().any(|line| !line.text.is_empty())
}

fn has_buttons(overlay: &Overlay) -> bool {
    overlay.place == Place::Free && !overlay.buttons.is_empty()
}

fn safe_font_size(line: &Line) -> f32 {
    if line.size.is_finite() && line.size > 0.0 {
        line.size as f32
    } else {
        16.0
    }
}

fn line_ruby_band(line: &Line) -> f32 {
    if line.ruby_spans().is_empty() {
        0.0
    } else {
        (safe_font_size(line) * 0.55).ceil()
    }
}

fn line_body_height(line: &Line) -> f32 {
    (safe_font_size(line) * 1.35).ceil().max(14.0)
}

fn visual_char_units(text: &str) -> f32 {
    text.chars()
        .map(|ch| {
            if ch.is_ascii() {
                0.62
            } else {
                1.08
            }
        })
        .sum()
}

fn estimate_size(overlay: &Overlay) -> (f32, f32) {
    let mut text_w = 0.0_f32;
    let mut lines_h = 0.0_f32;
    let mut count = 0usize;
    for line in overlay.lines.iter().filter(|l| !l.text.is_empty()) {
        if count > 0 {
            lines_h += LINE_GAP;
        }
        let est = visual_char_units(&line.text) * safe_font_size(line) + 28.0;
        text_w = text_w.max(est);
        lines_h += line_ruby_band(line) + line_body_height(line);
        count += 1;
    }
    let bar_w = if has_buttons(overlay) {
        let n = overlay.buttons.len() as f32;
        n * BUTTON_SIZE + (n - 1.0).max(0.0) * BUTTON_GAP + 16.0
    } else {
        0.0
    };
    let bar_h = if has_buttons(overlay) {
        BUTTON_SIZE + BAR_GAP
    } else {
        0.0
    };
    let width = (text_w.max(bar_w) + PLATE_PAD * 2.0).clamp(MIN_OVERLAY_WIDTH, MAX_OVERLAY_WIDTH);
    let height = (lines_h + bar_h + PLATE_PAD * 2.0).max(48.0);
    (width.ceil(), height.ceil())
}

fn primary_display_size(cx: &App) -> (f32, f32) {
    cx.primary_display()
        .map(|display| {
            let b = display.bounds();
            (
                f32::from(b.size.width).max(320.0),
                f32::from(b.size.height).max(240.0),
            )
        })
        .unwrap_or((1920.0, 1080.0))
}

#[cfg(feature = "linux")]
fn is_wayland_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

async fn handle_cmd(cmd: OverlayCmd, cx: &mut AsyncApp) {
    match cmd {
        OverlayCmd::Hide(id) => {
            bern_ffi::overlay::update_rect(&id, None);
            let existing = OVERLAYS.with(|map| map.borrow_mut().remove(&id));
            if let Some(entry) = existing {
                let _ = cx.update(|cx| {
                    let _ = entry.handle.update(cx, |_, window, _| {
                        window.remove_window();
                    });
                });
            }
        }
        OverlayCmd::Lit(id, overlay) => {
            let handle = OVERLAYS.with(|map| map.borrow().get(&id).map(|e| e.handle));
            if let Some(handle) = handle {
                let _ = cx.update(|cx| {
                    let _ = handle.update(cx, |view, _, cx| {
                        view.overlay = overlay;
                        cx.notify();
                    });
                });
            }
        }
        OverlayCmd::Color(id, overlay, style) => {
            let handle = OVERLAYS.with(|map| map.borrow().get(&id).map(|e| e.handle));
            if let Some(handle) = handle {
                let _ = cx.update(|cx| {
                    let _ = handle.update(cx, |view, _, cx| {
                        view.overlay = overlay;
                        view.style = style;
                        cx.notify();
                    });
                });
            }
        }
        OverlayCmd::Show(id, overlay, style) => {
            if !has_visible_lines(&overlay) {
                bern_ffi::overlay::update_rect(&id, None);
                let existing = OVERLAYS.with(|map| map.borrow_mut().remove(&id));
                if let Some(entry) = existing {
                    let _ = cx.update(|cx| {
                        let _ = entry.handle.update(cx, |_, window, _| {
                            window.remove_window();
                        });
                    });
                }
                return;
            }
            let existing = OVERLAYS.with(|map| map.borrow().get(&id).map(|e| e.handle));
            if let Some(handle) = existing {
                let _ = cx.update(|cx| {
                    let _ = handle.update(cx, |view, window, cx| {
                        view.apply_show(overlay, style, window, cx);
                    });
                });
                return;
            }
            open_overlay_window(id, overlay, style, cx).await;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_overlay_view(
    is_layer_shell: bool,
    id: String,
    overlay: Overlay,
    style: TextStyle,
    init_left: f32,
    init_bottom: f32,
    anchored_left: bool,
    window_size: (f32, f32),
    screen_size: (f32, f32),
    window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<OverlayView> {
    cx.new(|cx| {
        let view = OverlayView::new(
            id,
            overlay,
            style,
            is_layer_shell,
            init_left,
            init_bottom,
            anchored_left,
            window_size,
            screen_size,
        );
        view.report_screen_rect(window);
        if !is_layer_shell {
            cx.observe_window_bounds(window, |view, window, cx| {
                let (sw, sh) = primary_display_size(cx);
                view.screen_size = (sw, sh);
                if !view.overlay.locked && view.overlay.place == Place::Free {
                    let b = window.bounds();
                    let bw = f64::from(b.size.width);
                    let bh = f64::from(b.size.height);
                    let bx = f64::from(b.origin.x);
                    let by = f64::from(b.origin.y);
                    let bottom = (f64::from(sh) - by - bh).max(0.0);
                    bern_ffi::overlay::save_place(&view.id, bx + bw * 0.5, bottom);
                }
                view.report_screen_rect(window);
            })
            .detach();
        }
        view
    })
}

async fn open_overlay_window(id: String, overlay: Overlay, style: TextStyle, cx: &mut AsyncApp) {
    let (width, height) = estimate_size(&overlay);
    let (screen_w, screen_h) = cx.update(|cx| primary_display_size(cx));
    let saved = bern_ffi::overlay::saved_place(&id);
    let (init_left, init_bottom, anchored_left) = match saved {
        Some((cx_saved, bottom_saved)) => {
            let left = (cx_saved as f32 - width * 0.5).clamp(0.0, (screen_w - width).max(0.0));
            let bottom = (bottom_saved as f32).clamp(0.0, (screen_h - height).max(0.0));
            (left, bottom, true)
        }
        None => (
            ((screen_w - width) * 0.5).max(0.0),
            DEFAULT_BOTTOM_MARGIN,
            false,
        ),
    };

    let mut opened: Option<WindowHandle<OverlayView>> = None;

    #[cfg(feature = "linux")]
    if is_wayland_session() {
        use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
        let anchor = if anchored_left {
            Anchor::BOTTOM | Anchor::LEFT
        } else {
            Anchor::BOTTOM
        };
        let margin = if anchored_left {
            Some((px(0.0), px(0.0), px(init_bottom), px(init_left)))
        } else {
            Some((px(0.0), px(0.0), px(init_bottom), px(0.0)))
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.0), px(0.0)),
                size(px(width), px(height)),
            ))),
            titlebar: None,
            focus: false,
            show: true,
            kind: WindowKind::LayerShell(LayerShellOptions {
                namespace: "bern-overlay".to_string(),
                layer: Layer::Overlay,
                anchor,
                exclusive_zone: None,
                exclusive_edge: None,
                margin,
                keyboard_interactivity: KeyboardInteractivity::None,
            }),
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            app_id: Some("bern-overlay".to_string()),
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        };
        let id_clone = id.clone();
        let overlay_clone = overlay.clone();
        let style_clone = style.clone();
        let task = cx.update(|cx| {
            cx.open_window(options, move |window, cx| {
                build_overlay_view(
                    true,
                    id_clone,
                    overlay_clone,
                    style_clone,
                    init_left,
                    init_bottom,
                    anchored_left,
                    (width, height),
                    (screen_w, screen_h),
                    window,
                    cx,
                )
            })
        });
        if let Ok(handle) = task.await {
            opened = Some(handle);
        }
    }

    if opened.is_none() {
        let init_y = (screen_h - init_bottom - height).clamp(0.0, (screen_h - height).max(0.0));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(init_left), px(init_y)),
                size(px(width), px(height)),
            ))),
            titlebar: None,
            focus: false,
            show: true,
            kind: WindowKind::Floating,
            is_movable: true,
            is_resizable: false,
            is_minimizable: false,
            app_id: Some("bern-overlay".to_string()),
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        };
        let id_clone = id.clone();
        let task = cx.update(|cx| {
            cx.open_window(options, move |window, cx| {
                build_overlay_view(
                    false,
                    id_clone,
                    overlay,
                    style,
                    init_left,
                    init_bottom,
                    anchored_left,
                    (width, height),
                    (screen_w, screen_h),
                    window,
                    cx,
                )
            })
        });
        if let Ok(handle) = task.await {
            opened = Some(handle);
        }
    }

    if let Some(handle) = opened {
        let window_id = handle.window_id();
        OVERLAYS.with(|map| {
            map.borrow_mut().insert(id, OverlayEntry { handle, window_id });
        });
    }
}

struct OverlayView {
    id: String,
    overlay: Overlay,
    style: TextStyle,
    is_layer_shell: bool,
    hovered: bool,
    layer_left: f32,
    layer_bottom: f32,
    layer_anchored_left: bool,
    drag_anchor: Option<Point<Pixels>>,
    drag_applied_this_frame: bool,
    window_size: (f32, f32),
    screen_size: (f32, f32),
    last_input_region: Rc<RefCell<Option<Option<Vec<Bounds<Pixels>>>>>>,
    locked_button_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    button_hit_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    measured_max_width: Rc<Cell<f32>>,
}

impl OverlayView {
    #[allow(clippy::too_many_arguments)]
    fn new(
        id: String,
        overlay: Overlay,
        style: TextStyle,
        is_layer_shell: bool,
        layer_left: f32,
        layer_bottom: f32,
        layer_anchored_left: bool,
        window_size: (f32, f32),
        screen_size: (f32, f32),
    ) -> Self {
        Self {
            id,
            overlay,
            style,
            is_layer_shell,
            hovered: false,
            layer_left,
            layer_bottom,
            layer_anchored_left,
            drag_anchor: None,
            drag_applied_this_frame: false,
            window_size,
            screen_size,
            last_input_region: Rc::new(RefCell::new(None)),
            locked_button_bounds: Rc::new(RefCell::new(Vec::new())),
            button_hit_bounds: Rc::new(RefCell::new(Vec::new())),
            measured_max_width: Rc::new(Cell::new(0.0)),
        }
    }

    fn apply_show(
        &mut self,
        overlay: Overlay,
        style: TextStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.overlay = overlay;
        self.style = style;
        let (next_w, next_h) = estimate_size(&self.overlay);
        if (next_w - self.window_size.0).abs() > RESIZE_HYSTERESIS
            || (next_h - self.window_size.1).abs() > RESIZE_HYSTERESIS
        {
            self.window_size = (next_w, next_h);
            window.resize(size(px(next_w), px(next_h)));
        }
        if self.overlay.locked {
            self.drag_anchor = None;
        }
        self.report_screen_rect(window);
        cx.notify();
    }

    fn report_screen_rect(&self, window: &Window) {
        if self.overlay.locked || self.overlay.place != Place::Free || !has_visible_lines(&self.overlay) {
            bern_ffi::overlay::update_rect(&self.id, None);
            return;
        }
        if self.is_layer_shell {
            let (sw, sh) = self.screen_size;
            let (w, h) = self.window_size;
            let x = if self.layer_anchored_left {
                self.layer_left
            } else {
                ((sw - w) * 0.5).max(0.0)
            };
            let y = (sh - self.layer_bottom - h).max(0.0);
            bern_ffi::overlay::update_rect(
                &self.id,
                Some((f64::from(x), f64::from(y), f64::from(w), f64::from(h))),
            );
        } else {
            let b = window.bounds();
            bern_ffi::overlay::update_rect(
                &self.id,
                Some((
                    f64::from(b.origin.x),
                    f64::from(b.origin.y),
                    f64::from(b.size.width),
                    f64::from(b.size.height),
                )),
            );
        }
    }

    fn point_in_button(&self, pos: Point<Pixels>) -> bool {
        self.button_hit_bounds
            .borrow()
            .iter()
            .any(|b| b.contains(&pos))
    }

    fn apply_layer_position(&mut self, window: &Window) {
        #[cfg(feature = "linux")]
        {
            use gpui::layer_shell::Anchor;
            if !self.layer_anchored_left {
                self.layer_anchored_left = true;
                window.set_layer_anchor(Anchor::BOTTOM | Anchor::LEFT);
            }
            window.set_layer_margin((
                px(0.0),
                px(0.0),
                px(self.layer_bottom),
                px(self.layer_left),
            ));
        }
        #[cfg(not(feature = "linux"))]
        let _ = window;
    }

    fn finish_layer_drag(&mut self, window: &Window) {
        if self.drag_anchor.take().is_some() {
            let (w, _) = self.window_size;
            bern_ffi::overlay::save_place(
                &self.id,
                f64::from(self.layer_left + w * 0.5),
                f64::from(self.layer_bottom),
            );
            self.report_screen_rect(window);
        }
    }
}

/// Parse Ruby JSON (`[[start, end, "reading"]]`) into validated, sorted,
/// non-overlapping Unicode scalar spans.
pub(crate) fn parse_ruby_spans(text: &str, ruby: &str) -> Vec<(usize, usize, String)> {
    let line = Line {
        text: text.to_string(),
        ruby: ruby.to_string(),
        size: 16.0,
        bold: false,
        color: [255, 255, 255, 255],
        lit: None,
        route: None,
    };
    line.ruby_spans()
}

/// Evaluate the current lit character progress of a `Line` at `now_second`
/// (or using the live `Route::place()` when `override_second` is `None`).
pub(crate) fn resolve_lit_progress(line: &Line, override_second: Option<f64>) -> Option<f64> {
    if let Some(route) = &line.route {
        if route.points.is_empty() {
            return line.lit.filter(|v| *v >= 0.0);
        }
        let place = match override_second {
            Some(sec) => route.at(sec),
            None => route.place(),
        };
        Some(place.max(0.0))
    } else {
        line.lit.filter(|v| *v >= 0.0)
    }
}

fn rgba_from_u8(color: [u8; 4], opacity: f32) -> Rgba {
    Rgba {
        r: f32::from(color[0]) / 255.0,
        g: f32::from(color[1]) / 255.0,
        b: f32::from(color[2]) / 255.0,
        a: (f32::from(color[3]) / 255.0 * opacity).clamp(0.0, 1.0),
    }
}

fn effect_offsets(effect: TextEffect) -> &'static [(f32, f32)] {
    match effect {
        TextEffect::None => &[],
        TextEffect::Shadow => &[(0.0, 1.5)],
        TextEffect::Outline => &[
            (-1.0, -1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
            (1.0, 1.0),
            (0.0, -1.5),
            (0.0, 1.5),
            (-1.5, 0.0),
            (1.5, 0.0),
        ],
    }
}

fn effect_color(effect: TextEffect, base_alpha: f32) -> Hsla {
    let a = match effect {
        TextEffect::None => 0.0,
        TextEffect::Shadow => 0.85 * base_alpha,
        TextEffect::Outline => 0.9 * base_alpha,
    };
    Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: a.clamp(0.0, 1.0),
    }
    .into()
}

fn paint_line(
    bounds: Bounds<Pixels>,
    line: &Line,
    style: &TextStyle,
    lit_place: Option<f64>,
    measured_max_width: &Cell<f32>,
    window: &mut Window,
    cx: &mut App,
) {
    let mut font = window.text_style().font();
    if let Some(family) = style
        .font_family
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        font.family = SharedString::from(family.to_string());
    }
    font.weight = if line.bold {
        FontWeight::BOLD
    } else {
        FontWeight::NORMAL
    };

    let font_size = px(safe_font_size(line));
    let body_height = px(line_body_height(line));
    let ruby_band = line_ruby_band(line);
    let opacity = style.opacity.clamp(0.0, 1.0) as f32;
    let main_rgba = rgba_from_u8(line.color, opacity);
    let faded_rgba = rgba_from_u8(line.color, opacity * FADED as f32);

    let main_run = TextRun {
        len: line.text.len(),
        font: font.clone(),
        color: main_rgba.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window.text_system().shape_line(
        SharedString::from(line.text.clone()),
        font_size,
        std::slice::from_ref(&main_run),
        None,
    );

    let line_w = f32::from(shaped.width);
    if line_w > measured_max_width.get() {
        measured_max_width.set(line_w);
    }

    let origin_x = bounds.origin.x + ((bounds.size.width - shaped.width) * 0.5).max(px(0.0));
    let origin_y = bounds.origin.y + px(ruby_band);
    let origin = point(origin_x, origin_y);

    let spans = line.ruby_spans();
    let char_offsets: Vec<usize> = line
        .text
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(line.text.len()))
        .collect();

    let draw_pass = |text_rgba: Rgba, window: &mut Window, cx: &mut App| {
        let offsets = effect_offsets(style.effect);
        if !offsets.is_empty() {
            let shadow_run = TextRun {
                len: line.text.len(),
                font: font.clone(),
                color: effect_color(style.effect, text_rgba.a),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shadow_shaped = window.text_system().shape_line(
                SharedString::from(line.text.clone()),
                font_size,
                std::slice::from_ref(&shadow_run),
                None,
            );
            for &(dx, dy) in offsets {
                let _ = shadow_shaped.paint(
                    origin + point(px(dx), px(dy)),
                    body_height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        }

        let pass_run = TextRun {
            len: line.text.len(),
            font: font.clone(),
            color: text_rgba.into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let pass_shaped = window.text_system().shape_line(
            SharedString::from(line.text.clone()),
            font_size,
            std::slice::from_ref(&pass_run),
            None,
        );
        let _ = pass_shaped.paint(origin, body_height, TextAlign::Left, None, window, cx);

        if !spans.is_empty() {
            let base_ruby_size = safe_font_size(line) * 0.45;
            for (start, end, reading) in &spans {
                let x1 = shaped.x_for_index(char_offsets[*start]);
                let x2 = shaped.x_for_index(char_offsets[*end]);
                let available = (x2 - x1).abs().max(px(1.0));
                let ruby_run = TextRun {
                    len: reading.len(),
                    font: font.clone(),
                    color: text_rgba.into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let mut ruby_size = px(base_ruby_size);
                let mut ruby_shaped = window.text_system().shape_line(
                    SharedString::from(reading.clone()),
                    ruby_size,
                    std::slice::from_ref(&ruby_run),
                    None,
                );
                if ruby_shaped.width > available && f32::from(ruby_shaped.width) > 0.0 {
                    let shrink = f32::from(available) / f32::from(ruby_shaped.width);
                    ruby_size = px((base_ruby_size * shrink).max(6.0));
                    ruby_shaped = window.text_system().shape_line(
                        SharedString::from(reading.clone()),
                        ruby_size,
                        std::slice::from_ref(&ruby_run),
                        None,
                    );
                }
                let rx = origin_x + x1.min(x2) + (available - ruby_shaped.width) * 0.5;
                let ry = bounds.origin.y + px((ruby_band - f32::from(ruby_size)).max(0.0));
                let ruby_origin = point(rx, ry);

                if !offsets.is_empty() {
                    let shadow_ruby_run = TextRun {
                        len: reading.len(),
                        font: font.clone(),
                        color: effect_color(style.effect, text_rgba.a),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let shadow_ruby = window.text_system().shape_line(
                        SharedString::from(reading.clone()),
                        ruby_size,
                        std::slice::from_ref(&shadow_ruby_run),
                        None,
                    );
                    let _ = shadow_ruby.paint(
                        ruby_origin + point(px(0.0), px(1.0)),
                        ruby_size * 1.2,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                let _ = ruby_shaped.paint(
                    ruby_origin,
                    ruby_size * 1.2,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        }
    };

    if let Some(place) = lit_place {
        let char_count = char_offsets.len().saturating_sub(1);
        let split_x = if char_count == 0 || place <= 0.0 {
            origin_x
        } else if place >= char_count as f64 {
            origin_x + shaped.width
        } else {
            let idx = (place.floor() as usize).min(char_count - 1);
            let frac = place.fract().clamp(0.0, 1.0) as f32;
            let x0 = shaped.x_for_index(char_offsets[idx]);
            let x1 = shaped.x_for_index(char_offsets[idx + 1]);
            origin_x + x0 + (x1 - x0) * frac
        };

        let left_w = (split_x - bounds.origin.x).clamp(px(0.0), bounds.size.width);
        let right_w = (bounds.size.width - left_w).max(px(0.0));
        if left_w > px(0.0) {
            let lit_clip = Bounds::new(bounds.origin, size(left_w, bounds.size.height));
            window.with_content_mask(Some(ContentMask { bounds: lit_clip }), |window| {
                draw_pass(main_rgba, window, cx);
            });
        }
        if right_w > px(0.0) {
            let faded_clip = Bounds::new(
                point(bounds.origin.x + left_w, bounds.origin.y),
                size(right_w, bounds.size.height),
            );
            window.with_content_mask(Some(ContentMask { bounds: faded_clip }), |window| {
                draw_pass(faded_rgba, window, cx);
            });
        }
    } else {
        draw_pass(main_rgba, window, cx);
    }
}

fn paint_symbol(bounds: Bounds<Pixels>, symbol: &str, color: Hsla, window: &mut Window) {
    let ox = f32::from(bounds.origin.x);
    let oy = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    let cx = ox + w * 0.5;
    let cy = oy + h * 0.5;
    let pt = |dx: f32, dy: f32| point(px(cx + dx), px(cy + dy));

    match symbol {
        "play.fill" => {
            let mut p = PathBuilder::fill();
            p.move_to(pt(-4.0, -5.5));
            p.line_to(pt(5.5, 0.0));
            p.line_to(pt(-4.0, 5.5));
            p.close();
            if let Ok(path) = p.build() {
                window.paint_path(path, color);
            }
        }
        "pause.fill" => {
            for x0 in [-4.5_f32, 1.5_f32] {
                let mut p = PathBuilder::fill();
                p.move_to(pt(x0, -5.0));
                p.line_to(pt(x0 + 3.0, -5.0));
                p.line_to(pt(x0 + 3.0, 5.0));
                p.line_to(pt(x0, 5.0));
                p.close();
                if let Ok(path) = p.build() {
                    window.paint_path(path, color);
                }
            }
        }
        "backward.fill" | "backward.end.fill" => {
            let mut bar = PathBuilder::fill();
            bar.move_to(pt(-6.0, -5.0));
            bar.line_to(pt(-4.0, -5.0));
            bar.line_to(pt(-4.0, 5.0));
            bar.line_to(pt(-6.0, 5.0));
            bar.close();
            if let Ok(path) = bar.build() {
                window.paint_path(path, color);
            }
            let mut tri = PathBuilder::fill();
            tri.move_to(pt(-3.5, 0.0));
            tri.line_to(pt(5.5, -5.0));
            tri.line_to(pt(5.5, 5.0));
            tri.close();
            if let Ok(path) = tri.build() {
                window.paint_path(path, color);
            }
        }
        "forward.fill" | "forward.end.fill" => {
            let mut tri = PathBuilder::fill();
            tri.move_to(pt(-5.5, -5.0));
            tri.line_to(pt(3.5, 0.0));
            tri.line_to(pt(-5.5, 5.0));
            tri.close();
            if let Ok(path) = tri.build() {
                window.paint_path(path, color);
            }
            let mut bar = PathBuilder::fill();
            bar.move_to(pt(4.0, -5.0));
            bar.line_to(pt(6.0, -5.0));
            bar.line_to(pt(6.0, 5.0));
            bar.line_to(pt(4.0, 5.0));
            bar.close();
            if let Ok(path) = bar.build() {
                window.paint_path(path, color);
            }
        }
        "lock.fill" => {
            let mut shackle = PathBuilder::stroke(px(1.6));
            shackle.move_to(pt(-3.0, -1.0));
            shackle.line_to(pt(-3.0, -4.0));
            shackle.curve_to(pt(3.0, -4.0), pt(0.0, -7.2));
            shackle.line_to(pt(3.0, -1.0));
            if let Ok(path) = shackle.build() {
                window.paint_path(path, color);
            }
            let mut body = PathBuilder::fill();
            body.move_to(pt(-4.5, -1.0));
            body.line_to(pt(4.5, -1.0));
            body.line_to(pt(4.5, 5.5));
            body.line_to(pt(-4.5, 5.5));
            body.close();
            if let Ok(path) = body.build() {
                window.paint_path(path, color);
            }
        }
        "lock.open.fill" => {
            let mut shackle = PathBuilder::stroke(px(1.6));
            shackle.move_to(pt(-3.0, -1.0));
            shackle.line_to(pt(-3.0, -4.5));
            shackle.curve_to(pt(3.0, -4.5), pt(0.0, -7.5));
            if let Ok(path) = shackle.build() {
                window.paint_path(path, color);
            }
            let mut body = PathBuilder::fill();
            body.move_to(pt(-4.5, -1.0));
            body.line_to(pt(4.5, -1.0));
            body.line_to(pt(4.5, 5.5));
            body.line_to(pt(-4.5, 5.5));
            body.close();
            if let Ok(path) = body.build() {
                window.paint_path(path, color);
            }
        }
        "xmark" => {
            let mut p = PathBuilder::stroke(px(1.8));
            p.move_to(pt(-4.5, -4.5));
            p.line_to(pt(4.5, 4.5));
            p.move_to(pt(4.5, -4.5));
            p.line_to(pt(-4.5, 4.5));
            if let Ok(path) = p.build() {
                window.paint_path(path, color);
            }
        }
        "minus" => {
            let mut p = PathBuilder::stroke(px(1.8));
            p.move_to(pt(-4.5, 0.0));
            p.line_to(pt(4.5, 0.0));
            if let Ok(path) = p.build() {
                window.paint_path(path, color);
            }
        }
        "plus" => {
            let mut p = PathBuilder::stroke(px(1.8));
            p.move_to(pt(-4.5, 0.0));
            p.line_to(pt(4.5, 0.0));
            p.move_to(pt(0.0, -4.5));
            p.line_to(pt(0.0, 4.5));
            if let Ok(path) = p.build() {
                window.paint_path(path, color);
            }
        }
        _ => {
            let mut p = PathBuilder::stroke(px(1.6));
            p.move_to(pt(-4.5, -3.0));
            p.line_to(pt(4.5, -3.0));
            p.move_to(pt(-4.5, 0.0));
            p.line_to(pt(4.5, 0.0));
            p.move_to(pt(-4.5, 3.0));
            p.line_to(pt(4.5, 3.0));
            if let Ok(path) = p.build() {
                window.paint_path(path, color);
            }
        }
    }
}

impl Render for OverlayView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drag_applied_this_frame = false;
        self.locked_button_bounds.borrow_mut().clear();
        self.button_hit_bounds.borrow_mut().clear();
        self.measured_max_width.set(0.0);

        let any_moving = self
            .overlay
            .lines
            .iter()
            .any(|line| line.route.as_ref().is_some_and(Route::moving));
        if any_moving {
            window.request_animation_frame();
        }

        let locked = self.overlay.locked;
        let show_plate = self.hovered && !locked;
        let show_bar = has_buttons(&self.overlay);

        let mut bar = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(BUTTON_GAP))
            .h(px(BUTTON_SIZE));

        if show_bar {
            for (idx, described) in self.overlay.buttons.iter().enumerate() {
                let interactive = !locked || described.while_locked;
                let visible = self.hovered && interactive;
                let overlay_id = self.id.clone();
                let button_id = described.id.clone();
                let symbol = described.symbol.clone();
                let locked_bounds_sink = Rc::clone(&self.locked_button_bounds);
                let hit_bounds_sink = Rc::clone(&self.button_hit_bounds);
                let record_locked = locked && described.while_locked;

                let mut btn = div()
                    .id(ElementId::Name(format!("bern-overlay-btn-{idx}").into()))
                    .relative()
                    .w(px(BUTTON_SIZE))
                    .h(px(BUTTON_SIZE))
                    .rounded(px(BUTTON_SIZE * 0.5))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                if record_locked {
                                    locked_bounds_sink.borrow_mut().push(bounds);
                                }
                                if interactive {
                                    hit_bounds_sink.borrow_mut().push(bounds);
                                }
                            },
                            move |bounds, _, window, _| {
                                if visible {
                                    paint_symbol(
                                        bounds,
                                        &symbol,
                                        Rgba {
                                            r: 1.0,
                                            g: 1.0,
                                            b: 1.0,
                                            a: 1.0,
                                        }
                                        .into(),
                                        window,
                                    );
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    );

                if visible {
                    btn = btn
                        .bg(Rgba {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 0.35,
                        })
                        .hover(|s| {
                            s.bg(Rgba {
                                r: 0.0,
                                g: 0.0,
                                b: 0.0,
                                a: 0.6,
                            })
                        });
                }

                if interactive {
                    btn = btn
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            bern_ffi::overlay::press(&overlay_id, &button_id);
                        });
                }

                bar = bar.child(btn);
            }
        }

        let mut lines_col = div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .gap(px(LINE_GAP));

        for line in self.overlay.lines.iter().filter(|l| !l.text.is_empty()) {
            let line_owned = line.clone();
            let style_owned = self.style.clone();
            let lit_place = resolve_lit_progress(line, None);
            let total_h = line_ruby_band(line) + line_body_height(line);
            let measured_sink = Rc::clone(&self.measured_max_width);
            lines_col = lines_col.child(
                div().w_full().h(px(total_h)).child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            paint_line(
                                bounds,
                                &line_owned,
                                &style_owned,
                                lit_place,
                                &measured_sink,
                                window,
                                cx,
                            );
                        },
                    )
                    .size_full(),
                ),
            );
        }

        let locked_bounds_apply = Rc::clone(&self.locked_button_bounds);
        let last_input_apply = Rc::clone(&self.last_input_region);
        let input_region_sync = canvas(
            move |_, window, _| {
                let desired: Option<Vec<Bounds<Pixels>>> = if locked {
                    Some(locked_bounds_apply.borrow().clone())
                } else {
                    None
                };
                let mut last = last_input_apply.borrow_mut();
                if *last != Some(desired.clone()) {
                    match &desired {
                        None => window.set_input_region(None),
                        Some(rects) => window.set_input_region(Some(rects.as_slice())),
                    }
                    *last = Some(desired);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        let mut root = div()
            .id(ElementId::Name(format!("bern-overlay-{}", self.id).into()))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(BAR_GAP))
            .p(px(PLATE_PAD))
            .rounded(px(12.0))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if this.hovered != *hovered {
                    this.hovered = *hovered;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    if this.overlay.locked || this.point_in_button(event.position) {
                        return;
                    }
                    if this.is_layer_shell {
                        let (sw, sh) = primary_display_size(cx);
                        this.screen_size = (sw, sh);
                        if !this.layer_anchored_left {
                            this.layer_left = ((sw - this.window_size.0) * 0.5).max(0.0);
                        }
                        this.drag_anchor = Some(event.position);
                        this.drag_applied_this_frame = false;
                    } else {
                        window.start_window_move();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if !this.is_layer_shell || this.overlay.locked || this.drag_applied_this_frame {
                    return;
                }
                let Some(anchor) = this.drag_anchor else {
                    return;
                };
                if event.pressed_button != Some(MouseButton::Left) {
                    this.finish_layer_drag(window);
                    return;
                }
                let dx = f32::from(event.position.x - anchor.x);
                let dy = f32::from(event.position.y - anchor.y);
                if dx.abs() < 1.0 && dy.abs() < 1.0 {
                    return;
                }
                let (sw, sh) = this.screen_size;
                let (w, h) = this.window_size;
                this.layer_left = (this.layer_left + dx).clamp(0.0, (sw - w).max(0.0));
                this.layer_bottom = (this.layer_bottom - dy).clamp(0.0, (sh - h).max(0.0));
                this.drag_applied_this_frame = true;
                this.apply_layer_position(window);
                this.report_screen_rect(window);
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, window, _| {
                    if this.is_layer_shell {
                        this.finish_layer_drag(window);
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, window, _| {
                    if this.is_layer_shell {
                        this.finish_layer_drag(window);
                    }
                }),
            );

        if show_plate {
            root = root.bg(Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.3,
            });
        }

        if show_bar {
            root = root.child(bar);
        }
        root = root.child(lines_col).child(input_region_sync);
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruby_parsing_validates_and_orders_unicode_scalar_spans() {
        let spans = parse_ruby_spans(
            "東京の夜空",
            r#"[[3,5,"よぞら"],[0,2,"とうきょう"],[1,3,"overlap"],[5,6,"oob"],[2,2,"empty"]]"#,
        );
        assert_eq!(
            spans,
            vec![
                (0, 2, "とうきょう".to_string()),
                (3, 5, "よぞら".to_string()),
            ]
        );
    }

    #[test]
    fn ruby_parsing_ignores_invalid_json() {
        assert!(parse_ruby_spans("hello", "not-json").is_empty());
        assert!(parse_ruby_spans("hello", "").is_empty());
    }

    #[test]
    fn route_calculation_interpolates_and_clamps_endpoints() {
        let route = Route::new("1.0 0.0 3.0 4.0 5.0 10.0", 0.0, 0.0);
        let line = Line {
            text: "abcdefghij".to_string(),
            ruby: String::new(),
            size: 24.0,
            bold: false,
            color: [255, 255, 255, 255],
            lit: None,
            route: Some(route),
        };
        assert_eq!(resolve_lit_progress(&line, Some(0.0)), Some(0.0));
        assert_eq!(resolve_lit_progress(&line, Some(2.0)), Some(2.0));
        assert_eq!(resolve_lit_progress(&line, Some(4.0)), Some(7.0));
        assert_eq!(resolve_lit_progress(&line, Some(9.0)), Some(10.0));
    }

    #[test]
    fn lit_fallback_respects_negative_unlit_sentinel() {
        let mut line = Line {
            text: "abc".to_string(),
            ruby: String::new(),
            size: 20.0,
            bold: false,
            color: [255, 255, 255, 255],
            lit: Some(-1.0),
            route: None,
        };
        assert_eq!(resolve_lit_progress(&line, None), None);
        line.lit = Some(1.5);
        assert_eq!(resolve_lit_progress(&line, None), Some(1.5));
    }
}
