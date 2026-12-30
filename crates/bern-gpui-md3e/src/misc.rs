//! Material 3 Expressive styling for skeleton placeholders, window close confirmation
//! dialog, async query status cards, and the built-in media control bar.

use bern_gpui::host_kit::{Ctx, icons, px};
use bern_gpui::{El, SkeletonProps, SkeletonShape, text};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, Window, div,
};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{
    ButtonSize, ButtonTone, ButtonVariant, LoadingIndicator, MaterialButton,
};
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::{elevation, shape};
use std::rc::Rc;

/// Material 3 Expressive `Skeleton`: pulsing placeholder using `SURFACE_CONTAINER_HIGHEST`.
pub(crate) fn skeleton_md3e(c: &Ctx, props: SkeletonProps) -> El {
    let fg = mat_color(ColorRole::SURFACE_CONTAINER_HIGHEST);
    let base_opacity = if props.base_opacity > 0.0 {
        props.base_opacity.clamp(0.45, 1.0)
    } else {
        0.9
    };
    let reduced = bern_gpui::host_kit::motion::reduced(c);
    let corner = if props.corner > 0.0 {
        props.corner
    } else {
        f32::from(shape::RADIUS_SMALL)
    };
    let paint = bern_gpui::host_kit::skeleton::paint_skeleton_quad(
        fg,
        base_opacity,
        props.pulse,
        reduced,
        corner,
        props.shape,
    )
    .size_full();

    let mut frame = div();
    if let Some(w) = props.width {
        frame = frame.flex_none().w(px(w.max(0.0)));
        if let Some(h) = props.height {
            frame = frame.h(px(h.max(0.0)));
        } else if let Some(aspect) = props.aspect.filter(|a| *a > 0.0) {
            frame = frame.h(px((w / aspect).max(0.0)));
        } else if props.shape == SkeletonShape::Circle {
            frame = frame.h(px(w.max(0.0)));
        }
    } else if let Some(fraction) = props.fraction {
        let clamped = fraction.clamp(0.01, 1.0);
        let h = props.height.unwrap_or(12.0).max(0.0);
        if let Some(max_w) = props.max_width {
            let target = (max_w * clamped).max(0.0);
            frame = frame
                .w(px(target))
                .max_w(gpui::relative(clamped))
                .min_w(px(0.0))
                .h(px(h));
        } else {
            frame = frame.w(gpui::relative(clamped)).min_w(px(0.0)).h(px(h));
        }
    } else {
        frame = frame.w_full();
        if let Some(h) = props.height {
            frame = frame.h(px(h.max(0.0)));
        }
        if let Some(max_w) = props.max_width {
            frame = frame.max_w(px(max_w.max(0.0)));
        }
    }
    frame.child(paint).into_any_element()
}

pub(crate) type CloseDecisionFn = bern_gpui::kit::CloseDecisionFn;

/// Material 3 Expressive window close-confirmation dialog (28dp rounded `SURFACE_CONTAINER_HIGH`
/// with `MaterialButton` actions).
pub(crate) fn close_dialog_overlay_md3e(
    ctx: &Ctx,
    message: String,
    can_save: bool,
    decide: CloseDecisionFn,
) -> AnyElement {
    let detail = if can_save {
        text::tr("bern.close.save_detail")
    } else {
        text::tr("bern.close.discard_detail")
    };
    let scrim = mat_color(ColorRole::SCRIM).opacity(0.32);
    let surface_high = mat_color(ColorRole::SURFACE_CONTAINER_HIGH);
    let outline_variant = mat_color(ColorRole::OUTLINE_VARIANT);
    let on_surface = mat_color(ColorRole::ON_SURFACE);
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);

    let make_cb = |decision: u32| {
        let decide = Rc::clone(&decide);
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            cx.stop_propagation();
            decide(decision, window, cx);
        }
    };
    let keyboard_ring = |decision| {
        let selected = ctx.close_confirmation_keyboard_choice() == Some(decision);
        div().rounded_full().border_2().border_color(if selected {
            on_surface
        } else {
            gpui::Rgba {
                a: 0.0,
                ..on_surface
            }
        })
    };

    let mut buttons = div()
        .flex()
        .flex_row()
        .justify_end()
        .items_center()
        .gap(px(8.0))
        .pt(px(8.0));

    buttons = buttons.child(
        keyboard_ring(2)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                MaterialButton::new("bern-close-cancel")
                    .variant(ButtonVariant::Text)
                    .button_size(ButtonSize::Small)
                    .child(text::tr("bern.close.cancel"))
                    .on_click(make_cb(2)),
            ),
    );
    buttons = buttons.child(
        keyboard_ring(1)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                MaterialButton::new("bern-close-discard")
                    .variant(ButtonVariant::Tonal)
                    .tone(ButtonTone::Danger)
                    .button_size(ButtonSize::Small)
                    .child(if can_save {
                        text::tr("bern.close.dont_save")
                    } else {
                        text::tr("bern.close.discard")
                    })
                    .on_click(make_cb(1)),
            ),
    );
    if can_save {
        buttons = buttons.child(
            keyboard_ring(0)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    MaterialButton::new("bern-close-save")
                        .variant(ButtonVariant::Filled)
                        .button_size(ButtonSize::Small)
                        .child(text::tr("bern.close.save"))
                        .on_click(make_cb(0)),
                ),
        );
    }

    div()
        .id("bern-close-backdrop")
        // Modal backdrop must block hit-testing beneath it so hover, scroll,
        // and custom cursors do not leak through to the window content.
        .occlude()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(scrim)
        .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w(px(400.0))
                .p(px(24.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .rounded(px(28.0))
                .border_1()
                .border_color(outline_variant)
                .bg(surface_high)
                .shadow(elevation::level4())
                .child(
                    div()
                        .text_size(px(20.0))
                        .line_height(px(26.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(on_surface)
                        .child(message),
                )
                .child(
                    div()
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .text_color(on_surface_variant)
                        .child(detail),
                )
                .child(buttons),
        )
        .into_any_element()
}

/// Material 3 Expressive loading row for `Query` (uses expressive `LoadingIndicator`).
pub(crate) fn query_loading_md3e(c: &Ctx, id: &str, label: String) -> El {
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .py(px(18.0))
        .text_size(px(14.0))
        .text_color(on_surface_variant)
        .child(
            LoadingIndicator::new(c.element_id(&format!("{id}.loading")), label.clone()).size(24.0),
        )
        .child(label)
        .into_any_element()
}

/// Material 3 Expressive error/retry card for `Query` (`ERROR_CONTAINER` + `MaterialButton`).
pub(crate) fn query_failed_md3e(
    c: &Ctx,
    id: &str,
    label: String,
    retry: bern_gpui::host_kit::Press,
) -> El {
    let container = mat_color(ColorRole::ERROR_CONTAINER);
    let on_container = mat_color(ColorRole::ON_ERROR_CONTAINER);
    let retry_btn = div()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            MaterialButton::new(c.element_id(&format!("{id}.retry")))
                .variant(ButtonVariant::Filled)
                .tone(ButtonTone::Danger)
                .button_size(ButtonSize::ExtraSmall)
                .child(text::tr("bern.query.retry"))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    retry(cx);
                }),
        );
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .py(px(12.0))
        .px(px(12.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .px(px(16.0))
                .py(px(10.0))
                .rounded(shape::RADIUS_LARGE)
                .bg(container)
                .text_size(px(13.0))
                .text_color(on_container)
                .child(icons::icon("exclamationmark.triangle", 18.0, on_container))
                .child(label)
                .child(retry_btn),
        )
        .into_any_element()
}

/// Material 3 Expressive empty-state row for `Query`.
pub(crate) fn query_empty_md3e(icon: &'static str, label: String) -> El {
    let on_surface_variant = mat_color(ColorRole::ON_SURFACE_VARIANT);
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .py(px(20.0))
        .text_size(px(14.0))
        .text_color(on_surface_variant)
        .child(icons::icon(icon, 18.0, on_surface_variant))
        .child(label)
        .into_any_element()
}

/// Material 3 Expressive built-in media player control bar overlay.
///
/// Preserves Bern's `play_pause`, `seek`, and `mute` `session` controls and `SEEK_BOUNDS`
/// click-to-seek coordinate mapping verbatim while presenting an M3E floating dark pill bar
/// with expressive primary track fill and circular state-layer buttons.
pub(crate) fn media_control_bar_md3e(c: &Ctx, id: &'static str, player: &str) -> El {
    use bern_gpui::host_kit::media::{MediaOp, format_media_time, media, player_field};
    use bern_gpui::protocol::Value;

    let playing = bern_gpui::value::truthy(&player_field(player, "playing"));
    let muted = bern_gpui::value::truthy(&player_field(player, "muted"));
    let seekable = bern_gpui::value::truthy(&player_field(player, "seekable"));
    let position = bern_gpui::value::as_f64(&player_field(player, "position"));
    let duration = bern_gpui::value::as_f64(&player_field(player, "duration"));
    let progress = if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hidden = playing && c.win().idle();

    let player_toggle = player.to_string();
    let toggle_play: bern_gpui::host_kit::Press = {
        let c = c.clone();
        Rc::new(move |_| {
            let op = if playing {
                MediaOp::Pause
            } else {
                MediaOp::Play
            };
            media(&c, op, &player_toggle, Vec::new());
        })
    };
    let player_mute = player.to_string();
    let toggle_mute: bern_gpui::host_kit::Press = {
        let c = c.clone();
        Rc::new(move |_| {
            media(
                &c,
                MediaOp::SetMuted,
                &player_mute,
                vec![Value::Bool(!muted)],
            );
        })
    };
    let player_seek = player.to_string();
    let do_seek: Rc<dyn Fn(f64)> = {
        let c = c.clone();
        Rc::new(move |ms: f64| {
            let target = ms.max(0.0).round() as i64;
            media(&c, MediaOp::Seek, &player_seek, vec![Value::Int(target)]);
        })
    };

    c.list(bern_gpui::host_kit::Control {
        target: c.target(&format!("{id}.play_pause")),
        window: c.win().id.clone(),
        role: "button",
        label: if playing { "Pause" } else { "Play" }.to_string(),
        value: Some(if playing { "playing" } else { "paused" }.to_string()),
        enabled: c.enabled(),
        actions: bern_gpui::host_kit::Actions {
            activate: Some(Rc::clone(&toggle_play)),
            ..bern_gpui::host_kit::Actions::default()
        },
    });
    c.list(bern_gpui::host_kit::Control {
        target: c.target(&format!("{id}.seek")),
        window: c.win().id.clone(),
        role: "slider",
        label: "Seek".to_string(),
        value: Some(format!("{}", (position * 1000.0).round() as i64)),
        enabled: c.enabled() && seekable,
        actions: bern_gpui::host_kit::Actions {
            set_number: Some(Rc::clone(&do_seek)),
            ..bern_gpui::host_kit::Actions::default()
        },
    });
    c.list(bern_gpui::host_kit::Control {
        target: c.target(&format!("{id}.mute")),
        window: c.win().id.clone(),
        role: "button",
        label: if muted { "Unmute" } else { "Mute" }.to_string(),
        value: Some(muted.to_string()),
        enabled: c.enabled(),
        actions: bern_gpui::host_kit::Actions {
            activate: Some(Rc::clone(&toggle_mute)),
            ..bern_gpui::host_kit::Actions::default()
        },
    });

    if hidden {
        return div().into_any_element();
    }

    let palette = crate::theme::media_overlay_palette(c.theme().seed);
    let primary = palette.primary;
    let fg = palette.fg;
    let muted_fg = palette.muted_fg;
    let bar_bg = palette.bar_bg;
    let track_inactive = palette.track_inactive;
    let hover_bg = palette.hover_bg;

    let play_icon = if playing { "pause.fill" } else { "play.fill" };
    let mute_icon = if muted {
        "speaker.slash.fill"
    } else {
        "speaker.wave.3.fill"
    };

    let seek_key = format!("{}/{id}.seek", c.win().id);
    let seek_key_probe = seek_key.clone();
    let seek_key_down = seek_key;
    let seek_cb = Rc::clone(&do_seek);
    let duration_ms = (duration * 1000.0).max(0.0);

    let seek_track = div()
        .id(c.element_id(&format!("{id}.seek_track")))
        .relative()
        .flex()
        .items_center()
        .flex_1()
        .h(px(24.0))
        .when(seekable, |el| el.cursor_pointer())
        .child(
            gpui::canvas(
                move |bounds, _, _| {
                    bern_gpui::host_kit::media::record_seek_bounds(seek_key_probe.clone(), bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .w_full()
                .h(px(6.0))
                .rounded_full()
                .bg(track_inactive)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(progress as f32))
                        .rounded_full()
                        .bg(primary),
                ),
        )
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            cx.stop_propagation();
            if !seekable || duration_ms <= 0.0 {
                return;
            }
            if let Some(bounds) = bern_gpui::host_kit::media::seek_bounds(&seek_key_down) {
                let w = f32::from(bounds.size.width).max(1.0);
                let frac = ((f32::from(event.position.x) - f32::from(bounds.origin.x)) / w)
                    .clamp(0.0, 1.0);
                seek_cb(f64::from(frac) * duration_ms);
            }
        });

    let play_btn = div()
        .id(c.element_id(&format!("{id}.play")))
        .size(px(34.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            toggle_play(cx);
        })
        .child(icons::icon(play_icon, 18.0, fg));

    let mute_btn = div()
        .id(c.element_id(&format!("{id}.mute_btn")))
        .size(px(32.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            toggle_mute(cx);
        })
        .child(icons::icon(mute_icon, 16.0, fg));

    div()
        .absolute()
        .bottom(px(14.0))
        .left(px(14.0))
        .right(px(14.0))
        .h(px(48.0))
        .px(px(12.0))
        .rounded(px(24.0))
        .bg(bar_bg)
        .shadow(elevation::level3())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(play_btn)
        .child(
            div()
                .flex_none()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted_fg)
                .child(format_media_time(position)),
        )
        .child(seek_track)
        .child(
            div()
                .flex_none()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted_fg)
                .child(format_media_time(duration)),
        )
        .child(mute_btn)
        .into_any_element()
}
