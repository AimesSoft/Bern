//! What shows over the content: the panel of a popover button, the list of
//! a menu button and modals.
//!
//! Whether a popover is open is interface state of its window, kept here
//! by the control's target, so a press, a click outside, `Escape` and an
//! external entry all open and close the same panel, and its content is
//! built (and its controls listed) only while it is open.

use crate::ctx::Ctx;
use crate::layout::{Style, color};
use crate::session::{Actions, Control};
use crate::units::px;
use crate::{El, icons};
use gpui::prelude::FluentBuilder;
use gpui::{
    Anchor, AnchoredPositionMode, Bounds, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Pixels, StatefulInteractiveElement, Styled, anchored, deferred, div, point,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

thread_local! {
    /// Targets of the open popovers and menus.
    static OPEN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// Where each popover's and menu's button was laid out, in its window.
    static OPENERS: RefCell<HashMap<String, Bounds<Pixels>>> = RefCell::new(HashMap::new());
    /// Enclosing popover targets while rendering nested popover content.
    static POPOVER_STACK: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Open popover targets mapped to their enclosing ancestor popover targets.
    static OPEN_ANCESTORS: RefCell<HashMap<String, Vec<String>>> = RefCell::new(HashMap::new());
}

struct PopoverScopeGuard;

impl Drop for PopoverScopeGuard {
    fn drop(&mut self) {
        POPOVER_STACK.with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

fn current_popover_ancestors() -> Vec<String> {
    POPOVER_STACK.with(|stack| stack.borrow().clone())
}

pub fn has_open_descendant(target: &str) -> bool {
    OPEN_ANCESTORS.with(|map| {
        map.borrow()
            .values()
            .any(|ancestors| ancestors.iter().any(|a| a == target))
    })
}

fn record_open_popover_with(target: &str, ancestors: Vec<String>) {
    OPEN_ANCESTORS.with(|map| {
        map.borrow_mut().insert(target.to_string(), ancestors);
    });
}

pub fn record_open_popover(target: &str) {
    record_open_popover_with(target, current_popover_ancestors());
}

pub fn clear_open_popover(target: &str) {
    OPEN_ANCESTORS.with(|map| {
        let mut map = map.borrow_mut();
        map.remove(target);
        map.retain(|_, ancestors| !ancestors.iter().any(|a| a == target));
    });
}

pub fn opener_bounds(target: &str) -> Option<Bounds<Pixels>> {
    OPENERS.with(|openers| openers.borrow().get(target).copied())
}

pub fn popover_stack_depth() -> usize {
    POPOVER_STACK.with(|stack| stack.borrow().len())
}

pub fn with_popover_scope<R>(target: &str, f: impl FnOnce() -> R) -> R {
    POPOVER_STACK.with(|stack| stack.borrow_mut().push(target.to_string()));
    let _guard = PopoverScopeGuard;
    f()
}

const OVERLAY_OPENERS_LIMIT: usize = 256;

/// Notes where the button of the popover or menu `target` is, for its
/// panel to stand by it; laid over the button, as large as it.
pub fn opener_place(target: &str) -> impl IntoElement {
    let target = target.to_string();
    gpui::canvas(
        move |bounds, _, _| {
            OPENERS.with(|openers| {
                let mut map = openers.borrow_mut();
                if map.len() >= OVERLAY_OPENERS_LIMIT && !map.contains_key(&target) {
                    map.clear();
                }
                map.insert(target, bounds);
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// Open the menu `target` at `position` in the window, as a secondary
/// click does; its panel stands there instead of under a button.
pub fn open_at(target: &str, position: gpui::Point<gpui::Pixels>) {
    OPENERS.with(|openers| {
        openers.borrow_mut().insert(
            target.to_string(),
            gpui::Bounds::new(position, gpui::size(gpui::px(0.0), gpui::px(0.0))),
        )
    });
    close_all();
    set_open(target, true);
}

pub fn is_open(target: &str) -> bool {
    OPEN.with(|open| open.borrow().contains(target))
}

pub(crate) fn any_open() -> bool {
    OPEN.with(|open| !open.borrow().is_empty())
}

pub fn set_open(target: &str, open: bool) {
    let changed = OPEN.with(|set| {
        let mut set = set.borrow_mut();
        if open {
            set.insert(target.to_string())
        } else {
            let mut removed = set.remove(target);
            let descendants: Vec<String> = OPEN_ANCESTORS.with(|map| {
                map.borrow()
                    .iter()
                    .filter(|(_, ancestors)| ancestors.iter().any(|a| a == target))
                    .map(|(k, _)| k.clone())
                    .collect()
            });
            for child in descendants {
                removed |= set.remove(&child);
            }
            clear_open_popover(target);
            removed
        }
    });
    if changed {
        crate::host::redraw();
    }
}

/// Close every popover and menu, as a press outside them does.
pub(crate) fn close_all() {
    let any = OPEN.with(|open| {
        let mut open = open.borrow_mut();
        let any = !open.is_empty();
        open.clear();
        any
    });
    OPEN_ANCESTORS.with(|map| map.borrow_mut().clear());
    if any {
        crate::host::redraw();
    }
}

/// A panel below its button, over everything else, on the window's
/// raised surface; a press outside it closes it.
pub fn panel(c: &Ctx, target: &str, content: impl IntoElement) -> El {
    panel_with(c, target, content, None, None, None)
}

/// A panel placed above or below its button.
pub fn panel_placed(
    c: &Ctx,
    target: &str,
    content: impl IntoElement,
    placement: Option<&'static str>,
) -> El {
    panel_with(c, target, content, None, None, placement)
}

pub const POPOVER_GAP: f32 = 6.0;
pub const POPOVER_MARGIN: f32 = 8.0;
const POPOVER_MIN_BELOW: f32 = 260.0;
pub const POPOVER_MIN_MAX_HEIGHT: f32 = 120.0;

pub fn compute_popover_placement(
    placement: Option<&str>,
    button_top: f32,
    button_bottom: f32,
    top_edge: f32,
    bottom_edge: f32,
) -> (bool, f32) {
    popover_placement(placement, button_top, button_bottom, top_edge, bottom_edge)
}

/// Choose whether a popover/menu opens above its opener and how tall it may
/// grow on that side without being pushed back onto the opener button.
fn popover_placement(
    placement: Option<&str>,
    button_top: f32,
    button_bottom: f32,
    top_edge: f32,
    bottom_edge: f32,
) -> (bool, f32) {
    let space_above = (button_top - top_edge - POPOVER_GAP - POPOVER_MARGIN).max(0.0);
    let space_below = (bottom_edge - button_bottom - POPOVER_GAP - POPOVER_MARGIN).max(0.0);
    let above = match placement {
        Some("above") => true,
        Some("below") => false,
        _ => space_below < POPOVER_MIN_BELOW && space_above > space_below,
    };
    let available = if above { space_above } else { space_below };
    (above, available.max(POPOVER_MIN_MAX_HEIGHT))
}

/// A panel that a press outside closes: by `dismiss` when its open state
/// is a model's, else by forgetting it here.
pub fn panel_with(
    c: &Ctx,
    target: &str,
    content: impl IntoElement,
    dismiss: Option<crate::ctx::Press>,
    style: Option<&'static Style>,
    placement: Option<&'static str>,
) -> El {
    crate::kit::active().panel_with(
        c,
        target,
        content.into_any_element(),
        dismiss,
        style,
        placement,
    )
}

pub(crate) fn default_panel_with(
    c: &Ctx,
    target: &str,
    content: El,
    dismiss: Option<crate::ctx::Press>,
    style: Option<&'static Style>,
    placement: Option<&'static str>,
) -> El {
    // While an in-window close confirmation is active, suppress transient popup
    // deferred panels without mutating model-backed open state so nested
    // round-2 deferred hitboxes cannot occlude the confirmation dialog.
    if c.has_pending_close() {
        return div().into_any_element();
    }
    {
        let close = target.to_string();
        let win = Rc::clone(c.win());
        // Just above or below its button: from the button's trailing edge when the
        // button is in the window's trailing half, else from its leading edge,
        // so the panel stays by it instead of being pushed back from the
        // window's edge.
        let window_width = c.win().width.get();
        let window_height = c.win().height.get();
        let inset = c.win().inset.get();
        let top_edge = inset + c.win().title_bar.get();
        let bottom_edge = top_edge + window_height;
        let place = OPENERS.with(|openers| openers.borrow().get(target).copied());
        let (placed, max_height) = match place {
            Some(button) => {
                let gap = gpui::px(POPOVER_GAP);
                let (above, avail) = popover_placement(
                    placement,
                    f32::from(button.top()),
                    f32::from(button.bottom()),
                    top_edge,
                    bottom_edge,
                );
                let middle = inset + window_width / 2.0;
                let trailing = f32::from(button.center().x) > middle;
                let x = if trailing {
                    button.right()
                } else {
                    button.left()
                };
                let (anchor, y) = if above {
                    (
                        if trailing {
                            Anchor::BottomRight
                        } else {
                            Anchor::BottomLeft
                        },
                        button.top() - gap,
                    )
                } else {
                    (
                        if trailing {
                            Anchor::TopRight
                        } else {
                            Anchor::TopLeft
                        },
                        button.bottom() + gap,
                    )
                };
                (
                    anchored()
                        .position_mode(AnchoredPositionMode::Window)
                        .anchor(anchor)
                        .position(point(x, y)),
                    avail,
                )
            }
            None => {
                let above = placement == Some("above");
                let fallback_max = (window_height - POPOVER_GAP - POPOVER_MARGIN * 2.0)
                    .max(POPOVER_MIN_MAX_HEIGHT);
                (
                    anchored()
                        .anchor(if above {
                            Anchor::BottomLeft
                        } else {
                            Anchor::TopLeft
                        })
                        .offset(point(
                            px(0.0),
                            px(if above { -POPOVER_GAP } else { POPOVER_GAP }),
                        )),
                    fallback_max,
                )
            }
        };
        let panel_ir =
            bern_surface::controls::popover_panel(bern_surface::controls::PopoverPanelSpec {
                background: style.and_then(|s| s.background).map(|bg| {
                    let r = color(c, bg);
                    bern_surface::ColorValue::Rgba(bern_surface::Rgba8::new(
                        (r.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (r.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (r.b.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (r.a.clamp(0.0, 1.0) * 255.0).round() as u8,
                    ))
                }),
                foreground: style.and_then(|s| s.foreground).map(|fg| {
                    let r = color(c, fg);
                    bern_surface::ColorValue::Rgba(bern_surface::Rgba8::new(
                        (r.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (r.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (r.b.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (r.a.clamp(0.0, 1.0) * 255.0).round() as u8,
                    ))
                }),
            });
        let depth = POPOVER_STACK.with(|stack| stack.borrow().len());
        let panel_box = crate::surface::as_box(&panel_ir)
            .map(|b| crate::surface::apply_box(c, div(), b))
            .unwrap_or_else(div)
            .id(gpui::ElementId::Name(format!("{target}.panel").into()))
            .occlude()
            .max_h(px(max_height))
            .on_mouse_down_out(move |_, _, cx| {
                if win.has_pending_close() || has_open_descendant(&close) {
                    return;
                }
                clear_open_popover(&close);
                match &dismiss {
                    Some(dismiss) => dismiss(cx),
                    None => set_open(&close, false),
                }
            })
            .child(content);
        deferred(
            placed
                .snap_to_window_with_margin(px(POPOVER_MARGIN))
                .child(panel_box),
        )
        .with_priority(1 + depth)
        .into_any_element()
    }
}

/// The button a popover or menu opens from: a label, an icon or both.
#[allow(clippy::too_many_arguments)]
fn opener(
    c: &Ctx,
    id: &str,
    label: String,
    icon: Option<&'static str>,
    chevron: bool,
    shape: crate::look::Shape,
    height: Option<f32>,
    open: bool,
) -> gpui::Stateful<gpui::Div> {
    let recipe = "button.standard";
    let (default_height, padding, text) = crate::look::metrics(None, shape);
    let height = height.unwrap_or(default_height);
    let corner = if shape == crate::look::Shape::Default {
        8.0
    } else {
        height / 2.0
    };
    let foreground = c.slot(recipe, "rest", "foreground");
    let hover = c.slot(recipe, "hover", "background");
    div()
        .id(c.element_id(id))
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(6.0))
        .h(px(height))
        .px(px(padding))
        .rounded(px(corner))
        .border_1()
        .border_color(c.slot(recipe, "rest", "border"))
        .bg(if open {
            c.slot(recipe, "pressed", "background")
        } else {
            c.slot(recipe, "rest", "background")
        })
        .text_color(foreground)
        .text_size(px(text))
        .font_weight(FontWeight::MEDIUM)
        .hover(move |style| style.bg(hover))
        .children(icon.map(|icon| icons::icon(icon, 16.0, foreground)))
        .child(label)
        .when(chevron, |button| {
            button.child(icons::icon("chevron.down", 12.0, c.color("icon.secondary")))
        })
}

/// A button of only an icon `size` points large, the label being its
/// accessible name: square on the standard button's surface, or with
/// `plain`, without one, as an `IconButton(prominence: plain)`.
#[allow(clippy::too_many_arguments)]
fn icon_opener(
    c: &Ctx,
    id: &str,
    icon: &'static str,
    plain: bool,
    size: Option<f32>,
    shape: crate::look::Shape,
    height: Option<f32>,
    open: bool,
) -> gpui::Stateful<gpui::Div> {
    let recipe = if plain {
        "icon_button"
    } else {
        "button.standard"
    };
    let state = if open { "pressed" } else { "rest" };
    let foreground = c.slot(recipe, state, "foreground");
    let hover_foreground = c.slot(recipe, "hover", "foreground");
    let hover = c.slot(recipe, "hover", "background");
    let side = height.unwrap_or(36.0);
    let corner = if shape == crate::look::Shape::Capsule {
        side / 2.0
    } else {
        8.0
    };
    let button = div()
        .id(c.element_id(id))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(px(corner))
        .bg(c.slot(recipe, state, "background"))
        .text_color(foreground)
        .hover(move |style| style.bg(hover).text_color(hover_foreground))
        .child(icons::icon(icon, size.unwrap_or(16.0), foreground));
    if plain {
        button
    } else {
        button
            .border_1()
            .border_color(c.slot(recipe, "rest", "border"))
    }
}

/// `PopoverButton`: a button that opens a panel of content below it.
pub fn popover_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    icon: Option<&'static str>,
    props: PopoverProps,
    content: impl FnOnce() -> Vec<El>,
) -> El {
    let mut content = Some(content);
    let mut once = || content.take().expect("popover content called once")();
    crate::kit::active().popover_button(c, id, label, icon, props, &mut once)
}

pub(crate) fn default_popover_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    icon: Option<&'static str>,
    props: PopoverProps,
    content: &mut dyn FnMut() -> Vec<El>,
) -> El {
    let target = c.key(id);
    // Open while its draft or the engine says so, else while it was opened
    // here.
    let open = match &props.presented {
        Some(model) => model.value(c) == crate::protocol::Value::Bool(true),
        None => is_open(&target),
    };
    let enabled = c.enabled();
    let toggle: crate::ctx::Press = match &props.presented {
        Some(model) => {
            let c = c.clone();
            let model = model.clone();
            Rc::new(move |_| model.set(&c, crate::protocol::Value::Bool(!open)))
        }
        None => {
            let target = target.clone();
            Rc::new(move |_| set_open(&target, !is_open(&target)))
        }
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "popover_button",
        label: label.clone(),
        value: Some(open.to_string()),
        enabled,
        actions: Actions {
            activate: Some(toggle.clone()),
            ..Actions::default()
        },
    });
    if enabled {
        crate::controls::register_shortcut(c, props.shortcut.as_deref(), &toggle);
    }
    // With an icon the label is only its accessible name.
    let button = match icon {
        Some(icon) => icon_opener(
            c,
            id,
            icon,
            props.plain,
            props.size,
            props.shape,
            props.height,
            open,
        ),
        None => opener(c, id, label, None, false, props.shape, props.height, open),
    };
    let pressed = Rc::clone(&toggle);
    let button = if enabled {
        button
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                pressed(cx)
            })
    } else {
        button.opacity(0.5)
    };
    // The panel in its own appearance, as a dark panel over a light page.
    let panel_ctx = match props.dark {
        Some(dark) => c.with_appearance(dark),
        None => c.clone(),
    };
    let close: Option<crate::ctx::Press> = props.presented.as_ref().map(|_| Rc::clone(&toggle));
    if open {
        record_open_popover(&target);
    } else {
        clear_open_popover(&target);
    }
    div()
        .relative()
        .flex_none()
        .child(button)
        .child(opener_place(&target))
        .when(open, |element| {
            let children = {
                POPOVER_STACK.with(|stack| stack.borrow_mut().push(target.clone()));
                let _guard = PopoverScopeGuard;
                content()
            };
            let body = div()
                .flex()
                .flex_col()
                .min_h(px(0.0))
                .flex_shrink(1.0)
                .children(children);
            element.child(panel_with(
                &panel_ctx,
                &target,
                body,
                close,
                props.style,
                props.placement,
            ))
        })
        .into_any_element()
}

/// What opens a popover, and the appearance of its panel.
#[derive(Clone, Default)]
pub struct PopoverProps {
    /// A session field (`presented`) or engine state (`open`) that says
    /// whether it is open, which opening and dismissal change.
    pub presented: Option<crate::Model>,
    /// The panel in the dark (or light) appearance whatever the page's.
    pub dark: Option<bool>,
    /// `style!`'s background and text color of the panel.
    pub style: Option<&'static Style>,
    /// No surface under the button (`prominence: plain`).
    pub plain: bool,
    /// The size of its icon in points (`font_size`).
    pub size: Option<f32>,
    /// The shape of the trigger button (`shape: capsule`).
    pub shape: crate::look::Shape,
    /// The trigger button's height / diameter (`height`).
    pub height: Option<f32>,
    /// Preferred side (`"above"` or `"below"`).
    pub placement: Option<&'static str>,
    /// Keyboard shortcut that toggles the popover.
    pub shortcut: Option<String>,
}

/// An item of a menu: its label, whether it is checked and what choosing
/// it does.
pub type Entry = (String, bool, Rc<dyn Fn()>);

/// A menu button: the chosen item's label, which opens the list of items,
/// each with its label, whether it is checked and what choosing it does.
pub fn menu_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    shape: crate::look::Shape,
    height: Option<f32>,
    items: Vec<Entry>,
) -> El {
    crate::kit::active().menu_button(c, id, label, shape, height, items)
}

pub(crate) fn default_menu_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    shape: crate::look::Shape,
    height: Option<f32>,
    items: Vec<Entry>,
) -> El {
    let target = c.key(id);
    let open = is_open(&target);
    let enabled = c.enabled();
    let button = opener(c, id, label, None, true, shape, height, open);
    let button = if enabled {
        let target = target.clone();
        button
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                set_open(&target, !is_open(&target))
            })
    } else {
        button.opacity(0.5)
    };
    div()
        .relative()
        .flex_none()
        .child(button)
        .child(opener_place(&target))
        .when(open, |element| {
            let hover = c.slot("menu", "hover", "background");
            let check = c.slot("menu", "selected", "check");
            let list =
                div()
                    .id(gpui::ElementId::Name(format!("{target}.list").into()))
                    .flex()
                    .flex_col()
                    .min_w(px(180.0))
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .p(px(4.0))
                    .children(items.into_iter().enumerate().map(
                        |(index, (text, checked, choose))| {
                            let close = target.clone();
                            div()
                                .id(gpui::ElementId::Name(format!("{target}.{index}").into()))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .h(px(32.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .text_size(px(14.0))
                                .hover(move |style| style.bg(hover))
                                .child(div().size(px(14.0)).flex_none().when(checked, |mark| {
                                    mark.child(icons::icon("checkmark", 14.0, check))
                                }))
                                .child(text)
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    set_open(&close, false);
                                    choose();
                                })
                        },
                    ));
            element.child(panel(c, &target, list))
        })
        .into_any_element()
}

/// The outer radius of a `Modal`'s card for the active kit.
pub fn modal_corner() -> f32 {
    crate::kit::active().modal_corner()
}

/// The inner radius of a `Modal`'s card inside its 1pt border.
pub fn modal_inner_corner() -> f32 {
    modal_corner() - 1.0
}

/// The outer radius of a popover/menu panel for the active kit.
pub fn popup_corner() -> f32 {
    crate::kit::active().popup_corner()
}

/// The inner radius of a popover/menu panel inside its 1pt border.
pub fn popup_inner_corner() -> f32 {
    popup_corner() - 1.0
}

/// Size of a `Modal`'s card, and whether it covers a compact window.
#[derive(Clone, Default)]
pub struct ModalProps {
    pub width: Option<f32>,
    pub height: Option<f32>,
    /// Fill the window when it is compact, as a phone's full-screen flow.
    pub cover_compact: bool,
    /// Where its motion has it now: the scrim fades with the card, which
    /// moves and scales.
    pub pose: crate::Pose,
    /// Optional dismiss action run on Escape or clicking outside the card.
    pub dismiss: Option<crate::ctx::Act>,
}

/// `Modal`: its content on a card over a scrim that covers the window,
/// blocking what is under it.
pub fn modal(c: &Ctx, props: ModalProps, content: Vec<El>) -> El {
    crate::controls::mark_modal_open();
    crate::kit::active().modal(c, props, content)
}

pub(crate) fn default_modal(c: &Ctx, props: ModalProps, content: Vec<El>) -> El {
    let compact = crate::value::truthy(&c.window("compact"));
    let cover = props.cover_compact && compact;
    let dismiss: Option<crate::ctx::Press> = props.dismiss.map(|act| {
        let c = c.clone();
        Rc::new(move |_: &mut gpui::App| act(&c)) as crate::ctx::Press
    });
    if let Some(dismiss) = &dismiss {
        crate::controls::register_shortcut(c, Some("escape"), dismiss);
    }
    // In motion the modal is built at its scale (`motion::moving`): the
    // card's lengths scale, the window's do not.
    let pose = props.pose;
    let scale = pose.scale.max(0.001);
    let window_width = c.win().width.get() / scale;
    let window_height = c.win().height.get() / scale;
    let clamped_w = props.width.unwrap_or(560.0).min(window_width - 32.0);
    let clamped_h = props.height.map(|h| h.min(window_height - 32.0));
    let ir = bern_surface::controls::modal(bern_surface::controls::ModalSpec {
        width: Some(clamped_w),
        height: clamped_h,
        cover,
    });
    let card = crate::surface::as_box(&ir)
        .map(|b| crate::surface::apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id("bern-modal")
        .occlude()
        .when(!cover, |el| el.max_h(px(window_height - 32.0)))
        .relative()
        .left(px(pose.x / scale))
        .top(px(pose.y / scale))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
    let top = c.win().title_bar.get() / scale;
    let inset = c.win().inset.get() / scale;
    // Cover the entire window (including unified/inline title-bar content) so
    // underlying chrome items are dimmed and cannot be clicked through, while
    // dismissing only on bubble-phase left clicks on the scrim so higher-priority
    // window caption buttons (priority 10) and close confirmations (usize::MAX)
    // can stop propagation without dismissing the modal.
    let scrim = div()
        .id("bern-modal-scrim")
        .occlude()
        .w(px(window_width))
        .h(px(window_height + top))
        .pt(px(top))
        .flex()
        .items_center()
        .justify_center()
        .bg(c.slot("dialog", "open", "scrim"))
        .opacity(pose.opacity)
        .on_any_mouse_down(move |event, _, cx| {
            cx.stop_propagation();
            if event.button == gpui::MouseButton::Left
                && let Some(dismiss) = &dismiss
            {
                dismiss(cx);
            }
        })
        .child(card.children(content));
    deferred(
        anchored()
            .position_mode(gpui::AnchoredPositionMode::Window)
            .position(point(px(inset), px(inset)))
            .child(scrim),
    )
    .with_priority(2)
    .into_any_element()
}

/// How a `SplitButton` shows.
#[derive(Clone, Default)]
pub struct SplitProps {
    pub icon: Option<&'static str>,
    pub shape: crate::look::Shape,
    pub height: Option<f32>,
    /// The accessible name of the part that opens the popover.
    pub more_label: String,
    pub shortcut: Option<String>,
}

/// `SplitButton`: a toggle, and beside it a part that shows `content` in a
/// popover.
pub fn split_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    model: crate::Model,
    props: SplitProps,
    content: impl FnOnce() -> Vec<El>,
) -> El {
    let mut content = Some(content);
    let mut once = || content.take().expect("split button content called once")();
    crate::kit::active().split_button(c, id, label, model, props, &mut once)
}

pub(crate) fn default_split_button(
    c: &Ctx,
    id: &'static str,
    label: String,
    model: crate::Model,
    props: SplitProps,
    content: &mut dyn FnMut() -> Vec<El>,
) -> El {
    let toggle = crate::controls::switch(
        c,
        id,
        label,
        model.clone(),
        crate::controls::SwitchProps {
            style: crate::controls::SwitchStyle::Button,
            shape: props.shape,
            height: props.height,
            icon: props.icon,
            ..Default::default()
        },
    );
    if let Some(shortcut) = props.shortcut.as_deref() {
        let c2 = c.without_recording();
        let flip: crate::ctx::Press = Rc::new(move |_| {
            let on = model.value(&c2) == crate::protocol::Value::Bool(true);
            model.set(&c2, crate::protocol::Value::Bool(!on));
        });
        crate::controls::register_shortcut(c, Some(shortcut), &flip);
    }
    let more = format!("{id}.more");
    let target = c.key(&more);
    let open = is_open(&target);
    let flip: crate::ctx::Press = {
        let target = target.clone();
        Rc::new(move |_| set_open(&target, !is_open(&target)))
    };
    c.list(Control {
        target: c.target(&more),
        window: c.win().id.clone(),
        role: "popover_button",
        label: props.more_label.clone(),
        value: Some(open.to_string()),
        enabled: c.enabled(),
        actions: Actions {
            activate: Some(Rc::clone(&flip)),
            ..Actions::default()
        },
    });
    let (height, _, _) = crate::look::metrics(None, props.shape);
    let height = props.height.unwrap_or(height);
    let split_ir = bern_surface::controls::split_button(bern_surface::controls::SplitButtonSpec {
        height,
        open,
    });
    let chevron_box = crate::surface::as_box(&split_ir)
        .and_then(|b| b.children.get(1))
        .and_then(crate::surface::as_box);
    let chevron = chevron_box
        .map(|b| crate::surface::apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(&more))
        .child(icons::icon(
            "chevron.down",
            12.0,
            c.slot("button.standard", "rest", "foreground"),
        ))
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            flip(cx)
        });
    div()
        .relative()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(2.0))
        .child(toggle)
        .child(chevron)
        .child(opener_place(&target))
        .when(open, |element| {
            let body = div()
                .flex()
                .flex_col()
                .min_h(px(0.0))
                .flex_shrink(1.0)
                .children(content());
            element.child(panel(c, &target, body))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popover_flips_above_when_bottom_room_is_tight() {
        let (above, max_h) = popover_placement(None, 680.0, 716.0, 38.0, 750.0);
        assert!(above, "bottom bar button should open upward");
        assert!(
            max_h <= 680.0 - 38.0 - POPOVER_GAP - POPOVER_MARGIN + 0.01,
            "max_h={max_h} must stay above opener"
        );
        assert!(max_h > 500.0);
    }

    #[test]
    fn popover_opens_below_when_enough_room_below() {
        let (above, max_h) = popover_placement(None, 220.0, 256.0, 38.0, 750.0);
        assert!(!above, "upper/middle button should open downward");
        assert!((max_h - (750.0 - 256.0 - POPOVER_GAP - POPOVER_MARGIN)).abs() < 0.01);
    }

    #[test]
    fn popover_respects_explicit_placement() {
        let (above, _) = popover_placement(Some("above"), 120.0, 156.0, 38.0, 750.0);
        assert!(above);
        let (above, _) = popover_placement(Some("below"), 680.0, 716.0, 38.0, 750.0);
        assert!(!above);
    }

    #[test]
    fn modal_props_accepts_generated_act_dismiss_closure() {
        let called = Rc::new(std::cell::Cell::new(false));
        let flag = Rc::clone(&called);
        let props = ModalProps {
            width: Some(420.0),
            dismiss: Some(crate::ctx::act(move |_: &Ctx| flag.set(true))),
            ..ModalProps::default()
        };
        assert!(props.dismiss.is_some());
    }
}
