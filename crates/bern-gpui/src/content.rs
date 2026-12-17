//! What content shows: text in the type scale, labels with icons, pictures
//! of declared resources and progress.

use crate::El;
use crate::ctx::Ctx;
use crate::units::px;
use gpui::{
    FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, Styled, StyledImage,
    div, img, point,
};

/// `Text.style`, after the Web specification's type scale.
#[derive(Clone, Copy, Debug, Default)]
pub enum TextStyle {
    LargeTitle,
    Title,
    Title2,
    Title3,
    Headline,
    Subheadline,
    #[default]
    Body,
    Callout,
    Footnote,
    Caption,
    Caption2,
    /// A button title's font.
    Control,
    /// Monospaced, a little smaller than body.
    Code,
}

impl TextStyle {
    fn name(self) -> &'static str {
        match self {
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
        }
    }

    /// Size and line height in points, and weight: the type scale's, or
    /// the application's own for the style.
    pub(crate) fn metrics(self) -> (f32, f32, FontWeight) {
        let (size, line, weight) = self.scale();
        let own = crate::host::host()
            .def
            .text_weights
            .iter()
            .find(|(style, _, _)| *style == self.name())
            .map(|(_, weight, size)| (*weight, *size));
        match own {
            Some((own, own_size)) => {
                let size_now = own_size.unwrap_or(size);
                (
                    size_now,
                    (line * size_now / size).round(),
                    FontWeight(f32::from(own)),
                )
            }
            None => (size, line, weight),
        }
    }

    fn scale(self) -> (f32, f32, FontWeight) {
        let kind = match self {
            TextStyle::LargeTitle => bern_surface::controls::TextStyleKind::LargeTitle,
            TextStyle::Title => bern_surface::controls::TextStyleKind::Title,
            TextStyle::Title2 => bern_surface::controls::TextStyleKind::Title2,
            TextStyle::Title3 => bern_surface::controls::TextStyleKind::Title3,
            TextStyle::Headline => bern_surface::controls::TextStyleKind::Headline,
            TextStyle::Subheadline => bern_surface::controls::TextStyleKind::Subheadline,
            TextStyle::Body => bern_surface::controls::TextStyleKind::Body,
            TextStyle::Callout => bern_surface::controls::TextStyleKind::Callout,
            TextStyle::Footnote => bern_surface::controls::TextStyleKind::Footnote,
            TextStyle::Caption => bern_surface::controls::TextStyleKind::Caption,
            TextStyle::Caption2 => bern_surface::controls::TextStyleKind::Caption2,
            TextStyle::Control => bern_surface::controls::TextStyleKind::Control,
            TextStyle::Code => bern_surface::controls::TextStyleKind::Code,
        };
        let t = bern_surface::controls::text_scale(kind);
        (
            t.size,
            t.line_height.unwrap_or((t.size * 1.4).round()),
            FontWeight(f32::from(t.weight)),
        )
    }
}

/// The platform's monospaced font, for `style: code`.
const MONOSPACE: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else if cfg!(target_os = "windows") {
    "Cascadia Mono"
} else {
    "monospace"
};

/// `Text.emphasis`.
#[derive(Clone, Copy, Debug, Default)]
pub enum Emphasis {
    #[default]
    Primary,
    Secondary,
    Tertiary,
}

impl Emphasis {
    fn role(self) -> &'static str {
        match self {
            Emphasis::Primary => "text.primary",
            Emphasis::Secondary => "text.secondary",
            Emphasis::Tertiary => "text.placeholder",
        }
    }
}

/// How a `Text` shows.
#[derive(Clone, Debug, Default)]
pub struct TextProps {
    pub style: TextStyle,
    pub emphasis: Emphasis,
    /// At most this many lines, the last ending in an ellipsis.
    pub lines: Option<usize>,
    /// A size in points in place of the style's.
    pub size: Option<f32>,
    /// A theme role in place of the emphasis, as `Text(color:)` names it.
    pub color: Option<&'static str>,
    /// The height of each line in points.
    pub line_height: Option<f32>,
    /// The content is inline Markdown.
    pub markdown: bool,
    /// The color role of a mark under each line (`mark`).
    pub mark: Option<&'static str>,
    /// Bold while its condition holds (`bold`).
    pub bold: bool,
    /// JSON scalar-indexed [start, end, reading] ranges.
    pub ruby: Option<String>,
    /// Whether the user may select and copy the text.
    pub selectable: bool,
    /// Character progress lit so far (`Text(lit:)`): negative means fully lit.
    pub lit: Option<f64>,
    /// Timed character route (`Text(lit_path:)`).
    pub lit_path: Option<String>,
    /// Clock seconds for `lit_path` (`Text(lit_clock:)`).
    pub lit_clock: Option<f64>,
    /// Unix epoch seconds when `lit_clock` was captured (`Text(lit_since:)`).
    pub lit_since: Option<f64>,
    /// Visual text treatment (`Text(effect:)`): `""`/`"none"`, `"shadow"`, or `"outline"`.
    pub effect: Option<String>,
    /// Optional font family override (`Text(font_family:)`): `""` inherits window/platform default.
    pub font_family: Option<String>,
    /// Horizontal line alignment (`Text(align:)`): `None` keeps GPUI's default.
    pub align: Option<gpui::TextAlign>,
    /// Whether newly appended characters fade in progressively (`Text(streaming:)`).
    pub streaming: bool,
    /// Stable per-element key for streaming fade state (`None` disables tracking).
    pub stream_key: Option<String>,
}

/// Horizontal offset GPUI applies to a single shaped line of `line_width`
/// inside a box of `container_width` for `align`.
pub(crate) fn align_offset(
    align: gpui::TextAlign,
    container_width: gpui::Pixels,
    line_width: gpui::Pixels,
) -> gpui::Pixels {
    let extra = (container_width - line_width).max(px(0.0));
    match align {
        gpui::TextAlign::Left => px(0.0),
        gpui::TextAlign::Center => extra / 2.0,
        gpui::TextAlign::Right => extra,
    }
}

/// `Text`.
pub fn text(c: &Ctx, content: String, props: TextProps) -> El {
    crate::kit::active().text(c, content, props)
}

pub(crate) fn default_text(c: &Ctx, content: String, props: TextProps) -> El {
    let (size, line, weight) = props.style.metrics();
    let weight = if props.bold {
        gpui::FontWeight::BOLD
    } else {
        weight
    };
    let color = match (props.color, props.emphasis) {
        (Some(role), _) => c.color(role),
        (None, Emphasis::Primary) => c.foreground(),
        (None, emphasis) => c.color(emphasis.role()),
    };
    render_text_with(c, content, props, (size, line, weight), color)
}

/// Shared text layout/rendering helper for external kits that supply custom
/// typography metrics and foreground color while preserving markdown, ruby,
/// blur, and text-mark semantics.
pub fn render_text_with(
    c: &Ctx,
    content: String,
    props: TextProps,
    (size, line, weight): (f32, f32, gpui::FontWeight),
    color: gpui::Rgba,
) -> El {
    let (size, line) = match props.size {
        Some(custom) => (custom, (custom * line / size).round()),
        None => (size, line),
    };
    let mut annotations = ruby_ranges(&content, props.ruby.as_deref().unwrap_or(""));
    let inline = props.markdown.then(|| crate::markdown::parse(&content));
    if let Some(inline) = &inline {
        annotations = ruby_markdown_ranges(&content, &inline.text, annotations);
    }
    let line = if annotations.is_empty() {
        props.line_height.unwrap_or(line)
    } else {
        props.line_height.unwrap_or(line).max(size * 2.1)
    };
    let custom_font = props
        .font_family
        .as_deref()
        .map(str::trim)
        .filter(|family| !family.is_empty())
        .map(str::to_string);
    let element = match (props.style, custom_font) {
        (_, Some(family)) => div().font_family(family),
        (TextStyle::Code, None) => div().font_family(MONOSPACE),
        _ => div(),
    };
    let blur = c.blur();
    let element = element
        .text_size(px(size))
        .line_height(px(line))
        .font_weight(weight)
        .text_color(color);
    let element = match props.align {
        Some(align) => element.text_align(align),
        None => element,
    };
    // Never wider than its container: narrower than its single line, it
    // wraps, or with a number of lines ends in an ellipsis.
    let element = element.min_w(px(0.0)).max_w(gpui::relative(1.0));
    let line_limit = props.lines.filter(|&lines| lines > 0);
    let element = match line_limit {
        Some(1) => element.truncate(),
        Some(lines) => element.line_clamp(lines),
        None => element,
    };
    let element = c.grow().apply(element);
    let element = if annotations.is_empty() {
        element
    } else {
        element.relative().child(ruby_ink(
            inline
                .as_ref()
                .map_or_else(|| content.clone(), |inline| inline.text.clone()),
            annotations,
            inline
                .as_ref()
                .map_or_else(Vec::new, |inline| inline.marks.clone()),
            (color, c.color("accent.text")),
            blur,
            px(line),
            line_limit,
        ))
    };
    // Blurred, the text keeps its place but is drawn as spread copies.
    if blur > 0.05 {
        return element
            .relative()
            .text_color(gpui::transparent_black())
            .child(content.clone())
            .child(crate::filters::blurred_text(
                content, color, blur, line_limit,
            ))
            .into_any_element();
    }
    // A mark is drawn behind the text, taking no room.
    let element = match props.mark {
        Some(role) => {
            element
                .relative()
                .child(mark(content.clone(), c.color(role), px(line), line_limit))
        }
        None => element,
    };
    let element = if props.selectable {
        element.cursor_text()
    } else {
        element
    };
    if let Some(lit_val) = props.lit {
        let route = props
            .lit_path
            .as_deref()
            .filter(|p| !p.is_empty())
            .map(|path| {
                bern_ffi::overlay::Route::new(
                    path,
                    props.lit_clock.unwrap_or(0.0),
                    props.lit_since.unwrap_or(0.0),
                )
            });
        return element
            .child(LitText {
                text: content,
                color,
                lit: lit_val,
                route,
            })
            .into_any_element();
    }
    if let Some(stream_key) = props.stream_key {
        let now = crate::motion::now();
        let reduced = crate::motion::reduced(c);
        let listing = c.listing();
        if let Some(inline) = inline {
            let fade_ranges = stream_fade_ranges(
                &c.win().id,
                &stream_key,
                &inline.text,
                props.streaming,
                reduced,
                listing,
                now,
            );
            if !fade_ranges.is_empty() {
                let base_highlights = markdown_highlights(c, &inline.marks);
                let highlights = merge_stream_highlights(
                    inline.text.len(),
                    &base_highlights,
                    &fade_ranges,
                    color,
                );
                return element
                    .child(StreamFadeText {
                        text: inline.text,
                        highlights,
                        links: inline.links,
                        link_id: format!("md-{content:.32}"),
                    })
                    .into_any_element();
            }
            return element
                .child(markdown_element(inline, c, &content))
                .into_any_element();
        } else {
            let fade_ranges = stream_fade_ranges(
                &c.win().id,
                &stream_key,
                &content,
                props.streaming,
                reduced,
                listing,
                now,
            );
            if !fade_ranges.is_empty() {
                let highlights = merge_stream_highlights(content.len(), &[], &fade_ranges, color);
                return element
                    .child(StreamFadeText {
                        text: content,
                        highlights,
                        links: Vec::new(),
                        link_id: String::new(),
                    })
                    .into_any_element();
            }
            return element.child(content).into_any_element();
        }
    }
    if !props.markdown {
        return element.child(content).into_any_element();
    }
    element.child(markdown(c, &content)).into_any_element()
}

const STREAM_SLICE_CHARS: usize = 3;
const STREAM_STAGGER_MS: f64 = 16.0;
const STREAM_MAX_BURST_MS: f64 = 120.0;
const STREAM_FADE_DURATION_MS: f64 = 280.0;
const STREAM_FADE_DURATION: std::time::Duration = std::time::Duration::from_millis(280);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StreamFadeSlice {
    start_char: usize,
    end_char: usize,
    start_at: std::time::Instant,
}

#[derive(Default, Debug)]
struct StreamFadeTracker {
    initialized: bool,
    committed_chars: usize,
    slices: Vec<StreamFadeSlice>,
}

impl StreamFadeTracker {
    fn prune(&mut self, now: std::time::Instant) {
        self.slices
            .retain(|slice| now < slice.start_at + STREAM_FADE_DURATION);
    }

    fn update(
        &mut self,
        char_count: usize,
        streaming: bool,
        reduced: bool,
        now: std::time::Instant,
    ) {
        if reduced {
            self.initialized = true;
            self.committed_chars = char_count;
            self.slices.clear();
            return;
        }
        self.prune(now);
        if !self.initialized {
            self.initialized = true;
            if !streaming {
                self.committed_chars = char_count;
                self.slices.clear();
                return;
            }
            self.committed_chars = 0;
        }
        if char_count < self.committed_chars {
            for slice in &mut self.slices {
                slice.end_char = slice.end_char.min(char_count);
            }
            self.slices
                .retain(|slice| slice.start_char < slice.end_char);
            self.committed_chars = char_count;
        } else if char_count > self.committed_chars {
            if streaming {
                self.push_slices(self.committed_chars, char_count, now);
            }
            self.committed_chars = char_count;
        }
    }

    fn push_slices(&mut self, from_char: usize, to_char: usize, now: std::time::Instant) {
        let added = to_char.saturating_sub(from_char);
        if added == 0 {
            return;
        }
        let count = added.div_ceil(STREAM_SLICE_CHARS);
        let step_ms = if count <= 1 {
            0.0
        } else {
            STREAM_STAGGER_MS.min(STREAM_MAX_BURST_MS / (count - 1) as f64)
        };
        for i in 0..count {
            let start_char = from_char + i * STREAM_SLICE_CHARS;
            let end_char = (start_char + STREAM_SLICE_CHARS).min(to_char);
            let delay = std::time::Duration::from_secs_f64((i as f64 * step_ms) / 1000.0);
            self.slices.push(StreamFadeSlice {
                start_char,
                end_char,
                start_at: now + delay,
            });
        }
    }

    fn active_byte_ranges(
        &mut self,
        text: &str,
        now: std::time::Instant,
    ) -> Vec<(std::ops::Range<usize>, f32)> {
        self.prune(now);
        if self.slices.is_empty() {
            return Vec::new();
        }
        let offsets: Vec<usize> = text
            .char_indices()
            .map(|(idx, _)| idx)
            .chain(std::iter::once(text.len()))
            .collect();
        let char_count = offsets.len().saturating_sub(1);
        let mut ranges = Vec::with_capacity(self.slices.len());
        for slice in &self.slices {
            let start = slice.start_char.min(char_count);
            let end = slice.end_char.min(char_count);
            if start >= end {
                continue;
            }
            let alpha = if now <= slice.start_at {
                0.0
            } else {
                let elapsed_ms = now.duration_since(slice.start_at).as_secs_f64() * 1000.0;
                let p = (elapsed_ms / STREAM_FADE_DURATION_MS).clamp(0.0, 1.0);
                (1.0 - (1.0 - p).powi(3)) as f32
            };
            ranges.push((offsets[start]..offsets[end], alpha));
        }
        ranges
    }

    fn is_active(&self) -> bool {
        !self.slices.is_empty()
    }
}

struct StreamFadeEntry {
    window: String,
    seen: bool,
    tracker: StreamFadeTracker,
}

thread_local! {
    static STREAM_STATES: std::cell::RefCell<std::collections::HashMap<String, StreamFadeEntry>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub(crate) fn begin_streaming(window: &str) {
    STREAM_STATES.with(|states| {
        for entry in states.borrow_mut().values_mut() {
            if entry.window == window {
                entry.seen = false;
            }
        }
    });
}

/// Sweep unseen streaming text entries for `window` and return whether another
/// animation frame is needed for active fade-in slices.
pub(crate) fn end_streaming(window: &str, closed: bool) -> bool {
    let mut animate = false;
    STREAM_STATES.with(|states| {
        let mut states = states.borrow_mut();
        states.retain(|_, entry| entry.window != window || (entry.seen && !closed));
        if !closed {
            for entry in states.values() {
                if entry.window == window && entry.tracker.is_active() {
                    animate = true;
                    break;
                }
            }
        }
    });
    animate
}

fn stream_fade_ranges(
    window: &str,
    stream_key: &str,
    display_text: &str,
    streaming: bool,
    reduced: bool,
    listing: bool,
    now: std::time::Instant,
) -> Vec<(std::ops::Range<usize>, f32)> {
    if listing {
        return Vec::new();
    }
    let key = format!("{window}/stream:{stream_key}");
    let char_count = display_text.chars().count();
    STREAM_STATES.with(|states| {
        let mut states = states.borrow_mut();
        let entry = states.entry(key).or_insert_with(|| StreamFadeEntry {
            window: window.to_string(),
            seen: true,
            tracker: StreamFadeTracker::default(),
        });
        entry.seen = true;
        entry.tracker.update(char_count, streaming, reduced, now);
        entry.tracker.active_byte_ranges(display_text, now)
    })
}

/// Merge base Markdown highlights and streaming fade-in alpha ranges into a
/// sorted, non-overlapping highlight list suitable for `StyledText::with_highlights`.
fn merge_stream_highlights(
    text_len: usize,
    base: &[(std::ops::Range<usize>, gpui::HighlightStyle)],
    fades: &[(std::ops::Range<usize>, f32)],
    base_color: gpui::Rgba,
) -> Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> {
    if fades.is_empty() {
        return base.to_vec();
    }
    let mut boundaries = Vec::with_capacity((base.len() + fades.len()) * 2);
    for (range, _) in base {
        let start = range.start.min(text_len);
        let end = range.end.min(text_len);
        if start < end {
            boundaries.push(start);
            boundaries.push(end);
        }
    }
    for (range, _) in fades {
        let start = range.start.min(text_len);
        let end = range.end.min(text_len);
        if start < end {
            boundaries.push(start);
            boundaries.push(end);
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();

    let mut merged: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> = Vec::new();
    for pair in boundaries.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if start >= end {
            continue;
        }
        let mut style = gpui::HighlightStyle::default();
        let mut has_base = false;
        for (range, b) in base {
            if range.start <= start && end <= range.end {
                has_base = true;
                if b.color.is_some() {
                    style.color = b.color;
                }
                if b.font_weight.is_some() {
                    style.font_weight = b.font_weight;
                }
                if b.font_style.is_some() {
                    style.font_style = b.font_style;
                }
                if b.background_color.is_some() {
                    style.background_color = b.background_color;
                }
                if b.underline.is_some() {
                    style.underline = b.underline;
                }
                if b.strikethrough.is_some() {
                    style.strikethrough = b.strikethrough;
                }
                if b.fade_out.is_some() {
                    style.fade_out = b.fade_out;
                }
            }
        }
        let mut fade_alpha: Option<f32> = None;
        for (range, alpha) in fades {
            if range.start <= start && end <= range.end {
                fade_alpha = Some(match fade_alpha {
                    Some(prev) => prev.min(*alpha),
                    None => *alpha,
                });
            }
        }
        if let Some(alpha) = fade_alpha {
            let alpha = alpha.clamp(0.0, 1.0);
            style.color = Some(match style.color {
                Some(color) => gpui::Hsla {
                    a: color.a * alpha,
                    ..color
                },
                None => base_color.opacity(alpha).into(),
            });
            if let Some(ref mut underline) = style.underline
                && let Some(ref mut color) = underline.color
            {
                color.a *= alpha;
            }
            if let Some(ref mut struck) = style.strikethrough
                && let Some(ref mut color) = struck.color
            {
                color.a *= alpha;
            }
            if let Some(ref mut bg) = style.background_color {
                bg.a *= alpha;
            }
            merged.push((start..end, style));
        } else if has_base {
            merged.push((start..end, style));
        }
    }
    merged
}

/// Streaming text with active fade-in slices (`Text(streaming:)`).
#[derive(gpui::IntoElement)]
struct StreamFadeText {
    text: String,
    highlights: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)>,
    links: Vec<(std::ops::Range<usize>, String)>,
    link_id: String,
}

impl gpui::RenderOnce for StreamFadeText {
    fn render(self, window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        window.request_animation_frame();
        let styled = gpui::StyledText::new(self.text).with_highlights(self.highlights);
        if self.links.is_empty() {
            return styled.into_any_element();
        }
        let ranges: Vec<_> = self.links.iter().map(|(range, _)| range.clone()).collect();
        let addresses: Vec<String> = self.links.into_iter().map(|(_, address)| address).collect();
        gpui::InteractiveText::new(gpui::ElementId::Name(self.link_id.into()), styled)
            .on_click(ranges, move |index, _, cx| {
                if let Some(address) = addresses.get(index) {
                    cx.open_url(address);
                }
            })
            .into_any_element()
    }
}

/// Karaoke-style progressively lit text (`Text(lit:, lit_path:, lit_clock:, lit_since:)`).
#[derive(gpui::IntoElement)]
struct LitText {
    text: String,
    color: gpui::Rgba,
    lit: f64,
    route: Option<bern_ffi::overlay::Route>,
}

impl gpui::RenderOnce for LitText {
    fn render(self, window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        const FADED: f32 = 0.4;
        let place = if self.lit < 0.0 {
            self.lit
        } else if let Some(route) = &self.route {
            if route.moving() {
                window.request_animation_frame();
            }
            if route.points.is_empty() {
                self.lit
            } else {
                route.place()
            }
        } else {
            self.lit
        };
        if place < 0.0 {
            return gpui::StyledText::new(self.text).into_any_element();
        }
        let offsets: Vec<usize> = self
            .text
            .char_indices()
            .map(|(idx, _)| idx)
            .chain(std::iter::once(self.text.len()))
            .collect();
        let char_count = offsets.len().saturating_sub(1);
        let whole = (place.floor().max(0.0) as usize).min(char_count);
        let fract = if whole < char_count {
            place.fract().clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let mut highlights: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> = Vec::new();
        if whole < char_count {
            if fract > 0.01 {
                let edge_alpha = FADED + (1.0 - FADED) * fract;
                highlights.push((
                    offsets[whole]..offsets[whole + 1],
                    gpui::HighlightStyle {
                        color: Some(self.color.opacity(edge_alpha).into()),
                        ..Default::default()
                    },
                ));
                if whole + 1 < char_count {
                    highlights.push((
                        offsets[whole + 1]..self.text.len(),
                        gpui::HighlightStyle {
                            color: Some(self.color.opacity(FADED).into()),
                            ..Default::default()
                        },
                    ));
                }
            } else {
                highlights.push((
                    offsets[whole]..self.text.len(),
                    gpui::HighlightStyle {
                        color: Some(self.color.opacity(FADED).into()),
                        ..Default::default()
                    },
                ));
            }
        }
        gpui::StyledText::new(self.text)
            .with_highlights(highlights)
            .into_any_element()
    }
}

/// Resolve scalar indices once, before native shaping uses UTF-8 offsets.
fn ruby_ranges(content: &str, source: &str) -> Vec<(std::ops::Range<usize>, String)> {
    let Ok(ranges) = serde_json::from_str::<Vec<(usize, usize, String)>>(source) else {
        return Vec::new();
    };
    let offsets: Vec<_> = content
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(content.len()))
        .collect();
    let mut previous = 0;
    let mut result = Vec::new();
    for (start, end, reading) in ranges {
        if start < previous
            || start >= end
            || end >= offsets.len()
            || reading.is_empty()
            || reading.contains(['\n', '\r'])
        {
            continue;
        }
        let range = offsets[start]..offsets[end];
        if content[range.clone()].contains(['\n', '\r']) {
            continue;
        }
        result.push((range, reading));
        previous = end;
    }
    result
}

/// Carry source ranges through the existing parser, accepting a mapping
/// only when adding boundary sentinels did not change Markdown semantics.
fn ruby_markdown_ranges(
    source: &str,
    plain: &str,
    ranges: Vec<(std::ops::Range<usize>, String)>,
) -> Vec<(std::ops::Range<usize>, String)> {
    if source.contains(['\u{fdd0}', '\u{fdd1}']) {
        return Vec::new();
    }
    ranges
        .into_iter()
        .filter_map(|(range, reading)| {
            let marked = format!(
                "{}\u{fdd0}{}\u{fdd1}{}",
                &source[..range.start],
                &source[range.clone()],
                &source[range.end..]
            );
            let mapped = crate::markdown::parse(&marked).text;
            if mapped.replace(['\u{fdd0}', '\u{fdd1}'], "") != plain {
                return None;
            }
            let start = mapped.find('\u{fdd0}')?;
            let end = mapped
                .find('\u{fdd1}')?
                .checked_sub('\u{fdd0}'.len_utf8())?;
            (start < end).then_some((start..end, reading))
        })
        .collect()
}

/// Readings are painted from the same shaped base glyph advances; they do
/// not add characters to the text element or change its wrap opportunities.
fn ruby_ink(
    content: String,
    ranges: Vec<(std::ops::Range<usize>, String)>,
    marks: Vec<(std::ops::Range<usize>, crate::markdown::Mark)>,
    (color, accent): (gpui::Rgba, gpui::Rgba),
    blur: f32,
    line: gpui::Pixels,
    lines: Option<usize>,
) -> El {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let mut style = window.text_style();
            let align = style.text_align;
            let size = style.font_size.to_pixels(window.rem_size());
            let offsets = if blur > 0.05 {
                let taps = crate::filters::taps(blur, window.scale_factor());
                let stroke = f32::from(size) * 0.5 * (0.06 + 0.06 * (style.font_weight.0 / 700.0));
                let alpha = crate::filters::tap_alpha(blur, stroke, taps.len()) * color.a;
                style.color = gpui::Rgba { a: alpha, ..color }.into();
                taps
            } else {
                style.color = color.into();
                vec![point(px(0.0), px(0.0))]
            };
            let mut boundaries = vec![0, content.len()];
            for (range, _) in &marks {
                boundaries.extend([range.start, range.end]);
            }
            boundaries.sort_unstable();
            boundaries.dedup();
            let style_at = |at: usize| {
                let mut style = style.clone();
                for (range, mark) in &marks {
                    if !range.contains(&at) {
                        continue;
                    }
                    style = style.highlight(match mark {
                        crate::markdown::Mark::Strong => gpui::HighlightStyle {
                            font_weight: Some(FontWeight::BOLD),
                            ..Default::default()
                        },
                        crate::markdown::Mark::Emphasis => gpui::HighlightStyle {
                            font_style: Some(gpui::FontStyle::Italic),
                            ..Default::default()
                        },
                        crate::markdown::Mark::Link => gpui::HighlightStyle {
                            color: Some(accent.into()),
                            ..Default::default()
                        },
                        _ => gpui::HighlightStyle::default(),
                    });
                }
                style
            };
            let runs: Vec<_> = boundaries
                .windows(2)
                .map(|pair| style_at(pair[0]).to_run(pair[1] - pair[0]))
                .collect();
            let Ok(shaped) = window.text_system().shape_text(
                content.clone().into(),
                size,
                &runs,
                (lines != Some(1)).then_some(bounds.size.width),
                lines,
            ) else {
                return;
            };
            let mut paragraph_offset = 0;
            let mut row = 0;
            for paragraph in &shaped {
                let layout = &paragraph.unwrapped_layout;
                let mut start = 0;
                let mut ends: Vec<_> = paragraph
                    .wrap_boundaries
                    .iter()
                    .map(|b| layout.runs[b.run_ix].glyphs[b.glyph_ix].index)
                    .collect();
                ends.push(paragraph.text.len());
                for end in ends {
                    if lines.is_some_and(|limit| row >= limit) {
                        return;
                    }
                    let row_start_x = layout.x_for_index(start);
                    let row_end_x = if end == paragraph.text.len() {
                        layout.width
                    } else {
                        layout.x_for_index(end)
                    };
                    let row_width = (row_end_x - row_start_x).max(px(0.0));
                    let row_align = align_offset(align, bounds.size.width, row_width);
                    for (range, reading) in &ranges {
                        let a = range.start.max(paragraph_offset + start);
                        let b = range.end.min(paragraph_offset + end);
                        if a >= b {
                            continue;
                        }
                        let total = content[range.clone()].chars().count();
                        let before = content[range.start..a].chars().count();
                        let through = content[range.start..b].chars().count();
                        let chars: Vec<_> = reading.chars().collect();
                        let reading: String = chars
                            [chars.len() * before / total..chars.len() * through / total]
                            .iter()
                            .collect();
                        if reading.is_empty() {
                            continue;
                        }
                        let x1 = layout.x_for_index(a - paragraph_offset);
                        let x2 = layout.x_for_index(b - paragraph_offset);
                        let width = (x2 - x1).abs();
                        if width <= px(0.0) {
                            continue;
                        }
                        let reading_run = style_at(a).to_run(reading.len());
                        let mut ink = window.text_system().shape_line(
                            reading.clone().into(),
                            size * 0.5,
                            std::slice::from_ref(&reading_run),
                            None,
                        );
                        if ink.width > width {
                            ink = window.text_system().shape_line(
                                reading.into(),
                                size * (0.5 * f32::from(width) / f32::from(ink.width)),
                                std::slice::from_ref(&reading_run),
                                None,
                            );
                        }
                        let origin = point(
                            bounds.origin.x + row_align + x1.min(x2) - row_start_x
                                + (width - ink.width) / 2.0,
                            bounds.origin.y + line * row as f32 + (line - size) / 2.0 - size * 0.55,
                        );
                        for offset in &offsets {
                            let _ = ink.paint(
                                origin + *offset,
                                size * 0.55,
                                gpui::TextAlign::Left,
                                Some(width),
                                window,
                                cx,
                            );
                        }
                    }
                    start = end;
                    row += 1;
                }
                paragraph_offset += paragraph.text.len() + 1;
            }
        },
    )
    .absolute()
    .size_full()
    .into_any_element()
}

/// `Text(mark:)`: a capsule of `color` under each line of `content`, from
/// 74 % to 98 % of the line's height and 0.4 em longer than the line, laid
/// out as the text is, in its font, at the width it is given.
fn mark(content: String, color: gpui::Rgba, line: gpui::Pixels, lines: Option<usize>) -> El {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let style = window.text_style();
            let size = style.font_size.to_pixels(window.rem_size());
            let run = style.to_run(content.len());
            let wrap = (lines != Some(1)).then_some(bounds.size.width);
            let Ok(shaped) =
                window
                    .text_system()
                    .shape_text(content.clone().into(), size, &[run], wrap, lines)
            else {
                return;
            };
            let _ = cx;
            let mut row = 0usize;
            for paragraph in shaped.iter() {
                let layout = &paragraph.unwrapped_layout;
                let mut start = 0usize;
                let mut ends: Vec<usize> = paragraph
                    .wrap_boundaries
                    .iter()
                    .map(|boundary| layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index)
                    .collect();
                ends.push(paragraph.text.len());
                for end in ends {
                    let left = layout.x_for_index(start);
                    let right = if end == paragraph.text.len() {
                        layout.width
                    } else {
                        layout.x_for_index(end)
                    };
                    let width = (right - left).max(gpui::px(0.0)).min(bounds.size.width);
                    start = end;
                    if lines.is_some_and(|lines| row >= lines) {
                        return;
                    }
                    if width > gpui::px(0.0) {
                        let band = line * 0.24;
                        let origin = gpui::point(
                            bounds.origin.x
                                + align_offset(style.text_align, bounds.size.width, width),
                            bounds.origin.y + line * row as f32 + line * 0.74,
                        );
                        window.paint_quad(
                            gpui::fill(
                                gpui::Bounds::new(origin, gpui::size(width + size * 0.4, band)),
                                color,
                            )
                            .corner_radii(band / 2.0),
                        );
                    }
                    row += 1;
                }
            }
        },
    )
    .absolute()
    .size_full()
    .into_any_element()
}

/// Inline Markdown highlights for parsed marks.
fn markdown_highlights(
    c: &Ctx,
    marks: &[(std::ops::Range<usize>, crate::markdown::Mark)],
) -> Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> {
    use crate::markdown::Mark;
    use gpui::{FontStyle, HighlightStyle, StrikethroughStyle, UnderlineStyle};
    let accent: gpui::Hsla = c.color("accent.text").into();
    marks
        .iter()
        .map(|(range, mark)| {
            let style = match mark {
                Mark::Strong => HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
                Mark::Emphasis => HighlightStyle {
                    font_style: Some(FontStyle::Italic),
                    ..Default::default()
                },
                Mark::Code => HighlightStyle {
                    background_color: Some(c.color("surface.panel").into()),
                    ..Default::default()
                },
                Mark::Struck => HighlightStyle {
                    strikethrough: Some(StrikethroughStyle {
                        thickness: px(1.0),
                        color: None,
                    }),
                    ..Default::default()
                },
                Mark::Link => HighlightStyle {
                    color: Some(accent),
                    underline: Some(UnderlineStyle {
                        thickness: px(1.0),
                        color: Some(accent),
                        wavy: false,
                    }),
                    ..Default::default()
                },
            };
            (range.clone(), style)
        })
        .collect()
}

fn markdown_element(inline: crate::markdown::Inline, c: &Ctx, source: &str) -> gpui::AnyElement {
    use gpui::{InteractiveText, StyledText};
    let highlights = markdown_highlights(c, &inline.marks);
    let text = StyledText::new(inline.text).with_highlights(highlights);
    if inline.links.is_empty() {
        return text.into_any_element();
    }
    let ranges: Vec<_> = inline
        .links
        .iter()
        .map(|(range, _)| range.clone())
        .collect();
    let addresses: Vec<String> = inline
        .links
        .into_iter()
        .map(|(_, address)| address)
        .collect();
    InteractiveText::new(
        gpui::ElementId::Name(format!("md-{source:.32}").into()),
        text,
    )
    .on_click(ranges, move |index, _, cx| {
        if let Some(address) = addresses.get(index) {
            cx.open_url(address);
        }
    })
    .into_any_element()
}

/// Inline Markdown as styled text; links open in the browser.
fn markdown(c: &Ctx, source: &str) -> gpui::AnyElement {
    markdown_element(crate::markdown::parse(source), c, source)
}

/// `Label`: an icon before a title, in a style of the type scale; with
/// `icon_only`, the icon alone, the title its accessible name.
pub fn label(
    c: &Ctx,
    title: String,
    icon: Option<&'static str>,
    style: TextStyle,
    color: Option<&'static str>,
    font_size: Option<f32>,
    icon_only: bool,
) -> El {
    crate::kit::active().label(c, title, icon, style, color, font_size, icon_only)
}

pub(crate) fn default_label(
    c: &Ctx,
    title: String,
    icon: Option<&'static str>,
    style: TextStyle,
    color: Option<&'static str>,
    font_size: Option<f32>,
    icon_only: bool,
) -> El {
    let (size, line, weight) = style.metrics();
    let (size, line) = match font_size {
        Some(custom) => (custom, (custom * line / size).round()),
        None => (size, line),
    };
    let color = color
        .map(|role| c.color(role))
        .unwrap_or_else(|| c.foreground());
    if icon_only {
        return match icon {
            Some(icon) => crate::icons::icon(icon, size + 2.0, color),
            None => div().into_any_element(),
        };
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .text_size(px(size))
        .line_height(px(line))
        .font_weight(weight)
        .text_color(color)
        .children(icon.map(|icon| crate::icons::icon(icon, size + 2.0, color)))
        .child(title)
        .into_any_element()
}

fn render_placeholder(build: &dyn Fn() -> Vec<El>) -> El {
    let mut items = build();
    if items.len() == 1 {
        items.pop().unwrap()
    } else {
        div().size_full().children(items).into_any_element()
    }
}

/// `Image` of a declared resource; `dark` is the picture for the dark
/// appearance, where the build drew one.
#[allow(clippy::too_many_arguments)]
pub fn image(
    c: &Ctx,
    resource: &'static str,
    dark: Option<&'static str>,
    width: Option<f32>,
    height: Option<f32>,
    corner: Option<f32>,
    fit: Fit,
    template: bool,
    aspect: Option<f32>,
    saturation: Option<f32>,
    spin: Option<(&str, crate::spin::Spin)>,
    covers: bool,
    placeholder: Option<std::rc::Rc<dyn Fn() -> Vec<El>>>,
    element_id: &str,
) -> El {
    let name = match dark {
        Some(dark) if c.theme().dark => dark,
        _ => resource,
    };
    let path = std::path::PathBuf::from(crate::host::resources_dir()).join(name);
    // A turning picture draws itself, turned.
    if let Some((element, spin)) = spin {
        let template = template.then(|| c.color("text.primary"));
        let picture = crate::spin::picture(
            c, element, &path, template, width, height, corner, fit, aspect, saturation, spin,
        );
        return if covers {
            div()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(picture)
                .into_any_element()
        } else {
            picture
        };
    }
    // A template's shape in the text color.
    let (source, picture): (gpui::ImageSource, crate::filters::Picture) = match template
        .then(|| tinted(&path, c.color("text.primary")))
        .flatten()
    {
        Some(rendered) => (
            rendered.clone().into(),
            crate::filters::Picture::Rendered(rendered),
        ),
        None => (
            path.clone().into(),
            crate::filters::Picture::Source(gpui::Resource::Path(path.clone().into())),
        ),
    };
    let element = img(source).object_fit(match fit {
        Fit::Contain => ObjectFit::Contain,
        Fit::Cover => ObjectFit::Cover,
        Fit::Fill => ObjectFit::Fill,
    });
    let element = match placeholder {
        Some(placeholder) => element.with_loading(move || render_placeholder(&*placeholder)),
        None => element,
    };
    let element = match width {
        Some(width) => element.w(px(width)),
        None => element,
    };
    let element = match height {
        Some(height) => element.h(px(height)),
        None => element,
    };
    let element = crate::look::round_corners(element, c.effective_corners(corner));
    // With one side given, the other follows the shape; with neither, it
    // is as wide as its container.
    let element = match aspect {
        Some(aspect) if width.is_none() && height.is_none() => {
            element.aspect_ratio(aspect).w_full().min_w(px(0.0))
        }
        Some(aspect) => element.aspect_ratio(aspect),
        None => element,
    };
    let img_id = (!crate::motion::reduced(c))
        .then(|| gpui::ElementId::Name(format!("{}#{name}#img", c.key(element_id)).into()));
    framed(
        c,
        element,
        covers,
        Filtered {
            key: resource,
            picture,
            fit,
            corner,
            saturation: saturation.unwrap_or(1.0).clamp(0.0, 1.0),
        },
        None,
        img_id,
    )
}

/// What a picture is drawn from when it is blurred or desaturated.
struct Filtered<'a> {
    key: &'a str,
    picture: crate::filters::Picture,
    fit: Fit,
    corner: Option<f32>,
    saturation: f32,
}

/// A picture placed: at its own size, or covering the room its container
/// gives without asking for any, as a layer of a `Stack` under the rest.
/// Blurred or desaturated, it keeps that place and draws itself filtered there.
fn framed(
    c: &Ctx,
    element: gpui::Img,
    covers: bool,
    filtered: Filtered<'_>,
    opacity: Option<f32>,
    img_id: Option<gpui::ElementId>,
) -> El {
    let blur = c.blur();
    if blur > 0.05 || filtered.saturation < 0.999 {
        let corners = c.effective_corners(filtered.corner);
        let key = format!("{}/{}", c.key(filtered.key), filtered.key);
        let painted = crate::filters::filtered_picture(
            key,
            filtered.picture,
            filtered.fit,
            blur,
            filtered.saturation,
            corners,
        );
        let element = element.opacity(0.0);
        return if covers {
            let box_el = div()
                .absolute()
                .inset_0()
                .child(element.size_full())
                .child(painted);
            match opacity {
                Some(alpha) => box_el.opacity(alpha).into_any_element(),
                None => box_el.into_any_element(),
            }
        } else {
            let filled = c.grow();
            let element = crate::Grow {
                flex: false,
                width: filled.width || filled.flex,
                height: filled.height || filled.flex,
                keep: false,
            }
            .apply(element.flex_none());
            let box_el = filled.apply(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .child(element)
                    .child(painted),
            );
            match opacity {
                Some(alpha) => box_el.opacity(alpha).into_any_element(),
                None => box_el.into_any_element(),
            }
        };
    }
    let element = match opacity {
        Some(alpha) => element.opacity(alpha),
        None => element,
    };
    if let Some(id) = img_id {
        let element = element.id(id);
        if covers {
            element.absolute().inset_0().size_full().into_any_element()
        } else {
            c.grow().apply(element.flex_none()).into_any_element()
        }
    } else if covers {
        element.absolute().inset_0().size_full().into_any_element()
    } else {
        c.grow().apply(element.flex_none()).into_any_element()
    }
}

const IMAGE_CACHE_LIMIT: usize = 128;

thread_local! {
    /// Template pictures recolored, by cache key and color.
    static TINTED: std::cell::RefCell<std::collections::HashMap<(String, u32), std::sync::Arc<gpui::RenderImage>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    /// In-memory decoded pictures (e.g. `bern::files::serve`), by cache key.
    static DECODED: std::cell::RefCell<std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn rgba_key(color: gpui::Rgba) -> u32 {
    u32::from_be_bytes([
        (color.r.clamp(0.0, 1.0) * 255.0) as u8,
        (color.g.clamp(0.0, 1.0) * 255.0) as u8,
        (color.b.clamp(0.0, 1.0) * 255.0) as u8,
        (color.a.clamp(0.0, 1.0) * 255.0) as u8,
    ])
}

fn tinted_cached(cache_key: &str, color: gpui::Rgba) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let key = (cache_key.to_string(), rgba_key(color));
    TINTED.with(|tinted| tinted.borrow().get(&key).cloned())
}

fn decoded_cached(cache_key: &str) -> Option<std::sync::Arc<gpui::RenderImage>> {
    DECODED.with(|decoded| decoded.borrow().get(cache_key).cloned())
}

/// Decode encoded image `bytes` and tint its alpha mask to `color`, caching
/// under `(cache_key, color)` with a bounded capacity.
fn tinted_bytes(
    cache_key: &str,
    bytes: &[u8],
    color: gpui::Rgba,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let key = (cache_key.to_string(), rgba_key(color));
    if let Some(found) = TINTED.with(|tinted| tinted.borrow().get(&key).cloned()) {
        return Some(found);
    }
    let mut picture = image::load_from_memory(bytes).ok()?.into_rgba8();
    let [r, g, b] =
        [color.r, color.g, color.b].map(|channel| (channel.clamp(0.0, 1.0) * 255.0) as u8);
    let a = color.a.clamp(0.0, 1.0);
    for pixel in picture.pixels_mut() {
        // BGRA, as GPUI keeps pictures.
        let alpha = (f32::from(pixel[3]) * a) as u8;
        *pixel = image::Rgba([b, g, r, alpha]);
    }
    let frame = image::Frame::new(picture);
    let rendered = std::sync::Arc::new(gpui::RenderImage::new(smallvec::smallvec![frame]));
    TINTED.with(|tinted| {
        let mut cache = tinted.borrow_mut();
        if cache.len() >= IMAGE_CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(key, rendered.clone());
    });
    Some(rendered)
}

/// Decode encoded image `bytes` directly into a GPUI BGRA [`gpui::RenderImage`],
/// caching under `cache_key` with a bounded capacity.
fn decoded_bytes(cache_key: &str, bytes: &[u8]) -> Option<std::sync::Arc<gpui::RenderImage>> {
    if let Some(found) = DECODED.with(|decoded| decoded.borrow().get(cache_key).cloned()) {
        return Some(found);
    }
    let mut picture = image::load_from_memory(bytes).ok()?.into_rgba8();
    for pixel in picture.pixels_mut() {
        // BGRA, as GPUI keeps pictures.
        pixel.0.swap(0, 2);
    }
    let frame = image::Frame::new(picture);
    let rendered = std::sync::Arc::new(gpui::RenderImage::new(smallvec::smallvec![frame]));
    DECODED.with(|decoded| {
        let mut cache = decoded.borrow_mut();
        if cache.len() >= IMAGE_CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(cache_key.to_string(), rendered.clone());
    });
    Some(rendered)
}

/// Tint an already-decoded GPUI BGRA [`gpui::RenderImage`] by its alpha channel
/// for remote or local HTTP `Image(rendering: template)` pictures.
fn tint_bgra_image(
    cache_key: &str,
    source: &gpui::RenderImage,
    color: gpui::Rgba,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let key = (cache_key.to_string(), rgba_key(color));
    if let Some(found) = TINTED.with(|tinted| tinted.borrow().get(&key).cloned()) {
        return Some(found);
    }
    let raw = source.as_bytes(0)?;
    let size = source.size(0);
    let width = u32::try_from(i32::from(size.width)).ok()?;
    let height = u32::try_from(i32::from(size.height)).ok()?;
    let expected = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_mul(4)?;
    if width == 0 || height == 0 || raw.len() < expected {
        return None;
    }
    let [r, g, b] =
        [color.r, color.g, color.b].map(|channel| (channel.clamp(0.0, 1.0) * 255.0) as u8);
    let a = color.a.clamp(0.0, 1.0);
    let mut out = vec![0u8; expected];
    for (src, dst) in raw[..expected]
        .as_chunks::<4>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        let alpha = (f32::from(src[3]) * a) as u8;
        dst[0] = b;
        dst[1] = g;
        dst[2] = r;
        dst[3] = alpha;
    }
    let buffer = image::RgbaImage::from_raw(width, height, out)?;
    let frame = image::Frame::new(buffer);
    let rendered = std::sync::Arc::new(gpui::RenderImage::new(smallvec::smallvec![frame]));
    TINTED.with(|tinted| {
        let mut cache = tinted.borrow_mut();
        if cache.len() >= IMAGE_CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(key, rendered.clone());
    });
    Some(rendered)
}

/// A picture's alpha in one color, as a template image draws.
fn tinted(path: &std::path::Path, color: gpui::Rgba) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let cache_key = path.to_string_lossy();
    if let Some(found) = tinted_cached(&cache_key, color) {
        return Some(found);
    }
    let bytes = std::fs::read(path).ok()?;
    tinted_bytes(&cache_key, &bytes, color)
}

#[derive(Default)]
struct ImageSlotState {
    current_url: String,
    shown: Option<std::sync::Arc<gpui::RenderImage>>,
    shown_url: String,
    shown_tint: Option<u32>,
    pending_fade: bool,
    fade_since: Option<std::time::Instant>,
    watch: Option<crate::pictures::Watch>,
}

#[derive(gpui::IntoElement)]
struct ClearImageSlot {
    key: gpui::ElementId,
    child: El,
}

impl gpui::RenderOnce for ClearImageSlot {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let state = window.use_keyed_state(self.key, cx, |_, _| ImageSlotState::default());
        state.update(cx, |s, _| {
            s.current_url.clear();
            s.shown = None;
            s.shown_url.clear();
            s.shown_tint = None;
            s.pending_fade = false;
            s.fade_since = None;
            s.watch = None;
        });
        self.child
    }
}

#[derive(gpui::IntoElement)]
struct ImageSlot {
    key: gpui::ElementId,
    url: String,
    is_remote: bool,
    resource: Option<gpui::Resource>,
    tinted: Option<std::sync::Arc<gpui::RenderImage>>,
    template_color: Option<gpui::Rgba>,
    reduced: bool,
    build: Box<dyn FnOnce(gpui::ImageSource, crate::filters::Picture, Option<f32>) -> El>,
}

impl gpui::RenderOnce for ImageSlot {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        const FADE_DURATION: f32 = 0.25;
        let state = window.use_keyed_state(self.key, cx, |_, _| ImageSlotState::default());
        state.update(cx, |s, _| {
            if s.current_url != self.url {
                s.current_url = self.url.clone();
                s.watch = self
                    .is_remote
                    .then(|| crate::pictures::Watch::new(&self.url));
                if s.shown.is_none() {
                    let mem_hit = self.is_remote && crate::pictures::is_memory_cached(&self.url);
                    s.pending_fade = self.is_remote && !mem_hit && !self.reduced;
                } else {
                    s.pending_fade = false;
                    s.fade_since = None;
                }
            }
        });
        let loaded = match (self.tinted, &self.resource) {
            (Some(rendered), _) => Some(Ok(rendered)),
            (None, Some(resource)) => window
                .use_asset::<gpui::ImgResourceLoader>(resource, cx)
                .map(|result| {
                    result.map(|image| match self.template_color {
                        Some(color) => {
                            let key = format!("{}#id:{}", self.url, image.id.0);
                            tint_bgra_image(&key, &image, color).unwrap_or(image)
                        }
                        None => image,
                    })
                }),
            (None, None) => None,
        };
        let tint_key = self.template_color.map(rgba_key);
        let (source, picture, opacity) = match loaded {
            Some(Ok(image)) => {
                let mut elapsed = None;
                state.update(cx, |s, _| {
                    if s.shown_url != self.url || s.shown_tint != tint_key {
                        if s.shown_url != self.url {
                            if s.shown.is_none() && s.pending_fade && !self.reduced {
                                s.fade_since = Some(std::time::Instant::now());
                            } else {
                                s.fade_since = None;
                            }
                            s.pending_fade = false;
                        }
                        s.shown = Some(image.clone());
                        s.shown_url = self.url.clone();
                        s.shown_tint = tint_key;
                    }
                    if let Some(since) = s.fade_since {
                        let secs = since.elapsed().as_secs_f32();
                        if secs >= FADE_DURATION {
                            s.fade_since = None;
                        } else {
                            elapsed = Some(secs);
                        }
                    }
                });
                let opacity = elapsed.map(|secs| {
                    window.request_animation_frame();
                    (secs / FADE_DURATION).clamp(0.0, 1.0)
                });
                (
                    gpui::ImageSource::Render(image.clone()),
                    crate::filters::Picture::Rendered(image),
                    opacity,
                )
            }
            None => {
                // Stale-while-revalidate: keep the last decoded image visible while
                // the new non-empty URL loads asynchronously.
                let stale = state.read(cx).shown.clone();
                if let Some(prev) = stale {
                    (
                        gpui::ImageSource::Render(prev.clone()),
                        crate::filters::Picture::Rendered(prev),
                        None,
                    )
                } else {
                    let picture = self
                        .resource
                        .map(crate::filters::Picture::Source)
                        .unwrap_or_else(|| {
                            crate::filters::Picture::Source(gpui::Resource::Uri(
                                self.url.clone().into(),
                            ))
                        });
                    (
                        gpui::ImageSource::Custom(std::sync::Arc::new(|_, _| None)),
                        picture,
                        None,
                    )
                }
            }
            Some(Err(err)) => {
                state.update(cx, |s, _| {
                    s.shown = None;
                    s.shown_url.clear();
                    s.shown_tint = None;
                    s.pending_fade = false;
                    s.fade_since = None;
                });
                let picture = self
                    .resource
                    .map(crate::filters::Picture::Source)
                    .unwrap_or_else(|| {
                        crate::filters::Picture::Source(gpui::Resource::Uri(
                            self.url.clone().into(),
                        ))
                    });
                (
                    gpui::ImageSource::Custom(std::sync::Arc::new(move |_, _| {
                        Some(Err(err.clone()))
                    })),
                    picture,
                    None,
                )
            }
        };
        (self.build)(source, picture, opacity)
    }
}

/// `Image` of a picture from state: a file the user chose or an http(s)
/// address; nothing while there is none.
#[allow(clippy::too_many_arguments)]
pub fn image_url(
    c: &Ctx,
    url: String,
    width: Option<f32>,
    height: Option<f32>,
    corner: Option<f32>,
    fit: Fit,
    template: bool,
    aspect: Option<f32>,
    saturation: Option<f32>,
    covers: bool,
    placeholder: Option<std::rc::Rc<dyn Fn() -> Vec<El>>>,
    element_id: &str,
) -> El {
    let slot_key = gpui::ElementId::Name(format!("{}#image-slot", c.key(element_id)).into());
    let sized = |element: gpui::Div| {
        let element = match width {
            Some(width) => element.w(px(width)),
            None => element,
        };
        let element = match height {
            Some(height) => element.h(px(height)),
            None => element,
        };
        let element = crate::look::round_corners(element, c.effective_corners(corner));
        let element = if corner.is_some() {
            element.overflow_hidden()
        } else {
            element
        };
        match aspect {
            Some(aspect) if width.is_none() && height.is_none() => {
                element.aspect_ratio(aspect).w_full().min_w(px(0.0))
            }
            Some(aspect) => element.aspect_ratio(aspect),
            None => element,
        }
    };
    if url.is_empty() {
        let empty = if covers {
            div().absolute().inset_0().size_full()
        } else {
            c.grow().apply(sized(div()).flex_none())
        };
        let child = match placeholder {
            Some(placeholder) => empty
                .child(render_placeholder(&*placeholder))
                .into_any_element(),
            None => empty.into_any_element(),
        };
        return ClearImageSlot {
            key: slot_key,
            child,
        }
        .into_any_element();
    }
    let file = url::Url::parse(&url)
        .ok()
        .filter(|parsed| parsed.scheme() == "file")
        .and_then(|parsed| parsed.to_file_path().ok());
    let fg = c.color("text.primary");
    let is_served = file.is_none() && bern_ffi::files::served(&url);
    let served_image = if is_served {
        if template {
            tinted_cached(&url, fg).or_else(|| {
                let bytes = bern_ffi::files::read_served(&url)?;
                tinted_bytes(&url, &bytes, fg)
            })
        } else {
            decoded_cached(&url).or_else(|| {
                let bytes = bern_ffi::files::read_served(&url)?;
                decoded_bytes(&url, &bytes)
            })
        }
    } else {
        None
    };
    let is_remote = file.is_none() && !is_served;
    if is_remote {
        let priority = if covers || width.is_some_and(|w| w >= 180.0) {
            crate::pictures::Priority::High
        } else {
            crate::pictures::Priority::Normal
        };
        crate::pictures::set_priority(&url, priority);
    }
    let tinted = served_image.or_else(|| {
        file.as_ref()
            .filter(|_| template)
            .and_then(|path| tinted(path, fg))
    });
    let resource = if tinted.is_some() || is_served {
        None
    } else if let Some(path) = file {
        Some(gpui::Resource::Path(path.into()))
    } else {
        Some(gpui::Resource::Uri(url.clone().into()))
    };
    let c_owned = c.clone();
    let reduced = crate::motion::reduced(c);
    let template_color = (template && tinted.is_none()).then_some(fg);
    let saturation = saturation.unwrap_or(1.0).clamp(0.0, 1.0);
    let filter_key = element_id.to_string();
    ImageSlot {
        key: slot_key,
        url,
        is_remote: is_remote && tinted.is_none(),
        resource,
        tinted,
        template_color,
        reduced,
        build: Box::new(move |source, picture, opacity| {
            let element = img(source).object_fit(match fit {
                Fit::Contain => ObjectFit::Contain,
                Fit::Cover => ObjectFit::Cover,
                Fit::Fill => ObjectFit::Fill,
            });
            let element = if let Some(placeholder) = placeholder {
                element.with_loading(move || render_placeholder(&*placeholder))
            } else if !covers {
                let r = corner.unwrap_or(0.0);
                element.with_loading(move || crate::skeleton::media_placeholder(fg, reduced, r))
            } else {
                element
            };
            let element = match width {
                Some(width) => element.w(px(width)),
                None => element,
            };
            let element = match height {
                Some(height) => element.h(px(height)),
                None => element,
            };
            let element = crate::look::round_corners(element, c_owned.effective_corners(corner));
            let element = match aspect {
                Some(aspect) if width.is_none() && height.is_none() => {
                    element.aspect_ratio(aspect).w_full().min_w(px(0.0))
                }
                Some(aspect) => element.aspect_ratio(aspect),
                None => element,
            };
            let img_id = (!reduced)
                .then(|| gpui::ElementId::Name(format!("{}#img", c_owned.key(&filter_key)).into()));
            framed(
                &c_owned,
                element,
                covers,
                Filtered {
                    key: &filter_key,
                    picture,
                    fit,
                    corner,
                    saturation,
                },
                opacity,
                img_id,
            )
        }),
    }
    .into_any_element()
}

/// How a picture fills its frame (`Image.fit`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// All of it, letterboxed.
    #[default]
    Contain,
    /// The frame, cropped.
    Cover,
    /// The frame, stretched.
    Fill,
}

/// `Progress(style: ring)`: `value` of `total` as an arc in the accent from
/// the top, clockwise, with round ends, `width` across and `stroke` thick;
/// lowered through `bern-surface::controls::progress_ring`.
pub fn progress_ring(c: &Ctx, value: f64, total: f64, width: f32, stroke: f32) -> El {
    crate::kit::active().progress_ring(c, value, total, width, stroke)
}

pub(crate) fn default_progress_ring(
    c: &Ctx,
    value: f64,
    total: f64,
    width: f32,
    stroke: f32,
) -> El {
    let fraction = if total > 0.0 {
        (value / total).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let ir = bern_surface::controls::progress_ring(bern_surface::controls::ProgressRingSpec {
        fraction,
        diameter: width,
        stroke_width: stroke,
    });
    crate::surface::GpuiRenderer::new(c).render(&ir)
}

/// `Progress`: a bar filled by `value` of `total`, or an indeterminate one
/// without; the label above it, lowered through `bern-surface::controls::progress`.
pub fn progress(c: &Ctx, value: Option<(f64, f64)>, label: Option<String>) -> El {
    crate::kit::active().progress(c, value, label)
}

pub(crate) fn default_progress(c: &Ctx, value: Option<(f64, f64)>, label: Option<String>) -> El {
    let fraction = value
        .map(|(value, total)| {
            if total > 0.0 {
                (value / total).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .unwrap_or(0.3) as f32;
    let ir =
        bern_surface::controls::progress(bern_surface::controls::ProgressSpec { fraction, label });
    crate::surface::GpuiRenderer::new(c).render(&ir)
}

#[cfg(test)]
mod ruby_tests {
    use super::{TextProps, align_offset, ruby_markdown_ranges, ruby_ranges};
    use crate::units::px;

    #[test]
    fn scalar_ranges_become_utf8_ranges_without_touching_text() {
        assert_eq!(
            ruby_ranges("字𠮷文", r#"[[1,2,"よし"]]"#),
            vec![(3..7, "よし".into())]
        );
        for source in ["", "[]", "null", r#"[[1,4,"x"]]"#, r#"[[1,1,"x"]]"#] {
            assert!(ruby_ranges("字𠮷文", source).is_empty());
        }
    }

    #[test]
    fn markdown_mapping_keeps_original_source_scalar_indices() {
        let source = "**漢字**";
        let ranges = ruby_ranges(source, r#"[[2,4,"かんじ"]]"#);
        assert_eq!(
            ruby_markdown_ranges(source, "漢字", ranges),
            vec![(0..6, "かんじ".into())]
        );
    }

    #[test]
    fn align_offset_matches_left_center_right_and_clamps_overflow() {
        assert_eq!(
            align_offset(gpui::TextAlign::Left, px(200.0), px(80.0)),
            px(0.0)
        );
        assert_eq!(
            align_offset(gpui::TextAlign::Center, px(200.0), px(80.0)),
            px(60.0)
        );
        assert_eq!(
            align_offset(gpui::TextAlign::Right, px(200.0), px(80.0)),
            px(120.0)
        );
        assert_eq!(
            align_offset(gpui::TextAlign::Center, px(80.0), px(120.0)),
            px(0.0)
        );
        assert_eq!(
            align_offset(gpui::TextAlign::Right, px(80.0), px(120.0)),
            px(0.0)
        );
        assert_eq!(TextProps::default().align, None);
        assert!(!TextProps::default().streaming);
        assert_eq!(TextProps::default().stream_key, None);
    }

    #[test]
    fn stream_fade_tracker_handles_mount_slices_easing_burst_and_shrink() {
        use super::StreamFadeTracker;
        use std::time::{Duration, Instant};

        let t0 = Instant::now();

        // Initial mount with streaming = false skips animation entirely.
        let mut history = StreamFadeTracker::default();
        history.update(10, false, false, t0);
        assert!(!history.is_active());
        assert!(history.active_byte_ranges("0123456789", t0).is_empty());

        // Appending while streaming slices every 3 chars with 16ms stagger.
        let mut live = StreamFadeTracker::default();
        live.update(0, true, false, t0);
        assert!(!live.is_active());
        live.update(7, true, false, t0);
        assert_eq!(live.slices.len(), 3);
        assert_eq!(live.slices[0].start_at, t0);
        assert_eq!(live.slices[1].start_at, t0 + Duration::from_millis(16));
        assert_eq!(live.slices[2].start_at, t0 + Duration::from_millis(32));

        // Ease-out cubic at 140ms (p = 0.5): 1 - 0.5^3 = 0.875.
        let half = t0 + Duration::from_millis(140);
        let ranges = live.active_byte_ranges("你好世界abc", half);
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[0].0, 0.."你好世".len());
        assert!((ranges[0].1 - 0.875).abs() < 0.01, "alpha={}", ranges[0].1);

        // Text shrinking safely clamps slices without out-of-bounds panic.
        live.update(4, true, false, half);
        assert_eq!(live.slices.len(), 2);
        let shrunk = live.active_byte_ranges("你好世界", half);
        assert_eq!(shrunk[1].0, "你好世".len().."你好世界".len());

        // Single burst caps stagger at 120ms.
        let mut burst = StreamFadeTracker::default();
        burst.update(30, true, false, t0);
        assert_eq!(burst.slices.len(), 10);
        let max_delay_ms = burst
            .slices
            .last()
            .unwrap()
            .start_at
            .duration_since(t0)
            .as_secs_f64()
            * 1000.0;
        assert!(
            (max_delay_ms - 120.0).abs() < 0.5,
            "max_delay={max_delay_ms}"
        );

        // Reduced motion clears active slices immediately.
        burst.update(30, true, true, t0);
        assert!(!burst.is_active());

        // Slices expire cleanly once duration elapses.
        assert!(
            live.active_byte_ranges("你好世界", t0 + Duration::from_millis(400))
                .is_empty()
        );
        assert!(!live.is_active());
    }

    #[test]
    fn merge_stream_highlights_produces_sorted_non_overlapping_ranges() {
        use super::merge_stream_highlights;

        let text = "hello world";
        let base_color = gpui::rgba(0x112233ff);
        let link_color: gpui::Hsla = gpui::rgba(0x0066ccff).into();
        let bg_color: gpui::Hsla = gpui::rgba(0xeeeeeeff).into();

        // Overlapping bold + link + code highlights combined with split fade slices.
        let base = vec![
            (
                0..8,
                gpui::HighlightStyle {
                    font_weight: Some(gpui::FontWeight::BOLD),
                    ..Default::default()
                },
            ),
            (
                3..8,
                gpui::HighlightStyle {
                    color: Some(link_color),
                    underline: Some(gpui::UnderlineStyle {
                        thickness: px(1.0),
                        color: Some(link_color),
                        wavy: false,
                    }),
                    ..Default::default()
                },
            ),
            (
                8..11,
                gpui::HighlightStyle {
                    background_color: Some(bg_color),
                    ..Default::default()
                },
            ),
        ];
        let fades = vec![(5..9, 0.5_f32), (9..11, 0.25_f32)];

        let merged = merge_stream_highlights(text.len(), &base, &fades, base_color);
        assert!(!merged.is_empty());

        // Verify strict ordering, non-overlap, and char boundary validity.
        let mut prev_end = 0;
        for (range, _) in &merged {
            assert!(range.start >= prev_end, "overlap: {merged:?}");
            assert!(range.start < range.end, "empty range: {merged:?}");
            assert!(text.is_char_boundary(range.start));
            assert!(text.is_char_boundary(range.end));
            prev_end = range.end;
        }

        // Segment 0..3: bold only, no fade override.
        let seg0 = merged.iter().find(|(r, _)| *r == (0..3)).unwrap();
        assert_eq!(seg0.1.font_weight, Some(gpui::FontWeight::BOLD));
        assert_eq!(seg0.1.color, None);

        // Segment 5..8: bold + link color faded by 0.5 (including underline).
        let seg_link = merged.iter().find(|(r, _)| *r == (5..8)).unwrap();
        assert_eq!(seg_link.1.font_weight, Some(gpui::FontWeight::BOLD));
        assert!((seg_link.1.color.unwrap().a - 0.5).abs() < 0.01);
        assert!((seg_link.1.underline.unwrap().color.unwrap().a - 0.5).abs() < 0.01);

        // Segment 9..11: code background faded by 0.25 and text color faded by 0.25.
        let seg_code = merged.iter().find(|(r, _)| *r == (9..11)).unwrap();
        assert!((seg_code.1.background_color.unwrap().a - 0.25).abs() < 0.01);
        assert!((seg_code.1.color.unwrap().a - 0.25).abs() < 0.01);
    }

    #[test]
    fn served_and_remote_bytes_decode_and_tint_to_bgra() {
        use super::{decoded_bytes, tint_bgra_image, tinted_bytes};
        use image::{ImageEncoder, codecs::png::PngEncoder};

        // 2x1 PNG: pixel 0 is opaque red (#FF0000, a=255), pixel 1 is half-alpha green (#00FF00, a=128).
        let raw_rgba: [u8; 8] = [255, 0, 0, 255, 0, 255, 0, 128];
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(&raw_rgba, 2, 1, image::ExtendedColorType::Rgba8)
            .unwrap();

        let decoded = decoded_bytes("mem:unit-decoded", &png).expect("decoded PNG");
        let bytes = decoded.as_bytes(0).unwrap();
        // GPUI stores BGRA.
        assert_eq!(&bytes[0..4], &[0, 0, 255, 255]);
        assert_eq!(&bytes[4..8], &[0, 255, 0, 128]);

        let tint = gpui::Rgba {
            r: 0x10 as f32 / 255.0,
            g: 0x20 as f32 / 255.0,
            b: 0x30 as f32 / 255.0,
            a: 1.0,
        };
        let tinted = tinted_bytes("mem:unit-tinted", &png, tint).expect("tinted PNG");
        let tbytes = tinted.as_bytes(0).unwrap();
        assert_eq!(&tbytes[0..4], &[0x30, 0x20, 0x10, 255]);
        assert_eq!(&tbytes[4..8], &[0x30, 0x20, 0x10, 128]);

        let retinted =
            tint_bgra_image("http://127.0.0.1/icon.png#id:1", &decoded, tint).expect("bgra tint");
        assert_eq!(retinted.as_bytes(0).unwrap(), tbytes);
    }
}
