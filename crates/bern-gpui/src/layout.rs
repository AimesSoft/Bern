//! Containers: columns, rows, flows, layers, scrolling, adaptive layouts
//! and tabs.
//!
//! Some elements take the space they are given, as a scroll view, a
//! spacer, a divider or a text field do; a container holding one takes it
//! too. The generator works this out from the declaration and tells each
//! element through its context ([`Grow`]), so containers keep their
//! content's size unless something in them wants more.

use crate::ctx::Ctx;
use crate::theme::rgba;
use crate::units::px;
use crate::{Color, El};
use gpui::prelude::FluentBuilder;
use gpui::{
    BoxShadow, Div, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, hsla, point,
};

/// How an element takes the space its container gives: along the
/// container's axis (`flex`), and across its width or height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grow {
    pub flex: bool,
    pub width: bool,
    pub height: bool,
    /// With `flex`, it starts from its own length rather than from nothing:
    /// a stack that fills only through spacers inside it, beside a spacer
    /// of its container. Without, it does not shrink: a stack of controls
    /// in a row too narrow for them.
    pub keep: bool,
}

impl Grow {
    pub const NONE: Grow = Grow {
        flex: false,
        width: false,
        height: false,
        keep: false,
    };
    pub const ALL: Grow = Grow {
        flex: true,
        width: true,
        height: true,
        keep: false,
    };

    pub fn apply<E: Styled>(self, element: E) -> E {
        let element = match (self.flex, self.keep) {
            (true, true) => element.flex_auto().min_w(px(0.0)).min_h(px(0.0)),
            (true, false) => element.flex_1().min_w(px(0.0)).min_h(px(0.0)),
            (false, true) => element.flex_shrink_0(),
            (false, false) => element,
        };
        let element = if self.width {
            element.w_full()
        } else {
            element
        };
        if self.height {
            element.h_full()
        } else {
            element
        }
    }
}

/// A length: the content's, a number of points, or all the space given.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Len {
    #[default]
    Auto,
    Fixed(f32),
}

/// Padding: on every edge, or across and down, which win.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pad {
    pub all: f32,
    pub x: Option<f32>,
    pub y: Option<f32>,
}

/// Where children sit across a column or row, or where a layer sits in
/// a `Stack`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Baseline,
    TopLeading,
    Top,
    TopTrailing,
    Leading,
    Trailing,
    BottomLeading,
    Bottom,
    BottomTrailing,
}

/// A `style!` rule for a container's surface.
#[derive(Clone, Copy, Debug, Default)]
pub struct Style {
    pub background: Option<Color>,
    pub foreground: Option<Color>,
    /// Color and width of the border.
    pub border: Option<(Color, f32)>,
    pub hover_background: Option<Color>,
    pub corner: Option<f32>,
    /// Blur radius, offset down and opacity of the shadow.
    pub shadow: Option<(f32, f32, f32)>,
    /// Across and down scale factors while hovered.
    pub hover_scale: Option<(f32, f32)>,
    /// Blur radius, offset down and opacity of the hover shadow.
    pub hover_shadow: Option<(f32, f32, f32)>,
    /// The spring curve for hover scale/shadow transitions.
    pub hover_motion: Option<crate::Curve>,
    /// The spring curve back to rest (`settle`).
    pub settle: Option<crate::Curve>,
}

impl Style {
    /// No rule: the base generated rules fill in.
    pub const NONE: Style = Style {
        background: None,
        foreground: None,
        border: None,
        hover_background: None,
        corner: None,
        shadow: None,
        hover_scale: None,
        hover_shadow: None,
        hover_motion: None,
        settle: None,
    };
}

/// The color of `color` in the context's appearance.
pub fn color(c: &Ctx, color: Color) -> gpui::Rgba {
    match color {
        Color::Role(role) => c.color(role),
        Color::Fixed { light, dark } => {
            let (red, green, blue) = if c.theme().dark { dark } else { light };
            rgba(bern_theme::Srgb::new(red, green, blue), 0xff)
        }
    }
}

/// Default spring curve for `Stack` hover transitions when none is specified.
const STACK_HOVER_SMOOTH: crate::Curve = (0.45, 1.0);

thread_local! {
    /// Styled `Stack` keys currently under the pointer (for hover scale/shadow
    /// transitions), keyed by `{window_id}/{ctx_key}`.
    static HOVERED_STACKS: std::cell::RefCell<std::collections::HashSet<String>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
}

fn stack_track_key(c: &Ctx, key: &str) -> String {
    format!("{}/{}", c.win().id, c.key(key))
}

fn is_stack_hovered(key: &str) -> bool {
    HOVERED_STACKS.with(|hovered| hovered.borrow().contains(key))
}

fn set_stack_hovered(key: &str, hovered: bool) -> bool {
    HOVERED_STACKS.with(|all| {
        let mut all = all.borrow_mut();
        if hovered {
            all.insert(key.to_string())
        } else {
            all.remove(key)
        }
    })
}

fn clear_stack_hover(key: &str) {
    HOVERED_STACKS.with(|all| {
        all.borrow_mut().remove(key);
    });
}

fn effective_corners(c: &Ctx, style: &Style) -> Option<crate::ctx::Corners> {
    match style.corner {
        Some(corner) => Some(c.effective_corners(Some(corner))),
        None if style.background.is_some()
            || style.border.is_some()
            || style.hover_background.is_some() =>
        {
            Some(c.round())
        }
        None => None,
    }
}

/// GPUI draws a shadow of the box itself rather than arbitrary child glyphs:
/// allow a box shadow whenever the surface declares a background or an explicit
/// rounded card clip (`corner`), so rounded media cards without a fill still
/// cast a crisp drop shadow.
fn can_cast_box_shadow(style: &Style) -> bool {
    style.background.is_some() || style.corner.is_some()
}

fn box_shadow(shadow: (f32, f32, f32)) -> BoxShadow {
    let (radius, y, opacity) = shadow;
    BoxShadow {
        color: hsla(0.0, 0.0, 0.0, opacity.clamp(0.0, 1.0)),
        offset: point(px(0.0), px(y)),
        blur_radius: px(radius.max(0.0)),
        spread_radius: px(0.0),
        inset: false,
    }
}

fn interpolate_shadow(
    base: Option<(f32, f32, f32)>,
    hover: Option<(f32, f32, f32)>,
    progress: f32,
) -> Option<(f32, f32, f32)> {
    let t = progress.clamp(0.0, 1.0);
    match (base, hover) {
        (None, None) => None,
        (Some(base), None) => Some(base),
        (None, Some((r1, y1, a1))) => {
            if t <= 0.001 {
                None
            } else {
                Some((r1 * t, y1 * t, (a1 * t).clamp(0.0, 1.0)))
            }
        }
        (Some((r0, y0, a0)), Some((r1, y1, a1))) => {
            let r = r0 + (r1 - r0) * t;
            let y = y0 + (y1 - y0) * t;
            let a = (a0 + (a1 - a0) * t).clamp(0.0, 1.0);
            (a > 0.001).then_some((r.max(0.0), y, a))
        }
    }
}

fn stack_hover_curve(style: &Style, hovering: bool) -> crate::Curve {
    if hovering {
        style.hover_motion.unwrap_or(STACK_HOVER_SMOOTH)
    } else {
        style
            .settle
            .or(style.hover_motion)
            .unwrap_or(STACK_HOVER_SMOOTH)
    }
}

fn apply_surface(
    c: &Ctx,
    element: Div,
    style: Option<&Style>,
    hovered_override: Option<bool>,
    shadow_override: Option<Option<(f32, f32, f32)>>,
) -> Div {
    let Some(style) = style else {
        return element;
    };
    let mut element = element;
    let corners = effective_corners(c, style);
    let active_background = match hovered_override {
        Some(true) => style.hover_background.or(style.background),
        _ => style.background,
    };
    if let Some(background) = active_background {
        // Under a video the surface paints nothing, so the video shows.
        let window = c.win().id.clone();
        let backdrop_corner = corners
            .unwrap_or([0.0; 4])
            .into_iter()
            .fold(0.0_f32, f32::max);
        element = if crate::media::has_video(&window) {
            element.child(crate::media::backdrop(
                &window,
                color(c, background),
                backdrop_corner * crate::units::scale(),
            ))
        } else {
            element.bg(color(c, background))
        };
    }
    if let Some(foreground) = style.foreground {
        element = element.text_color(color(c, foreground));
    }
    if let Some((border_color, width)) = style.border {
        element = element
            .border(px(width))
            .border_color(color(c, border_color));
    }
    if hovered_override.is_none()
        && c.enabled()
        && let Some(hover_bg) = style.hover_background
    {
        let hover_bg = color(c, hover_bg);
        element = element.hover(move |s| s.bg(hover_bg));
    }
    if let Some(corners) = corners {
        element = crate::look::round_corners(element, corners);
        if style.corner.is_some() {
            element = element.overflow_hidden();
        }
    }
    let shadow = match shadow_override {
        Some(shadow) => shadow,
        None => style.shadow.filter(|_| can_cast_box_shadow(style)),
    };
    if let Some(shadow) = shadow {
        element = element.shadow(vec![box_shadow(shadow)]);
    }
    element
}

pub fn styled(c: &Ctx, element: Div, style: Option<&Style>) -> Div {
    apply_surface(c, element, style, None, None)
}

/// Spacing, size and alignment of a column, row or flow.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flex {
    pub gap: f32,
    pub pad: Pad,
    pub width: Len,
    pub max_width: Option<f32>,
    pub height: Len,
    pub align: Align,
}

fn valid_max_width(max_width: Option<f32>) -> Option<f32> {
    max_width.filter(|width| width.is_finite() && *width > 0.0)
}

fn apply_grow_and_max_width(c: &Ctx, props: Flex, inner: Div) -> El {
    let Some(max_w) = valid_max_width(props.max_width) else {
        return c.faded(c.grow().apply(inner)).into_any_element();
    };
    let grow = c.grow();
    let horizontal_flex = grow.width || (grow.flex && c.is_in_row());
    if horizontal_flex {
        return c
            .faded(grow.apply(inner))
            .max_w(px(max_w))
            .into_any_element();
    }
    // Without horizontal `w_full` or row `flex_1`, GPUI only stores a single
    // `max_w` per box. Keep `max_w(100%)` and vertical `grow` on an outer
    // flex wrapper so narrow parents still shrink and wrap text (including
    // columns holding vertical `Spacer`s), while the inner box caps width
    // at `max_w`.
    let inner = if grow.flex || grow.height {
        inner.max_w(px(max_w)).flex_1().min_h(px(0.0))
    } else {
        inner.max_w(px(max_w))
    };
    let outer = c.faded(
        grow.apply(
            div()
                .flex()
                .flex_col()
                .min_w(px(0.0))
                .max_w(gpui::relative(1.0)),
        ),
    );
    outer.child(inner).into_any_element()
}

fn sized(element: Div, width: Len, height: Len) -> Div {
    let element = match width {
        Len::Fixed(width) => element.w(px(width)).flex_none(),
        Len::Auto => element,
    };
    match height {
        Len::Fixed(height) => element.h(px(height)),
        Len::Auto => element,
    }
}

fn padded(element: Div, pad: Pad) -> Div {
    let x = pad.x.unwrap_or(pad.all);
    let y = pad.y.unwrap_or(pad.all);
    element.px(px(x)).py(px(y))
}

/// The group of containers whose `reveal: hover` content shows while the
/// pointer is over them.
pub const REVEAL: &str = "bern-reveal";

/// Content shown only while the pointer is over its container.
pub fn reveal(c: &Ctx, content: El) -> El {
    c.grow()
        .apply(
            div()
                .flex()
                .flex_col()
                .opacity(0.0)
                .group_hover(REVEAL, |style| style.opacity(1.0))
                .child(content),
        )
        .into_any_element()
}

/// Wrapper for an unsized `NativeView`: fills width in columns and both axes
/// when layered inside a `Stack`.
pub fn native_host(c: &Ctx, child: El) -> El {
    c.grow()
        .apply(div().flex().flex_col().min_w(px(0.0)).min_h(px(0.0)))
        .child(child)
        .into_any_element()
}

/// Hides the pointer cursor while hovering `child` when `hidden` is true.
pub fn cursor_hidden(_c: &Ctx, hidden: bool, child: El) -> El {
    if !hidden {
        return child;
    }
    CursorHiddenElement { child }.into_any_element()
}

struct CursorHiddenElement {
    child: El,
}

impl gpui::Element for CursorHiddenElement {
    type RequestLayoutState = ();
    type PrepaintState = gpui::Hitbox;

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Self::PrepaintState {
        self.child.prepaint(window, cx);
        window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        self.child.paint(window, cx);
        window.set_cursor_hidden(hitbox);
    }
}

/// Marks a region whose hover counts down to `window.idle` after `seconds`;
/// resting over other controls keeps the window awake until the pointer leaves.
pub fn idle_area(c: &Ctx, key: &'static str, seconds: f64, child: El) -> El {
    let win = std::rc::Rc::clone(c.win());
    win.has_idle_areas.set(true);
    let replay_win = std::rc::Rc::clone(&win);
    crate::cache::journal(move || replay_win.has_idle_areas.set(true));
    c.grow()
        .apply(
            div()
                .id(c.element_id(key))
                .flex()
                .flex_col()
                .min_w(px(0.0))
                .min_h(px(0.0)),
        )
        .on_hover(move |hovered, _, _| {
            if *hovered {
                win.hovered_idle_area.set(Some(seconds));
            } else if win.hovered_idle_area.get() == Some(seconds) {
                win.hovered_idle_area.set(None);
            }
        })
        .child(child)
        .into_any_element()
}

fn flex(c: &Ctx, props: Flex, children: Vec<El>) -> Div {
    // A column or row is never wider than its container and may be
    // narrower than its content's single lines, so the text in it wraps
    // instead of running past the container (GPUI measures text's
    // narrowest width as its single line).
    let element = div()
        .flex()
        .min_w(px(0.0))
        .max_w(gpui::relative(1.0))
        .gap(px(props.gap));
    let element = if c.reveals() {
        element.group(REVEAL)
    } else {
        element
    };
    let element = match props.align {
        Align::Center => element.items_center(),
        Align::End | Align::Trailing | Align::Bottom => element.items_end(),
        Align::Baseline => element.items_baseline(),
        _ => element.items_start(),
    };
    let element = padded(element, props.pad);
    sized(element, props.width, props.height).children(children)
}

/// `Column`: children top to bottom.
pub fn column(c: &Ctx, props: Flex, children: Vec<El>) -> El {
    apply_grow_and_max_width(c, props, flex(c, props, children).flex_col())
}

/// `Row`: children from the leading edge.
pub fn row(c: &Ctx, props: Flex, children: Vec<El>) -> El {
    apply_grow_and_max_width(c, props, flex(c, props, children).flex_row())
}

/// `Flow`: children from the leading edge, or from `align`, wrapping onto
/// new lines, each line centring its children in its height.
pub fn flow(c: &Ctx, props: Flex, children: Vec<El>) -> El {
    let line = props.align;
    let element = flex(
        c,
        Flex {
            align: Align::Center,
            ..props
        },
        children,
    )
    .flex_row()
    .flex_wrap();
    let element = c.faded(c.grow().apply(element));
    match line {
        Align::Center => element.justify_center(),
        Align::End => element.justify_end(),
        _ => element,
    }
    .into_any_element()
}

/// `Spacer`: takes the free space along its container.
pub fn spacer(_c: &Ctx) -> El {
    div().flex_1().into_any_element()
}

/// `Divider`: a hairline across its container, lowered through `bern-surface`.
pub fn divider(c: &Ctx) -> El {
    crate::kit::active().divider(c)
}

pub(crate) fn default_divider(c: &Ctx) -> El {
    if c.grow().height && !c.grow().width {
        return div()
            .flex_none()
            .w(px(1.0))
            .h_full()
            .self_stretch()
            .bg(c.color("separator"))
            .into_any_element();
    }

    let ir = bern_surface::controls::divider(bern_surface::controls::DividerSpec);
    crate::surface::GpuiRenderer::new(c).render(&ir)
}

/// `List`: a vertical list of static or keyed rows, lowered through `bern-surface`.
pub fn list(c: &Ctx, children: Vec<El>) -> El {
    crate::kit::active().list(c, children)
}

pub(crate) fn default_list(c: &Ctx, children: Vec<El>) -> El {
    let ir = bern_surface::controls::list(bern_surface::controls::ListSpec { gap: 2.0 });
    let element = crate::surface::as_box(&ir)
        .map(|b| crate::surface::apply_box(c, div(), b))
        .unwrap_or_else(div)
        .children(children);
    c.grow().apply(element).into_any_element()
}

/// `Inspector`: a trailing side panel shown beside `body` while `presented` is true.
pub fn inspector(
    c: &Ctx,
    presented: crate::Field,
    width: Option<f32>,
    body: El,
    panel: Vec<El>,
) -> El {
    crate::kit::active().inspector(c, presented, width, body, panel)
}

pub(crate) fn default_inspector(
    c: &Ctx,
    presented: crate::Field,
    width: Option<f32>,
    body: El,
    panel: Vec<El>,
) -> El {
    let open = c.read(presented) == crate::protocol::Value::Bool(true);
    let ir = bern_surface::controls::inspector(bern_surface::controls::InspectorSpec {
        presented: open,
        width,
    });
    let body_wrap = div()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .child(body)
        .into_any_element();
    let el = crate::surface::GpuiRenderer::new(c)
        .slot_one("body", body_wrap)
        .slot("panel", panel)
        .render(&ir);
    c.grow()
        .apply(div().size_full().child(el))
        .into_any_element()
}

/// `WindowButtons`: the horizontal room the window's own caption buttons take
/// at `trailing` (or leading when false) under a unified title bar.
pub fn window_buttons(c: &Ctx, trailing: bool) -> El {
    if c.win().inline_menu.get() {
        return div().flex_none().w(px(0.0)).h(px(0.0)).into_any_element();
    }
    let (leading_w, trailing_w) = c.win().caption.get();
    let width = if trailing { trailing_w } else { leading_w };
    if width <= 0.5 {
        return div().flex_none().w(px(0.0)).h(px(0.0)).into_any_element();
    }
    div().flex_none().w(px(width)).h(px(1.0)).into_any_element()
}

/// A layer of a stack that covers it whole with an opaque surface
/// (`cover`).
pub struct Cover(El);

impl gpui::Element for Cover {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> (gpui::LayoutId, ()) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        self.0.paint(window, cx);
    }
}

/// A layer that covers its stack whole with an opaque surface: while the
/// window shows a video, the layers under it are not drawn. The video
/// stands under the window's own drawing, so anything drawn under the
/// cover would show where the picture is.
pub fn cover(element: El) -> El {
    Cover(element).into_any_element()
}

/// Size, alignment and surface of a `Stack`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Layers {
    /// Fill the window to its edges, under a transparent title bar.
    pub under_bars: bool,
    pub align: Align,
    pub width: Len,
    pub height: Len,
    pub style: Option<&'static Style>,
    /// Stable key for a styled Stack that reacts to hover: GPUI only tracks
    /// hover state and schedules repaints for elements with an element id.
    pub key: &'static str,
}

fn stack_layers(c: &Ctx, align: Align, mut children: Vec<El>) -> Vec<Div> {
    // Under the last layer that covers the stack, nothing shows while a
    // video plays (`cover`).
    let covered = if crate::media::has_video(&c.win().id) {
        children
            .iter_mut()
            .rposition(|layer| layer.downcast_mut::<Cover>().is_some())
            .unwrap_or(0)
    } else {
        0
    };
    children
        .into_iter()
        .enumerate()
        .map(|(index, layer)| {
            let layer = if index < covered {
                crate::motion::unseen(layer)
            } else {
                layer
            };
            let place = div()
                .row_start(1)
                .col_start(1)
                .flex()
                .flex_col()
                .min_w(px(0.0))
                .min_h(px(0.0));
            let place = match align {
                Align::TopLeading | Align::Start => place.justify_start().items_start(),
                Align::Top => place.justify_start().items_center(),
                Align::TopTrailing => place.justify_start().items_end(),
                Align::Leading => place.justify_center().items_start(),
                Align::Center | Align::Baseline => place.justify_center().items_center(),
                Align::Trailing => place.justify_center().items_end(),
                Align::BottomLeading => place.justify_end().items_start(),
                Align::Bottom => place.justify_end().items_center(),
                Align::BottomTrailing | Align::End => place.justify_end().items_end(),
            };
            place.child(layer)
        })
        .collect()
}

fn stack_surface_div(
    c: &Ctx,
    props: Layers,
    children: Vec<El>,
    hovered_override: Option<bool>,
    active_shadow: Option<(f32, f32, f32)>,
    has_any_shadow: bool,
) -> Div {
    let layers = stack_layers(c, props.align, children);
    // Keep drop shadows on an outer wrapper outside `overflow_hidden` whenever
    // rounded corner clipping is active so the shadow is never clipped.
    let split_shadow_wrapper =
        has_any_shadow && props.style.is_some_and(|style| style.corner.is_some());
    if !split_shadow_wrapper {
        return apply_surface(
            c,
            div().grid().grid_cols(1).grid_rows(1),
            props.style,
            hovered_override,
            Some(active_shadow),
        )
        .children(layers);
    }
    let inner = apply_surface(
        c,
        div()
            .row_start(1)
            .col_start(1)
            .grid()
            .grid_cols(1)
            .grid_rows(1)
            .min_w(px(0.0))
            .min_h(px(0.0)),
        props.style,
        hovered_override,
        Some(None),
    )
    .children(layers);
    let mut outer = div().grid().grid_cols(1).grid_rows(1);
    if let Some(style) = props.style
        && let Some(corners) = effective_corners(c, style)
    {
        outer = crate::look::round_corners(outer, corners);
    }
    if let Some(shadow) = active_shadow {
        outer = outer.shadow(vec![box_shadow(shadow)]);
    }
    outer.child(inner)
}

fn apply_stack_layout(c: &Ctx, props: Layers, element: Div) -> Div {
    let element = if c.reveals() {
        element.group(REVEAL)
    } else {
        element
    };
    let element = c.faded(c.grow().apply(element));
    // Under the title bar: after growing, which would let it shrink back
    // to the space below the bar. Nested `Stack(under_bars:)` inherits the
    // outer lift and must not subtract `title_bar` a second time.
    let element = if props.under_bars
        && !c.is_under_bars()
        && !c.win().inline_menu.get()
        && c.win().title_bar.get() > 0.0
    {
        let top = c.win().title_bar.get();
        element
            .mt(px(-top))
            .pt(px(0.0))
            .min_h(px(c.win().height.get() + top))
    } else {
        element
    };
    sized(element, props.width, props.height)
}

/// `Stack`: layers on top of each other in one cell of a grid, later ones
/// above earlier ones, the stack as large as the largest; each layer sits
/// where `align` says. A canvas without a size fills the stack without
/// widening it.
pub fn stack(c: &Ctx, props: Layers, children: Vec<El>) -> El {
    let style = props.style;
    let casts_shadow = style.is_some_and(can_cast_box_shadow);
    let has_hover_shadow = casts_shadow && style.is_some_and(|style| style.hover_shadow.is_some());
    let has_any_shadow = casts_shadow
        && style.is_some_and(|style| style.shadow.is_some() || style.hover_shadow.is_some());

    if has_hover_shadow && !props.key.is_empty() {
        let style = style.expect("has_hover_shadow requires a style");
        let track_key = stack_track_key(c, props.key);
        if !c.enabled() {
            clear_stack_hover(&track_key);
            let element = stack_surface_div(
                c,
                props,
                children,
                Some(false),
                style.shadow,
                has_any_shadow,
            );
            return apply_stack_layout(c, props, element).into_any_element();
        }
        let hovering = is_stack_hovered(&track_key);
        let curve = stack_hover_curve(style, hovering);
        let progress = crate::motion::spring_to(
            c,
            &format!("{track_key}^shadow"),
            curve,
            if hovering { 1.0 } else { 0.0 },
            1.0,
        );
        let active_shadow = interpolate_shadow(style.shadow, style.hover_shadow, progress);
        let element = stack_surface_div(
            c,
            props,
            children,
            Some(hovering),
            active_shadow,
            has_any_shadow,
        );
        let element = apply_stack_layout(c, props, element);
        let hover_key = track_key;
        return element
            .id(c.element_id(props.key))
            .on_hover(move |hovered, window, _| {
                if set_stack_hovered(&hover_key, *hovered) {
                    window.refresh();
                }
            })
            .into_any_element();
    }

    let active_shadow = style
        .filter(|_| casts_shadow)
        .and_then(|style| style.shadow);
    let element = stack_surface_div(c, props, children, None, active_shadow, has_any_shadow);
    let element = apply_stack_layout(c, props, element);
    // GPUI only listens for hover changes and schedules repaints on elements
    // with an id, so a Stack whose style reacts to the pointer gets one.
    if c.enabled()
        && !props.key.is_empty()
        && props
            .style
            .is_some_and(|style| style.hover_background.is_some())
    {
        element.id(c.element_id(props.key)).into_any_element()
    } else {
        element.into_any_element()
    }
}

/// `Stack` whose hover style scales its layers about their center: keeps the
/// rest footprint stable via an invisible placeholder while scaling the active
/// face under [`crate::units::scaled`] and synchronizing optional hover shadow
/// and background transitions.
pub fn stack_with(c: &Ctx, props: Layers, children: impl Fn(&Ctx) -> Vec<El>) -> El {
    let Some(style) = props.style else {
        return stack(c, props, children(c));
    };
    let Some((hx, hy)) = style.hover_scale else {
        return stack(c, props, children(c));
    };
    if props.key.is_empty() || c.listing() {
        return stack(c, props, children(c));
    }
    let track_key = stack_track_key(c, props.key);
    let casts_shadow = can_cast_box_shadow(style);
    let has_any_shadow = casts_shadow && (style.shadow.is_some() || style.hover_shadow.is_some());
    if !c.enabled() {
        clear_stack_hover(&track_key);
        let active_shadow = casts_shadow.then_some(style.shadow).flatten();
        let element = stack_surface_div(
            c,
            props,
            children(c),
            Some(false),
            active_shadow,
            has_any_shadow,
        );
        return apply_stack_layout(c, props, element).into_any_element();
    }
    let hovering = is_stack_hovered(&track_key);
    let curve = stack_hover_curve(style, hovering);
    let progress = crate::motion::spring_to(
        c,
        &format!("{track_key}^scale"),
        curve,
        if hovering { 1.0 } else { 0.0 },
        1.0,
    );
    let sx = (1.0 + (hx - 1.0) * progress).max(0.01);
    let sy = (1.0 + (hy - 1.0) * progress).max(0.01);
    let active_shadow = if casts_shadow {
        interpolate_shadow(style.shadow, style.hover_shadow, progress)
    } else {
        None
    };
    let is_scaled = (sx - 1.0).abs() >= 0.0005 || (sy - 1.0).abs() >= 0.0005;
    let hover_key = track_key;
    if !is_scaled {
        let element = stack_surface_div(
            c,
            props,
            children(c),
            Some(hovering),
            active_shadow,
            has_any_shadow,
        );
        let element = apply_stack_layout(c, props, element);
        return element
            .id(c.element_id(props.key))
            .on_hover(move |hovered, window, _| {
                if set_stack_hovered(&hover_key, *hovered) {
                    window.refresh();
                }
            })
            .into_any_element();
    }
    // Keep the rest footprint stable while scaling so sibling layout does not
    // jitter and the pointer never enters a hover-flicker loop.
    let placeholder_ctx = c.with_key("__rest".into()).with_enabled(false);
    let mut placeholder = stack_surface_div(
        &placeholder_ctx,
        props,
        children(&placeholder_ctx),
        Some(false),
        None,
        false,
    )
    .invisible();
    if c.grow().height || matches!(props.height, Len::Fixed(_)) {
        placeholder = placeholder.flex_1().h_full();
    }
    if c.grow().width || matches!(props.width, Len::Fixed(_)) {
        placeholder = placeholder.w_full();
    }
    let uniform_scale = sx.min(sy);
    let face = crate::units::scaled(uniform_scale, || {
        stack_surface_div(
            c,
            props,
            children(c),
            Some(hovering),
            active_shadow,
            has_any_shadow,
        )
        .size_full()
    });
    let (dx, dy) = ((1.0 - sx) / 2.0, (1.0 - sy) / 2.0);
    let overlay = div()
        .absolute()
        .left(gpui::relative(dx))
        .right(gpui::relative(dx))
        .top(gpui::relative(dy))
        .bottom(gpui::relative(dy))
        .flex()
        .flex_col()
        .child(face);
    let wrapper = apply_stack_layout(c, props, div().relative().flex().flex_col())
        .child(placeholder)
        .child(overlay);
    wrapper
        .id(c.element_id(props.key))
        .on_hover(move |hovered, window, _| {
            if set_stack_hovered(&hover_key, *hovered) {
                window.refresh();
            }
        })
        .into_any_element()
}

/// `ScrollView`: its content, scrolling down, or across with
/// `horizontal`, when it does not fit.
pub fn scroll(c: &Ctx, id: &'static str, horizontal: bool, children: Vec<El>) -> El {
    crate::scroll::scroll_view(
        c,
        id,
        crate::scroll::ScrollProps {
            horizontal,
            ..Default::default()
        },
        children,
    )
}

/// The layout sizes of `Adaptive`, smallest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Compact,
    Medium,
    Expanded,
    Large,
}

impl Size {
    fn current(c: &Ctx) -> Size {
        let is = |name: &str| crate::value::truthy(&c.window(name));
        if is("compact") {
            Size::Compact
        } else if is("medium") {
            Size::Medium
        } else if is("expanded") {
            Size::Expanded
        } else {
            Size::Large
        }
    }
}

/// Content built only if it is chosen.
pub type Later<'a> = Box<dyn FnOnce() -> Vec<El> + 'a>;

/// `Adaptive`: the layout declared for the window's size, or the largest
/// declared one below it, or the smallest declared.
pub fn adaptive(c: &Ctx, layouts: Vec<(Size, Later<'_>)>) -> El {
    let current = Size::current(c);
    let chosen = layouts
        .iter()
        .map(|(size, _)| *size)
        .filter(|size| *size <= current)
        .max()
        .or_else(|| layouts.iter().map(|(size, _)| *size).min());
    let children = layouts
        .into_iter()
        .find(|(size, _)| Some(*size) == chosen)
        .map(|(_, build)| build())
        .unwrap_or_default();
    let element = div().flex().flex_col().children(children);
    c.grow().apply(element).into_any_element()
}

/// The tab of `Tabs` to show: the chosen one while it is among `tabs`;
/// once it is gone, `fallback` or else the first tab, written back as the
/// selection.
pub fn tab_selection(
    c: &Ctx,
    tabs: &[(crate::protocol::Value, String, Option<&'static str>, bool)],
    chosen: crate::protocol::Value,
    fallback: Option<crate::protocol::Value>,
    model: &crate::Model,
) -> crate::protocol::Value {
    let present = |value: &crate::protocol::Value| tabs.iter().any(|(tab, ..)| tab == value);
    if tabs.is_empty() || present(&chosen) {
        return chosen;
    }
    let Some(replacement) = fallback
        .filter(|value| present(value))
        .or_else(|| tabs.first().map(|(value, ..)| value.clone()))
    else {
        return chosen;
    };
    model.set(c, replacement.clone());
    replacement
}

/// `Tabs`: the selected tab's content over a bar of the tabs, each an icon
/// over its label. `select` runs with the tab's value when one is chosen.
pub fn tabs(
    c: &Ctx,
    id: &'static str,
    tabs: Vec<(crate::protocol::Value, String, Option<&'static str>, bool)>,
    selected: crate::protocol::Value,
    model: crate::Model,
    content: Vec<El>,
    accessory: Option<Vec<El>>,
) -> El {
    crate::kit::active().tabs(c, id, tabs, selected, model, content, accessory)
}

pub(crate) fn default_tabs(
    c: &Ctx,
    id: &'static str,
    tabs: Vec<(crate::protocol::Value, String, Option<&'static str>, bool)>,
    selected: crate::protocol::Value,
    model: crate::Model,
    content: Vec<El>,
    accessory: Option<Vec<El>>,
) -> El {
    let tab_items: Vec<El> = tabs
        .into_iter()
        .enumerate()
        .map(|(index, (value, label, icon, icon_only))| {
            let chosen = value == selected;
            let target = format!("{id}.{index}");
            let ctx = c.clone();
            let model = model.clone();
            let pick = value.clone();
            let choose: std::rc::Rc<dyn Fn()> =
                std::rc::Rc::new(move || model.set(&ctx, pick.clone()));
            c.list(crate::session::Control {
                target: c.target(&target),
                window: c.win().id.clone(),
                role: "tab",
                label: label.clone(),
                value: Some(chosen.to_string()),
                enabled: c.enabled(),
                actions: crate::session::Actions {
                    activate: Some(std::rc::Rc::new({
                        let choose = choose.clone();
                        move |_: &mut gpui::App| choose()
                    })),
                    ..Default::default()
                },
            });
            let ir = bern_surface::controls::tab_item(bern_surface::controls::TabItemSpec {
                label: label.clone(),
                icon,
                icon_only,
                selected: chosen,
            });
            let color = if chosen {
                c.slot("tab", "selected", "foreground")
            } else {
                c.slot("tab", "rest", "foreground")
            };
            crate::surface::as_box(&ir)
                .map(|b| crate::surface::apply_box(c, div(), b))
                .unwrap_or_else(div)
                .id(c.element_id(&target))
                .children(icon.map(|icon| crate::icons::icon(icon, 22.0, color)))
                // With `display: icon` the label is only the accessible name.
                .when(!(icon_only && icon.is_some()), |tab| {
                    tab.child(label.clone())
                })
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    choose()
                })
                .into_any_element()
        })
        .collect();
    let has_accessory = accessory.is_some();
    let ir = bern_surface::controls::tabs(bern_surface::controls::TabsSpec { has_accessory });
    let mut renderer = crate::surface::GpuiRenderer::new(c)
        .slot("content", content)
        .slot("tabs", tab_items);
    if let Some(acc) = accessory {
        renderer = renderer.slot("accessory", acc);
    }
    let rendered = renderer.render(&ir);
    Grow::ALL.apply(div().child(rendered)).into_any_element()
}

const LAYOUT_CACHE_LIMIT: usize = 256;
/// Preload overscan before and after the visible viewport (as a fraction of
/// viewport extent): `[-0.15, +1.10]` screens.
const LAZY_OVERSCAN_BEFORE: f32 = 0.15;
const LAZY_OVERSCAN_AFTER: f32 = 0.10;
/// Hysteresis margin before triggering a lazy viewport rebuild while scrolling.
const LAZY_REBUILD_MARGIN: f32 = 0.05;

/// Compute the `[from, to]` overscanned coordinate window for a lazy container.
pub(crate) fn lazy_visible_window(start: f32, end: f32) -> (f32, f32) {
    let page = (end - start).max(0.0);
    (
        (start - page * LAZY_OVERSCAN_BEFORE).max(0.0),
        (end + page * LAZY_OVERSCAN_AFTER).max(0.0),
    )
}

/// Allocation-free 64-bit FNV-1a hash of a list item's key value, matching
/// [`crate::value::key_text`] semantics for `Int` and `Text` keys.
pub(crate) fn value_key_hash(value: &crate::protocol::Value) -> u64 {
    fn fnv_bytes(bytes: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }
    match value {
        crate::protocol::Value::Text(s) => fnv_bytes(s.as_bytes()),
        crate::protocol::Value::Int(n) => {
            let mut buf = [0u8; 24];
            let mut pos = buf.len();
            let negative = *n < 0;
            let mut mag = n.unsigned_abs();
            if mag == 0 {
                pos -= 1;
                buf[pos] = b'0';
            } else {
                while mag > 0 {
                    pos -= 1;
                    buf[pos] = b'0' + (mag % 10) as u8;
                    mag /= 10;
                }
                if negative {
                    pos -= 1;
                    buf[pos] = b'-';
                }
            }
            fnv_bytes(&buf[pos..])
        }
        other => {
            let text = crate::value::key_text(other);
            fnv_bytes(text.as_bytes())
        }
    }
}

fn bound_map<V>(map: &mut std::collections::HashMap<String, V>, key: &str, limit: usize) {
    if map.len() >= limit && !map.contains_key(key) {
        map.clear();
    }
}

thread_local! {
    /// The width each grid was last given, by target.
    static GRID_WIDTHS: std::cell::RefCell<std::collections::HashMap<String, f32>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Purge per-window layout/virtualization caches when a window closes.
pub(crate) fn forget_window(window_id: &str) {
    let prefix = format!("{window_id}/");
    LAZY.with(|all| all.borrow_mut().retain(|k, _| !k.starts_with(&prefix)));
    LAZY_ROWS.with(|all| all.borrow_mut().retain(|k, _| !k.starts_with(&prefix)));
    GRID_WIDTHS.with(|all| all.borrow_mut().retain(|k, _| !k.starts_with(&prefix)));
    PREVIEW_HEIGHTS.with(|all| all.borrow_mut().retain(|k, _| !k.starts_with(&prefix)));
    HOVERED_STACKS.with(|all| all.borrow_mut().retain(|k| !k.starts_with(&prefix)));
}

/// How a `Grid` lays out its children.
#[derive(Clone, Copy, Debug, Default)]
pub struct GridProps {
    pub min_width: f32,
    pub gap: f32,
    pub row_gap: Option<f32>,
    pub pad: Pad,
    /// Rows the column width divided by this, plus `cell_extra`, tall.
    pub cell_ratio: Option<f32>,
    pub cell_extra: f32,
    /// A list from a column: its rows stand across as the column's
    /// children would, and without rows it takes no place.
    pub align: Option<Align>,
}

/// Record a measured layout extent with 0.5pt hysteresis so sub-pixel rounding
/// differences or transient zero-sized frames never trigger redraw storms.
fn record_extent(
    map: &mut std::collections::HashMap<String, f32>,
    key: String,
    value: f32,
) -> bool {
    if !value.is_finite() || value <= 0.0 {
        return false;
    }
    if let Some(&prev) = map.get(&key)
        && (prev - value).abs() <= 0.5
    {
        return false;
    }
    bound_map(map, &key, LAYOUT_CACHE_LIMIT);
    map.insert(key, value);
    true
}

/// `Grid`: equal columns, as many as fit at least `min_width` wide, filled
/// row by row; with `cell_ratio`, rows of a height that follows the column
/// width, their content at the top. A masonry grid lays out as rows here.
pub fn grid(c: &Ctx, id: &str, props: GridProps, children: Vec<El>) -> El {
    let win_id = c.win().id.to_string();
    let target = format!("{win_id}/{}", c.key(id));
    let given = GRID_WIDTHS
        .with(|widths| widths.borrow().get(&target).copied())
        .unwrap_or(c.win().width.get());
    let scale = crate::units::scale();
    let inner = given / scale - props.pad.x.unwrap_or(props.pad.all) * 2.0;
    let columns = (((inner + props.gap) / (props.min_width + props.gap)).floor() as usize).max(1);
    let column_width = (inner - props.gap * (columns as f32 - 1.0)) / columns as f32;
    let row_height = props
        .cell_ratio
        .filter(|ratio| *ratio > 0.0)
        .map(|ratio| column_width / ratio + props.cell_extra);
    let measured = target.clone();
    let element = div()
        .relative()
        .grid()
        .grid_cols(columns as u16)
        .gap_x(px(props.gap))
        .gap_y(px(props.row_gap.unwrap_or(props.gap)))
        .child(
            gpui::canvas(
                move |bounds, _, _| {
                    let width = f32::from(bounds.size.width);
                    let changed = GRID_WIDTHS.with(|widths| {
                        record_extent(&mut widths.borrow_mut(), measured.clone(), width)
                    });
                    if changed {
                        crate::host::redraw_window(win_id.clone());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .children(children.into_iter().map(|child| {
            let cell = div().flex().flex_col().min_w(px(0.0));
            match row_height {
                Some(height) => cell.h(px(height)).child(child),
                None => cell.child(child),
            }
        }));
    let element = padded(element, props.pad);
    c.faded(c.grow().apply(element.w_full())).into_any_element()
}

thread_local! {
    /// Grids that build only the rows near the view, by target: what of
    /// each was in sight in the last frame, its built items' heights, and
    /// where its rows lay.
    static LAZY: std::cell::RefCell<std::collections::HashMap<String, Lazy>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    /// Horizontal rows that build only the items near the view, by target.
    static LAZY_ROWS: std::cell::RefCell<std::collections::HashMap<String, LazyRow>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// What a lazy grid knew in the last frame, in its own units.
#[derive(Default)]
struct Lazy {
    /// The part of the grid in sight: its top and bottom.
    sight: Option<(f32, f32)>,
    /// Heights of built items by 64-bit key hash, at the column width `laid`;
    /// the guess for the rest.
    heights: std::collections::HashMap<u64, f32>,
    guess: f32,
    laid: f32,
    /// For a scroll view's `position`: the view, the items' key hashes, where
    /// each row starts, and where the grid lay in the window.
    scroll: Option<std::rc::Rc<str>>,
    key_hashes: Vec<u64>,
    starts: Vec<f32>,
    fixed_row: Option<f32>,
    row_gap: f32,
    columns: usize,
    cell: f32,
    gap: f32,
    pad: (f32, f32),
    bounds: Option<gpui::Bounds<gpui::Pixels>>,
}

/// What a lazy horizontal row knew in the last frame, in its own units.
#[derive(Default)]
struct LazyRow {
    /// The part of the row in sight: its left and right.
    sight: Option<(f32, f32)>,
    /// Widths of built items by 64-bit key hash; the guess for the rest.
    widths: std::collections::HashMap<u64, f32>,
    guess: f32,
    /// For a scroll view's `position`: the view, the items' key hashes, where
    /// each item starts, and where the row lay in the window.
    scroll: Option<std::rc::Rc<str>>,
    key_hashes: Vec<u64>,
    starts: Vec<f32>,
    gap: f32,
    pad: (f32, f32),
    bounds: Option<gpui::Bounds<gpui::Pixels>>,
}

fn record_extent_hash(map: &mut std::collections::HashMap<u64, f32>, key: u64, value: f32) -> bool {
    if !value.is_finite() || value < 0.0 {
        return false;
    }
    if let Some(&prev) = map.get(&key)
        && (prev - value).abs() <= 0.5
    {
        return false;
    }
    map.insert(key, value);
    true
}

/// Where the item `key` of a lazy grid or lazy row in the scroll view `scroll`
/// would be in the window, built or not: for a scroll view's `position` to
/// bring it near the view, where it is then built.
pub(crate) fn lazy_reach(
    scroll: &str,
    key: &crate::protocol::Value,
) -> Option<gpui::Bounds<gpui::Pixels>> {
    let wanted = value_key_hash(key);
    let scale = crate::units::scale();
    LAZY.with(|all| {
        all.borrow().values().find_map(|grid| {
            if grid.scroll.as_deref() != Some(scroll) {
                return None;
            }
            let bounds = grid.bounds?;
            let at = grid.key_hashes.iter().position(|&one| one == wanted)?;
            let row = at / grid.columns.max(1);
            let (top, bottom) = match grid.fixed_row {
                Some(h) => {
                    let top = row as f32 * (h + grid.row_gap);
                    (top, top + h)
                }
                None => {
                    let top = *grid.starts.get(row)?;
                    let bottom = grid
                        .starts
                        .get(row + 1)
                        .map_or(top, |next| next - grid.row_gap);
                    (top, bottom)
                }
            };
            let x = grid.pad.0 + (at % grid.columns.max(1)) as f32 * (grid.cell + grid.gap);
            Some(gpui::Bounds::new(
                bounds.origin
                    + gpui::point(gpui::px(x * scale), gpui::px((grid.pad.1 + top) * scale)),
                gpui::size(
                    gpui::px(grid.cell * scale),
                    gpui::px((bottom - top).max(0.0) * scale),
                ),
            ))
        })
    })
    .or_else(|| {
        LAZY_ROWS.with(|all| {
            all.borrow().values().find_map(|row| {
                if row.scroll.as_deref() != Some(scroll) {
                    return None;
                }
                let bounds = row.bounds?;
                let at = row.key_hashes.iter().position(|&one| one == wanted)?;
                let left = *row.starts.get(at)?;
                let right = row.starts.get(at + 1).map_or(left, |next| next - row.gap);
                Some(gpui::Bounds::new(
                    bounds.origin
                        + gpui::point(
                            gpui::px((row.pad.0 + left) * scale),
                            gpui::px(row.pad.1 * scale),
                        ),
                    gpui::size(
                        gpui::px((right - left).max(0.0) * scale),
                        (bounds.size.height - gpui::px(row.pad.1 * 2.0 * scale)).max(gpui::px(0.0)),
                    ),
                ))
            })
        })
    })
}

/// A `Row` whose items are one `ForEach` inside a horizontal scroll view:
/// builds only the items near what is in sight (`[-0.15, +1.10]` screens),
/// updating cached layout state in place without cloning item key strings.
pub fn lazy_row(
    c: &Ctx,
    id: &str,
    props: Flex,
    items: Vec<(crate::protocol::Value, bool)>,
    key: impl Fn(&crate::protocol::Value) -> crate::protocol::Value,
    row: impl Fn(&Ctx, &crate::protocol::Value, bool) -> Vec<El>,
) -> El {
    let win_id = c.win().id.to_string();
    let target = format!("{win_id}/{}", c.key(id));
    let scale = crate::units::scale();
    let pad = (
        props.pad.x.unwrap_or(props.pad.all),
        props.pad.y.unwrap_or(props.pad.all),
    );
    let gap = props.gap;
    let count = items.len();
    let scroll_of = c.scroll_of();
    let (from, to, start_from, start_to, total, visible_hashes) = LAZY_ROWS.with(|all| {
        let mut all = all.borrow_mut();
        bound_map(&mut all, &target, LAYOUT_CACHE_LIMIT);
        let state = all.entry(target.clone()).or_default();
        state.key_hashes.clear();
        state.key_hashes.reserve(count);
        for (item, _) in &items {
            state.key_hashes.push(value_key_hash(&key(item)));
        }
        state.starts.resize(count + 1, 0.0);
        let mut at = 0.0;
        for i in 0..count {
            state.starts[i] = at;
            let width = state
                .widths
                .get(&state.key_hashes[i])
                .copied()
                .unwrap_or(state.guess);
            at += width + gap;
        }
        state.starts[count] = at;
        let total = if count > 0 { at - gap } else { 0.0 };
        let item_at = |x: f32| {
            state.starts[1..]
                .partition_point(|start| start - gap <= x)
                .min(count)
        };
        let known = state.guess > 0.0;
        let (from, to) = match state.sight {
            Some((left, right)) if known => {
                let (win_left, win_right) = lazy_visible_window(left, right);
                let from = item_at(win_left);
                (from, (item_at(win_right) + 1).min(count).max(from))
            }
            Some(_) => {
                let zero_items = state
                    .key_hashes
                    .iter()
                    .take_while(|h| matches!(state.widths.get(*h), Some(&w) if w <= 0.0))
                    .count();
                (0, count.min(zero_items + 12))
            }
            None => (0, count.min(12)),
        };
        state.scroll = scroll_of;
        state.gap = gap;
        state.pad = pad;
        let visible_hashes: Vec<u64> = state.key_hashes[from..to].to_vec();
        (
            from,
            to,
            state.starts[from],
            state.starts[to],
            total,
            visible_hashes,
        )
    });
    let cells = (from..to).enumerate().map(|(offset, i)| {
        let key_hash = visible_hashes[offset];
        let measured_target = target.clone();
        let measured_win = win_id.clone();
        let (item, gone) = &items[i];
        let mut cell = div().relative().flex().flex_row().flex_none().gap(px(gap));
        cell = match props.align {
            Align::Center => cell.items_center(),
            Align::End | Align::Trailing | Align::Bottom => cell.items_end(),
            Align::Baseline => cell.items_baseline(),
            _ => cell.items_start(),
        };
        let row_ctx = c.in_row();
        cell = cell.children(row(&row_ctx, item, *gone));
        if !*gone {
            let probe = gpui::canvas(
                move |bounds, _, _| {
                    let width = f32::from(bounds.size.width) / scale;
                    if !width.is_finite() || width < 0.0 {
                        return;
                    }
                    let changed = LAZY_ROWS.with(|all| {
                        let mut all = all.borrow_mut();
                        let Some(lazy) = all.get_mut(&measured_target) else {
                            return false;
                        };
                        if lazy.guess <= 0.0 && width > 0.0 {
                            lazy.guess = width;
                        }
                        record_extent_hash(&mut lazy.widths, key_hash, width)
                    });
                    if changed {
                        crate::host::redraw_window(measured_win.clone());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full();
            cell = cell.child(probe);
        }
        cell
    });
    let span = (
        start_from,
        if to > from {
            start_to - gap
        } else {
            start_from
        },
    );
    let seen = target.clone();
    let seen_win = win_id.clone();
    let probe = gpui::canvas(
        move |bounds, window, _| {
            let mask = window.content_mask().bounds;
            let left = (f32::from(mask.origin.x) - f32::from(bounds.origin.x)) / scale - pad.0;
            let right = left + f32::from(mask.size.width) / scale;
            let moved = LAZY_ROWS.with(|all| {
                let mut all = all.borrow_mut();
                let Some(lazy) = all.get_mut(&seen) else {
                    return false;
                };
                lazy.bounds = Some(bounds);
                let before = lazy.sight.replace((left, right));
                let page = (right - left).max(0.0);
                let margin = page * LAZY_REBUILD_MARGIN;
                let covered = (span.0 <= (left - margin).max(0.0) + 0.5 || from == 0)
                    && (span.1 >= (right + margin).min(total) - 0.5 || to == count);
                before.is_none() || !covered
            });
            if moved {
                crate::host::redraw_window(seen_win.clone());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    let mut body = div().flex().flex_row().flex_none().gap(px(gap));
    body = match props.align {
        Align::Center => body.items_center(),
        Align::End | Align::Trailing | Align::Bottom => body.items_end(),
        Align::Baseline => body.items_baseline(),
        _ => body.items_start(),
    };
    let body = body.children(cells);
    let after = if to < count {
        total - start_to + if to > from { gap } else { 0.0 }
    } else {
        0.0
    };
    let element = div()
        .relative()
        .flex()
        .flex_row()
        .flex_none()
        .child(div().flex_none().w(px(start_from)))
        .child(body)
        .child(div().flex_none().w(px(after.max(0.0))))
        .child(probe);
    let element = if c.reveals() {
        element.group(REVEAL)
    } else {
        element
    };
    let element = padded(element, props.pad);
    apply_grow_and_max_width(c, props, sized(element, props.width, props.height))
}

/// A `Grid` whose items are one `ForEach`: in a scroll view it builds only
/// the rows near what is in sight (`[-0.15, +1.10]` screens), updating cached
/// layout state in place without per-frame `Vec<String>` allocations.
pub fn lazy_grid(
    c: &Ctx,
    id: &str,
    props: GridProps,
    items: Vec<(crate::protocol::Value, bool)>,
    key: impl Fn(&crate::protocol::Value) -> crate::protocol::Value,
    row: impl Fn(&Ctx, &crate::protocol::Value, bool) -> Vec<El>,
) -> El {
    let win_id = c.win().id.to_string();
    let target = format!("{win_id}/{}", c.key(id));
    let scale = crate::units::scale();
    let given = GRID_WIDTHS
        .with(|widths| widths.borrow().get(&target).copied())
        .unwrap_or(c.win().width.get());
    let pad = (
        props.pad.x.unwrap_or(props.pad.all),
        props.pad.y.unwrap_or(props.pad.all),
    );
    let inner = given / scale - pad.0 * 2.0;
    let columns = (((inner + props.gap) / (props.min_width + props.gap)).floor() as usize).max(1);
    let cell = ((inner - props.gap * (columns as f32 - 1.0)) / columns as f32).max(0.0);
    let row_gap = props.row_gap.unwrap_or(props.gap);
    let fixed = props
        .cell_ratio
        .filter(|ratio| *ratio > 0.0)
        .map(|ratio| cell / ratio + props.cell_extra);
    let count = items.len();
    let rows = count.div_ceil(columns);
    let scroll_of = c.scroll_of();
    let (from, to, start_from, start_to, total, visible_hashes) = LAZY.with(|all| {
        let mut all = all.borrow_mut();
        bound_map(&mut all, &target, LAYOUT_CACHE_LIMIT);
        let state = all.entry(target.clone()).or_default();
        // Another width wraps text otherwise: heights are measured again.
        if (state.laid - cell).abs() > 0.5 {
            state.laid = cell;
            state.heights.clear();
            state.guess = 0.0;
        }
        let need_all_hashes = scroll_of.is_some() || fixed.is_none();
        if need_all_hashes {
            state.key_hashes.clear();
            state.key_hashes.reserve(count);
            for (item, _) in &items {
                state.key_hashes.push(value_key_hash(&key(item)));
            }
        } else {
            state.key_hashes.clear();
        }
        let (from, to, start_from, start_to, total) = if let Some(fixed_h) = fixed {
            let step = (fixed_h + row_gap).max(1.0);
            let total = if rows > 0 {
                rows as f32 * step - row_gap
            } else {
                0.0
            };
            let (from, to) = match state.sight {
                Some((top, bottom)) => {
                    let (win_top, win_bottom) = lazy_visible_window(top, bottom);
                    let from = ((win_top / step).floor().max(0.0) as usize).min(rows);
                    let to = (((win_bottom / step).ceil().max(0.0) as usize) + 1)
                        .min(rows)
                        .max(from);
                    (from, to)
                }
                None => (0, rows.min(24usize.div_ceil(columns))),
            };
            state.starts.clear();
            (from, to, from as f32 * step, to as f32 * step, total)
        } else {
            state.starts.resize(rows + 1, 0.0);
            let mut at = 0.0;
            for line in 0..rows {
                state.starts[line] = at;
                let line_start = line * columns;
                let line_end = ((line + 1) * columns).min(count);
                let tallest = state.key_hashes[line_start..line_end]
                    .iter()
                    .map(|h| state.heights.get(h).copied().unwrap_or(state.guess))
                    .fold(0.0, f32::max);
                at += tallest + row_gap;
            }
            state.starts[rows] = at;
            let total = if rows > 0 { at - row_gap } else { 0.0 };
            let row_at = |y: f32| {
                state.starts[1..]
                    .partition_point(|start| start - row_gap <= y)
                    .min(rows)
            };
            let known = state.guess > 0.0;
            let (from, to) = match state.sight {
                Some((top, bottom)) if known => {
                    let (win_top, win_bottom) = lazy_visible_window(top, bottom);
                    let from = row_at(win_top);
                    (from, (row_at(win_bottom) + 1).min(rows).max(from))
                }
                Some(_) => {
                    let batch = 24usize.div_ceil(columns);
                    let zero_rows = (0..rows)
                        .take_while(|&line| {
                            let line_start = line * columns;
                            let line_end = ((line + 1) * columns).min(count);
                            state.key_hashes[line_start..line_end].iter().all(
                                |h| matches!(state.heights.get(h), Some(&height) if height <= 0.0),
                            )
                        })
                        .count();
                    (0, rows.min(zero_rows + batch))
                }
                None => (0, rows.min(24usize.div_ceil(columns))),
            };
            (from, to, state.starts[from], state.starts[to], total)
        };
        state.scroll = scroll_of;
        state.fixed_row = fixed;
        state.row_gap = row_gap;
        state.columns = columns;
        state.cell = cell;
        state.gap = props.gap;
        state.pad = pad;
        let first = (from * columns).min(count);
        let last = (to * columns).min(count);
        let visible_hashes: Vec<u64> = if fixed.is_none() {
            state.key_hashes[first..last].to_vec()
        } else {
            Vec::new()
        };
        (from, to, start_from, start_to, total, visible_hashes)
    });
    let first = (from * columns).min(count);
    let last = (to * columns).min(count);
    let cells = (first..last).enumerate().map(|(offset, i)| {
        let (item, gone) = &items[i];
        let cell = div().relative().flex().flex_col().min_w(px(0.0));
        let cell = match props.align {
            Some(Align::Center) => cell.items_center(),
            Some(Align::End | Align::Trailing) => cell.items_end(),
            Some(_) => cell.items_start(),
            None => cell,
        };
        let cell = cell.children(row(c, item, *gone));
        match fixed {
            Some(height) => cell.h(px(height)),
            None => {
                let key_hash = visible_hashes[offset];
                let measured_target = target.clone();
                let measured_win = win_id.clone();
                let probe = gpui::canvas(
                    move |bounds, _, _| {
                        let height = f32::from(bounds.size.height) / scale;
                        let changed = LAZY.with(|all| {
                            let mut all = all.borrow_mut();
                            let Some(grid) = all.get_mut(&measured_target) else {
                                return false;
                            };
                            if grid.guess <= 0.0 && height > 0.0 {
                                grid.guess = height;
                            }
                            record_extent_hash(&mut grid.heights, key_hash, height)
                        });
                        if changed {
                            crate::host::redraw_window(measured_win.clone());
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full();
                cell.child(probe)
            }
        }
    });
    let span = (
        start_from,
        if to > from {
            start_to - row_gap
        } else {
            start_from
        },
    );
    let seen = target.clone();
    let seen_win = win_id.clone();
    // What of the grid is in sight, and how wide it is: when the rows to
    // build change, the next frame builds them.
    let probe = gpui::canvas(
        move |bounds, window, _| {
            let width = f32::from(bounds.size.width);
            let mask = window.content_mask().bounds;
            let top = (f32::from(mask.origin.y) - f32::from(bounds.origin.y)) / scale - pad.1;
            let bottom = top + f32::from(mask.size.height) / scale;
            let widened = GRID_WIDTHS
                .with(|widths| record_extent(&mut widths.borrow_mut(), seen.clone(), width));
            let moved = LAZY.with(|all| {
                let mut all = all.borrow_mut();
                let Some(grid) = all.get_mut(&seen) else {
                    return false;
                };
                let page = bottom - top;
                if !width.is_finite() || width <= 0.0 || !page.is_finite() || page <= 0.0 {
                    return false;
                }
                grid.bounds = Some(bounds);
                let before = grid.sight.replace((top, bottom));
                let margin = page * LAZY_REBUILD_MARGIN;
                let covered = (span.0 <= (top - margin).max(0.0) + 0.5 || from == 0)
                    && (span.1 >= (bottom + margin).min(total) - 0.5 || to == rows);
                before.is_none() || !covered
            });
            if widened || moved {
                crate::host::redraw_window(seen_win.clone());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    let body = div()
        .grid()
        .grid_cols(columns as u16)
        .gap_x(px(props.gap))
        .gap_y(px(row_gap))
        .children(cells);
    let below = if to < rows {
        total - start_to + row_gap
    } else {
        0.0
    };
    let element = div()
        .relative()
        .flex()
        .flex_col()
        .child(div().flex_none().h(px(start_from)))
        .child(body)
        .child(div().flex_none().h(px(below.max(0.0))))
        .child(probe);
    let element = padded(element, props.pad);
    // A list without rows takes no place, nor a gap, in its column.
    let element = if props.align.is_some() && rows == 0 {
        element.hidden()
    } else {
        element
    };
    c.faded(c.grow().apply(element.w_full())).into_any_element()
}

thread_local! {
    /// The height each preview list was last given, by target.
    static PREVIEW_HEIGHTS: std::cell::RefCell<std::collections::HashMap<String, f32>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// How a `PreviewList` lays out its rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct PreviewProps {
    pub item_height: f32,
    pub gap: f32,
    /// The height of the `+N` badge for the rows left out.
    pub more_height: f32,
}

pub fn preview_height(target: &str) -> Option<f32> {
    PREVIEW_HEIGHTS.with(|heights| heights.borrow().get(target).copied())
}

pub fn record_preview_height(target: String, height: f32) -> bool {
    PREVIEW_HEIGHTS.with(|heights| record_extent(&mut heights.borrow_mut(), target, height))
}

/// `PreviewList`: as many whole rows as its height holds, then a `+N`
/// badge for the rest when not all fit; it does not scroll.
pub fn preview_list(
    c: &Ctx,
    id: &str,
    items: Vec<crate::protocol::Value>,
    key: usize,
    props: PreviewProps,
    row: &dyn Fn(&Ctx, crate::protocol::Value) -> Vec<El>,
) -> El {
    crate::kit::active().preview_list(c, id, items, key, props, row)
}

pub(crate) fn default_preview_list(
    c: &Ctx,
    id: &str,
    items: Vec<crate::protocol::Value>,
    key: usize,
    props: PreviewProps,
    row: &dyn Fn(&Ctx, crate::protocol::Value) -> Vec<El>,
) -> El {
    let win_id = c.win().id.to_string();
    let target = c.key(id);
    let height = PREVIEW_HEIGHTS.with(|heights| heights.borrow().get(&target).copied());
    let step = props.item_height + props.gap;
    let fits = |room: f32| (((room + props.gap) / step).floor().max(0.0)) as usize;
    let total = items.len();
    let shown = match height {
        // Before it is measured, every row.
        None => total,
        Some(height) if fits(height / crate::units::scale()) >= total => total,
        Some(height) => fits(height / crate::units::scale() - props.more_height - props.gap),
    };
    let measured = target.clone();
    let rows = items.into_iter().take(shown).map(|item| {
        let key = crate::value::at(item.clone(), &[key]);
        let c = c.with_item(&key);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h(px(props.item_height))
            .overflow_hidden()
            .children(row(&c, item))
    });
    let element = div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(props.gap))
        .overflow_hidden()
        .children(rows)
        .when(shown < total, |element| {
            element.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .h(px(props.more_height))
                    .text_size(px(12.0))
                    .text_color(c.color("text.secondary"))
                    .child(format!("+{}", total - shown)),
            )
        })
        .child(
            gpui::canvas(
                move |bounds, _, _| {
                    let height = f32::from(bounds.size.height);
                    let changed = PREVIEW_HEIGHTS.with(|heights| {
                        record_extent(&mut heights.borrow_mut(), measured.clone(), height)
                    });
                    if changed {
                        crate::host::redraw_window(win_id.clone());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        );
    Grow::ALL.apply(element).into_any_element()
}

/// How an `Accordion` lays out its columns.
#[derive(Clone, Copy, Debug, Default)]
pub struct AccordionProps {
    /// The accordion's id, by which its columns spring.
    pub id: &'static str,
    /// The spring of `animate`.
    pub motion: Option<crate::Curve>,
    pub selected: usize,
    pub collapsed_width: f32,
    pub height: Option<f32>,
    pub gap: f32,
    pub corner: f32,
}

/// `Accordion`: columns side by side, the chosen one taking the width the
/// others, each `collapsed_width` wide, leave.
pub fn accordion(c: &Ctx, props: AccordionProps, columns: Vec<El>) -> El {
    crate::kit::active().accordion(c, props, columns)
}

pub(crate) fn default_accordion(c: &Ctx, props: AccordionProps, columns: Vec<El>) -> El {
    let columns = columns.into_iter().enumerate().map(|(index, column)| {
        let element = div()
            .flex()
            .flex_col()
            .h_full()
            .rounded(px(props.corner))
            .overflow_hidden()
            .child(column);
        // How open each column is springs with `animate`: the free space
        // goes to the columns by how open they are.
        let open = if index == props.selected { 1.0 } else { 0.0 };
        let open = match props.motion {
            Some(curve) => crate::motion::spring_to(
                c,
                &format!("{}#open{index}", c.key(props.id)),
                curve,
                open,
                1.0,
            ),
            None => open,
        };
        let mut element = element
            .flex_basis(px(props.collapsed_width))
            .flex_shrink_0()
            .min_w(px(0.0));
        element.style().flex_grow = Some(open.max(0.0));
        element
    });
    let element = div().flex().flex_row().gap(px(props.gap)).children(columns);
    let element = match props.height {
        Some(height) => element.h(px(height)).w_full(),
        None => c.grow().apply(element.size_full()),
    };
    element.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_extent_ignores_zero_and_subpixel_jitter() {
        let mut map = std::collections::HashMap::new();
        assert!(!record_extent(&mut map, "g".into(), 0.0));
        assert!(!record_extent(&mut map, "g".into(), -5.0));
        assert!(!record_extent(&mut map, "g".into(), f32::NAN));
        assert!(record_extent(&mut map, "g".into(), 640.0));
        assert!(!record_extent(&mut map, "g".into(), 640.4));
        assert!(!record_extent(&mut map, "g".into(), 639.6));
        assert!(record_extent(&mut map, "g".into(), 641.0));
        assert_eq!(map.get("g"), Some(&641.0));
    }

    #[test]
    fn valid_max_width_only_accepts_finite_positive_lengths() {
        assert_eq!(Flex::default().max_width, None);
        assert_eq!(valid_max_width(None), None);
        assert_eq!(valid_max_width(Some(0.0)), None);
        assert_eq!(valid_max_width(Some(-12.0)), None);
        assert_eq!(valid_max_width(Some(f32::NAN)), None);
        assert_eq!(valid_max_width(Some(f32::INFINITY)), None);
        assert_eq!(valid_max_width(Some(480.0)), Some(480.0));
    }

    #[test]
    fn lazy_visible_window_uses_tight_overscan_and_clamps_zero() {
        let (lo, hi) = lazy_visible_window(1000.0, 2000.0);
        assert!((lo - 850.0).abs() < 0.01, "lo={lo}");
        assert!((hi - 2100.0).abs() < 0.01, "hi={hi}");

        let (lo0, hi0) = lazy_visible_window(50.0, 1050.0);
        assert_eq!(lo0, 0.0);
        assert!((hi0 - 1150.0).abs() < 0.01, "hi0={hi0}");
    }

    #[test]
    fn value_key_hash_matches_int_and_text_key_text_without_heap_alloc() {
        use crate::protocol::Value;
        assert_eq!(
            value_key_hash(&Value::Int(42)),
            value_key_hash(&Value::Text("42".into()))
        );
        assert_eq!(
            value_key_hash(&Value::Int(-1024)),
            value_key_hash(&Value::Text("-1024".into()))
        );
        assert_eq!(
            value_key_hash(&Value::Int(0)),
            value_key_hash(&Value::Text("0".into()))
        );
        assert_ne!(
            value_key_hash(&Value::Text("item-1".into())),
            value_key_hash(&Value::Text("item-2".into()))
        );
    }

    #[test]
    fn stack_shadow_helper_supports_rounded_backgroundless_cards_and_smooth_interpolation() {
        let plain = Style::NONE;
        assert!(!can_cast_box_shadow(&plain));

        let rounded_card = Style {
            corner: Some(12.0),
            hover_shadow: Some((16.0, 6.0, 0.24)),
            ..Style::NONE
        };
        assert!(can_cast_box_shadow(&rounded_card));

        let filled_card = Style {
            background: Some(Color::Role("surface.raised")),
            ..Style::NONE
        };
        assert!(can_cast_box_shadow(&filled_card));

        // Without base shadow: resting frame produces None, hovered frame reaches target.
        assert_eq!(interpolate_shadow(None, Some((16.0, 6.0, 0.24)), 0.0), None);
        let mid = interpolate_shadow(None, Some((16.0, 6.0, 0.24)), 0.5).unwrap();
        assert!((mid.0 - 8.0).abs() < 1e-4);
        assert!((mid.1 - 3.0).abs() < 1e-4);
        assert!((mid.2 - 0.12).abs() < 1e-4);
        let full = interpolate_shadow(None, Some((16.0, 6.0, 0.24)), 1.0).unwrap();
        assert_eq!(full, (16.0, 6.0, 0.24));

        // With both base and hover shadow: smoothly interpolates between them.
        let blended =
            interpolate_shadow(Some((6.0, 2.0, 0.10)), Some((18.0, 8.0, 0.30)), 0.5).unwrap();
        assert!((blended.0 - 12.0).abs() < 1e-4);
        assert!((blended.1 - 5.0).abs() < 1e-4);
        assert!((blended.2 - 0.20).abs() < 1e-4);

        // With base shadow only: stays constant regardless of progress.
        assert_eq!(
            interpolate_shadow(Some((6.0, 2.0, 0.10)), None, 0.75),
            Some((6.0, 2.0, 0.10))
        );
    }
}

#[cfg(all(test, feature = "test-support"))]
mod stack_hover_tests {
    use super::*;

    #[gpui::test]
    fn stack_hover_repaints_immediately_without_any_tooltip(cx: &mut gpui::TestAppContext) {
        use crate::ctx::{Ctx, Win};
        use gpui::{
            AppContext as _, Context, IntoElement, ParentElement, Render, Window, div, point, px,
        };
        use std::cell::Cell;
        use std::rc::Rc;

        static HOVER: Style = Style {
            hover_background: Some(Color::Fixed {
                light: (200, 200, 200),
                dark: (200, 200, 200),
            }),
            ..Style::NONE
        };

        struct StackHoverView {
            renders: Rc<Cell<usize>>,
            stack_bounds: Rc<Cell<(f32, f32, f32, f32)>>,
        }

        impl Render for StackHoverView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                let win = Win::new(0, 0, "main".into(), vec![], (800.0, 600.0), None);
                let ctx = Ctx::root(
                    crate::theme::of(true, None),
                    (None, None),
                    win,
                    "main",
                    None,
                );
                let probe_bounds = Rc::clone(&self.stack_bounds);
                let probe = gpui::canvas(
                    move |b, _, _| {
                        probe_bounds.set((
                            f32::from(b.origin.x),
                            f32::from(b.origin.y),
                            f32::from(b.size.width),
                            f32::from(b.size.height),
                        ));
                    },
                    |_, _, _, _| {},
                )
                .size_full()
                .into_any_element();
                div().size_full().child(stack(
                    &ctx,
                    Layers {
                        key: "stack.hover.test",
                        width: Len::Fixed(100.0),
                        height: Len::Fixed(100.0),
                        style: Some(&HOVER),
                        ..Default::default()
                    },
                    vec![probe],
                ))
            }
        }

        let renders = Rc::new(Cell::new(0));
        let stack_bounds = Rc::new(Cell::new((0.0, 0.0, 0.0, 0.0)));
        let window = cx.add_window({
            let renders = Rc::clone(&renders);
            let stack_bounds = Rc::clone(&stack_bounds);
            move |_, _| StackHoverView {
                renders,
                stack_bounds,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            // Park the pointer outside the Stack so the hover transition below
            // starts from a resting state.
            window.simulate_mouse_move(point(px(300.0), px(300.0)), cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert_eq!(stack_bounds.get(), (0.0, 0.0, 100.0, 100.0));

        let before = renders.get();
        cx.update_window(handle, |_, window, cx| {
            window.simulate_mouse_move(point(px(50.0), px(50.0)), cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(
            renders.get() > before,
            "moving onto a hovered Stack must schedule a repaint without a tooltip"
        );

        let before = renders.get();
        cx.update_window(handle, |_, window, cx| {
            window.simulate_mouse_move(point(px(300.0), px(300.0)), cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(
            renders.get() > before,
            "moving off a hovered Stack must schedule a repaint"
        );
    }

    #[gpui::test]
    fn disabled_stack_does_not_schedule_hover_repaints(cx: &mut gpui::TestAppContext) {
        use crate::ctx::{Ctx, Win};
        use gpui::{
            AppContext as _, Context, IntoElement, ParentElement, Render, Window, div, point, px,
        };
        use std::cell::Cell;
        use std::rc::Rc;

        static HOVER: Style = Style {
            hover_background: Some(Color::Fixed {
                light: (200, 200, 200),
                dark: (200, 200, 200),
            }),
            ..Style::NONE
        };

        struct DisabledStackView {
            renders: Rc<Cell<usize>>,
        }

        impl Render for DisabledStackView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                let win = Win::new(0, 0, "main".into(), vec![], (800.0, 600.0), None);
                let ctx = Ctx::root(
                    crate::theme::of(true, None),
                    (None, None),
                    win,
                    "main",
                    None,
                )
                .with_enabled(false);
                div().size_full().child(stack(
                    &ctx,
                    Layers {
                        key: "stack.hover.disabled",
                        width: Len::Fixed(100.0),
                        height: Len::Fixed(100.0),
                        style: Some(&HOVER),
                        ..Default::default()
                    },
                    vec![],
                ))
            }
        }

        let renders = Rc::new(Cell::new(0));
        let window = cx.add_window({
            let renders = Rc::clone(&renders);
            move |_, _| DisabledStackView { renders }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.simulate_mouse_move(point(px(300.0), px(300.0)), cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();

        let before = renders.get();
        cx.update_window(handle, |_, window, cx| {
            window.simulate_mouse_move(point(px(50.0), px(50.0)), cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(
            renders.get(),
            before,
            "disabled Stack must not schedule hover repaints"
        );
    }

    #[gpui::test]
    fn stack_hover_scale_grows_overlay_keeps_rest_footprint_and_clears_when_disabled(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::ctx::{Ctx, Win};
        use gpui::{
            AppContext as _, Context, IntoElement, ParentElement, Render, Window, div, point, px,
        };
        use std::cell::Cell;
        use std::rc::Rc;

        static SCALE_CARD: Style = Style {
            corner: Some(12.0),
            hover_scale: Some((1.10, 1.10)),
            hover_shadow: Some((18.0, 8.0, 0.24)),
            hover_motion: Some((0.04, 1.0)),
            settle: Some((0.04, 1.0)),
            ..Style::NONE
        };

        struct ScaleCardView {
            enabled: bool,
            face_bounds: Rc<Cell<(f32, f32, f32, f32)>>,
            sibling_x: Rc<Cell<f32>>,
        }

        impl Render for ScaleCardView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let win = Win::new(
                    0,
                    0,
                    "stack-hover-scale".into(),
                    vec![],
                    (800.0, 600.0),
                    None,
                );
                let ctx = Ctx::root(
                    crate::theme::of(true, None),
                    (None, None),
                    win,
                    "main",
                    None,
                )
                .with_enabled(self.enabled);
                let face_bounds = Rc::clone(&self.face_bounds);
                let sibling_x = Rc::clone(&self.sibling_x);
                let view_enabled = self.enabled;
                let sibling = gpui::canvas(
                    move |b, _, _| sibling_x.set(f32::from(b.origin.x)),
                    |_, _, _, _| {},
                )
                .w(px(40.0))
                .h(px(100.0));
                div()
                    .size_full()
                    .p(px(20.0))
                    .flex()
                    .flex_row()
                    .items_start()
                    .child(stack_with(
                        &ctx,
                        Layers {
                            key: "stack.hover.scale.card",
                            width: Len::Fixed(100.0),
                            height: Len::Fixed(100.0),
                            style: Some(&SCALE_CARD),
                            ..Default::default()
                        },
                        |inner_ctx| {
                            let record = inner_ctx.enabled() || !view_enabled;
                            let bounds_slot = Rc::clone(&face_bounds);
                            vec![
                                gpui::canvas(
                                    move |b, _, _| {
                                        if record {
                                            bounds_slot.set((
                                                f32::from(b.origin.x),
                                                f32::from(b.origin.y),
                                                f32::from(b.size.width),
                                                f32::from(b.size.height),
                                            ));
                                        }
                                    },
                                    |_, _, _, _| {},
                                )
                                .size_full()
                                .into_any_element(),
                            ]
                        },
                    ))
                    .child(sibling)
            }
        }

        let face_bounds = Rc::new(Cell::new((0.0, 0.0, 0.0, 0.0)));
        let sibling_x = Rc::new(Cell::new(0.0));
        let window = cx.add_window({
            let face_bounds = Rc::clone(&face_bounds);
            let sibling_x = Rc::clone(&sibling_x);
            move |_, _| ScaleCardView {
                enabled: true,
                face_bounds,
                sibling_x,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        let probe_ctx = Ctx::root(
            crate::theme::of(true, None),
            (None, None),
            Win::new(
                0,
                0,
                "stack-hover-scale".into(),
                vec![],
                (800.0, 600.0),
                None,
            ),
            "main",
            None,
        );
        let track_key = stack_track_key(&probe_ctx, "stack.hover.scale.card");

        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.simulate_mouse_move(point(px(300.0), px(300.0)), cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert_eq!(face_bounds.get(), (20.0, 20.0, 100.0, 100.0));
        assert_eq!(sibling_x.get(), 120.0);

        // Hover the card and advance the spring so the scaled overlay expands
        // around its center without pushing the adjacent sibling.
        cx.update_window(handle, |_, window, cx| {
            window.simulate_mouse_move(point(px(70.0), px(70.0)), cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(is_stack_hovered(&track_key));
        std::thread::sleep(std::time::Duration::from_millis(30));
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let (x, y, w, h) = face_bounds.get();
        assert!(
            w > 101.0 && h > 101.0 && x < 19.5 && y < 19.5,
            "hovered scaled Stack overlay must expand about its center, got ({x}, {y}, {w}, {h})"
        );
        assert_eq!(
            sibling_x.get(),
            120.0,
            "scaled Stack must preserve its rest footprint without shifting siblings"
        );

        // Disabling while hovered must clear tracked hover state and return
        // immediately to rest bounds.
        window
            .update(cx, |view, _, cx| {
                view.enabled = false;
                cx.notify();
            })
            .unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert_eq!(
            face_bounds.get(),
            (20.0, 20.0, 100.0, 100.0),
            "disabling a hovered scaled Stack must reset it to rest footprint"
        );
        assert!(
            !is_stack_hovered(&track_key),
            "disabling a hovered Stack must clear HOVERED_STACKS"
        );
    }

    #[gpui::test]
    fn stack_hover_shadow_on_rounded_backgroundless_card_clears_when_disabled(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::ctx::{Ctx, Win};
        use gpui::{
            AppContext as _, Context, IntoElement, ParentElement, Render, Window, div, point, px,
        };
        use std::cell::Cell;
        use std::rc::Rc;

        static POSTER_SHADOW: Style = Style {
            corner: Some(12.0),
            hover_shadow: Some((16.0, 6.0, 0.25)),
            hover_motion: Some((0.04, 1.0)),
            ..Style::NONE
        };

        struct ShadowCardView {
            enabled: bool,
            renders: Rc<Cell<usize>>,
        }

        impl Render for ShadowCardView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                let win = Win::new(
                    0,
                    0,
                    "stack-hover-shadow".into(),
                    vec![],
                    (800.0, 600.0),
                    None,
                );
                let ctx = Ctx::root(
                    crate::theme::of(true, None),
                    (None, None),
                    win,
                    "main",
                    None,
                )
                .with_enabled(self.enabled);
                div().size_full().child(stack(
                    &ctx,
                    Layers {
                        key: "stack.hover.shadow.poster",
                        width: Len::Fixed(100.0),
                        height: Len::Fixed(140.0),
                        style: Some(&POSTER_SHADOW),
                        ..Default::default()
                    },
                    vec![div().size_full().into_any_element()],
                ))
            }
        }

        let renders = Rc::new(Cell::new(0));
        let window = cx.add_window({
            let renders = Rc::clone(&renders);
            move |_, _| ShadowCardView {
                enabled: true,
                renders,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        let probe_ctx = Ctx::root(
            crate::theme::of(true, None),
            (None, None),
            Win::new(
                0,
                0,
                "stack-hover-shadow".into(),
                vec![],
                (800.0, 600.0),
                None,
            ),
            "main",
            None,
        );
        let track_key = stack_track_key(&probe_ctx, "stack.hover.shadow.poster");

        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.simulate_mouse_move(point(px(300.0), px(300.0)), cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(!is_stack_hovered(&track_key));

        let before = renders.get();
        cx.update_window(handle, |_, window, cx| {
            window.simulate_mouse_move(point(px(50.0), px(70.0)), cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(is_stack_hovered(&track_key));
        assert!(
            renders.get() > before,
            "hovering a rounded backgroundless Stack with hover_shadow must schedule a repaint"
        );

        // Disabling clears tracked hover state and stops hover repaints.
        window
            .update(cx, |view, _, cx| {
                view.enabled = false;
                cx.notify();
            })
            .unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        assert!(!is_stack_hovered(&track_key));

        let before_disabled = renders.get();
        cx.update_window(handle, |_, window, cx| {
            window.simulate_mouse_move(point(px(300.0), px(300.0)), cx);
            window.simulate_mouse_move(point(px(50.0), px(70.0)), cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(
            renders.get(),
            before_disabled,
            "disabled Stack with hover_shadow must not schedule hover repaints"
        );
    }
}
