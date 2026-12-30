//! High-frequency UI controls for the GPUI runtime:
//! `Tooltip`, `Banner`, `Disclosure`, `NumberInput`, and `Alert`.

use crate::controls::ButtonProps;
use crate::ctx::{Act, Ctx, Field, Model, Press};
use crate::icons;
use crate::session::{Actions, Control};
use crate::surface::{GpuiRenderer, apply_box, as_box};
use crate::{El, Prominence, Role, protocol::Value};
use bern_surface::Axis;
use bern_surface::controls::{
    AlertSpec, AvatarSpec, BadgeSpec, BadgeTone, BannerSeverity, BannerSpec, BottomSheetSpec,
    DatePickerSpec, DisclosureSpec, EmptyStateSpec, NumberInputSpec, RefreshableSpec,
    ReorderRowSpec, SplitPaneSpec, TimePickerSpec, TooltipSpec, TreeRowSpec, alert as ir_alert,
    avatar as ir_avatar, badge as ir_badge, banner as ir_banner, bottom_sheet as ir_bottom_sheet,
    date_picker as ir_date_picker, disclosure as ir_disclosure, empty_state as ir_empty_state,
    number_input as ir_number_input, refreshable as ir_refreshable, reorder_row as ir_reorder_row,
    split_pane as ir_split_pane, time_picker as ir_time_picker, tooltip as ir_tooltip,
    tree_row as ir_tree_row,
};
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Render, Window, anchored, canvas, deferred, div, point, px,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

thread_local! {
    static DISCLOSURE_OPEN: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
    static TREE_SELECTION: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
    static TREE_EXPANDED: RefCell<HashMap<String, Vec<Value>>> = RefCell::new(HashMap::new());
    static SPLIT_RATIO: RefCell<HashMap<String, f64>> = RefCell::new(HashMap::new());
    static SPLIT_DRAGGING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static SPLIT_BOUNDS: RefCell<HashMap<String, Bounds<Pixels>>> = RefCell::new(HashMap::new());
    static TOOLTIP_HOVERED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static TOOLTIP_EXPANDED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static TOOLTIP_GENERATIONS: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
    static TOOLTIP_BOUNDS: RefCell<HashMap<String, Bounds<Pixels>>> = RefCell::new(HashMap::new());
    static REORDER_DRAG: RefCell<Option<(String, usize, usize)>> = const { RefCell::new(None) };
    static TOOLTIPS_ENABLED: Cell<bool> = const { Cell::new(true) };
    #[cfg(all(test, feature = "test-support"))]
    static TOOLTIP_BUILD_COUNT: Cell<u64> = const { Cell::new(0) };
}

pub fn disclosure_open(key: &str) -> bool {
    DISCLOSURE_OPEN.with(|map| map.borrow().get(key).copied().unwrap_or(false))
}

pub fn set_disclosure_open(key: &str, open: bool) {
    DISCLOSURE_OPEN.with(|map| {
        map.borrow_mut().insert(key.to_string(), open);
    });
}

/// Global switch for GPUI tooltips. Disabling immediately dismisses any visible
/// tooltip and suppresses hover handling without changing layout.
pub fn set_tooltips_enabled(enabled: bool) {
    if TOOLTIPS_ENABLED.replace(enabled) == enabled {
        return;
    }
    if !enabled {
        TOOLTIP_HOVERED.with(|set| set.borrow_mut().clear());
        TOOLTIP_EXPANDED.with(|set| set.borrow_mut().clear());
        TOOLTIP_GENERATIONS.with(|map| map.borrow_mut().clear());
        TOOLTIP_BOUNDS.with(|map| map.borrow_mut().clear());
    }
    crate::host::redraw();
}

pub fn tooltips_enabled() -> bool {
    TOOLTIPS_ENABLED.with(Cell::get)
}

pub fn tooltip_is_hovered(target: &str) -> bool {
    TOOLTIP_HOVERED.with(|set| set.borrow().contains(target))
}

pub fn tooltip_is_expanded(target: &str) -> bool {
    TOOLTIP_EXPANDED.with(|set| set.borrow().contains(target))
}

pub fn tooltip_bounds(target: &str) -> Option<Bounds<Pixels>> {
    TOOLTIP_BOUNDS.with(|map| map.borrow().get(target).copied())
}

pub fn tooltip_record_bounds(target: String, bounds: Bounds<Pixels>) {
    TOOLTIP_BOUNDS.with(|map| {
        map.borrow_mut().insert(target, bounds);
    });
}

/// Update tooltip visibility for `target_hover`. The complete tooltip (title,
/// shortcut keys, and body) is revealed once after `delay_ms` and stays visible
/// while the pointer remains inside; there is no second expansion stage.
pub fn tooltip_handle_hover(
    target_hover: &str,
    inside: bool,
    _has_detail: bool,
    delay_ms: f64,
    cx: &mut App,
) {
    if !tooltips_enabled() {
        return;
    }
    let token = TOOLTIP_GENERATIONS.with(|gens| {
        let mut map = gens.borrow_mut();
        let entry = map.entry(target_hover.to_string()).or_insert(0);
        *entry = entry.wrapping_add(1);
        *entry
    });
    TOOLTIP_HOVERED.with(|set| {
        let mut set = set.borrow_mut();
        if inside {
            set.insert(target_hover.to_string());
        } else {
            set.remove(target_hover);
        }
    });
    let changed = TOOLTIP_EXPANDED.with(|set| {
        let mut set = set.borrow_mut();
        if inside && delay_ms <= 0.0 {
            set.insert(target_hover.to_string())
        } else {
            set.remove(target_hover)
        }
    });
    if inside && delay_ms > 0.0 {
        let show_key = target_hover.to_string();
        let dur = std::time::Duration::from_secs_f64(delay_ms / 1000.0);
        cx.spawn(async move |cx| {
            cx.background_executor().timer(dur).await;
            let still_valid = TOOLTIP_GENERATIONS
                .with(|gens| gens.borrow().get(&show_key).copied() == Some(token))
                && TOOLTIP_HOVERED.with(|set| set.borrow().contains(&show_key));
            if still_valid && TOOLTIP_EXPANDED.with(|set| set.borrow_mut().insert(show_key)) {
                cx.update(|_| crate::host::redraw());
            }
        })
        .detach();
    }
    if changed {
        crate::host::redraw();
    }
}

pub fn tooltip_handle_mouse_down(target_down: &str) {
    TOOLTIP_GENERATIONS.with(|gens| {
        let mut map = gens.borrow_mut();
        let entry = map.entry(target_down.to_string()).or_insert(0);
        *entry = entry.wrapping_add(1);
    });
    let hid = TOOLTIP_HOVERED.with(|set| set.borrow_mut().remove(target_down));
    let collapsed = TOOLTIP_EXPANDED.with(|set| set.borrow_mut().remove(target_down));
    if hid || collapsed {
        crate::host::redraw();
    }
}

pub fn tree_selection_get(key: &str) -> Option<Value> {
    TREE_SELECTION.with(|m| m.borrow().get(key).cloned())
}

pub fn tree_selection_set(key: &str, value: Value) {
    TREE_SELECTION.with(|m| {
        m.borrow_mut().insert(key.to_string(), value);
    });
}

pub fn tree_expanded_get(key: &str) -> Vec<Value> {
    TREE_EXPANDED.with(|m| m.borrow().get(key).cloned().unwrap_or_default())
}

pub fn tree_expanded_set(key: &str, values: Vec<Value>) {
    TREE_EXPANDED.with(|m| {
        m.borrow_mut().insert(key.to_string(), values);
    });
}

pub fn split_ratio_get(key: &str) -> f64 {
    SPLIT_RATIO.with(|m| m.borrow().get(key).copied().unwrap_or(0.5))
}

pub fn split_ratio_set(key: &str, ratio: f64) {
    SPLIT_RATIO.with(|m| {
        m.borrow_mut().insert(key.to_string(), ratio);
    });
}

pub fn split_is_dragging(key: &str) -> bool {
    SPLIT_DRAGGING.with(|s| s.borrow().contains(key))
}

pub fn split_set_dragging(key: &str, dragging: bool) {
    SPLIT_DRAGGING.with(|s| {
        let mut s = s.borrow_mut();
        if dragging {
            s.insert(key.to_string());
        } else {
            s.remove(key);
        }
    });
}

pub fn split_record_bounds(key: String, bounds: Bounds<Pixels>) {
    SPLIT_BOUNDS.with(|m| {
        m.borrow_mut().insert(key, bounds);
    });
}

pub fn split_bounds(key: &str) -> Option<Bounds<Pixels>> {
    SPLIT_BOUNDS.with(|m| m.borrow().get(key).copied())
}

pub fn reorder_active_drag(list_key: &str) -> Option<(usize, usize)> {
    REORDER_DRAG.with(|drag| {
        drag.borrow()
            .as_ref()
            .filter(|(k, _, _)| k == list_key)
            .map(|(_, from, over)| (*from, *over))
    })
}

pub fn reorder_start_drag(list_key: String, idx: usize) {
    REORDER_DRAG.with(|drag| {
        *drag.borrow_mut() = Some((list_key, idx, idx));
    });
    crate::host::redraw();
}

pub fn reorder_update_over(list_key: &str, idx: usize) {
    let changed = REORDER_DRAG.with(|drag| {
        let mut drag = drag.borrow_mut();
        if let Some((key, _, over)) = drag.as_mut()
            && key == list_key
            && *over != idx
        {
            *over = idx;
            return true;
        }
        false
    });
    if changed {
        crate::host::redraw();
    }
}

pub fn reorder_finish_drag(list_key: &str) -> Option<(usize, usize)> {
    REORDER_DRAG.with(|drag| {
        let mut drag = drag.borrow_mut();
        if drag.as_ref().is_some_and(|(key, _, _)| key == list_key) {
            drag.take().map(|(_, from, to)| (from, to))
        } else {
            None
        }
    })
}

pub fn reorder_cancel_drag(list_key: &str) {
    let cleared = REORDER_DRAG.with(|drag| {
        let mut drag = drag.borrow_mut();
        if drag.as_ref().is_some_and(|(key, _, _)| key == list_key) {
            drag.take().is_some()
        } else {
            false
        }
    });
    if cleared {
        crate::host::redraw();
    }
}

/// Properties of a `Tooltip`.
#[derive(Clone, Debug, Default)]
pub struct TooltipProps {
    pub content: String,
    pub keys: Option<String>,
    pub placement: Option<&'static str>,
    pub detail: Option<String>,
    pub detail_delay: Option<f64>,
}

pub fn format_shortcut_keys(spec: &str) -> String {
    let mut parts: Vec<&str> = spec
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let Some(raw_key) = parts.pop() else {
        return String::new();
    };
    let key_lower = raw_key.to_ascii_lowercase();
    let apple = cfg!(target_os = "macos");
    let key_label = match key_lower.as_str() {
        "space" => crate::text::tr("bern.shortcut.space"),
        "escape" => if apple { "⎋" } else { "Esc" }.to_string(),
        "return" | "enter" => if apple { "↩" } else { "Enter" }.to_string(),
        "tab" => if apple { "⇥" } else { "Tab" }.to_string(),
        "delete" | "backspace" => if apple { "⌫" } else { "Backspace" }.to_string(),
        "up" => "↑".to_string(),
        "down" => "↓".to_string(),
        "left" => "←".to_string(),
        "right" => "→".to_string(),
        "home" => if apple { "↖" } else { "Home" }.to_string(),
        "end" => if apple { "↘" } else { "End" }.to_string(),
        "pageup" => if apple { "⇞" } else { "PgUp" }.to_string(),
        "pagedown" => if apple { "⇟" } else { "PgDn" }.to_string(),
        _ => raw_key.to_uppercase(),
    };
    let lower_mods: Vec<String> = parts.iter().map(|m| m.to_ascii_lowercase()).collect();
    if apple {
        let mut out = String::new();
        for (name, glyph) in [("ctrl", "⌃"), ("alt", "⌥"), ("shift", "⇧"), ("cmd", "⌘")] {
            if lower_mods.iter().any(|m| m == name) {
                out.push_str(glyph);
            }
        }
        out.push_str(&key_label);
        out
    } else {
        let mut out = Vec::new();
        if lower_mods.iter().any(|m| m == "cmd" || m == "ctrl") {
            out.push("Ctrl".to_string());
        }
        if lower_mods.iter().any(|m| m == "alt") {
            out.push("Alt".to_string());
        }
        if lower_mods.iter().any(|m| m == "shift") {
            out.push("Shift".to_string());
        }
        out.push(key_label);
        out.join("+")
    }
}

struct TooltipBubble {
    c: Ctx,
    text: String,
    keys: Option<String>,
    detail: Option<String>,
}

impl TooltipBubble {
    fn view(&self) -> El {
        let ir = ir_tooltip(TooltipSpec {
            content: self.text.clone(),
            keys: self.keys.clone(),
            detail: self.detail.clone(),
        });
        GpuiRenderer::new(&self.c).render(&ir)
    }
}

struct EmptyTooltip;

impl Render for EmptyTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Render for TooltipBubble {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if !tooltips_enabled() {
            return div().into_any_element();
        }
        self.view()
    }
}

/// Single-stage tooltip card shared by every GPUI kit. The surface uses the
/// active theme's popup tokens so M3E and the default kit draw the same
/// dark/light popup surface, and `detail` is shown immediately with the title
/// after the configured hover delay.
pub fn standard_tooltip(c: &Ctx, key: &'static str, props: TooltipProps, child: El) -> El {
    let target_bounds = c.key(key);
    let bounds_probe = canvas(
        move |b, _, _| {
            tooltip_record_bounds(target_bounds.clone(), b);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0();
    if !tooltips_enabled() || c.has_pending_close() {
        return c
            .grow()
            .apply(div().id(c.element_id(key)).relative())
            .child(bounds_probe)
            .child(child)
            .into_any_element();
    }
    let formatted_keys = props
        .keys
        .as_deref()
        .map(format_shortcut_keys)
        .filter(|s| !s.is_empty());
    let detail = props.detail.filter(|d| !d.trim().is_empty());
    let delay_ms = props.detail_delay.unwrap_or(500.0).max(0.0);
    let bubble_c = c.clone();
    let text = props.content;
    let keys = formatted_keys;
    let tooltip_id = gpui::ElementId::Name(format!("{}|tooltip", c.key(key)).into());
    let build_tooltip = move |_: &mut Window, cx: &mut App| {
        if !tooltips_enabled() || bubble_c.has_pending_close() {
            return cx.new(|_| EmptyTooltip).into();
        }
        #[cfg(all(test, feature = "test-support"))]
        TOOLTIP_BUILD_COUNT.with(|count| count.set(count.get() + 1));
        let text = text.clone();
        let keys = keys.clone();
        let detail = detail.clone();
        let bubble_c = bubble_c.clone();
        cx.new(move |_| TooltipBubble {
            c: bubble_c,
            text,
            keys,
            detail,
        })
        .into()
    };
    // Some interactive children (for example MaterialButton in M3E) install a
    // `BlockMouseExceptScroll` hitbox. GPUI's hit test stops collecting hover
    // hitboxes at that control, so a tooltip attached to the ancestor wrapper
    // would never be considered hovered. Put the native tooltip on a
    // transparent overlay after the child so its normal hitbox sits above the
    // blocking control, while clicks and scrolling still reach the child.
    let placement = match props.placement {
        Some("above") => Some(gpui::TooltipPlacement::Above),
        Some("below") => Some(gpui::TooltipPlacement::Below),
        _ => None,
    };
    let mut overlay = div()
        .id(tooltip_id)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .tooltip(build_tooltip)
        .tooltip_show_delay(std::time::Duration::from_secs_f64(delay_ms / 1000.0));
    if let Some(placement) = placement {
        overlay = overlay.tooltip_placement(placement);
    }
    let wrapper = div()
        .id(c.element_id(key))
        .relative()
        .child(bounds_probe)
        .child(child)
        .child(overlay);
    c.grow().apply(wrapper).into_any_element()
}

/// Shared visual card for GPUI native controls that own their hover surface.
/// Mirrors the `Tooltip` IR: title, optional detail, popup surface/border, and
/// the same geometry as the generic component.
pub fn native_tooltip_card(
    title: impl Into<String>,
    detail: impl Into<String>,
    surface: gpui::Rgba,
    border: gpui::Rgba,
    text_primary: gpui::Rgba,
    text_secondary: gpui::Rgba,
) -> gpui::AnyElement {
    let title = title.into();
    let detail = detail.into();
    let has_detail = !detail.trim().is_empty();
    let mut card = div()
        .occlude()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .bg(surface)
        .border_1()
        .border_color(border)
        .shadow_md()
        .when(has_detail, |el| el.w(px(298.0)))
        .when(!has_detail, |el| el.max_w(px(298.0)))
        .child(
            div()
                .min_w(px(0.0))
                .text_size(px(12.0))
                .line_height(px(16.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(text_primary)
                .child(title),
        );
    if has_detail {
        card = card.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .text_size(px(11.5))
                .line_height(px(16.0))
                .text_color(text_secondary)
                .child(detail),
        );
    }
    card.into_any_element()
}

/// `Tooltip`: attaches a hover tooltip (with optional formatted shortcut keys,
/// `above` / `below` placement, and a directly shown `detail` body) to its
/// single child. `detail_delay` is the whole-tooltip reveal delay.
pub fn tooltip(c: &Ctx, key: &'static str, props: TooltipProps, child: El) -> El {
    crate::kit::active().tooltip(c, key, props, child)
}

pub(crate) fn default_tooltip(c: &Ctx, key: &'static str, props: TooltipProps, child: El) -> El {
    standard_tooltip(c, key, props, child)
}

pub struct BannerProps {
    pub id: Option<&'static str>,
    pub severity: &'static str,
    pub title: Option<String>,
    pub content: String,
    pub icon: Option<&'static str>,
    pub dismiss_label: Option<String>,
}

/// `Banner`: inline semantic status banner with optional title, actions and dismiss.
pub fn banner(c: &Ctx, props: BannerProps, dismiss: Option<Act>, actions: Vec<El>) -> El {
    crate::kit::active().banner(c, props, dismiss, actions)
}

pub(crate) fn default_banner(
    c: &Ctx,
    props: BannerProps,
    dismiss: Option<Act>,
    actions: Vec<El>,
) -> El {
    let has_actions = !actions.is_empty();
    let dismissible = dismiss.is_some();
    let ir = ir_banner(BannerSpec {
        severity: BannerSeverity::parse(props.severity),
        title: props.title,
        content: props.content.clone(),
        icon: props.icon,
        has_actions,
        dismissible,
    });
    let mut renderer = GpuiRenderer::new(c);
    if has_actions {
        let actions_row = div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .children(actions)
            .into_any_element();
        renderer = renderer.slot_one("actions", actions_row);
    }
    if let Some(on_dismiss) = dismiss {
        let close_label = props.dismiss_label.unwrap_or_else(|| props.content.clone());
        let c_run = c.clone();
        let run: Press = Rc::new(move |_| on_dismiss(&c_run));
        if let Some(id) = props.id {
            c.list(Control {
                target: c.target(id),
                window: c.win().id.clone(),
                role: "button",
                label: close_label,
                value: None,
                enabled: c.enabled(),
                actions: Actions {
                    activate: Some(Rc::clone(&run)),
                    ..Actions::default()
                },
            });
        }
        let hover = c.color("hover.overlay");
        let close_id = props.id.unwrap_or("banner.close");
        let close_btn = div()
            .id(c.element_id(close_id))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded(px(6.0))
            .hover(move |s| s.bg(hover))
            .child(icons::icon("xmark", 12.0, c.color("icon.secondary")))
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                run(cx);
            })
            .into_any_element();
        renderer = renderer.slot_one("dismiss", close_btn);
    }
    renderer.render(&ir)
}

/// `Disclosure`: collapsible header + content body.
pub fn disclosure(
    c: &Ctx,
    id: &'static str,
    label: String,
    icon: Option<&'static str>,
    model: Option<Model>,
    then: Option<Act>,
    children: impl FnOnce() -> Vec<El>,
) -> El {
    let mut children = Some(children);
    let mut once = || children.take().expect("disclosure children called once")();
    crate::kit::active().disclosure(c, id, label, icon, model, then, &mut once)
}

pub(crate) fn default_disclosure(
    c: &Ctx,
    id: &'static str,
    label: String,
    icon: Option<&'static str>,
    model: Option<Model>,
    then: Option<Act>,
    children: &mut dyn FnMut() -> Vec<El>,
) -> El {
    let key = c.key(id);
    let expanded = match &model {
        Some(m) => crate::value::truthy(&m.value(c)),
        None => disclosure_open(&key),
    };
    let set_open: Rc<dyn Fn(bool)> = {
        let c = c.clone();
        let key = key.clone();
        let model = model.clone();
        let then = then.clone();
        Rc::new(move |next: bool| {
            if let Some(m) = &model {
                if crate::value::truthy(&m.value(&c)) != next {
                    m.set(&c, Value::Bool(next));
                }
            } else if disclosure_open(&key) != next {
                set_disclosure_open(&key, next);
                if let Some(act) = &then {
                    act(&c);
                }
            }
        })
    };
    let toggle: Press = {
        let set_open = Rc::clone(&set_open);
        Rc::new(move |_| set_open(!expanded))
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "disclosure",
        label: label.clone(),
        value: Some(if expanded { "true" } else { "false" }.to_string()),
        enabled: c.enabled(),
        actions: Actions {
            activate: Some(Rc::clone(&toggle)),
            set_bool: Some(Rc::clone(&set_open)),
            ..Actions::default()
        },
    });
    let ir = ir_disclosure(DisclosureSpec {
        label: label.clone(),
        icon,
        expanded,
    });
    let root_box = as_box(&ir);
    let header_box = root_box.and_then(|b| b.children.first()).and_then(as_box);
    let body_box = root_box.and_then(|b| b.children.get(1)).and_then(as_box);
    let chevron = if expanded {
        "chevron.down"
    } else {
        "chevron.right"
    };
    let header = header_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(id))
        .child(icons::icon(chevron, 12.0, c.color("icon.secondary")))
        .children(icon.map(|ic| icons::icon(ic, 15.0, c.color("icon.primary"))))
        .child(
            div()
                .flex_1()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.color("text.primary"))
                .child(label),
        )
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            toggle(cx);
        });
    let mut col = root_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .child(header);
    if expanded {
        let body = body_box
            .map(|b| apply_box(c, div(), b))
            .unwrap_or_else(div)
            .children(children());
        col = col.child(body);
    }
    col.into_any_element()
}

pub struct NumberInputProps {
    pub label: String,
    pub label_hidden: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: f64,
    pub precision: u32,
    pub enabled: bool,
}

/// `NumberInput`: numeric field with `-` / `+` stepper buttons.
pub fn number_input(c: &Ctx, id: &'static str, props: NumberInputProps, model: Model) -> El {
    crate::kit::active().number_input(c, id, props, model)
}

pub(crate) fn default_number_input(
    c: &Ctx,
    id: &'static str,
    props: NumberInputProps,
    model: Model,
) -> El {
    let enabled = props.enabled && c.enabled();
    let prec = props.precision.min(6);
    let factor = 10_f64.powi(prec as i32);
    let min = props.min;
    let max = props.max;
    let step = props.step;
    let clamp_round = move |raw: f64| -> f64 {
        let mut v = raw;
        if let Some(lo) = min {
            v = v.max(lo);
        }
        if let Some(hi) = max {
            v = v.min(hi);
        }
        (v * factor).round() / factor
    };
    let current = clamp_round(crate::value::as_f64(&model.value(c)));
    let formatted = if prec == 0 {
        format!("{}", current.round() as i64)
    } else {
        format!("{current:.*}", prec as usize)
    };
    let commit: Rc<dyn Fn(f64)> = {
        let c = c.without_recording();
        let model = model.clone();
        Rc::new(move |raw: f64| {
            if !raw.is_finite() {
                return;
            }
            let next = clamp_round(raw);
            if (crate::value::as_f64(&model.value(&c)) - next).abs() > 1e-12 {
                model.set(&c, Value::Float(next));
            }
        })
    };
    let commit_edit = Rc::clone(&commit);
    let commit_num = Rc::clone(&commit);
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "number_input",
        label: props.label.clone(),
        value: Some(crate::value::number(current)),
        enabled,
        actions: Actions {
            edit: Some(Rc::new(move |text| {
                if let Ok(v) = text.trim().parse::<f64>() {
                    commit_edit(v);
                }
            })),
            set_number: Some(Rc::new(move |v| commit_num(v))),
            ..Actions::default()
        },
    });
    let can_dec = enabled && min.is_none_or(|lo| current > lo);
    let can_inc = enabled && max.is_none_or(|hi| current < hi);
    let ir = ir_number_input(NumberInputSpec {
        label: props.label.clone(),
        label_hidden: true,
        formatted: formatted.clone(),
        can_decrement: can_dec,
        can_increment: can_inc,
        enabled,
    });
    let group_box = as_box(&ir);
    let dec_box = group_box.and_then(|b| b.children.first()).and_then(as_box);
    let readout_node = group_box.and_then(|b| b.children.get(1));
    let inc_box = group_box.and_then(|b| b.children.get(2)).and_then(as_box);
    let dec_commit = Rc::clone(&commit);
    let inc_commit = Rc::clone(&commit);
    let dec_btn = dec_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(&format!("{id}.dec")))
        .when(can_dec, |el| {
            el.on_click(move |_, _, cx| {
                cx.stop_propagation();
                dec_commit(current - step);
            })
        })
        .child(icons::icon("minus", 12.0, c.color("icon.primary")));
    let inc_btn = inc_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(&format!("{id}.inc")))
        .when(can_inc, |el| {
            el.on_click(move |_, _, cx| {
                cx.stop_propagation();
                inc_commit(current + step);
            })
        })
        .child(icons::icon("plus", 12.0, c.color("icon.primary")));
    let readout = readout_node
        .map(|n| GpuiRenderer::new(c).render(n))
        .unwrap_or_else(|| div().child(formatted).into_any_element());
    let controls_row = group_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .child(dec_btn)
        .child(readout)
        .child(inc_btn);
    if props.label_hidden {
        return controls_row.into_any_element();
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(13.5))
                .text_color(c.color("text.primary"))
                .child(props.label),
        )
        .child(controls_row)
        .into_any_element()
}

pub struct AlertActionSpec {
    pub id: &'static str,
    pub label: String,
    pub role: &'static str,
    pub enabled: bool,
    pub action: Option<Act>,
}

/// `Alert`: modal confirmation dialog over a dimmed scrim.
pub fn alert(
    c: &Ctx,
    title: String,
    message: Option<String>,
    actions: Vec<AlertActionSpec>,
    dismiss: Option<Act>,
) -> El {
    crate::controls::mark_modal_open();
    crate::kit::active().alert(c, title, message, actions, dismiss)
}

pub(crate) fn default_alert(
    c: &Ctx,
    title: String,
    message: Option<String>,
    actions: Vec<AlertActionSpec>,
    dismiss: Option<Act>,
) -> El {
    let window_width = c.win().width.get();
    let window_height = c.win().height.get();
    let top = c.win().title_bar.get();
    let inset = c.win().inset.get();
    let buttons: Vec<El> = actions
        .into_iter()
        .map(|spec| {
            let (role, prominence) = match spec.role {
                "destructive" => (Role::Destructive, Prominence::Standard),
                "cancel" => (Role::Cancel, Prominence::Standard),
                _ => (Role::Normal, Prominence::Prominent),
            };
            crate::controls::button(
                c,
                spec.id,
                ButtonProps {
                    label: spec.label,
                    role,
                    prominence,
                    enabled: spec.enabled,
                    ..ButtonProps::default()
                },
                spec.action,
            )
        })
        .collect();
    let card_ir = ir_alert(AlertSpec {
        title,
        message,
        width: 380.0_f32.min((window_width - 32.0).max(220.0)),
    });
    let card_inner = GpuiRenderer::new(c)
        .slot("actions", buttons)
        .render(&card_ir);
    let card = div().id("bern-alert").occlude().child(card_inner);
    let c_dismiss = c.clone();
    let mut scrim = div()
        .id("bern-alert-scrim")
        .occlude()
        .w(px(window_width))
        .h(px(window_height + top))
        .pt(px(top))
        .flex()
        .items_center()
        .justify_center()
        .bg(c.slot("dialog", "open", "scrim"))
        .child(card);
    if let Some(on_dismiss) = dismiss {
        scrim = scrim.on_mouse_down(MouseButton::Left, move |_, _, _| on_dismiss(&c_dismiss));
    }
    deferred(
        anchored()
            .position_mode(gpui::AnchoredPositionMode::Window)
            .position(point(px(inset), px(inset)))
            .child(scrim),
    )
    .with_priority(3)
    .into_any_element()
}

pub fn date_ymd(value: &Value) -> (i64, i64, i64) {
    if let Value::Record(fields) = value
        && fields.len() >= 3
        && let (Value::Int(y), Value::Int(m), Value::Int(d)) = (&fields[0], &fields[1], &fields[2])
    {
        let y = if (1..=9999).contains(y) { *y } else { 2026 };
        let m = (*m).clamp(1, 12);
        let d = (*d).clamp(1, 31);
        return (y, m, d);
    }
    (2026, 1, 1)
}

pub fn date_value((y, m, d): (i64, i64, i64)) -> Value {
    Value::Record(vec![Value::Int(y), Value::Int(m), Value::Int(d)])
}

pub fn format_iso_date((y, m, d): (i64, i64, i64)) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 30,
    }
}

pub fn shift_date((mut y, mut m, mut d): (i64, i64, i64), delta: i64) -> (i64, i64, i64) {
    d += delta;
    while d > days_in_month(y, m) {
        d -= days_in_month(y, m);
        m += 1;
        if m > 12 {
            m = 1;
            y = (y + 1).min(9999);
        }
    }
    while d < 1 {
        m -= 1;
        if m < 1 {
            m = 12;
            y = (y - 1).max(1);
        }
        d += days_in_month(y, m);
    }
    (y, m, d)
}

pub fn parse_iso_date(raw: &str) -> Option<(i64, i64, i64)> {
    let mut parts = raw.trim().split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=9999).contains(&y) || !(1..=12).contains(&m) {
        return None;
    }
    let max_d = days_in_month(y, m);
    if !(1..=max_d).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

pub struct DatePickerProps {
    pub label: String,
    pub label_hidden: bool,
    pub min: Option<Value>,
    pub max: Option<Value>,
    pub enabled: bool,
}

/// `DatePicker`: calendar date stepper and ISO date editor.
pub fn date_picker(c: &Ctx, id: &'static str, props: DatePickerProps, model: Model) -> El {
    crate::kit::active().date_picker(c, id, props, model)
}

pub(crate) fn default_date_picker(
    c: &Ctx,
    id: &'static str,
    props: DatePickerProps,
    model: Model,
) -> El {
    let enabled = props.enabled && c.enabled();
    let min_ymd = props.min.as_ref().map(date_ymd);
    let max_ymd = props.max.as_ref().map(date_ymd);
    let clamp = move |mut ymd: (i64, i64, i64)| -> (i64, i64, i64) {
        if let Some(lo) = min_ymd
            && ymd < lo
        {
            ymd = lo;
        }
        if let Some(hi) = max_ymd
            && ymd > hi
        {
            ymd = hi;
        }
        ymd
    };
    let current = clamp(date_ymd(&model.value(c)));
    let c_edit = c.without_recording();
    let m_edit = model.clone();
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "date_picker",
        label: props.label.clone(),
        value: Some(format_iso_date(current)),
        enabled,
        actions: Actions {
            edit: Some(Rc::new(move |text| {
                if let Some(parsed) = parse_iso_date(&text) {
                    let next = clamp(parsed);
                    m_edit.set(&c_edit, date_value(next));
                }
            })),
            ..Actions::default()
        },
    });
    let formatted = format_iso_date(current);
    let ir = ir_date_picker(DatePickerSpec {
        label: props.label.clone(),
        label_hidden: true,
        formatted: formatted.clone(),
        enabled,
    });
    let group_box = as_box(&ir);
    let dec_box = group_box.and_then(|b| b.children.first()).and_then(as_box);
    let readout_node = group_box.and_then(|b| b.children.get(1));
    let inc_box = group_box.and_then(|b| b.children.get(2)).and_then(as_box);
    let c_dec = c.without_recording();
    let m_dec = model.clone();
    let dec = dec_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(&format!("{id}.prev")))
        .child(icons::icon("chevron.left", 12.0, c.color("icon.primary")))
        .when(enabled, |el| {
            el.on_click(move |_, _, cx| {
                cx.stop_propagation();
                let next = clamp(shift_date(current, -1));
                m_dec.set(&c_dec, date_value(next));
            })
        });
    let c_inc = c.without_recording();
    let m_inc = model.clone();
    let inc = inc_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(&format!("{id}.next")))
        .child(icons::icon("chevron.right", 12.0, c.color("icon.primary")))
        .when(enabled, |el| {
            el.on_click(move |_, _, cx| {
                cx.stop_propagation();
                let next = clamp(shift_date(current, 1));
                m_inc.set(&c_inc, date_value(next));
            })
        });
    let readout = readout_node
        .map(|n| GpuiRenderer::new(c).render(n))
        .unwrap_or_else(|| div().child(formatted).into_any_element());
    let controls_row = group_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .child(dec)
        .child(readout)
        .child(inc);
    if props.label_hidden {
        return controls_row.into_any_element();
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(13.5))
                .text_color(c.color("text.primary"))
                .child(props.label),
        )
        .child(controls_row)
        .into_any_element()
}

pub fn clamp_time_minutes(raw: f64, lo: f64, hi: f64, step: f64) -> f64 {
    if !raw.is_finite() {
        return lo;
    }
    let s = step.round().max(1.0);
    let clamped = raw.clamp(lo, hi);
    let snapped = lo + ((clamped - lo) / s).round() * s;
    snapped.round().clamp(lo, hi)
}

pub fn format_time_minutes(mins: f64) -> String {
    let total = if mins.is_finite() {
        mins.round().clamp(0.0, 1439.0) as i32
    } else {
        0
    };
    format!("{:02}:{:02}", total / 60, total % 60)
}

pub fn parse_time_minutes(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if let Some((h, m)) = trimmed.split_once(':') {
        let hh: i32 = h.trim().parse().ok()?;
        let mm: i32 = m.trim().parse().ok()?;
        if (0..=23).contains(&hh) && (0..=59).contains(&mm) {
            return Some(f64::from(hh * 60 + mm));
        }
    }
    trimmed.parse::<f64>().ok().filter(|v| v.is_finite())
}

pub struct TimePickerProps {
    pub label: String,
    pub label_hidden: bool,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub enabled: bool,
}

/// `TimePicker`: time-of-day stepper storing minutes since midnight (0..=1439).
pub fn time_picker(c: &Ctx, id: &'static str, props: TimePickerProps, model: Model) -> El {
    crate::kit::active().time_picker(c, id, props, model)
}

pub(crate) fn default_time_picker(
    c: &Ctx,
    id: &'static str,
    props: TimePickerProps,
    model: Model,
) -> El {
    let enabled = props.enabled && c.enabled();
    let lo = props.min.clamp(0.0, 1439.0);
    let hi = props.max.clamp(lo, 1439.0);
    let step = props.step.round().clamp(1.0, 60.0);
    let current = clamp_time_minutes(crate::value::as_f64(&model.value(c)), lo, hi, step);
    let c_edit = c.without_recording();
    let m_edit = model.clone();
    let c_num = c.without_recording();
    let m_num = model.clone();
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "time_picker",
        label: props.label.clone(),
        value: Some(format_time_minutes(current)),
        enabled,
        actions: Actions {
            edit: Some(Rc::new(move |text| {
                if let Some(mins) = parse_time_minutes(&text) {
                    m_edit.set(
                        &c_edit,
                        Value::Float(clamp_time_minutes(mins, lo, hi, step)),
                    );
                }
            })),
            set_number: Some(Rc::new(move |v| {
                if v.is_finite() {
                    m_num.set(&c_num, Value::Float(clamp_time_minutes(v, lo, hi, step)));
                }
            })),
            ..Actions::default()
        },
    });
    let formatted = format_time_minutes(current);
    let ir = ir_time_picker(TimePickerSpec {
        label: props.label.clone(),
        label_hidden: true,
        formatted: formatted.clone(),
        enabled,
    });
    let group_box = as_box(&ir);
    let dec_box = group_box.and_then(|b| b.children.first()).and_then(as_box);
    let readout_node = group_box.and_then(|b| b.children.get(1));
    let inc_box = group_box.and_then(|b| b.children.get(2)).and_then(as_box);
    let c_dec = c.without_recording();
    let m_dec = model.clone();
    let dec = dec_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(&format!("{id}.dec")))
        .child(icons::icon("minus", 12.0, c.color("icon.primary")))
        .when(enabled, |el| {
            el.on_click(move |_, _, cx| {
                cx.stop_propagation();
                m_dec.set(
                    &c_dec,
                    Value::Float(clamp_time_minutes(current - step, lo, hi, step)),
                );
            })
        });
    let c_inc = c.without_recording();
    let m_inc = model.clone();
    let inc = inc_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(&format!("{id}.inc")))
        .child(icons::icon("plus", 12.0, c.color("icon.primary")))
        .when(enabled, |el| {
            el.on_click(move |_, _, cx| {
                cx.stop_propagation();
                m_inc.set(
                    &c_inc,
                    Value::Float(clamp_time_minutes(current + step, lo, hi, step)),
                );
            })
        });
    let readout = readout_node
        .map(|n| GpuiRenderer::new(c).render(n))
        .unwrap_or_else(|| div().child(formatted).into_any_element());
    let controls_row = group_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .child(dec)
        .child(readout)
        .child(inc);
    if props.label_hidden {
        return controls_row.into_any_element();
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(13.5))
                .text_color(c.color("text.primary"))
                .child(props.label),
        )
        .child(controls_row)
        .into_any_element()
}

/// `EmptyState`: centered placeholder view with icon, title, message, and actions.
pub fn empty_state(
    c: &Ctx,
    title: String,
    message: Option<String>,
    icon: Option<&'static str>,
    actions: Vec<El>,
) -> El {
    crate::kit::active().empty_state(c, title, message, icon, actions)
}

pub(crate) fn default_empty_state(
    c: &Ctx,
    title: String,
    message: Option<String>,
    icon: Option<&'static str>,
    actions: Vec<El>,
) -> El {
    let ir = ir_empty_state(EmptyStateSpec {
        title,
        message,
        icon,
        has_actions: !actions.is_empty(),
    });
    GpuiRenderer::new(c).slot("actions", actions).render(&ir)
}

/// `Badge`: compact semantic status capsule.
pub fn badge(c: &Ctx, content: String, tone: &'static str, icon: Option<&'static str>) -> El {
    crate::kit::active().badge(c, content, tone, icon)
}

pub(crate) fn default_badge(
    c: &Ctx,
    content: String,
    tone: &'static str,
    icon: Option<&'static str>,
) -> El {
    let ir = ir_badge(BadgeSpec {
        content,
        tone: BadgeTone::parse(tone),
        icon,
    });
    GpuiRenderer::new(c).render(&ir)
}

pub struct AvatarProps {
    pub label: String,
    pub resource: Option<&'static str>,
    pub url: Option<String>,
    pub size: f32,
    pub rounded: bool,
}

/// `Avatar`: circular or rounded avatar with optional image and initials fallback.
pub fn avatar(c: &Ctx, props: AvatarProps) -> El {
    crate::kit::active().avatar(c, props)
}

pub(crate) fn default_avatar(c: &Ctx, props: AvatarProps) -> El {
    let side = props.size.max(8.0);
    let radius = if props.rounded {
        (side * 0.22).max(4.0)
    } else {
        side * 0.5
    };
    let image_el: Option<El> = if let Some(res) = props.resource {
        Some(
            div()
                .absolute()
                .inset_0()
                .child(crate::content::image(
                    c,
                    res,
                    None,
                    Some(side),
                    Some(side),
                    Some(radius),
                    crate::content::Fit::Cover,
                    false,
                    None,
                    None,
                    None,
                    false,
                    None,
                    "avatar.image",
                ))
                .into_any_element(),
        )
    } else {
        props.url.filter(|u| !u.is_empty()).map(|url| {
            div()
                .absolute()
                .inset_0()
                .child(crate::content::image_url(
                    c,
                    url,
                    Some(side),
                    Some(side),
                    Some(radius),
                    crate::content::Fit::Cover,
                    false,
                    None,
                    None,
                    false,
                    None,
                    "avatar.image",
                ))
                .into_any_element()
        })
    };
    let ir = ir_avatar(AvatarSpec {
        label: props.label,
        size: side,
        rounded: props.rounded,
        has_image: image_el.is_some(),
    });
    let mut renderer = GpuiRenderer::new(c);
    if let Some(img) = image_el {
        renderer = renderer.slot_one("image", img);
    }
    renderer.render(&ir)
}

pub struct TreeViewProps {
    pub label: String,
    pub key_field: usize,
    pub parent_field: usize,
    pub selection: Option<Field>,
    pub expanded: Option<Field>,
}

/// `TreeView`: hierarchical expandable tree with selection and keyboard/CLI support.
pub fn tree_view(
    c: &Ctx,
    id: &'static str,
    props: TreeViewProps,
    items: Vec<Value>,
    row: &dyn Fn(&Ctx, Value) -> El,
    action: Option<Act>,
) -> El {
    crate::kit::active().tree_view(c, id, props, items, row, action)
}

pub(crate) fn default_tree_view(
    c: &Ctx,
    id: &'static str,
    props: TreeViewProps,
    items: Vec<Value>,
    row: &dyn Fn(&Ctx, Value) -> El,
    action: Option<Act>,
) -> El {
    let store_key = c.key(id);
    let key_of = |item: &Value| crate::value::at(item.clone(), &[props.key_field]);
    let parent_of =
        |item: &Value| crate::value::some(crate::value::at(item.clone(), &[props.parent_field]));

    let selected_val: Option<Value> = match props.selection {
        Some(f) => {
            let v = c.read(f);
            if matches!(v, Value::Unit) {
                None
            } else {
                Some(v)
            }
        }
        None => TREE_SELECTION.with(|m| m.borrow().get(&store_key).cloned()),
    };
    let expanded_list: Vec<Value> = match props.expanded {
        Some(f) => crate::value::as_list(c.read(f)),
        None => TREE_EXPANDED.with(|m| m.borrow().get(&store_key).cloned().unwrap_or_default()),
    };
    let expanded_keys: HashSet<String> = expanded_list.iter().map(crate::value::key_text).collect();

    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (idx, item) in items.iter().enumerate() {
        by_key.insert(crate::value::key_text(&key_of(item)), idx);
    }
    let mut children_of: HashMap<String, Vec<usize>> = HashMap::new();
    let mut roots: Vec<usize> = Vec::new();
    for (idx, item) in items.iter().enumerate() {
        match parent_of(item) {
            Some(pid) => {
                let pk = crate::value::key_text(&pid);
                if by_key.contains_key(&pk) {
                    children_of.entry(pk).or_default().push(idx);
                } else {
                    roots.push(idx);
                }
            }
            None => roots.push(idx),
        }
    }

    struct FlatRow {
        idx: usize,
        key: Value,
        key_text: String,
        depth: usize,
        has_children: bool,
        open: bool,
    }
    #[allow(clippy::too_many_arguments)]
    fn walk(
        idx: usize,
        depth: usize,
        items: &[Value],
        key_field: usize,
        children_of: &HashMap<String, Vec<usize>>,
        expanded_keys: &HashSet<String>,
        visited: &mut HashSet<String>,
        out: &mut Vec<FlatRow>,
    ) {
        let key = crate::value::at(items[idx].clone(), &[key_field]);
        let kt = crate::value::key_text(&key);
        if !visited.insert(kt.clone()) {
            return;
        }
        let kids = children_of.get(&kt);
        let has_children = kids.is_some_and(|k| !k.is_empty());
        let open = has_children && expanded_keys.contains(&kt);
        out.push(FlatRow {
            idx,
            key,
            key_text: kt.clone(),
            depth,
            has_children,
            open,
        });
        if open && let Some(kids) = kids {
            for &kid in kids {
                walk(
                    kid,
                    depth + 1,
                    items,
                    key_field,
                    children_of,
                    expanded_keys,
                    visited,
                    out,
                );
            }
        }
    }
    let mut flat = Vec::new();
    let mut visited = HashSet::new();
    for root_idx in roots {
        walk(
            root_idx,
            0,
            &items,
            props.key_field,
            &children_of,
            &expanded_keys,
            &mut visited,
            &mut flat,
        );
    }

    let select_key: Rc<dyn Fn(Value)> = {
        let c = c.clone();
        let store_key = store_key.clone();
        let sel_field = props.selection;
        Rc::new(move |k: Value| {
            if let Some(f) = sel_field {
                c.write(f, k);
            } else {
                TREE_SELECTION.with(|m| {
                    m.borrow_mut().insert(store_key.clone(), k);
                });
                crate::host::redraw();
            }
        })
    };
    let toggle_expand: Rc<dyn Fn(Value)> = {
        let c = c.clone();
        let store_key = store_key.clone();
        let exp_field = props.expanded;
        Rc::new(move |k: Value| {
            let kt = crate::value::key_text(&k);
            let mut cur = match exp_field {
                Some(f) => crate::value::as_list(c.read(f)),
                None => {
                    TREE_EXPANDED.with(|m| m.borrow().get(&store_key).cloned().unwrap_or_default())
                }
            };
            if let Some(pos) = cur.iter().position(|v| crate::value::key_text(v) == kt) {
                cur.remove(pos);
            } else {
                cur.push(k);
            }
            if let Some(f) = exp_field {
                c.write(f, Value::List(cur));
            } else {
                TREE_EXPANDED.with(|m| {
                    m.borrow_mut().insert(store_key.clone(), cur);
                });
                crate::host::redraw();
            }
        })
    };

    let key_lookup: Vec<(String, Value)> = items
        .iter()
        .map(|item| {
            let k = key_of(item);
            (crate::value::key_text(&k), k)
        })
        .collect();
    let cli_select = {
        let lookup = key_lookup.clone();
        let select_key = Rc::clone(&select_key);
        Rc::new(move |text: &str| {
            let wanted = text.trim();
            if let Some((_, k)) = lookup.iter().find(|(kt, _)| kt == wanted) {
                select_key(k.clone());
                true
            } else {
                false
            }
        })
    };
    let cli_edit = {
        let lookup = key_lookup;
        let toggle_expand = Rc::clone(&toggle_expand);
        Rc::new(move |text: String| {
            let wanted = text.trim();
            if let Some((_, k)) = lookup.iter().find(|(kt, _)| kt == wanted) {
                toggle_expand(k.clone());
            }
        })
    };
    let cli_activate = action.as_ref().map(|act| {
        let act = Rc::clone(act);
        let c = c.clone();
        Rc::new(move |_: &mut App| act(&c)) as Press
    });

    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "tree_view",
        label: props.label,
        value: selected_val.as_ref().map(crate::value::key_text),
        enabled: c.enabled(),
        actions: Actions {
            activate: cli_activate,
            select: Some(cli_select),
            edit: Some(cli_edit),
            ..Actions::default()
        },
    });

    let hover = c.color("hover.overlay");
    let selected_text = selected_val.as_ref().map(crate::value::key_text);
    let mut rows_els: Vec<El> = Vec::with_capacity(flat.len());
    for entry in flat {
        let is_selected = selected_text.as_deref() == Some(entry.key_text.as_str());
        let row_ctx = c.with_key(entry.key_text.clone());
        let content = row(&row_ctx, items[entry.idx].clone());
        let chevron: El = if entry.has_children {
            let k_toggle = entry.key.clone();
            let toggle = Rc::clone(&toggle_expand);
            div()
                .id(c.element_id(&format!("{id}.toggle.{}", entry.key_text)))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(20.0))
                .rounded(px(4.0))
                .hover(move |s| s.bg(hover))
                .child(icons::icon(
                    if entry.open {
                        "chevron.down"
                    } else {
                        "chevron.right"
                    },
                    12.0,
                    c.color("icon.secondary"),
                ))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    toggle(k_toggle.clone());
                })
                .into_any_element()
        } else {
            div().flex_none().size(px(20.0)).into_any_element()
        };
        let k_sel = entry.key.clone();
        let select = Rc::clone(&select_key);
        let row_act = action.clone();
        let c_act = c.clone();
        let row_ir = ir_tree_row(TreeRowSpec {
            depth: entry.depth,
            has_children: entry.has_children,
            expanded: entry.open,
            selected: is_selected,
        });
        let row_div = as_box(&row_ir)
            .map(|b| apply_box(c, div(), b))
            .unwrap_or_else(div)
            .id(c.element_id(&format!("{id}.row.{}", entry.key_text)))
            .child(chevron)
            .child(div().flex_1().min_w(px(0.0)).child(content))
            .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                select(k_sel.clone());
                if event.click_count >= 2
                    && let Some(act) = &row_act
                {
                    act(&c_act);
                }
            });
        rows_els.push(row_div.into_any_element());
    }
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(2.0))
        .children(rows_els)
        .into_any_element()
}

pub struct SplitPaneProps {
    pub id: Option<&'static str>,
    pub vertical: bool,
    pub ratio: Option<Field>,
    pub min_first: f32,
    pub min_second: f32,
}

/// `SplitPane`: resizable two-pane split container with draggable divider.
pub fn split_pane(c: &Ctx, key: &'static str, props: SplitPaneProps, first: El, second: El) -> El {
    crate::kit::active().split_pane(c, key, props, first, second)
}

pub(crate) fn default_split_pane(
    c: &Ctx,
    key: &'static str,
    props: SplitPaneProps,
    first: El,
    second: El,
) -> El {
    let store_key = c.key(props.id.unwrap_or(key));
    let clamp_ratio = |raw: f64, total: f64| -> f64 {
        let mut r = if raw.is_finite() { raw } else { 0.5 };
        let mut lo = 0.05_f64;
        let mut hi = 0.95_f64;
        let min_a = f64::from(props.min_first.max(0.0));
        let min_b = f64::from(props.min_second.max(0.0));
        let min_sum = min_a + min_b;
        if total > 0.0 {
            if total > min_sum {
                lo = (min_a / total).clamp(0.05, 0.90);
                hi = (1.0 - min_b / total).clamp(0.05, 0.95).max(lo);
            } else if min_sum > 0.0 {
                let share = (min_a / min_sum).clamp(0.05, 0.95);
                lo = share;
                hi = share;
            }
        }
        r = r.clamp(lo, hi);
        r
    };
    let measured_usable = SPLIT_BOUNDS
        .with(|m| {
            m.borrow().get(&store_key).map(|b| {
                let total = if props.vertical {
                    f64::from(b.size.height)
                } else {
                    f64::from(b.size.width)
                };
                if total > 1.0 {
                    (total - 8.0).max(1.0)
                } else {
                    0.0
                }
            })
        })
        .unwrap_or(0.0);
    let current = match props.ratio {
        Some(f) => clamp_ratio(crate::value::as_f64(&c.read(f)), measured_usable),
        None => clamp_ratio(
            SPLIT_RATIO.with(|m| m.borrow().get(&store_key).copied().unwrap_or(0.5)),
            measured_usable,
        ),
    };
    let write_ratio: Rc<dyn Fn(f64)> = {
        let c = c.clone();
        let store_key = store_key.clone();
        let field = props.ratio;
        Rc::new(move |next: f64| {
            if let Some(f) = field {
                c.write(f, Value::Float(next));
            } else {
                SPLIT_RATIO.with(|m| {
                    m.borrow_mut().insert(store_key.clone(), next);
                });
                crate::host::redraw();
            }
        })
    };
    if let Some(id) = props.id {
        let write_cli = Rc::clone(&write_ratio);
        let min_first = props.min_first;
        let min_second = props.min_second;
        c.list(Control {
            target: c.target(id),
            window: c.win().id.clone(),
            role: "split_pane",
            label: id.to_string(),
            value: Some(format!("{current:.4}")),
            enabled: c.enabled(),
            actions: Actions {
                set_number: Some(Rc::new(move |v| {
                    if v.is_finite() {
                        let _ = (min_first, min_second);
                        write_cli(v.clamp(0.05, 0.95));
                    }
                })),
                ..Actions::default()
            },
        });
    }

    let key_measure = store_key.clone();
    let key_down = store_key.clone();
    let key_move = store_key.clone();
    let key_up = store_key.clone();
    let key_up_out = store_key.clone();
    let write_move = Rc::clone(&write_ratio);
    let vertical = props.vertical;
    let min_first = props.min_first;
    let min_second = props.min_second;

    let ratio_at = move |pos: gpui::Point<Pixels>, b: Bounds<Pixels>| -> f64 {
        let total = if vertical {
            f64::from(b.size.height)
        } else {
            f64::from(b.size.width)
        };
        if total <= 1.0 {
            return current;
        }
        let usable = (total - 8.0).max(1.0);
        let offset = (if vertical {
            f64::from(pos.y - b.origin.y)
        } else {
            f64::from(pos.x - b.origin.x)
        }) - 4.0;
        let min_a = f64::from(min_first.max(0.0));
        let min_b = f64::from(min_second.max(0.0));
        let min_sum = min_a + min_b;
        let (lo, hi) = if usable > min_sum {
            let lo = (min_a / usable).clamp(0.05, 0.90);
            let hi = (1.0 - min_b / usable).clamp(0.05, 0.95).max(lo);
            (lo, hi)
        } else if min_sum > 0.0 {
            let share = (min_a / min_sum).clamp(0.05, 0.95);
            (share, share)
        } else {
            (0.05, 0.95)
        };
        (offset / usable).clamp(lo, hi)
    };

    let sp_ir = ir_split_pane(SplitPaneSpec {
        axis: if vertical {
            Axis::Vertical
        } else {
            Axis::Horizontal
        },
        ratio: current as f32,
        min_first: props.min_first.max(0.0),
        min_second: props.min_second.max(0.0),
    });
    let sp_box = as_box(&sp_ir);
    let handle_box = sp_box.and_then(|b| b.children.get(1)).and_then(as_box);
    let rule_node = handle_box.and_then(|b| b.children.first());
    let handle = handle_box
        .map(|b| apply_box(c, div(), b))
        .unwrap_or_else(div)
        .id(c.element_id(&format!("{key}.handle")))
        .children(rule_node.map(|n| GpuiRenderer::new(c).render(n)))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            cx.stop_propagation();
            SPLIT_DRAGGING.with(|s| {
                s.borrow_mut().insert(key_down.clone());
            });
        });

    let ratio_a = (current as f32).clamp(0.05, 0.95);
    let ratio_b = 1.0 - ratio_a;
    let raw_min_a = props.min_first.max(0.0);
    let raw_min_b = props.min_second.max(0.0);
    let raw_min_sum = raw_min_a + raw_min_b;
    let (eff_min_first, eff_min_second) =
        if measured_usable > 0.0 && (measured_usable as f32) < raw_min_sum && raw_min_sum > 0.0 {
            let u = measured_usable as f32;
            (
                (u * (raw_min_a / raw_min_sum)).max(0.0),
                (u * (raw_min_b / raw_min_sum)).max(0.0),
            )
        } else {
            (raw_min_a, raw_min_b)
        };

    let mut pane_a = div()
        .flex()
        .flex_col()
        .flex_basis(px(0.0))
        .flex_shrink(1.0)
        .overflow_hidden()
        .when(vertical, |el| {
            el.w_full().min_w(px(0.0)).min_h(px(eff_min_first))
        })
        .when(!vertical, |el| {
            el.h_full().min_h(px(0.0)).min_w(px(eff_min_first))
        })
        .child(first);
    pane_a.style().flex_grow = Some(ratio_a);

    let mut pane_b = div()
        .flex()
        .flex_col()
        .flex_basis(px(0.0))
        .flex_shrink(1.0)
        .overflow_hidden()
        .when(vertical, |el| {
            el.w_full().min_w(px(0.0)).min_h(px(eff_min_second))
        })
        .when(!vertical, |el| {
            el.h_full().min_h(px(0.0)).min_w(px(eff_min_second))
        })
        .child(second);
    pane_b.style().flex_grow = Some(ratio_b);

    let element = div()
        .id(c.element_id(key))
        .relative()
        .flex()
        .when(vertical, |el| el.flex_col())
        .when(!vertical, |el| el.flex_row())
        .size_full()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .child(
            canvas(
                move |b, _, _| {
                    let changed = SPLIT_BOUNDS.with(|m| {
                        let prev = m.borrow_mut().insert(key_measure.clone(), b);
                        match prev {
                            Some(old) => {
                                let old_len = if vertical {
                                    f32::from(old.size.height)
                                } else {
                                    f32::from(old.size.width)
                                };
                                let new_len = if vertical {
                                    f32::from(b.size.height)
                                } else {
                                    f32::from(b.size.width)
                                };
                                (new_len - old_len).abs() > 0.5
                            }
                            None => true,
                        }
                    });
                    if changed {
                        crate::host::redraw();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .child(pane_a)
        .child(handle)
        .child(pane_b)
        .on_mouse_move(move |event: &MouseMoveEvent, _, _| {
            let is_dragging = SPLIT_DRAGGING.with(|s| s.borrow().contains(&key_move));
            if !is_dragging {
                return;
            }
            if event.pressed_button != Some(MouseButton::Left) {
                SPLIT_DRAGGING.with(|s| {
                    s.borrow_mut().remove(&key_move);
                });
                return;
            }
            if let Some(b) = SPLIT_BOUNDS.with(|m| m.borrow().get(&key_move).copied()) {
                write_move(ratio_at(event.position, b));
            }
        })
        .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, _| {
            SPLIT_DRAGGING.with(|s| {
                s.borrow_mut().remove(&key_up);
            });
        })
        .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, _, _| {
            SPLIT_DRAGGING.with(|s| {
                s.borrow_mut().remove(&key_up_out);
            });
        });
    c.grow().apply(element).into_any_element()
}

pub struct ReorderableProps {
    pub label: String,
    pub key_field: usize,
    pub from: Field,
    pub to: Field,
    pub move_buttons: bool,
}

/// `Reorderable`: reorderable vertical list with pointer drag-to-reorder,
/// move up/down buttons, horizontal row content (`Spacer`-aware), and CLI `edit("from:to")`.
pub fn reorderable(
    c: &Ctx,
    id: &'static str,
    props: ReorderableProps,
    items: Vec<Value>,
    row: &dyn Fn(&Ctx, Value) -> Vec<El>,
    on_move: Option<Act>,
) -> El {
    crate::kit::active().reorderable(c, id, props, items, row, on_move)
}

pub(crate) fn default_reorderable(
    c: &Ctx,
    id: &'static str,
    props: ReorderableProps,
    items: Vec<Value>,
    row: &dyn Fn(&Ctx, Value) -> Vec<El>,
    on_move: Option<Act>,
) -> El {
    let list_key = c.key(id);
    let count = items.len();
    let commit_move: Rc<dyn Fn(usize, usize)> = {
        let c = c.clone();
        let from = props.from;
        let to = props.to;
        let on_move = on_move.clone();
        Rc::new(move |src: usize, dst: usize| {
            if src >= count || dst >= count || src == dst {
                return;
            }
            c.write(from, Value::Int(src as i64));
            c.write(to, Value::Int(dst as i64));
            if let Some(act) = &on_move {
                act(&c);
            }
        })
    };
    let cli_edit = {
        let commit = Rc::clone(&commit_move);
        Rc::new(move |text: String| {
            let trimmed = text.trim();
            let parts: Vec<&str> = trimmed
                .split([':', ',', '-', '>'])
                .filter(|s| !s.is_empty())
                .collect();
            if parts.len() == 2
                && let (Ok(src), Ok(dst)) = (parts[0].trim().parse(), parts[1].trim().parse())
            {
                commit(src, dst);
            }
        })
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "reorderable",
        label: props.label,
        value: Some(count.to_string()),
        enabled: c.enabled(),
        actions: Actions {
            edit: Some(cli_edit),
            ..Actions::default()
        },
    });

    let active_drag = REORDER_DRAG.with(|drag| {
        drag.borrow()
            .as_ref()
            .filter(|(k, _, _)| *k == list_key)
            .map(|(_, from, over)| (*from, *over))
    });
    let hover = c.color("hover.overlay");
    let mut rows_els: Vec<El> = Vec::with_capacity(count);
    for (idx, item) in items.into_iter().enumerate() {
        let kt = crate::value::key_text(&crate::value::at(item.clone(), &[props.key_field]));
        let row_ctx = c.with_key(kt.clone());
        let content = row(&row_ctx, item);
        let actions = props.move_buttons.then(|| {
            let can_up = idx > 0;
            let can_down = idx + 1 < count;
            let commit_up = Rc::clone(&commit_move);
            let commit_down = Rc::clone(&commit_move);
            let up_btn = div()
                .id(c.element_id(&format!("{id}.up.{kt}")))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .rounded(px(5.0))
                .child(icons::icon("chevron.up", 12.0, c.color("icon.secondary")))
                .when(can_up, |el| {
                    el.hover(move |s| s.bg(hover)).on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        commit_up(idx, idx - 1);
                    })
                })
                .when(!can_up, |el| el.opacity(0.35));
            let down_btn = div()
                .id(c.element_id(&format!("{id}.down.{kt}")))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .rounded(px(5.0))
                .child(icons::icon("chevron.down", 12.0, c.color("icon.secondary")))
                .when(can_down, |el| {
                    el.hover(move |s| s.bg(hover)).on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        commit_down(idx, idx + 1);
                    })
                })
                .when(!can_down, |el| el.opacity(0.35));
            div()
                .flex()
                .flex_row()
                .gap(px(2.0))
                .child(up_btn)
                .child(down_btn)
        });
        let is_source = active_drag.is_some_and(|(from, _)| from == idx);
        let is_target = active_drag.is_some_and(|(from, over)| from != over && over == idx);
        let drag_down_key = list_key.clone();
        let drag_move_key = list_key.clone();
        let drag_up_key = list_key.clone();
        let commit_drop = Rc::clone(&commit_move);
        let row_ir = ir_reorder_row(ReorderRowSpec {
            is_source,
            is_target,
            move_buttons: props.move_buttons,
        });
        rows_els.push(
            as_box(&row_ir)
                .map(|b| apply_box(c, div(), b))
                .unwrap_or_else(div)
                .id(c.element_id(&format!("{id}.row.{kt}")))
                .on_mouse_down(MouseButton::Left, move |_, _, _| {
                    REORDER_DRAG.with(|drag| {
                        *drag.borrow_mut() = Some((drag_down_key.clone(), idx, idx));
                    });
                    crate::host::redraw();
                })
                .on_mouse_move(move |event: &MouseMoveEvent, _, _| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    let changed = REORDER_DRAG.with(|drag| {
                        let mut drag = drag.borrow_mut();
                        if let Some((key, _, over)) = drag.as_mut()
                            && *key == drag_move_key
                            && *over != idx
                        {
                            *over = idx;
                            return true;
                        }
                        false
                    });
                    if changed {
                        crate::host::redraw();
                    }
                })
                .on_mouse_up(MouseButton::Left, move |_, _, _| {
                    let finished = REORDER_DRAG.with(|drag| {
                        let mut drag = drag.borrow_mut();
                        if drag.as_ref().is_some_and(|(key, _, _)| *key == drag_up_key) {
                            drag.take()
                        } else {
                            None
                        }
                    });
                    if let Some((_, from, to)) = finished {
                        if from != to {
                            commit_drop(from, to);
                        } else {
                            crate::host::redraw();
                        }
                    }
                })
                .child(icons::icon(
                    "chevron.up.chevron.down",
                    13.0,
                    c.color("icon.secondary"),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .flex_1()
                        .min_w(px(0.0))
                        .children(content),
                )
                .when_some(actions, |el, actions| el.child(actions))
                .into_any_element(),
        );
    }
    let cancel_key = list_key.clone();
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(4.0))
        .on_mouse_up_out(MouseButton::Left, move |_, _, _| {
            let cleared = REORDER_DRAG.with(|drag| {
                let mut drag = drag.borrow_mut();
                if drag.as_ref().is_some_and(|(key, _, _)| *key == cancel_key) {
                    drag.take().is_some()
                } else {
                    false
                }
            });
            if cleared {
                crate::host::redraw();
            }
        })
        .children(rows_els)
        .into_any_element()
}

pub struct BottomSheetProps {
    pub detents: &'static str,
    pub drag_indicator: bool,
}

/// `BottomSheet`: bottom-anchored overlay sheet over a dimmed scrim.
pub fn bottom_sheet(
    c: &Ctx,
    props: BottomSheetProps,
    children: Vec<El>,
    dismiss: Option<Act>,
) -> El {
    crate::controls::mark_modal_open();
    crate::kit::active().bottom_sheet(c, props, children, dismiss)
}

pub(crate) fn default_bottom_sheet(
    c: &Ctx,
    props: BottomSheetProps,
    children: Vec<El>,
    dismiss: Option<Act>,
) -> El {
    let window_width = c.win().width.get();
    let window_height = c.win().height.get();
    let top = c.win().title_bar.get();
    let inset = c.win().inset.get();
    let max_h = match props.detents {
        "medium" => (window_height * 0.55).max(180.0),
        _ => (window_height * 0.88).max(240.0),
    };
    let sheet_ir = ir_bottom_sheet(BottomSheetSpec {
        width: 640.0_f32.min(window_width.max(240.0)),
        max_height: max_h,
        drag_indicator: props.drag_indicator,
    });
    let sheet_inner = GpuiRenderer::new(c)
        .slot("content", children)
        .render(&sheet_ir);
    let sheet = div()
        .id("bern-bottom-sheet")
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(sheet_inner);

    let c_dismiss = c.clone();
    let mut scrim = div()
        .id("bern-bottom-sheet-scrim")
        .occlude()
        .w(px(window_width))
        .h(px(window_height + top))
        .pt(px(top))
        .flex()
        .items_end()
        .justify_center()
        .bg(c.slot("dialog", "open", "scrim"))
        .child(sheet);
    if let Some(on_dismiss) = dismiss {
        scrim = scrim.on_mouse_down(MouseButton::Left, move |_, _, _| on_dismiss(&c_dismiss));
    }
    deferred(
        anchored()
            .position_mode(gpui::AnchoredPositionMode::Window)
            .position(point(px(inset), px(inset)))
            .child(scrim),
    )
    .with_priority(3)
    .into_any_element()
}

/// `Refreshable`: wraps scrollable content with a refresh indicator and CLI activate trigger.
pub fn refreshable(
    c: &Ctx,
    id: &'static str,
    refreshing: bool,
    child: El,
    on_refresh: Option<Act>,
) -> El {
    crate::kit::active().refreshable(c, id, refreshing, child, on_refresh)
}

pub(crate) fn default_refreshable(
    c: &Ctx,
    id: &'static str,
    refreshing: bool,
    child: El,
    on_refresh: Option<Act>,
) -> El {
    let cli_activate = on_refresh.map(|act| {
        let c = c.clone();
        Rc::new(move |_: &mut App| act(&c)) as Press
    });
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "refreshable",
        label: id.to_string(),
        value: Some(if refreshing { "true" } else { "false" }.to_string()),
        enabled: c.enabled(),
        actions: Actions {
            activate: cli_activate,
            ..Actions::default()
        },
    });
    let ir = ir_refreshable(RefreshableSpec { refreshing });
    GpuiRenderer::new(c).slot_one("body", child).render(&ir)
}

#[cfg(all(test, feature = "test-support"))]
mod gpui_tooltip_tests {
    use super::*;
    use crate::ctx::Win;
    use crate::theme;
    use gpui::{
        AnyWindowHandle, Context, InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
        Render, ScrollDelta, ScrollEvent, ScrollHandle, ScrollSource, TestAppContext, TouchPhase,
        Window, point, px,
    };
    use std::cell::Cell;
    use std::time::Duration;

    struct TooltipHitTestView {
        win: Rc<Win>,
        clicks: Rc<Cell<u32>>,
        scroll: ScrollHandle,
    }

    impl Render for TooltipHitTestView {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let viewport = window.viewport_size();
            self.win.width.set(f32::from(viewport.width));
            self.win.height.set(f32::from(viewport.height));
            let c = Ctx::root(
                theme::of(false, None),
                (None, None),
                Rc::clone(&self.win),
                "tooltip-regression",
                None,
            );
            let clicks = Rc::clone(&self.clicks);
            let button = div()
                .id("blocking-child")
                .flex()
                .items_center()
                .justify_center()
                .w(px(96.0))
                .h(px(32.0))
                .block_mouse_except_scroll()
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .child("Button")
                .into_any_element();
            let tooltip = standard_tooltip(
                &c,
                "regression-tip",
                TooltipProps {
                    content: "Tooltip title".to_string(),
                    keys: Some("cmd+k".to_string()),
                    placement: None,
                    detail: Some("Tooltip detail".to_string()),
                    detail_delay: Some(0.0),
                },
                button,
            );
            let content = div()
                .flex()
                .flex_col()
                .items_start()
                .child(div().h(px(8.0)))
                .child(tooltip)
                .child(div().h(px(300.0)));
            div().size_full().child(
                div()
                    .id("scroll-region")
                    .w(px(200.0))
                    .h(px(120.0))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(content),
            )
        }
    }

    #[gpui::test]
    fn overlay_tooltip_survives_blocking_child_and_preserves_click_and_scroll(
        cx: &mut TestAppContext,
    ) {
        set_tooltips_enabled(true);
        TOOLTIP_BUILD_COUNT.with(|count| count.set(0));

        let win = Win::new(
            0,
            1,
            "tooltip-regression".into(),
            Vec::new(),
            (400.0, 400.0),
            None,
        );
        let clicks = Rc::new(Cell::new(0));
        let scroll = ScrollHandle::new();
        let window = cx.add_window({
            let win = Rc::clone(&win);
            let clicks = Rc::clone(&clicks);
            let scroll = scroll.clone();
            move |_, _| TooltipHitTestView {
                win,
                clicks,
                scroll,
            }
        });
        let handle = AnyWindowHandle::from(window);

        for _ in 0..2 {
            cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
        }

        let point_on_button = point(px(48.0), px(24.0));

        // The child has a `BlockMouseExceptScroll` hitbox. The tooltip's
        // overlay hitbox sits after it and must still trigger a native tooltip.
        cx.update_window(handle, |_, window, cx| {
            window.simulate_mouse_move(point_on_button, cx);
        })
        .unwrap();
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();

        assert!(
            TOOLTIP_BUILD_COUNT.with(Cell::get) > 0,
            "native tooltip should be built while hovering over the blocking child"
        );

        // The transparent overlay must not intercept button clicks.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: point_on_button,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: point_on_button,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        assert_eq!(clicks.get(), 1, "child button click should still fire");

        // Scrolling over the tooltip target must still move the scroll view.
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                ScrollEvent {
                    position: point_on_button,
                    delta: ScrollDelta::Pixels(point(px(0.0), px(-30.0))),
                    modifiers: Modifiers::default(),
                    touch_phase: TouchPhase::Moved,
                    source: ScrollSource::default(),
                }
                .to_platform_input(),
                cx,
            );
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        assert!(
            scroll.offset().y < px(0.0),
            "scroll wheel over the tooltip target should still scroll, got {:?}",
            scroll.offset()
        );
    }

    struct TooltipPlacementView {
        win: Rc<Win>,
        placement: Option<&'static str>,
        target_key: Rc<RefCell<Option<String>>>,
    }

    impl Render for TooltipPlacementView {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let viewport = window.viewport_size();
            self.win.width.set(f32::from(viewport.width));
            self.win.height.set(f32::from(viewport.height));
            let c = Ctx::root(
                theme::of(false, None),
                (None, None),
                Rc::clone(&self.win),
                "tooltip-placement",
                None,
            );
            *self.target_key.borrow_mut() = Some(c.key("placed-tip"));
            let button = div()
                .id("anchored-child")
                .w(px(96.0))
                .h(px(32.0))
                .child("Button")
                .into_any_element();
            let tip = standard_tooltip(
                &c,
                "placed-tip",
                TooltipProps {
                    content: "Anchored title".to_string(),
                    keys: None,
                    placement: self.placement,
                    detail: None,
                    detail_delay: Some(0.0),
                },
                button,
            );
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(tip)
        }
    }

    #[gpui::test]
    fn tooltip_placement_anchors_above_and_below_target(cx: &mut TestAppContext) {
        set_tooltips_enabled(true);
        for (placement, expect_above) in [(Some("above"), true), (Some("below"), false)] {
            let win = Win::new(
                0,
                1,
                "tooltip-placement".into(),
                Vec::new(),
                (400.0, 400.0),
                None,
            );
            let target_key = Rc::new(RefCell::new(None));
            let window = cx.add_window({
                let win = Rc::clone(&win);
                let target_key = Rc::clone(&target_key);
                move |_, _| TooltipPlacementView {
                    win,
                    placement,
                    target_key,
                }
            });
            let handle = AnyWindowHandle::from(window);
            for _ in 0..2 {
                cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx))
                    .unwrap();
            }

            let key = target_key
                .borrow()
                .clone()
                .expect("tooltip key recorded during render");
            let target_bounds = tooltip_bounds(&key).expect("target bounds recorded");
            let hover_point = target_bounds.center();
            cx.update_window(handle, |_, window, cx| {
                window.simulate_mouse_move(hover_point, cx);
            })
            .unwrap();
            cx.executor().advance_clock(Duration::from_millis(20));
            cx.run_until_parked();
            let painted_bounds = cx
                .update_window(handle, |_, window, cx| {
                    window.draw(cx).clear(cx);
                    window.active_tooltip_bounds()
                })
                .unwrap()
                .expect("native tooltip should be painted");

            if expect_above {
                assert!(
                    painted_bounds.bottom() <= target_bounds.top(),
                    "placement=above should sit above target: tooltip={painted_bounds:?}, target={target_bounds:?}"
                );
            } else {
                assert!(
                    painted_bounds.top() >= target_bounds.bottom(),
                    "placement=below should sit below target: tooltip={painted_bounds:?}, target={target_bounds:?}"
                );
            }
        }
    }
}
