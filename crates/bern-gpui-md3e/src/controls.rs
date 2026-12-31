//! Material 3 Expressive (`gpui-kit-material 0.6.0`) implementations of Bern's
//! core interactive controls: `button`, `button_with`, `icon_button`,
//! `switch`, `picker`, `text_input`, `text_input_controlled`, and `drop_area`.
//!
//! Every function preserves Bern's session registration (`ui.inspect` /
//! `ui.activate` / `ui.edit` / `ui.select` / `ui.set_bool` / `ui.set_file`),
//! draft & controlled model updates, keyboard shortcuts, focus tracking, and
//! disabled/reveal semantics.

use crate::icons as md3_icons;
use bern_gpui::El;
use bern_gpui::host_kit::controls::{
    self, ButtonProps, FilePrompt, Hooks, IconButtonProps, InputKind, InputProps, PickerStyle,
    Prominence, Role, SwitchProps, SwitchStyle,
};
use bern_gpui::host_kit::look::{ControlSize, Shape};
use bern_gpui::host_kit::px;
use bern_gpui::host_kit::{Act, Ctx, Field, Model};
use bern_gpui::host_kit::{Actions, Control};
use bern_gpui::protocol::Value;
use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, ElementId, Entity, ExternalPaths, InteractiveElement, IntoElement,
    MouseButton, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div,
};
use gpui_base::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{
    ButtonShape, ButtonSize, ButtonTone, ButtonVariant, CheckboxState, ConnectedButtonGroup,
    ExposedDropdown, FilterChip, GroupSelection, IconButton, IconButtonVariant, LabelPosition,
    MaterialButton, MaterialCheckbox, MaterialSwitch, SwitchIcons, TextField as MaterialTextField,
    TextFieldDensity, TextFieldShape, TextFieldVariant,
};
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::shape::{RADIUS_EXTRA_SMALL, RADIUS_MEDIUM};
use gpui_kit_material::tokens::typography::{TypeRole, rem};
use std::cell::RefCell;
use std::rc::Rc;

fn map_button_size(size: Option<ControlSize>, height: Option<f32>, shape: Shape) -> ButtonSize {
    if let Some(h) = height {
        if h <= 34.0 {
            return ButtonSize::ExtraSmall;
        }
        if h <= 46.0 {
            return ButtonSize::Small;
        }
        if h <= 72.0 {
            return ButtonSize::Medium;
        }
        return ButtonSize::Large;
    }
    match size {
        Some(ControlSize::Small) => ButtonSize::ExtraSmall,
        Some(ControlSize::Regular) => ButtonSize::Small,
        Some(ControlSize::Large) => ButtonSize::Medium,
        Some(ControlSize::ExtraLarge) => ButtonSize::Large,
        None => match shape {
            Shape::Chip => ButtonSize::ExtraSmall,
            Shape::Default | Shape::Capsule => ButtonSize::Small,
        },
    }
}

fn map_button_variant(prominence: Prominence, role: Role) -> ButtonVariant {
    match (prominence, role) {
        (Prominence::Prominent, _) => ButtonVariant::Filled,
        (Prominence::Plain, _) => ButtonVariant::Text,
        (Prominence::Standard, Role::Cancel) => ButtonVariant::Outlined,
        (Prominence::Standard, _) => ButtonVariant::Tonal,
    }
}

fn map_button_tone(role: Role) -> ButtonTone {
    match role {
        Role::Destructive => ButtonTone::Danger,
        Role::Normal | Role::Cancel => ButtonTone::Standard,
    }
}

fn map_button_shape(
    shape: Shape,
    style: Option<&bern_gpui::host_kit::look::ControlStyle>,
) -> ButtonShape {
    match shape {
        Shape::Capsule | Shape::Chip => ButtonShape::Round,
        Shape::Default => match style.and_then(|s| s.corner) {
            Some(r) if r <= 12.0 => ButtonShape::Square,
            _ => ButtonShape::Round,
        },
    }
}

pub(crate) fn button(c: &Ctx, id: &'static str, props: ButtonProps, action: Option<Act>) -> El {
    button_of(c, id, props, action, None)
}

pub(crate) fn button_with(
    c: &Ctx,
    id: &'static str,
    props: ButtonProps,
    action: Option<Act>,
    content: bern_gpui::host_kit::Content<'_>,
) -> El {
    button_of(c, id, props, action, Some(content))
}

fn button_of(
    c: &Ctx,
    id: &'static str,
    props: ButtonProps,
    action: Option<Act>,
    content: Option<bern_gpui::host_kit::Content<'_>>,
) -> El {
    let double_tap = props.double_tap.clone();
    let enabled = props.enabled && c.enabled();
    let (set_file, file_kinds) = controls::file_actions(c, props.pick.as_ref(), action.as_ref());
    let press = controls::press_with_paste(c, props.pick, props.paste, action);
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "button",
        label: props.label.clone(),
        value: None,
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&press)),
            set_file,
            file_kinds,
            ..Actions::default()
        },
    });
    if enabled {
        controls::register_shortcut(c, props.shortcut.as_deref(), &press);
    }

    let style = props.style;
    let framed = props.shape == Shape::Capsule;

    // Non-capsule `button_with` wraps arbitrary clickable cards/rows; delegate
    // to Bern's scale-aware `painted_face` (using MD3E colors from `c`) so
    // `style!` hover/press scale springs and `WindowDragArea` suppression work
    // identically without forcing a 40dp button chrome around cards.
    if let Some(content) = content
        && !framed
    {
        let corner = style.and_then(|s| s.corner).unwrap_or(12.0);
        let (_, _, text) =
            bern_gpui::host_kit::look::metrics(style.and_then(|s| s.size), props.shape);
        let inner = c.grown(bern_gpui::Grow::NONE).with_foreground(
            style
                .and_then(|s| s.base.foreground)
                .map(|fg| bern_gpui::host_kit::layout::color(c, fg))
                .unwrap_or_else(|| c.foreground()),
        );
        let group = c.reveals();
        let build = move || {
            div()
                .when(group, |el| el.group(bern_gpui::host_kit::layout::REVEAL))
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .rounded(px(corner))
                .text_size(px(text))
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .max_w(gpui::relative(1.0))
                .when_some(style.and_then(|s| s.padding), |el, p| el.p(px(p)))
                .when(style.and_then(|s| s.corner).is_some(), |el| {
                    el.overflow_hidden()
                })
                .children(content(&inner))
        };
        let clear = bern_gpui::host_kit::look::Colors {
            background: c.color("transparent"),
            foreground: c.color("text.primary"),
            border: None,
            shadow: None,
            opacity: 1.0,
        };
        let rest = clear.with(c, style.map(|s| &s.base));
        let element = if !enabled {
            bern_gpui::host_kit::look::paint(
                build().id(c.element_id(id)),
                rest.with(c, style.and_then(|s| s.disabled.as_ref())),
            )
        } else {
            let state =
                |rules: Option<&bern_gpui::host_kit::look::Look>,
                 default: Option<bern_gpui::host_kit::look::Colors>| {
                    match rules {
                        Some(rules) if rules.none => None,
                        Some(rules) => Some(rest.with(c, Some(rules))),
                        None => default,
                    }
                };
            let hover = state(style.and_then(|s| s.hover.as_ref()), None);
            let pressed = state(
                style.and_then(|s| s.pressed.as_ref()),
                Some(bern_gpui::host_kit::look::Colors {
                    opacity: 0.85,
                    ..rest
                }),
            );
            controls::painted_face(
                c,
                id,
                build,
                controls::States {
                    rest,
                    hover,
                    pressed,
                },
                style,
            )
        };
        let element = c.grow().apply(element);
        let element = match (enabled, props.cursor) {
            (true, Some("pointer")) => element.cursor_pointer(),
            (_, Some("default")) => element.cursor_default(),
            _ => element,
        };
        let state_key = format!("{}/{}#tap", c.win().id, c.key(id));
        if !enabled {
            bern_gpui::host_kit::cancel_button_gesture(&state_key);
            return element.into_any_element();
        }
        if double_tap.is_some()
            || props.window_drag
            || props.repeat
            || bern_gpui::host_kit::button_gesture_suppressing_release(&state_key)
        {
            let double = double_tap
                .map(|action| bern_gpui::host_kit::controls::press(c, None, Some(action)));
            let repeat = props.repeat.then(|| {
                bern_gpui::host_kit::RepeatConfig::from_secs(
                    props.repeat_delay,
                    props.repeat_interval,
                )
            });
            return bern_gpui::host_kit::ButtonGesture {
                key: ElementId::Name(format!("{}#tap", c.key(id)).into()),
                state_key,
                element,
                press,
                double,
                window_drag: props.window_drag,
                repeat,
                attach_click: true,
            }
            .into_any_element();
        }
        bern_gpui::host_kit::cancel_button_gesture(&state_key);
        return element
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                press(cx);
            })
            .into_any_element();
    }

    let state_key = format!("{}/{}#tap", c.win().id, c.key(id));
    let use_gesture = enabled
        && (double_tap.is_some()
            || props.window_drag
            || props.repeat
            || bern_gpui::host_kit::button_gesture_suppressing_release(&state_key));
    let double = if use_gesture {
        double_tap.map(|action| bern_gpui::host_kit::controls::press(c, None, Some(action)))
    } else {
        None
    };

    let variant = map_button_variant(props.prominence, props.role);
    let tone = map_button_tone(props.role);
    let size = map_button_size(style.and_then(|s| s.size), props.height, props.shape);
    let shape = map_button_shape(props.shape, style);

    let mut btn = MaterialButton::new(c.element_id(id))
        .variant(variant)
        .tone(tone)
        .button_size(size)
        .shape(shape)
        .disabled(!enabled)
        .accessibility_label(props.label.clone());

    if let Some(icon_name) = props.icon {
        btn = btn.icon(md3_icons::icon_or_fallback(icon_name, None));
    }

    if let Some(content) = content {
        let fg_role = match (variant, tone) {
            (ButtonVariant::Filled, ButtonTone::Danger) => ColorRole::ON_ERROR,
            (ButtonVariant::Filled, _) => ColorRole::ON_PRIMARY,
            (ButtonVariant::Tonal, ButtonTone::Danger) => ColorRole::ON_ERROR_CONTAINER,
            (ButtonVariant::Tonal, _) => ColorRole::ON_SECONDARY_CONTAINER,
            (_, ButtonTone::Danger) => ColorRole::ERROR,
            (ButtonVariant::Outlined, _) => ColorRole::ON_SURFACE_VARIANT,
            _ => ColorRole::PRIMARY,
        };
        let inner = c
            .grown(bern_gpui::Grow::NONE)
            .with_foreground(mat_color(fg_role));
        btn = btn.children(content(&inner));
    } else if !props.label.is_empty() {
        btn = btn.child(props.label.clone());
    }

    if use_gesture {
        // MaterialButton uses `BlockMouseExceptScroll` and owns keyboard focus,
        // so forward its `on_click` through the outer ButtonGesture's shared
        // state while disabling ButtonGesture's own wrapper `on_click` to
        // prevent double-firing.
        let click_key = state_key.clone();
        let click_press = Rc::clone(&press);
        let click_double = double.clone();
        btn = btn.on_click(move |event, window, cx| {
            bern_gpui::host_kit::dispatch_button_gesture_click(
                &click_key,
                event,
                &click_press,
                click_double.as_ref(),
                window,
                cx,
            );
        });
    } else if enabled {
        let press_cb = Rc::clone(&press);
        btn = btn.on_click(move |_, _, cx| {
            cx.stop_propagation();
            press_cb(cx);
        });
    }

    if let Some(h) = props.height {
        btn = btn.h(px(h)).overflow_hidden();
        if h <= 26.0 {
            btn = btn.text_size(px(12.0)).line_height(px(16.0));
        }
    }
    let compact_height = props.height.is_some_and(|h| h <= 30.0);
    let explicit_padding = style.and_then(|s| s.padding);
    if compact_height || explicit_padding.is_some() {
        let pad_x = match explicit_padding {
            Some(p) => p.max(4.0),
            None => match props.height {
                Some(h) if h <= 26.0 => 6.0,
                _ => 8.0,
            },
        };
        btn = btn.min_w(px(0.0)).px(px(pad_x));
    }
    if let Some(r) = style.and_then(|s| s.corner)
        && r <= 6.0
    {
        btn = btn.rounded(px(r));
    }

    let grow = c.grow();
    let btn = grow.apply(btn);
    let btn = match (enabled, props.cursor) {
        (true, Some("pointer")) => btn.cursor_pointer(),
        (_, Some("default")) => btn.cursor_default(),
        _ => btn,
    };

    if use_gesture {
        let repeat = props.repeat.then(|| {
            bern_gpui::host_kit::RepeatConfig::from_secs(props.repeat_delay, props.repeat_interval)
        });
        let wrapper = grow.apply(
            div()
                .id(c.element_id(&format!("{id}#gesture")))
                .min_w(px(0.0))
                .when(!grow.width && !grow.flex, |el| el.flex_none())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(btn),
        );
        return bern_gpui::host_kit::ButtonGesture {
            key: ElementId::Name(format!("{}#tap", c.key(id)).into()),
            state_key,
            element: wrapper,
            press,
            double,
            window_drag: props.window_drag,
            repeat,
            attach_click: false,
        }
        .into_any_element();
    }

    bern_gpui::host_kit::cancel_button_gesture(&state_key);
    let wrap = div()
        .min_w(px(0.0))
        .when(!grow.width && !grow.flex, |el| el.flex_none())
        .when(enabled, |el| {
            el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        })
        .child(btn);
    grow.apply(wrap).into_any_element()
}

pub(crate) fn icon_button(
    c: &Ctx,
    id: &'static str,
    icon: &'static str,
    props: IconButtonProps,
    action: Option<Act>,
) -> El {
    let enabled = props.enabled && c.enabled();
    let (set_file, file_kinds) = controls::file_actions(c, props.pick.as_ref(), action.as_ref());
    let press = controls::press_with_paste(c, props.pick, props.paste, action);
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "button",
        label: props.label.clone(),
        value: None,
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&press)),
            set_file,
            file_kinds,
            ..Actions::default()
        },
    });
    if enabled {
        controls::register_shortcut(c, props.shortcut.as_deref(), &press);
    }

    let round = props.height.is_some();
    let variant = match (props.prominence, round) {
        (Prominence::Prominent, _) => IconButtonVariant::Filled,
        (Prominence::Standard, true) => IconButtonVariant::Tonal,
        _ => IconButtonVariant::Standard,
    };
    let size = match props.height {
        Some(h) if h <= 34.0 => ButtonSize::ExtraSmall,
        Some(h) if h >= 52.0 => ButtonSize::Medium,
        _ => ButtonSize::Small,
    };
    let tone = match props.color {
        Some("status.error") | Some("status.error.surface") => ButtonTone::Danger,
        Some("accent") | Some("accent.text") => ButtonTone::Accent,
        _ => ButtonTone::Standard,
    };
    let shape = if round {
        ButtonShape::Round
    } else {
        match props.style.and_then(|s| s.corner) {
            Some(r) if r <= 12.0 => ButtonShape::Square,
            _ => ButtonShape::Round,
        }
    };

    let state_key = format!("{}/{}#tap", c.win().id, c.key(id));
    let use_gesture = enabled
        && (props.repeat || bern_gpui::host_kit::button_gesture_suppressing_release(&state_key));
    let has_decoration =
        props.icon_progress.is_some() || (props.badge_visible && props.badge_icon.is_some());

    let btn: gpui::AnyElement = if let Some(h) = props.height.filter(|&h| h <= 30.0) {
        if props.size.is_some() || h <= 26.0 {
            let icon_px = props.size.unwrap_or_else(|| (h - 8.0).clamp(12.0, 18.0));
            let btn_variant = match variant {
                IconButtonVariant::Standard => ButtonVariant::Text,
                IconButtonVariant::Filled => ButtonVariant::Filled,
                IconButtonVariant::Tonal => ButtonVariant::Tonal,
                IconButtonVariant::Outlined => ButtonVariant::Outlined,
            };
            let icon_fg = if !enabled {
                mat_color(ColorRole::ON_SURFACE).opacity(0.38)
            } else {
                match (variant, tone) {
                    (IconButtonVariant::Filled, ButtonTone::Danger) => {
                        mat_color(ColorRole::ON_ERROR)
                    }
                    (IconButtonVariant::Filled, _) => mat_color(ColorRole::ON_PRIMARY),
                    (IconButtonVariant::Tonal, ButtonTone::Danger) => {
                        mat_color(ColorRole::ON_ERROR_CONTAINER)
                    }
                    (IconButtonVariant::Tonal, _) => mat_color(ColorRole::ON_SECONDARY_CONTAINER),
                    (_, ButtonTone::Danger) => mat_color(ColorRole::ERROR),
                    (_, ButtonTone::Accent) => mat_color(ColorRole::PRIMARY),
                    _ => mat_color(ColorRole::ON_SURFACE_VARIANT),
                }
            };
            let mut btn = MaterialButton::new(c.element_id(id))
                .variant(btn_variant)
                .tone(tone)
                .button_size(size)
                .shape(shape)
                .disabled(!enabled)
                .accessibility_label(props.label)
                .size(px(h))
                .min_w(px(0.0))
                .px(px(0.0))
                .overflow_hidden()
                .child(md3_icons::render_icon(icon, icon_px, icon_fg));
            if use_gesture {
                let click_key = state_key.clone();
                let click_press = Rc::clone(&press);
                btn = btn.on_click(move |event, window, cx| {
                    bern_gpui::host_kit::dispatch_button_gesture_click(
                        &click_key,
                        event,
                        &click_press,
                        None,
                        window,
                        cx,
                    );
                });
            } else if enabled {
                let press_cb = Rc::clone(&press);
                btn = btn.on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    press_cb(cx);
                });
            }
            btn.into_any_element()
        } else {
            let mut btn = IconButton::new(
                c.element_id(id),
                md3_icons::icon_or_fallback(icon, None),
                props.label,
            )
            .variant(variant)
            .tone(tone)
            .button_size(size)
            .shape(shape)
            .disabled(!enabled)
            .size(px(h))
            .min_w(px(0.0))
            .overflow_hidden();
            if use_gesture {
                let click_key = state_key.clone();
                let click_press = Rc::clone(&press);
                btn = btn.on_click(move |event, window, cx| {
                    bern_gpui::host_kit::dispatch_button_gesture_click(
                        &click_key,
                        event,
                        &click_press,
                        None,
                        window,
                        cx,
                    );
                });
            } else if enabled {
                let press_cb = Rc::clone(&press);
                btn = btn.on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    press_cb(cx);
                });
            }
            btn.into_any_element()
        }
    } else {
        let mut btn = IconButton::new(
            c.element_id(id),
            md3_icons::icon_or_fallback(icon, None),
            props.label,
        )
        .variant(variant)
        .tone(tone)
        .button_size(size)
        .shape(shape)
        .disabled(!enabled);

        if use_gesture {
            let click_key = state_key.clone();
            let click_press = Rc::clone(&press);
            btn = btn.on_click(move |event, window, cx| {
                bern_gpui::host_kit::dispatch_button_gesture_click(
                    &click_key,
                    event,
                    &click_press,
                    None,
                    window,
                    cx,
                );
            });
        } else if enabled {
            let press_cb = Rc::clone(&press);
            btn = btn.on_click(move |_, _, cx| {
                cx.stop_propagation();
                press_cb(cx);
            });
        }
        btn.into_any_element()
    };

    if !has_decoration {
        if use_gesture {
            let wrapper = div()
                .id(c.element_id(&format!("{id}#gesture")))
                .flex_none()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(btn);
            return bern_gpui::host_kit::ButtonGesture {
                key: ElementId::Name(format!("{}#tap", c.key(id)).into()),
                state_key,
                element: wrapper,
                press,
                double: None,
                window_drag: false,
                repeat: props.repeat.then(|| {
                    bern_gpui::host_kit::RepeatConfig::from_secs(
                        props.repeat_delay,
                        props.repeat_interval,
                    )
                }),
                attach_click: false,
            }
            .into_any_element();
        }
        bern_gpui::host_kit::cancel_button_gesture(&state_key);
        let wrap = div()
            .flex_none()
            .when(enabled, |el| {
                el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .child(btn);
        return wrap.into_any_element();
    }

    // Preserve Bern's optional progress fill or corner badge decoration cleanly
    // above the Material IconButton surface.
    let badge_el = props
        .badge_icon
        .filter(|_| props.badge_visible)
        .map(|badge| {
            div()
                .absolute()
                .right(px(2.0))
                .bottom(px(2.0))
                .size(px(14.0))
                .rounded_full()
                .bg(mat_color(ColorRole::PRIMARY_CONTAINER))
                .flex()
                .items_center()
                .justify_center()
                .child(md3_icons::render_icon(
                    badge,
                    9.0,
                    mat_color(ColorRole::ON_PRIMARY_CONTAINER),
                ))
        });
    let progress_bar = props
        .icon_progress
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|fraction| {
            let clamped = fraction.clamp(0.0, 1.0);
            div()
                .absolute()
                .left(px(6.0))
                .right(px(6.0))
                .bottom(px(3.0))
                .h(px(2.5))
                .rounded_full()
                .bg(mat_color(ColorRole::SURFACE_CONTAINER_HIGHEST))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(clamped))
                        .bg(mat_color(ColorRole::PRIMARY)),
                )
        });

    if use_gesture {
        let wrapper = div()
            .id(c.element_id(&format!("{id}#gesture")))
            .relative()
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(btn)
            .children(progress_bar)
            .children(badge_el);
        return bern_gpui::host_kit::ButtonGesture {
            key: ElementId::Name(format!("{}#tap", c.key(id)).into()),
            state_key,
            element: wrapper,
            press,
            double: None,
            window_drag: false,
            repeat: props.repeat.then(|| {
                bern_gpui::host_kit::RepeatConfig::from_secs(
                    props.repeat_delay,
                    props.repeat_interval,
                )
            }),
            attach_click: false,
        }
        .into_any_element();
    }

    bern_gpui::host_kit::cancel_button_gesture(&state_key);
    div()
        .relative()
        .flex_none()
        .when(enabled, |el| {
            el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        })
        .child(btn)
        .children(progress_bar)
        .children(badge_el)
        .into_any_element()
}

pub(crate) fn switch(
    c: &Ctx,
    id: &'static str,
    label: String,
    model: Model,
    props: SwitchProps,
) -> El {
    let style = props.style;
    let enabled = c.enabled();
    let on = model.value(c) == Value::Bool(true);
    let toggle: Rc<dyn Fn(bool)> = {
        let c = c.clone();
        let model = model.clone();
        Rc::new(move |value| model.set(&c, Value::Bool(value)))
    };
    let flip = Rc::clone(&toggle);
    let activate: bern_gpui::host_kit::Press = Rc::new(move |_| flip(!on));
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: match style {
            SwitchStyle::Checkbox => "checkbox",
            SwitchStyle::Button => "toggle_button",
            SwitchStyle::Switch => "switch",
        },
        label: label.clone(),
        value: Some(on.to_string()),
        enabled,
        actions: Actions {
            activate: Some(Rc::clone(&activate)),
            set_bool: Some(toggle.clone()),
            ..Actions::default()
        },
    });
    if enabled {
        controls::register_shortcut(c, props.shortcut.as_deref(), &activate);
    }

    match style {
        SwitchStyle::Button => {
            let size = map_button_size(None, props.height, props.shape);
            let shape = match props.shape {
                Shape::Capsule | Shape::Chip => ButtonShape::Round,
                Shape::Default => ButtonShape::Square,
            };
            let mut btn = MaterialButton::new(c.element_id(id))
                .variant(ButtonVariant::Tonal)
                .button_size(size)
                .shape(shape)
                .toggle(true)
                .selected(on)
                .disabled(!enabled)
                .accessibility_label(label.clone());
            if let Some(icon_name) = props.icon {
                btn = btn.icon(md3_icons::icon_or_fallback(icon_name, Some(on)));
            }
            if !props.label_hidden || props.icon.is_none() {
                btn = btn.child(label);
            }
            if enabled {
                btn = btn.on_change(move |next, _, _, cx| {
                    cx.stop_propagation();
                    toggle(next);
                });
            }
            let wrap = div()
                .when(enabled, |el| {
                    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                })
                .child(btn);
            c.grow().apply(wrap).into_any_element()
        }
        SwitchStyle::Switch => {
            let mut sw = MaterialSwitch::new(c.element_id(id), label)
                .checked(on)
                .disabled(!enabled)
                .icons(SwitchIcons::Selected)
                .show_label(!props.label_hidden)
                .label_position(LabelPosition::Start);
            if enabled {
                sw = sw.on_change(move |next, _, _| toggle(*next));
            }
            let sw_el: El = if let Some(fg_name) = props.look.and_then(|s| s.foreground) {
                let fg = bern_gpui::host_kit::layout::color(c, fg_name);
                let scoped = crate::theme::scheme_with_role_rgba(
                    c.theme().dark,
                    c.theme().seed,
                    ColorRole::ON_PRIMARY,
                    fg,
                );
                gpui_kit_material::scope::Scope::new(ElementId::Name(
                    format!("{}.look", c.key(id)).into(),
                ))
                .scheme(scoped)
                .child(sw)
                .into_any_element()
            } else {
                sw.into_any_element()
            };
            let wrap = div()
                .when(enabled, |el| {
                    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                })
                .child(sw_el);
            if props.label_hidden {
                wrap.into_any_element()
            } else {
                c.grow().apply(wrap.w_full()).into_any_element()
            }
        }
        SwitchStyle::Checkbox => {
            let mut cb = MaterialCheckbox::new(c.element_id(id), label)
                .checked(on)
                .disabled(!enabled)
                .show_label(!props.label_hidden)
                .label_position(LabelPosition::End);
            if enabled {
                cb = cb.on_change(move |state, _, _| toggle(*state == CheckboxState::Checked));
            }
            div()
                .when(enabled, |el| {
                    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                })
                .child(cb)
                .into_any_element()
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn picker(
    c: &Ctx,
    id: &'static str,
    label: String,
    label_hidden: bool,
    model: Model,
    options: Vec<(Value, String)>,
    style: PickerStyle,
    shape: Shape,
    height: Option<f32>,
) -> El {
    let enabled = c.enabled();
    let capsule = shape != Shape::Default;
    let current = model.value(c);
    let chosen_index = options.iter().position(|(value, _)| *value == current);
    let chosen_label = chosen_index
        .and_then(|idx| options.get(idx))
        .map(|(_, text)| text.clone())
        .unwrap_or_default();
    let choose: Rc<dyn Fn(Value)> = {
        let c = c.clone();
        let model = model.clone();
        Rc::new(move |value| model.set(&c, value))
    };
    let select: Rc<dyn Fn(&str) -> bool> = {
        let choose = Rc::clone(&choose);
        let options = options.clone();
        Rc::new(move |wanted: &str| {
            let found = options.iter().find(|(value, label)| {
                label == wanted || bern_gpui::value::key_text(value) == wanted
            });
            match found {
                Some((value, _)) => {
                    choose(value.clone());
                    true
                }
                None => false,
            }
        })
    };
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "picker",
        label: label.clone(),
        value: Some(chosen_label.clone()),
        enabled,
        actions: Actions {
            select: Some(select),
            ..Actions::default()
        },
    });

    // When a label is shown beside the picker, `c.grow()` belongs to the outer
    // `[label | field]` row; only a label-less standalone picker expands the
    // control itself to fill its parent.
    let field_grow = if label_hidden {
        c.grow()
    } else {
        bern_gpui::Grow::NONE
    };

    let field = match style {
        PickerStyle::Segmented => {
            let values: Rc<Vec<Value>> = Rc::new(options.iter().map(|(v, _)| v.clone()).collect());
            let indexed_options: Vec<(String, String)> = options
                .into_iter()
                .enumerate()
                .map(|(idx, (_, text))| (idx.to_string(), text))
                .collect();
            let mut group = ConnectedButtonGroup::new(c.element_id(id), label.clone())
                .selection(GroupSelection::Single)
                .required(true)
                .variant(ButtonVariant::Tonal)
                .shape(if capsule {
                    ButtonShape::Round
                } else {
                    ButtonShape::Square
                })
                .button_size(if height.is_some_and(|h| h <= 34.0) {
                    ButtonSize::ExtraSmall
                } else {
                    ButtonSize::Small
                })
                .options(indexed_options)
                .disabled(!enabled);
            if field_grow.width || field_grow.flex {
                group = group.full_width();
            }
            if let Some(idx) = chosen_index {
                group = group.selected(idx.to_string());
            }
            if enabled {
                let choose = Rc::clone(&choose);
                group = group.on_change(move |selected_key, _, _| {
                    if let Ok(idx) = selected_key.as_ref().parse::<usize>()
                        && let Some(val) = values.get(idx)
                    {
                        choose(val.clone());
                    }
                });
            }
            field_grow
                .apply(
                    div()
                        .min_w(px(0.0))
                        .when(!field_grow.width && !field_grow.flex, |el| el.flex_none())
                        .when(enabled, |el| {
                            el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        })
                        .child(group),
                )
                .into_any_element()
        }
        PickerStyle::Chips => {
            let chips = options
                .into_iter()
                .enumerate()
                .map(|(index, (value, text))| {
                    let selected = value == current;
                    let mut chip =
                        FilterChip::new(c.element_id(&format!("{id}.chip.{index}")), text)
                            .selected(selected)
                            .disabled(!enabled);
                    if enabled {
                        let choose = Rc::clone(&choose);
                        chip = chip.on_toggle(move |_, _, _| {
                            if !selected {
                                choose(value.clone());
                            }
                        });
                    }
                    chip
                });
            field_grow
                .apply(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .min_w(px(0.0))
                        .when(label_hidden, |el| el.w_full())
                        .when(!label_hidden, |el| el.flex_1())
                        .gap(rem(8.0))
                        .children(chips),
                )
                .into_any_element()
        }
        PickerStyle::Menu => {
            if capsule || height.is_some() || label_hidden {
                crate::overlay::menu_button(
                    &c.grown(field_grow),
                    id,
                    chosen_label,
                    shape,
                    height,
                    options
                        .into_iter()
                        .map(|(value, text)| {
                            let checked = value == current;
                            let choose = Rc::clone(&choose);
                            (
                                text,
                                checked,
                                Rc::new(move || choose(value.clone())) as Rc<dyn Fn()>,
                            )
                        })
                        .collect(),
                )
            } else {
                let target = c.key(id);
                let open = bern_gpui::host_kit::overlay::is_open(&target);
                let values: Rc<Vec<Value>> =
                    Rc::new(options.iter().map(|(v, _)| v.clone()).collect());
                let labels: Vec<String> = options.into_iter().map(|(_, text)| text).collect();
                let toggle_target = target.clone();
                let select_target = target.clone();
                let choose_cb = Rc::clone(&choose);
                let mut dropdown = ExposedDropdown::new(c.element_id(id), label.clone())
                    .variant(TextFieldVariant::Outlined)
                    .density(TextFieldDensity::Compact)
                    .shape(TextFieldShape::Standard)
                    .show_label(false)
                    .options(labels)
                    .selected(chosen_index)
                    .open(open)
                    .full_width()
                    .disabled(!enabled);
                if enabled {
                    dropdown = dropdown
                        .on_open_change(move |next, _, _| {
                            bern_gpui::host_kit::overlay::set_open(&toggle_target, *next);
                        })
                        .on_select(move |idx, _, _| {
                            bern_gpui::host_kit::overlay::set_open(&select_target, false);
                            if let Some(val) = values.get(*idx) {
                                choose_cb(val.clone());
                            }
                        });
                }
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .max_w(px(260.0))
                    .when(enabled, |el| {
                        el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    })
                    .child(dropdown)
                    .into_any_element()
            }
        }
    };

    if label_hidden {
        return field;
    }
    let scale = TypeRole::BodyMedium.scale();
    c.grow()
        .apply(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rem(8.0))
                .min_h(rem(40.0))
                .min_w(px(0.0))
                .child(
                    div()
                        .flex_shrink_1()
                        .min_w(px(0.0))
                        .max_w(gpui::relative(0.5))
                        .truncate()
                        .text_size(scale.font_size)
                        .line_height(scale.line_height)
                        .text_color(mat_color(ColorRole::ON_SURFACE))
                        .child(label),
                )
                .child(field),
        )
        .into_any_element()
}

// MARK: - TextField

enum Md3Editor {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

struct Md3FieldState {
    editor: Md3Editor,
    hooks: Rc<RefCell<Hooks>>,
    auto_focused: std::cell::Cell<bool>,
    _events: Subscription,
}

#[derive(IntoElement)]
struct Md3TextFieldElement {
    key: SharedString,
    id: ElementId,
    props: InputProps,
    value: String,
    controlled: bool,
    enabled: bool,
    hooks: Hooks,
}

impl RenderOnce for Md3TextFieldElement {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let key = self.key.clone();
        let uses_material_field = !props.bare
            && !(props.kind != InputKind::Multiline && props.height.is_some_and(|h| h < 44.0));
        let state = window.use_keyed_state(self.key.clone(), cx, |window, cx| {
            let hooks = Rc::new(RefCell::new(Hooks::default()));
            let events = Rc::clone(&hooks);
            match props.kind {
                InputKind::Multiline => {
                    let editor = cx.new(|cx| {
                        let s = TextareaState::new(window, cx);
                        if uses_material_field {
                            s
                        } else {
                            s.placeholder(props.prompt.clone())
                        }
                    });
                    controls::register_textarea_editor(&key, &editor);
                    let key = key.clone();
                    let events =
                        cx.subscribe_in(&editor, window, move |_, editor, event, _, cx| {
                            let value = editor.read(cx).value().to_string();
                            controls::hooked(&key, &events, event, || value, cx)
                        });
                    Md3FieldState {
                        editor: Md3Editor::Lines(editor),
                        hooks,
                        auto_focused: std::cell::Cell::new(false),
                        _events: events,
                    }
                }
                kind => {
                    let editor = cx.new(|cx| {
                        let s = InputState::new(window, cx).masked(kind == InputKind::Secure);
                        if uses_material_field {
                            s
                        } else {
                            s.placeholder(props.prompt.clone())
                        }
                    });
                    controls::register_input_editor(&key, &editor);
                    let key = key.clone();
                    let events =
                        cx.subscribe_in(&editor, window, move |_, editor, event, _, cx| {
                            let value = editor.read(cx).value().to_string();
                            controls::hooked(&key, &events, event, || value, cx)
                        });
                    Md3FieldState {
                        editor: Md3Editor::Line(editor),
                        hooks,
                        auto_focused: std::cell::Cell::new(false),
                        _events: events,
                    }
                }
            }
        });

        let clear = self.hooks.change.clone();
        let has_text = !self.value.is_empty();
        *state.read(cx).hooks.borrow_mut() = self.hooks;

        let requested = controls::take_focus_request(&self.key);
        let auto_focus = props.auto_focus && !state.read(cx).auto_focused.replace(true);
        let focus_now = requested || auto_focus;
        let value = self.value;
        let sync_value = !self.controlled || !controls::focused(&self.key);

        let editor = state.read(cx).editor.clone_ref();
        let target_prompt = if uses_material_field {
            ""
        } else {
            props.prompt.as_str()
        };
        match &editor {
            Md3Editor::Line(input_state) => {
                let shown = input_state.read(cx).value().to_string();
                if sync_value && shown != value {
                    input_state.update(cx, |input, cx| input.set_value(value, window, cx));
                }
                if input_state.read(cx).presentation().placeholder().as_str() != target_prompt {
                    let prompt = target_prompt.to_owned();
                    input_state.update(cx, |input, cx| input.set_placeholder(prompt, window, cx));
                }
                if focus_now {
                    input_state.update(cx, |input, cx| input.focus(window, cx));
                }
            }
            Md3Editor::Lines(textarea_state) => {
                let shown = textarea_state.read(cx).value().to_string();
                if sync_value && shown != value {
                    textarea_state.update(cx, |input, cx| input.set_value(value, window, cx));
                }
                if textarea_state
                    .read(cx)
                    .presentation()
                    .placeholder()
                    .as_str()
                    != target_prompt
                {
                    let prompt = target_prompt.to_owned();
                    textarea_state
                        .update(cx, |input, cx| input.set_placeholder(prompt, window, cx));
                }
                if focus_now {
                    textarea_state.update(cx, |input, cx| input.focus(window, cx));
                }
            }
        }

        // Bare inputs live inside composite containers (e.g. search bars or
        // custom cards) that supply their own border/surface.
        if props.bare {
            let inner_editor = match &editor {
                Md3Editor::Line(s) => Input::new(s).into_any_element(),
                Md3Editor::Lines(s) => Textarea::new(s).into_any_element(),
            };
            let font_size = props.font_size.unwrap_or(14.0);
            let mut bare = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(8.0))
                .w_full()
                .min_w(px(0.0))
                .text_size(px(font_size))
                .text_color(mat_color(ColorRole::ON_SURFACE))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(div().flex_1().min_w(px(0.0)).child(inner_editor));
            if let Some(h) = props.height {
                bare = bare.min_h(px(h));
            }
            return bare.into_any_element();
        }

        let search = props.kind == InputKind::Search;
        let has_outlined_label = !props.label_hidden && !props.label.is_empty();

        // Single-line compact inputs (< 44dp) cannot shrink `MaterialTextField`'s
        // fixed 48dp internal container without clipping text or the outline;
        // render a compact M3E outlined field directly over the underlying editor.
        if let Some(h) = props.height.filter(|&h| h < 44.0)
            && let Md3Editor::Line(input_state) = &editor
        {
            let is_focused = controls::focused(&self.key);
            let font_size = props
                .font_size
                .unwrap_or(if h <= 30.0 { 12.5 } else { 13.5 });
            let border_color = if is_focused {
                mat_color(ColorRole::PRIMARY)
            } else {
                mat_color(ColorRole::OUTLINE)
            };
            let mut compact = div()
                .id(self.id.clone())
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .w_full()
                .min_w(px(0.0))
                .h(px(h))
                .px(px(if search { 8.0 } else { 10.0 }))
                .py(px(2.0))
                .overflow_hidden()
                .rounded(if search {
                    RADIUS_MEDIUM
                } else {
                    RADIUS_EXTRA_SMALL
                })
                .border_1()
                .border_color(border_color)
                .text_size(px(font_size))
                .text_color(mat_color(ColorRole::ON_SURFACE))
                .when(!self.enabled, |el| el.opacity(0.38))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation());
            if search {
                compact = compact.child(md3_icons::render_icon(
                    "magnifyingglass",
                    (h * 0.5).clamp(13.0, 16.0),
                    mat_color(ColorRole::ON_SURFACE_VARIANT),
                ));
            }
            compact = compact.child(div().flex_1().min_w(px(0.0)).child(Input::new(input_state)));
            if search && has_text && self.enabled {
                let key = self.key.clone();
                let clear_side = (h - 8.0).clamp(16.0, 24.0);
                compact = compact.child(
                    div()
                        .id(ElementId::Name(format!("{}.clear", self.key).into()))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(clear_side))
                        .rounded_full()
                        .cursor_pointer()
                        .child(md3_icons::render_icon(
                            "xmark",
                            13.0,
                            mat_color(ColorRole::ON_SURFACE_VARIANT),
                        ))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            if let Some(clear) = &clear {
                                clear(String::new());
                            }
                            controls::request_focus(&key);
                        }),
                );
            }
            if !has_outlined_label {
                return compact.into_any_element();
            }
            return div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.0))
                .gap(px(4.0))
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(if is_focused {
                            mat_color(ColorRole::PRIMARY)
                        } else {
                            mat_color(ColorRole::ON_SURFACE_VARIANT)
                        })
                        .child(props.label),
                )
                .child(compact)
                .into_any_element();
        }

        let density = match props.height {
            Some(h) if h >= 52.0 => TextFieldDensity::Default,
            _ => TextFieldDensity::Compact,
        };
        let mut field = match &editor {
            Md3Editor::Line(s) => MaterialTextField::new(self.id.clone(), s),
            Md3Editor::Lines(s) => MaterialTextField::multi_line(self.id.clone(), s),
        }
        .variant(TextFieldVariant::Outlined)
        .density(density)
        .shape(if search {
            TextFieldShape::Rounded
        } else {
            TextFieldShape::Standard
        })
        .disabled(!self.enabled);

        if has_outlined_label {
            field = field.label(props.label);
        }
        if !props.prompt.is_empty() {
            field = field.placeholder(props.prompt);
        }
        if search {
            field = field.leading_icon(md3_icons::render_icon(
                "magnifyingglass",
                18.0,
                mat_color(ColorRole::ON_SURFACE_VARIANT),
            ));
            if has_text && self.enabled {
                let key = self.key.clone();
                let clear_btn = IconButton::new(
                    ElementId::Name(format!("{}.clear", self.key).into()),
                    md3_icons::icon_or_fallback("xmark", None),
                    "Clear",
                )
                .button_size(ButtonSize::ExtraSmall)
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    if let Some(clear) = &clear {
                        clear(String::new());
                    }
                    controls::request_focus(&key);
                });
                field = field.trailing_icon(clear_btn);
            }
        }

        div()
            .w_full()
            .min_w(px(0.0))
            .when(has_outlined_label, |el| el.pt(px(8.0)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(field.w_full())
            .into_any_element()
    }
}

impl Md3Editor {
    fn clone_ref(&self) -> Self {
        match self {
            Md3Editor::Line(e) => Md3Editor::Line(e.clone()),
            Md3Editor::Lines(e) => Md3Editor::Lines(e.clone()),
        }
    }
}

pub(crate) fn text_input(
    c: &Ctx,
    id: &str,
    props: InputProps,
    field: Field,
    submit: Option<Act>,
) -> El {
    let enabled = c.enabled();
    let value = bern_gpui::value::as_text(&c.read(field));
    let change: Rc<dyn Fn(String)> = {
        let c = c.clone();
        Rc::new(move |text| {
            if bern_gpui::value::as_text(&c.read(field)) != text {
                c.write(field, Value::Text(text));
            }
        })
    };
    let clear_on_submit = props.clear_on_submit;
    let submit: Option<Rc<dyn Fn()>> = submit.map(|submit| {
        let c = c.clone();
        Rc::new(move || {
            submit(&c);
            if clear_on_submit {
                c.write(field, Value::Text(String::new()));
            }
        }) as Rc<dyn Fn()>
    });
    if let Some(key) = props.clear_key {
        controls::apply_clear_key(c, id, field, key);
    }
    let focus_key = c.key(id);
    let focus: bern_gpui::host_kit::Press = Rc::new(move |_| controls::request_focus(&focus_key));
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: if props.kind == InputKind::Search {
            "search"
        } else {
            "text_input"
        },
        label: props.label.clone(),
        value: Some(if props.kind == InputKind::Secure {
            "•".repeat(value.chars().count())
        } else {
            value.clone()
        }),
        enabled,
        actions: Actions {
            edit: Some(Rc::clone(&change)),
            submit: submit.clone(),
            focus: Some(focus),
            ..Actions::default()
        },
    });
    let element = Md3TextFieldElement {
        key: c.key(id).into(),
        id: c.element_id(id),
        props,
        value,
        controlled: false,
        enabled,
        hooks: Hooks {
            change: enabled.then_some(change),
            submit: if enabled { submit } else { None },
        },
    };
    c.grow()
        .apply(div().flex().flex_col().min_w(px(0.0)).child(element))
        .into_any_element()
}

pub(crate) fn text_input_controlled(c: &Ctx, id: &str, props: InputProps, model: Model) -> El {
    let enabled = c.enabled();
    let value = bern_gpui::value::as_text(&model.value(c));
    let change: Rc<dyn Fn(String)> = {
        let c = c.clone();
        let model = model.clone();
        Rc::new(move |text| {
            model.set(&c, Value::Text(text));
        })
    };
    let focus_key = c.key(id);
    let focus: bern_gpui::host_kit::Press = Rc::new(move |_| controls::request_focus(&focus_key));
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: if props.kind == InputKind::Search {
            "search"
        } else {
            "text_input"
        },
        label: props.label.clone(),
        value: Some(if props.kind == InputKind::Secure {
            "•".repeat(value.chars().count())
        } else {
            value.clone()
        }),
        enabled,
        actions: Actions {
            edit: Some(Rc::clone(&change)),
            focus: Some(focus),
            ..Actions::default()
        },
    });
    let element = Md3TextFieldElement {
        key: c.key(id).into(),
        id: c.element_id(id),
        props,
        value,
        controlled: true,
        enabled,
        hooks: Hooks {
            change: enabled.then_some(change),
            submit: None,
        },
    };
    c.grow()
        .apply(div().flex().flex_col().min_w(px(0.0)).child(element))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn drop_area(
    c: &Ctx,
    id: &'static str,
    label: String,
    files: &'static str,
    opens: bool,
    field: Field,
    over: Option<Field>,
    action: Option<Act>,
    children: Vec<El>,
) -> El {
    let enabled = c.enabled();
    let prompt = FilePrompt {
        field,
        kinds: files,
        save: false,
        suggested_name: None,
    };
    let (set_file, file_kinds) = controls::file_actions(c, Some(&prompt), action.as_ref());
    if opens
        && enabled
        && let Some(deliver) = set_file.as_ref()
    {
        bern_gpui::host_kit::host::register_opener(&c.win().id, files, Rc::clone(deliver));
    }
    c.list(Control {
        target: c.target(id),
        window: c.win().id.clone(),
        role: "drop",
        label,
        value: None,
        enabled,
        actions: Actions {
            set_file,
            file_kinds,
            ..Actions::default()
        },
    });

    let active = over.is_some_and(|over_field| bern_gpui::value::truthy(&c.read(over_field)));
    let ctx = c.clone();
    let moved = c.clone();
    let over_fill = mat_color(ColorRole::PRIMARY_CONTAINER).opacity(0.18);
    let over_border = mat_color(ColorRole::PRIMARY);
    let target = div()
        .id(c.element_id(id))
        .relative()
        .flex()
        .flex_col()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .when(!enabled, |el| el.opacity(0.38))
        .when(!active, |el| {
            el.drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(over_fill))
        })
        .when_some(over, |element, over_field| {
            element.on_drag_move::<ExternalPaths>(move |event, _, _| {
                let inside = event.bounds.contains(&event.event.position);
                if bern_gpui::value::truthy(&moved.read(over_field)) != inside {
                    moved.write(over_field, Value::Bool(inside));
                }
            })
        })
        .on_drop(move |paths: &ExternalPaths, _, _| {
            if let Some(over_field) = over {
                ctx.write(over_field, Value::Bool(false));
            }
            if !enabled {
                return;
            }
            if let Some(path) = paths.paths().first()
                && controls::write_picked_paths(&ctx, field, std::slice::from_ref(path), false)
                && let Some(action) = &action
            {
                action(&ctx);
            }
        })
        .children(children)
        .when(active, |el| {
            el.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(RADIUS_MEDIUM)
                    .border_2()
                    .border_dashed()
                    .border_color(over_border)
                    .bg(over_fill),
            )
        });
    c.grow().apply(target).into_any_element()
}
