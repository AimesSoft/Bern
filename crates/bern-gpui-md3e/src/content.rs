//! Material 3 Expressive typography scale (`TypeRole`), icon labels, and
//! progress indicators (`LinearProgress`, `CircularProgress`,
//! `LoadingIndicator`).

use crate::icons as md3_icons;
use bern_gpui::host_kit::Ctx;
use bern_gpui::host_kit::px;
use bern_gpui::{El, Emphasis, TextProps, TextStyle};
use gpui::{ElementId, FontWeight, IntoElement, ParentElement, Rgba, Styled, div};
use gpui_kit_material::color::ColorRole;
use gpui_kit_material::components::{CircularProgress, LinearProgress, LoadingIndicator};
use gpui_kit_material::theme::color as mat_color;
use gpui_kit_material::tokens::typography::{BASE_PX, TypeRole, rem};

/// Map Bern's semantic [`TextStyle`] onto Material 3 Expressive's 15-step
/// [`TypeRole`] scale.
pub(crate) fn type_role(style: TextStyle) -> TypeRole {
    match style {
        TextStyle::LargeTitle => TypeRole::HeadlineLarge,
        TextStyle::Title => TypeRole::HeadlineMedium,
        TextStyle::Title2 => TypeRole::HeadlineSmall,
        TextStyle::Title3 => TypeRole::TitleLarge,
        TextStyle::Headline => TypeRole::TitleMedium,
        TextStyle::Subheadline => TypeRole::TitleSmall,
        TextStyle::Body => TypeRole::BodyMedium,
        TextStyle::Callout => TypeRole::BodyLarge,
        TextStyle::Footnote => TypeRole::BodySmall,
        TextStyle::Caption => TypeRole::LabelMedium,
        TextStyle::Caption2 => TypeRole::LabelSmall,
        TextStyle::Control => TypeRole::LabelLarge,
        TextStyle::Code => TypeRole::BodySmall,
    }
}

/// Resolve `(font_size_px, line_height_px, FontWeight)` from M3E's
/// [`TypeRole`] scale (using `.emphasized()` when `bold` is requested), while
/// still honoring explicit `app.text_weights` overrides from `style!`.
pub(crate) fn text_metrics(style: TextStyle, bold: bool) -> (f32, f32, FontWeight) {
    let role = type_role(style);
    let scale = if bold {
        role.emphasized()
    } else {
        role.scale()
    };
    let size = scale.font_size.0 * BASE_PX;
    let line = scale.line_height.0 * BASE_PX;
    let base_weight = if bold {
        // Ensure explicit bold reads clearly distinct even on 500-weight roles.
        FontWeight(f32::from(scale.font_weight).max(600.0))
    } else {
        FontWeight(f32::from(scale.font_weight))
    };
    let style_name = match style {
        TextStyle::LargeTitle => "large_title",
        TextStyle::Title => "title",
        TextStyle::Title2 => "title2",
        TextStyle::Title3 => "title3",
        TextStyle::Headline => "headline",
        TextStyle::Subheadline => "subheadline",
        TextStyle::Body => "body",
        TextStyle::Callout => "callout",
        TextStyle::Footnote => "footnote",
        TextStyle::Caption => "caption",
        TextStyle::Caption2 => "caption2",
        TextStyle::Control => "control",
        TextStyle::Code => "code",
    };
    let own = bern_gpui::host_kit::host::text_weights()
        .iter()
        .find(|(name, _, _)| *name == style_name)
        .map(|(_, weight, custom_size)| (*weight, *custom_size));
    match own {
        Some((own_weight, own_size)) => {
            let size_now = own_size.unwrap_or(size);
            let weight_now = if bold {
                FontWeight(f32::from(own_weight).max(600.0))
            } else {
                FontWeight(f32::from(own_weight))
            };
            (size_now, (line * size_now / size).round(), weight_now)
        }
        None => (size, line, base_weight),
    }
}

/// Resolve M3E text foreground color for Bern's [`Emphasis`] when no explicit
/// color role is set.
pub(crate) fn emphasis_color(c: &Ctx, emphasis: Emphasis) -> Rgba {
    match emphasis {
        Emphasis::Primary => c.foreground(),
        Emphasis::Secondary => mat_color(ColorRole::ON_SURFACE_VARIANT),
        Emphasis::Tertiary => {
            let mut muted = mat_color(ColorRole::ON_SURFACE_VARIANT);
            muted.a *= 0.72;
            muted
        }
    }
}

pub(crate) fn text(c: &Ctx, content: String, props: TextProps) -> El {
    let metrics = text_metrics(props.style, props.bold);
    let color = match (props.color, props.emphasis) {
        (Some(role), _) => c.color(role),
        (None, emphasis) => emphasis_color(c, emphasis),
    };
    bern_gpui::host_kit::content::render_text_with(c, content, props, metrics, color)
}

/// Material 3 Expressive `Label`: Material Symbol icon paired with M3E
/// `TypeRole` typography.
pub(crate) fn label(
    c: &Ctx,
    title: String,
    icon: Option<&'static str>,
    style: TextStyle,
    color: Option<&'static str>,
    font_size: Option<f32>,
    icon_only: bool,
) -> El {
    let (size, line, weight) = text_metrics(style, false);
    let (size, line) = match font_size {
        Some(custom) => (custom, (custom * line / size).round()),
        None => (size, line),
    };
    let color = color
        .map(|role| c.color(role))
        .unwrap_or_else(|| c.foreground());
    if icon_only {
        return match icon {
            Some(name) => md3_icons::render_icon(name, size + 2.0, color),
            None => div().into_any_element(),
        };
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(8.0))
        .text_size(px(size))
        .line_height(px(line))
        .font_weight(weight)
        .text_color(color)
        .children(icon.map(|name| md3_icons::render_icon(name, size + 2.0, color)))
        .child(title)
        .into_any_element()
}

/// Material 3 Expressive `Progress(style: ring)`:
/// - Indeterminate (`total <= 0.0`): renders M3E's signature morphing-polygon
///   [`LoadingIndicator`].
/// - Determinate (`total > 0.0`): renders [`CircularProgress`] (wavy Expressive
///   ring for larger sizes, clean flat ring for compact badges/cells).
pub(crate) fn progress_ring(c: &Ctx, value: f64, total: f64, width: f32, stroke: f32) -> El {
    let id = ElementId::Name(format!("{}.progress_ring", c.key("progress_ring")).into());
    if total <= 0.0 || !total.is_finite() {
        return LoadingIndicator::new(id, "Loading")
            .size(width.max(24.0))
            .into_any_element();
    }
    let fraction = (value / total).clamp(0.0, 1.0) as f32;
    let mut ring = CircularProgress::new(id, "Progress")
        .value(Some(fraction))
        .size(width.max(16.0))
        .thickness(px(stroke.max(2.0)))
        .show_track(true);
    if width >= 32.0 {
        ring = ring.wavy();
    }
    ring.into_any_element()
}

/// Material 3 Expressive `Progress`: [`LinearProgress`] supporting both
/// determinate (Expressive wavy track with stop indicator) and indeterminate
/// states, with an optional M3E `LabelMedium` caption above it.
pub(crate) fn progress(c: &Ctx, value: Option<(f64, f64)>, label: Option<String>) -> El {
    let accessible = label.as_deref().unwrap_or("Progress").to_string();
    let id = ElementId::Name(format!("{}.progress", c.key("progress")).into());
    let fraction = value.map(|(v, total)| {
        if total > 0.0 && total.is_finite() {
            (v / total).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    });
    let mut bar = LinearProgress::new(id, accessible).value(fraction);
    if fraction.is_some() {
        bar = bar.wavy();
    }
    let Some(text) = label else {
        return c.grow().apply(div().w_full().child(bar)).into_any_element();
    };
    let label_scale = TypeRole::LabelMedium.scale();
    c.grow()
        .apply(
            div()
                .flex()
                .flex_col()
                .gap(rem(6.0))
                .w_full()
                .child(
                    div()
                        .text_size(label_scale.font_size)
                        .line_height(label_scale.line_height)
                        .font_weight(FontWeight(f32::from(label_scale.font_weight)))
                        .text_color(mat_color(ColorRole::ON_SURFACE_VARIANT))
                        .child(text),
                )
                .child(bar),
        )
        .into_any_element()
}
