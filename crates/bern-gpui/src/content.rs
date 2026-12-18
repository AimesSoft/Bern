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
        let view_key = format!("{}/lit:{}:{:.32}", c.win().id, c.key("lit"), content);
        return element
            .child(LitTextHost {
                key: view_key,
                text: content,
                color,
                lit: lit_val,
                route,
            })
            .into_any_element();
    }
    if let Some(stream_key) = props.stream_key {
        let reduced = crate::motion::reduced(c);
        let listing = c.listing();
        if listing {
            if let Some(inline) = inline {
                return element
                    .child(markdown_element(inline, c, &content))
                    .into_any_element();
            }
            return element.child(content).into_any_element();
        }
        let view_key = format!("{}/stream:{stream_key}", c.win().id);
        if let Some(inline) = inline {
            let base_highlights = markdown_highlights(c, &inline.marks);
            return element
                .child(StreamFadeHost {
                    key: view_key,
                    text: inline.text,
                    base_highlights,
                    links: inline.links,
                    link_id: format!("md-{content:.32}"),
                    color,
                    streaming: props.streaming,
                    reduced,
                })
                .into_any_element();
        }
        return element
            .child(StreamFadeHost {
                key: view_key,
                text: content,
                base_highlights: Vec::new(),
                links: Vec::new(),
                link_id: String::new(),
                color,
                streaming: props.streaming,
                reduced,
            })
            .into_any_element();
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

/// No-op hook kept for frame lifecycle symmetry: streaming fade animations are
/// now owned by isolated `Entity<StreamFadeView>` sub-views so they drive their
/// own frame notifications without rebuilding the whole window tree.
pub(crate) fn begin_streaming(_window: &str) {}

/// No-op hook kept for frame lifecycle symmetry (see [`begin_streaming`]).
pub(crate) fn end_streaming(_window: &str, _closed: bool) -> bool {
    false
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

/// Isolated GPUI sub-view for streaming text fade-in (`Text(streaming:)`).
/// Animation frame requests notify this `Entity` rather than driving a full
/// window-level streaming poll loop.
#[derive(Default)]
struct StreamFadeView {
    text: String,
    base_highlights: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)>,
    links: Vec<(std::ops::Range<usize>, String)>,
    link_id: String,
    color: gpui::Rgba,
    streaming: bool,
    reduced: bool,
    tracker: StreamFadeTracker,
}

impl gpui::Render for StreamFadeView {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        let now = crate::motion::now();
        let fade_ranges = self.tracker.active_byte_ranges(&self.text, now);
        if self.tracker.is_active() {
            window.request_animation_frame();
        }
        let highlights = if fade_ranges.is_empty() {
            self.base_highlights.clone()
        } else {
            merge_stream_highlights(
                self.text.len(),
                &self.base_highlights,
                &fade_ranges,
                self.color,
            )
        };
        let styled = if highlights.is_empty() {
            gpui::StyledText::new(self.text.clone())
        } else {
            gpui::StyledText::new(self.text.clone()).with_highlights(highlights)
        };
        if self.links.is_empty() {
            return styled.into_any_element();
        }
        let ranges: Vec<_> = self.links.iter().map(|(range, _)| range.clone()).collect();
        let addresses: Vec<String> = self
            .links
            .iter()
            .map(|(_, address)| address.clone())
            .collect();
        gpui::InteractiveText::new(gpui::ElementId::Name(self.link_id.clone().into()), styled)
            .on_click(ranges, move |index, _, cx| {
                if let Some(address) = addresses.get(index) {
                    cx.open_url(address);
                }
            })
            .into_any_element()
    }
}

const SUBVIEW_CACHE_LIMIT: usize = 256;

thread_local! {
    static STREAM_VIEWS: std::cell::RefCell<
        std::collections::HashMap<String, gpui::Entity<StreamFadeView>>,
    > = std::cell::RefCell::new(std::collections::HashMap::new());
    static LIT_VIEWS: std::cell::RefCell<
        std::collections::HashMap<String, gpui::Entity<LitTextView>>,
    > = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Drop isolated sub-view entities owned by `window_id` when that window closes.
pub(crate) fn forget_window(window_id: &str) {
    let prefix = format!("{window_id}/");
    STREAM_VIEWS.with(|views| views.borrow_mut().retain(|k, _| !k.starts_with(&prefix)));
    LIT_VIEWS.with(|views| views.borrow_mut().retain(|k, _| !k.starts_with(&prefix)));
}

#[derive(gpui::IntoElement)]
struct StreamFadeHost {
    key: String,
    text: String,
    base_highlights: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)>,
    links: Vec<(std::ops::Range<usize>, String)>,
    link_id: String,
    color: gpui::Rgba,
    streaming: bool,
    reduced: bool,
}

impl gpui::RenderOnce for StreamFadeHost {
    fn render(self, _window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        use gpui::AppContext as _;
        let view = STREAM_VIEWS.with(|views| {
            let mut views = views.borrow_mut();
            if let Some(existing) = views.get(&self.key) {
                return existing.clone();
            }
            if views.len() >= SUBVIEW_CACHE_LIMIT {
                views.clear();
            }
            let created = cx.new(|_| StreamFadeView::default());
            views.insert(self.key.clone(), created.clone());
            created
        });
        let now = crate::motion::now();
        view.update(cx, |v, cx| {
            let changed = v.text != self.text
                || v.streaming != self.streaming
                || v.reduced != self.reduced
                || v.color != self.color
                || v.link_id != self.link_id
                || v.links != self.links
                || v.base_highlights != self.base_highlights;
            if changed {
                let char_count = self.text.chars().count();
                v.text = self.text;
                v.base_highlights = self.base_highlights;
                v.links = self.links;
                v.link_id = self.link_id;
                v.color = self.color;
                v.streaming = self.streaming;
                v.reduced = self.reduced;
                v.tracker.update(char_count, v.streaming, v.reduced, now);
                cx.notify();
            }
        });
        view.into_any_element()
    }
}

/// Isolated GPUI sub-view for karaoke-style progressively lit text
/// (`Text(lit:, lit_path:, lit_clock:, lit_since:)`).
#[derive(Default)]
struct LitTextView {
    text: String,
    color: gpui::Rgba,
    lit: f64,
    route: Option<bern_ffi::overlay::Route>,
}

impl gpui::Render for LitTextView {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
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
            return gpui::StyledText::new(self.text.clone()).into_any_element();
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
        gpui::StyledText::new(self.text.clone())
            .with_highlights(highlights)
            .into_any_element()
    }
}

#[derive(gpui::IntoElement)]
struct LitTextHost {
    key: String,
    text: String,
    color: gpui::Rgba,
    lit: f64,
    route: Option<bern_ffi::overlay::Route>,
}

impl gpui::RenderOnce for LitTextHost {
    fn render(self, _window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        use gpui::AppContext as _;
        let view = LIT_VIEWS.with(|views| {
            let mut views = views.borrow_mut();
            if let Some(existing) = views.get(&self.key) {
                return existing.clone();
            }
            if views.len() >= SUBVIEW_CACHE_LIMIT {
                views.clear();
            }
            let created = cx.new(|_| LitTextView::default());
            views.insert(self.key.clone(), created.clone());
            created
        });
        view.update(cx, |v, cx| {
            let route_changed = match (&v.route, &self.route) {
                (None, None) => false,
                (Some(a), Some(b)) => {
                    a.points != b.points
                        || a.clock.to_bits() != b.clock.to_bits()
                        || a.since.to_bits() != b.since.to_bits()
                }
                _ => true,
            };
            if v.text != self.text
                || v.color != self.color
                || v.lit.to_bits() != self.lit.to_bits()
                || route_changed
            {
                v.text = self.text;
                v.color = self.color;
                v.lit = self.lit;
                v.route = self.route;
                cx.notify();
            }
        });
        view.into_any_element()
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
    let win_size = (c.win().width.get(), c.win().height.get());
    let static_max_px = compute_decode_max_px(width, height, aspect, covers, win_size, 2.0);
    if template && let Some(rendered) = tinted(&path, c.color("text.primary"), static_max_px) {
        let source: gpui::ImageSource = rendered.clone().into();
        let picture = crate::filters::Picture::Rendered(rendered);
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
        let element = match aspect {
            Some(aspect) if width.is_none() && height.is_none() => {
                element.aspect_ratio(aspect).w_full().min_w(px(0.0))
            }
            Some(aspect) => element.aspect_ratio(aspect),
            None => element,
        };
        let img_id = (!crate::motion::reduced(c))
            .then(|| gpui::ElementId::Name(format!("{}#{name}#img", c.key(element_id)).into()));
        return framed(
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
        );
    }
    let resource_path = gpui::Resource::Path(path.into());
    let c_owned = c.clone();
    let reduced = crate::motion::reduced(c);
    let saturation = saturation.unwrap_or(1.0).clamp(0.0, 1.0);
    let filter_key = resource;
    let element_id_owned = element_id.to_string();
    ResourceImageSlot {
        resource: resource_path,
        width,
        height,
        aspect,
        covers,
        win_size,
        build: Box::new(move |source, picture| {
            let element = img(source).object_fit(match fit {
                Fit::Contain => ObjectFit::Contain,
                Fit::Cover => ObjectFit::Cover,
                Fit::Fill => ObjectFit::Fill,
            });
            let element = match placeholder {
                Some(placeholder) => {
                    element.with_loading(move || render_placeholder(&*placeholder))
                }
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
            let element = crate::look::round_corners(element, c_owned.effective_corners(corner));
            let element = match aspect {
                Some(aspect) if width.is_none() && height.is_none() => {
                    element.aspect_ratio(aspect).w_full().min_w(px(0.0))
                }
                Some(aspect) => element.aspect_ratio(aspect),
                None => element,
            };
            let img_id = (!reduced).then(|| {
                gpui::ElementId::Name(
                    format!("{}#{name}#img", c_owned.key(&element_id_owned)).into(),
                )
            });
            framed(
                &c_owned,
                element,
                covers,
                Filtered {
                    key: filter_key,
                    picture,
                    fit,
                    corner,
                    saturation,
                },
                None,
                img_id,
            )
        }),
    }
    .into_any_element()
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
        let key = format!("{}/{}/{}", c.win().id, c.key(filtered.key), filtered.key);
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

/// Hard cap on any decoded image dimension (1× physical downsampling).
pub(crate) const MAX_DECODE_SIDE_PX: u32 = 1920;

const TINTED_MAX_ENTRIES: usize = 48;
const TINTED_MAX_BYTES: usize = 2 * 1024 * 1024;
const TINTED_IDLE_ENTRIES: usize = 12;
const TINTED_IDLE_BYTES: usize = 512 * 1024;

const DECODED_MAX_ENTRIES: usize = 48;
const DECODED_MAX_BYTES: usize = 4 * 1024 * 1024;
const DECODED_IDLE_ENTRIES: usize = 12;
const DECODED_IDLE_BYTES: usize = 1024 * 1024;

const ASSET_MAX_ENTRIES: usize = 48;
const ASSET_MAX_BYTES: usize = 6 * 1024 * 1024;
const ASSET_IDLE_ENTRIES: usize = 12;
const ASSET_IDLE_BYTES: usize = 1024 * 1024;

/// Compute the 1× physical pixel decoding cap for an image slot, clamped to
/// [`MAX_DECODE_SIDE_PX`] and lightly quantized to avoid re-decoding on
/// sub-pixel window resize jitter.
pub(crate) fn compute_decode_max_px(
    width_pt: Option<f32>,
    height_pt: Option<f32>,
    aspect: Option<f32>,
    covers: bool,
    win_size_pt: (f32, f32),
    scale_factor: f32,
) -> u32 {
    let win_max = win_size_pt.0.max(win_size_pt.1);
    let fallback = if win_max > 1.0 { win_max } else { 1280.0 };
    let logical = if covers {
        fallback
    } else {
        match (
            width_pt,
            height_pt,
            aspect.filter(|a| a.is_finite() && *a > 0.0),
        ) {
            (Some(w), Some(h), _) => w.max(h),
            (Some(w), None, Some(a)) => w.max(w / a),
            (None, Some(h), Some(a)) => h.max(h * a),
            (Some(w), None, None) => w,
            (None, Some(h), None) => h,
            (None, None, _) => fallback,
        }
    };
    let raw = (logical.max(1.0) * scale_factor.max(1.0)).ceil() as u32;
    let bucket = if raw <= 256 {
        32
    } else if raw <= 1024 {
        64
    } else {
        128
    };
    let quantized = raw.div_ceil(bucket).saturating_mul(bucket);
    quantized.clamp(32, MAX_DECODE_SIDE_PX)
}

/// Strict downsample-only target dimensions: never upscales images smaller than
/// `max_px`, and preserves aspect ratio with `dst_w.max(dst_h) <= max_px`.
pub(crate) fn downsample_dimensions(src_w: u32, src_h: u32, max_px: u32) -> (u32, u32) {
    let cap = max_px.clamp(1, MAX_DECODE_SIDE_PX);
    if src_w == 0 || src_h == 0 || (src_w <= cap && src_h <= cap) {
        return (src_w, src_h);
    }
    let scale = cap as f32 / src_w.max(src_h) as f32;
    let dst_w = ((src_w as f32 * scale).round() as u32).clamp(1, cap.min(src_w));
    let dst_h = ((src_h as f32 * scale).round() as u32).clamp(1, cap.min(src_h));
    (dst_w, dst_h)
}

fn decode_rgba_downsampled(bytes: &[u8], max_px: u32) -> Option<image::RgbaImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let (sw, sh) = (img.width(), img.height());
    let (dw, dh) = downsample_dimensions(sw, sh, max_px);
    if (dw, dh) != (sw, sh) {
        Some(
            img.resize_exact(dw, dh, image::imageops::FilterType::Triangle)
                .into_rgba8(),
        )
    } else {
        Some(img.into_rgba8())
    }
}

fn rgba_to_bgra_frame(mut rgba: image::RgbaImage) -> image::Frame {
    for pixel in rgba.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    image::Frame::new(rgba)
}

fn decode_downsampled_render_image(
    bytes: &[u8],
    max_px: u32,
) -> Result<std::sync::Arc<gpui::RenderImage>, gpui::ImageCacheError> {
    use image::{AnimationDecoder, ImageFormat};
    use std::io::Cursor;

    let cap = max_px.clamp(1, MAX_DECODE_SIDE_PX);
    let format = image::guess_format(bytes)?;
    let frames: smallvec::SmallVec<[image::Frame; 1]> = match format {
        ImageFormat::Gif => {
            let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))?;
            let mut out = smallvec::SmallVec::new();
            for frame in decoder.into_frames() {
                let frame = frame?;
                let left = frame.left();
                let top = frame.top();
                let delay = frame.delay();
                let mut buf = frame.into_buffer();
                let (sw, sh) = (buf.width(), buf.height());
                let (dw, dh) = downsample_dimensions(sw, sh, cap);
                if (dw, dh) != (sw, sh) {
                    buf = image::imageops::resize(
                        &buf,
                        dw,
                        dh,
                        image::imageops::FilterType::Triangle,
                    );
                }
                for pixel in buf.pixels_mut() {
                    pixel.0.swap(0, 2);
                }
                out.push(image::Frame::from_parts(buf, left, top, delay));
            }
            out
        }
        ImageFormat::WebP => {
            let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))?;
            if decoder.has_animation() {
                let mut out = smallvec::SmallVec::new();
                for frame in decoder.into_frames() {
                    let frame = frame?;
                    let left = frame.left();
                    let top = frame.top();
                    let delay = frame.delay();
                    let mut buf = frame.into_buffer();
                    let (sw, sh) = (buf.width(), buf.height());
                    let (dw, dh) = downsample_dimensions(sw, sh, cap);
                    if (dw, dh) != (sw, sh) {
                        buf = image::imageops::resize(
                            &buf,
                            dw,
                            dh,
                            image::imageops::FilterType::Triangle,
                        );
                    }
                    for pixel in buf.pixels_mut() {
                        pixel.0.swap(0, 2);
                    }
                    out.push(image::Frame::from_parts(buf, left, top, delay));
                }
                out
            } else {
                let mut img = image::load_from_memory_with_format(bytes, ImageFormat::WebP)?;
                let (sw, sh) = (img.width(), img.height());
                let (dw, dh) = downsample_dimensions(sw, sh, cap);
                if (dw, dh) != (sw, sh) {
                    img = img.resize_exact(dw, dh, image::imageops::FilterType::Triangle);
                }
                smallvec::smallvec![rgba_to_bgra_frame(img.into_rgba8())]
            }
        }
        _ => {
            let mut img = image::load_from_memory_with_format(bytes, format)?;
            let (sw, sh) = (img.width(), img.height());
            let (dw, dh) = downsample_dimensions(sw, sh, cap);
            if (dw, dh) != (sw, sh) {
                img = img.resize_exact(dw, dh, image::imageops::FilterType::Triangle);
            }
            smallvec::smallvec![rgba_to_bgra_frame(img.into_rgba8())]
        }
    };
    Ok(std::sync::Arc::new(gpui::RenderImage::new(frames)))
}

/// Asset key pairing a GPUI [`gpui::Resource`] with its 1× physical pixel cap.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DownsampledResource {
    pub(crate) resource: gpui::Resource,
    pub(crate) max_px: u32,
}

/// GPUI [`gpui::Asset`] loader that decodes remote/local/embedded images at 1×
/// physical display resolution (strictly downsample-only, capped at 1920 px).
#[derive(Clone)]
pub(crate) enum DownsampledImageLoader {}

impl gpui::Asset for DownsampledImageLoader {
    type Source = DownsampledResource;
    type Output = Result<std::sync::Arc<gpui::RenderImage>, gpui::ImageCacheError>;

    fn load(
        source: Self::Source,
        cx: &mut gpui::App,
    ) -> impl std::future::Future<Output = Self::Output> + Send + 'static {
        let client = cx.http_client();
        let svg_renderer = cx.svg_renderer();
        let asset_source = cx.asset_source().clone();
        async move {
            let bytes = match source.resource.clone() {
                gpui::Resource::Path(uri) => std::fs::read(uri.as_ref())?,
                gpui::Resource::Uri(uri) => {
                    use futures::AsyncReadExt as _;
                    let mut response = client
                        .get(uri.as_ref(), ().into(), true)
                        .await
                        .map_err(|err| gpui::ImageCacheError::Other(std::sync::Arc::new(err)))?;
                    let mut body = Vec::new();
                    response.body_mut().read_to_end(&mut body).await?;
                    if !response.status().is_success() {
                        let mut body = String::from_utf8_lossy(&body).into_owned();
                        let first_line = body.lines().next().unwrap_or("").trim_end();
                        body.truncate(first_line.len());
                        return Err(gpui::ImageCacheError::BadStatus {
                            uri,
                            status: response.status(),
                            body,
                        });
                    }
                    body
                }
                gpui::Resource::Embedded(path) => {
                    let data = asset_source.load(&path).ok().flatten();
                    if let Some(data) = data {
                        data.to_vec()
                    } else {
                        return Err(gpui::ImageCacheError::Asset(
                            format!("Embedded resource not found: {path}").into(),
                        ));
                    }
                }
            };
            if image::guess_format(&bytes).is_ok() {
                decode_downsampled_render_image(&bytes, source.max_px)
            } else {
                svg_renderer
                    .render_single_frame(&bytes, 1.0)
                    .map_err(Into::into)
            }
        }
    }
}

struct AssetLruEntry {
    image: std::sync::Arc<gpui::RenderImage>,
    bytes: usize,
    last_used: u64,
}

/// Byte- and entry-bounded LRU index mirroring loaded [`DownsampledImageLoader`]
/// entries so GPUI's `App::loading_assets` and GPU sprite atlas stay bounded.
struct AssetLru {
    entries: std::collections::HashMap<DownsampledResource, AssetLruEntry>,
    order: std::collections::VecDeque<(DownsampledResource, u64)>,
    total_bytes: usize,
    clock: u64,
    max_entries: usize,
    max_bytes: usize,
}

impl AssetLru {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: std::collections::HashMap::new(),
            order: std::collections::VecDeque::new(),
            total_bytes: 0,
            clock: 0,
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1),
        }
    }

    fn touch_or_insert(
        &mut self,
        key: DownsampledResource,
        image: std::sync::Arc<gpui::RenderImage>,
    ) -> Vec<(DownsampledResource, std::sync::Arc<gpui::RenderImage>)> {
        let mut evicted = Vec::new();
        if let Some(existing) = self.entries.get_mut(&key) {
            self.clock = self.clock.wrapping_add(1);
            existing.last_used = self.clock;
            if !std::sync::Arc::ptr_eq(&existing.image, &image) {
                let bytes = crate::filters::render_image_bytes(&image);
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(existing.bytes)
                    .saturating_add(bytes);
                let old = std::mem::replace(&mut existing.image, image);
                existing.bytes = bytes;
                evicted.push((key.clone(), old));
            }
            self.order.push_back((key, self.clock));
            self.compact();
            return evicted;
        }
        let bytes = crate::filters::render_image_bytes(&image);
        self.clock = self.clock.wrapping_add(1);
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.entries.insert(
            key.clone(),
            AssetLruEntry {
                image,
                bytes,
                last_used: self.clock,
            },
        );
        self.order.push_back((key, self.clock));
        self.evict_to(self.max_entries, self.max_bytes, &mut evicted);
        self.compact();
        evicted
    }

    fn trim_to(
        &mut self,
        max_entries: usize,
        max_bytes: usize,
    ) -> Vec<(DownsampledResource, std::sync::Arc<gpui::RenderImage>)> {
        let mut evicted = Vec::new();
        self.evict_to(max_entries, max_bytes, &mut evicted);
        self.compact();
        evicted
    }

    fn remove_uri(
        &mut self,
        uri: &str,
    ) -> Vec<(DownsampledResource, std::sync::Arc<gpui::RenderImage>)> {
        let mut evicted = Vec::new();
        self.entries.retain(|k, entry| {
            let matches = matches!(&k.resource, gpui::Resource::Uri(u) if u.as_ref() == uri);
            if matches {
                self.total_bytes = self.total_bytes.saturating_sub(entry.bytes);
                evicted.push((k.clone(), entry.image.clone()));
                false
            } else {
                true
            }
        });
        self.compact();
        evicted
    }

    fn evict_to(
        &mut self,
        target_entries: usize,
        target_bytes: usize,
        evicted: &mut Vec<(DownsampledResource, std::sync::Arc<gpui::RenderImage>)>,
    ) {
        while (self.entries.len() > target_entries || self.total_bytes > target_bytes)
            && self.entries.len() > usize::from(target_entries > 0 && target_bytes > 0)
        {
            let Some((key, stamp)) = self.order.pop_front() else {
                break;
            };
            if self
                .entries
                .get(&key)
                .is_some_and(|entry| entry.last_used == stamp)
                && let Some(removed) = self.entries.remove(&key)
            {
                self.total_bytes = self.total_bytes.saturating_sub(removed.bytes);
                evicted.push((key, removed.image));
            }
        }
    }

    fn compact(&mut self) {
        let threshold = self.entries.len().max(32) * 2;
        if self.order.len() <= threshold {
            return;
        }
        let entries = &self.entries;
        self.order
            .retain(|(k, stamp)| entries.get(k).is_some_and(|e| e.last_used == *stamp));
    }
}

thread_local! {
    /// Template pictures recolored, by `(cache_key, color, max_px)` in a byte-bounded LRU.
    static TINTED: std::cell::RefCell<crate::filters::ImageLru<(String, u32, u32)>> =
        std::cell::RefCell::new(crate::filters::ImageLru::new(TINTED_MAX_ENTRIES, TINTED_MAX_BYTES));
    /// In-memory decoded pictures (e.g. `bern::files::serve`), by `(cache_key, max_px)` in a byte-bounded LRU.
    static DECODED: std::cell::RefCell<crate::filters::ImageLru<(String, u32)>> =
        std::cell::RefCell::new(crate::filters::ImageLru::new(DECODED_MAX_ENTRIES, DECODED_MAX_BYTES));
    /// Loaded `DownsampledImageLoader` entries tracked for byte-bounded LRU eviction.
    static ASSET_INDEX: std::cell::RefCell<AssetLru> =
        std::cell::RefCell::new(AssetLru::new(ASSET_MAX_ENTRIES, ASSET_MAX_BYTES));
    /// All requested `max_px` caps per remote URI (including failed/refused loads)
    /// so `forget_refused` can purge them from GPUI's `loading_assets`.
    static URI_ASSET_CAPS: std::cell::RefCell<std::collections::HashMap<String, Vec<u32>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    /// Evicted `RenderImage`s waiting to be dropped from GPU sprite atlases.
    static PENDING_DROPS: std::cell::RefCell<Vec<std::sync::Arc<gpui::RenderImage>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn queue_drops(images: Vec<std::sync::Arc<gpui::RenderImage>>) {
    if images.is_empty() {
        return;
    }
    PENDING_DROPS.with(|drops| drops.borrow_mut().extend(images));
}

/// Flush any queued GPU texture drops on `window`.
pub(crate) fn flush_pending_drops(window: &mut gpui::Window) {
    let drops = PENDING_DROPS.with(|pending| std::mem::take(&mut *pending.borrow_mut()));
    for image in drops {
        let _ = window.drop_image(image);
    }
}

/// Load `resource` via [`DownsampledImageLoader`] capped at `max_px`, tracking
/// loaded textures in the bounded [`ASSET_INDEX`] and releasing evicted GPU
/// textures immediately.
pub(crate) fn use_downsampled_asset(
    window: &mut gpui::Window,
    cx: &mut gpui::App,
    resource: &gpui::Resource,
    max_px: u32,
) -> Option<Result<std::sync::Arc<gpui::RenderImage>, gpui::ImageCacheError>> {
    flush_pending_drops(window);
    let cap = max_px.clamp(32, MAX_DECODE_SIDE_PX);
    if let gpui::Resource::Uri(uri) = resource {
        URI_ASSET_CAPS.with(|caps| {
            let mut caps = caps.borrow_mut();
            if caps.len() >= 256 && !caps.contains_key(uri.as_ref()) {
                caps.clear();
            }
            let list = caps.entry(uri.to_string()).or_default();
            if !list.contains(&cap) {
                list.push(cap);
            }
        });
    }
    let key = DownsampledResource {
        resource: resource.clone(),
        max_px: cap,
    };
    let result = window.use_asset::<DownsampledImageLoader>(&key, cx);
    if let Some(Ok(ref image)) = result {
        let evicted =
            ASSET_INDEX.with(|index| index.borrow_mut().touch_or_insert(key, image.clone()));
        for (old_key, old_image) in evicted {
            cx.remove_asset::<DownsampledImageLoader>(&old_key);
            let _ = window.drop_image(old_image);
        }
    }
    result
}

/// Remove all cached downsampled asset entries for `uri` (called when network
/// changes and refused URIs may now succeed).
pub(crate) fn remove_downsampled_assets_for_uri(cx: &mut gpui::App, uri: &str) {
    let caps = URI_ASSET_CAPS
        .with(|map| map.borrow_mut().remove(uri))
        .unwrap_or_default();
    for cap in caps {
        cx.remove_asset::<DownsampledImageLoader>(&DownsampledResource {
            resource: gpui::Resource::Uri(uri.to_string().into()),
            max_px: cap,
        });
    }
    let evicted = ASSET_INDEX.with(|index| index.borrow_mut().remove_uri(uri));
    for (old_key, old_image) in evicted {
        cx.remove_asset::<DownsampledImageLoader>(&old_key);
        cx.drop_image(old_image, None);
    }
}

/// Trim decoded, tinted, and downsampled asset caches on idle/background and
/// release evicted GPU textures across windows.
pub(crate) fn trim_idle(cx: &mut gpui::App) {
    let mut dropped = PENDING_DROPS.with(|pending| std::mem::take(&mut *pending.borrow_mut()));
    dropped.extend(TINTED.with(|cache| {
        cache
            .borrow_mut()
            .trim_to(TINTED_IDLE_ENTRIES, TINTED_IDLE_BYTES)
    }));
    dropped.extend(DECODED.with(|cache| {
        cache
            .borrow_mut()
            .trim_to(DECODED_IDLE_ENTRIES, DECODED_IDLE_BYTES)
    }));
    let evicted_assets = ASSET_INDEX.with(|index| {
        index
            .borrow_mut()
            .trim_to(ASSET_IDLE_ENTRIES, ASSET_IDLE_BYTES)
    });
    for (old_key, old_image) in evicted_assets {
        cx.remove_asset::<DownsampledImageLoader>(&old_key);
        dropped.push(old_image);
    }
    for image in dropped {
        cx.drop_image(image, None);
    }
}

fn rgba_key(color: gpui::Rgba) -> u32 {
    u32::from_be_bytes([
        (color.r.clamp(0.0, 1.0) * 255.0) as u8,
        (color.g.clamp(0.0, 1.0) * 255.0) as u8,
        (color.b.clamp(0.0, 1.0) * 255.0) as u8,
        (color.a.clamp(0.0, 1.0) * 255.0) as u8,
    ])
}

fn tinted_cached(
    cache_key: &str,
    color: gpui::Rgba,
    max_px: u32,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let key = (cache_key.to_string(), rgba_key(color), max_px);
    TINTED.with(|tinted| tinted.borrow_mut().get(&key).map(|(img, _)| img))
}

fn decoded_cached(cache_key: &str, max_px: u32) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let key = (cache_key.to_string(), max_px);
    DECODED.with(|decoded| decoded.borrow_mut().get(&key).map(|(img, _)| img))
}

/// Decode encoded image `bytes` (downsampled to `max_px`) and tint its alpha
/// mask to `color`, caching under `(cache_key, color, max_px)` in a byte-bounded LRU.
fn tinted_bytes_max(
    cache_key: &str,
    bytes: &[u8],
    color: gpui::Rgba,
    max_px: u32,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let cap = max_px.clamp(1, MAX_DECODE_SIDE_PX);
    let key = (cache_key.to_string(), rgba_key(color), cap);
    if let Some(found) = TINTED.with(|tinted| tinted.borrow_mut().get(&key).map(|(img, _)| img)) {
        return Some(found);
    }
    let mut picture = decode_rgba_downsampled(bytes, cap)?;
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
    let evicted = TINTED.with(|tinted| tinted.borrow_mut().insert(key, rendered.clone(), ()));
    queue_drops(evicted);
    Some(rendered)
}

#[cfg(test)]
fn tinted_bytes(
    cache_key: &str,
    bytes: &[u8],
    color: gpui::Rgba,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    tinted_bytes_max(cache_key, bytes, color, MAX_DECODE_SIDE_PX)
}

/// Decode encoded image `bytes` (downsampled to `max_px`) directly into a GPUI
/// BGRA [`gpui::RenderImage`], caching under `(cache_key, max_px)` in a byte-bounded LRU.
fn decoded_bytes_max(
    cache_key: &str,
    bytes: &[u8],
    max_px: u32,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let cap = max_px.clamp(1, MAX_DECODE_SIDE_PX);
    let key = (cache_key.to_string(), cap);
    if let Some(found) = DECODED.with(|decoded| decoded.borrow_mut().get(&key).map(|(img, _)| img))
    {
        return Some(found);
    }
    let mut picture = decode_rgba_downsampled(bytes, cap)?;
    for pixel in picture.pixels_mut() {
        // BGRA, as GPUI keeps pictures.
        pixel.0.swap(0, 2);
    }
    let frame = image::Frame::new(picture);
    let rendered = std::sync::Arc::new(gpui::RenderImage::new(smallvec::smallvec![frame]));
    let evicted = DECODED.with(|decoded| decoded.borrow_mut().insert(key, rendered.clone(), ()));
    queue_drops(evicted);
    Some(rendered)
}

#[cfg(test)]
fn decoded_bytes(cache_key: &str, bytes: &[u8]) -> Option<std::sync::Arc<gpui::RenderImage>> {
    decoded_bytes_max(cache_key, bytes, MAX_DECODE_SIDE_PX)
}

/// Tint an already-decoded GPUI BGRA [`gpui::RenderImage`] by its alpha channel
/// for remote or local HTTP `Image(rendering: template)` pictures.
fn tint_bgra_image(
    cache_key: &str,
    source: &gpui::RenderImage,
    color: gpui::Rgba,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let size = source.size(0);
    let width = u32::try_from(i32::from(size.width)).ok()?;
    let height = u32::try_from(i32::from(size.height)).ok()?;
    let max_dim = width.max(height).clamp(1, MAX_DECODE_SIDE_PX);
    let key = (cache_key.to_string(), rgba_key(color), max_dim);
    if let Some(found) = TINTED.with(|tinted| tinted.borrow_mut().get(&key).map(|(img, _)| img)) {
        return Some(found);
    }
    let raw = source.as_bytes(0)?;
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
    let evicted = TINTED.with(|tinted| tinted.borrow_mut().insert(key, rendered.clone(), ()));
    queue_drops(evicted);
    Some(rendered)
}

/// A picture's alpha in one color, as a template image draws.
fn tinted(
    path: &std::path::Path,
    color: gpui::Rgba,
    max_px: u32,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let cache_key = path.to_string_lossy();
    let cap = max_px.clamp(1, MAX_DECODE_SIDE_PX);
    if let Some(found) = tinted_cached(&cache_key, color, cap) {
        return Some(found);
    }
    let bytes = std::fs::read(path).ok()?;
    tinted_bytes_max(&cache_key, &bytes, color, cap)
}

#[derive(gpui::IntoElement)]
struct ResourceImageSlot {
    resource: gpui::Resource,
    width: Option<f32>,
    height: Option<f32>,
    aspect: Option<f32>,
    covers: bool,
    win_size: (f32, f32),
    build: Box<dyn FnOnce(gpui::ImageSource, crate::filters::Picture) -> El>,
}

impl gpui::RenderOnce for ResourceImageSlot {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let decode_max = compute_decode_max_px(
            self.width,
            self.height,
            self.aspect,
            self.covers,
            self.win_size,
            window.scale_factor(),
        );
        let loaded = use_downsampled_asset(window, cx, &self.resource, decode_max);
        let (source, picture) = match loaded {
            Some(Ok(image)) => (
                gpui::ImageSource::Render(image.clone()),
                crate::filters::Picture::Rendered(image),
            ),
            None => (
                gpui::ImageSource::Custom(std::sync::Arc::new(|_, _| None)),
                crate::filters::Picture::Source(self.resource),
            ),
            Some(Err(err)) => (
                gpui::ImageSource::Custom(std::sync::Arc::new(move |_, _| Some(Err(err.clone())))),
                crate::filters::Picture::Source(self.resource),
            ),
        };
        (self.build)(source, picture)
    }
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
        flush_pending_drops(window);
        let state = window.use_keyed_state(self.key, cx, |_, _| ImageSlotState::default());
        let old = state.update(cx, |s, _| {
            s.current_url.clear();
            let old = s.shown.take();
            s.shown_url.clear();
            s.shown_tint = None;
            s.pending_fade = false;
            s.fade_since = None;
            s.watch = None;
            old
        });
        if let Some(old) = old {
            let _ = window.drop_image(old);
        }
        self.child
    }
}

#[derive(gpui::IntoElement)]
struct ImageSlot {
    key: gpui::ElementId,
    window_id: String,
    url: String,
    is_remote: bool,
    resource: Option<gpui::Resource>,
    tinted: Option<std::sync::Arc<gpui::RenderImage>>,
    template_color: Option<gpui::Rgba>,
    width: Option<f32>,
    height: Option<f32>,
    aspect: Option<f32>,
    covers: bool,
    win_size: (f32, f32),
    reduced: bool,
    build: Box<dyn FnOnce(gpui::ImageSource, crate::filters::Picture, Option<f32>) -> El>,
}

impl gpui::RenderOnce for ImageSlot {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        const FADE_DURATION: f32 = 0.25;
        flush_pending_drops(window);
        let state = window.use_keyed_state(self.key, cx, |_, _| ImageSlotState::default());
        state.update(cx, |s, _| {
            if s.current_url != self.url {
                s.current_url = self.url.clone();
                s.watch = self
                    .is_remote
                    .then(|| crate::pictures::Watch::new_for_window(&self.url, &self.window_id));
                if s.shown.is_none() {
                    let mem_hit = self.is_remote && crate::pictures::is_memory_cached(&self.url);
                    s.pending_fade = self.is_remote && !mem_hit && !self.reduced;
                } else {
                    s.pending_fade = false;
                    s.fade_since = None;
                }
            }
        });
        let decode_max = compute_decode_max_px(
            self.width,
            self.height,
            self.aspect,
            self.covers,
            self.win_size,
            window.scale_factor(),
        );
        let loaded = match (self.tinted, &self.resource) {
            (Some(rendered), _) => Some(Ok(rendered)),
            (None, Some(resource)) => {
                use_downsampled_asset(window, cx, resource, decode_max).map(|result| {
                    result.map(|image| match self.template_color {
                        Some(color) => {
                            let key = format!("{}#id:{}", self.url, image.id.0);
                            tint_bgra_image(&key, &image, color).unwrap_or(image)
                        }
                        None => image,
                    })
                })
            }
            (None, None) => None,
        };
        let tint_key = self.template_color.map(rgba_key);
        let (source, picture, opacity) = match loaded {
            Some(Ok(image)) => {
                let mut elapsed = None;
                let mut replaced_old = None;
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
                        if let Some(old) = s.shown.replace(image.clone())
                            && !std::sync::Arc::ptr_eq(&old, &image)
                        {
                            replaced_old = Some(old);
                        }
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
                if let Some(old) = replaced_old {
                    let _ = window.drop_image(old);
                }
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
                let old = state.update(cx, |s, _| {
                    let old = s.shown.take();
                    s.shown_url.clear();
                    s.shown_tint = None;
                    s.pending_fade = false;
                    s.fade_since = None;
                    old
                });
                if let Some(old) = old {
                    let _ = window.drop_image(old);
                }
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
    let win_size = (c.win().width.get(), c.win().height.get());
    let served_max_px = compute_decode_max_px(width, height, aspect, covers, win_size, 2.0);
    let is_served = file.is_none() && bern_ffi::files::served(&url);
    let served_image = if is_served {
        if template {
            tinted_cached(&url, fg, served_max_px).or_else(|| {
                let bytes = bern_ffi::files::read_served(&url)?;
                tinted_bytes_max(&url, &bytes, fg, served_max_px)
            })
        } else {
            decoded_cached(&url, served_max_px).or_else(|| {
                let bytes = bern_ffi::files::read_served(&url)?;
                decoded_bytes_max(&url, &bytes, served_max_px)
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
            .and_then(|path| tinted(path, fg, served_max_px))
    });
    let resource = if tinted.is_some() || is_served {
        None
    } else if let Some(path) = file {
        Some(gpui::Resource::Path(path.into()))
    } else {
        Some(gpui::Resource::Uri(url.clone().into()))
    };
    let c_owned = c.clone();
    let window_id = c.win().id.to_string();
    let reduced = crate::motion::reduced(c);
    let template_color = (template && tinted.is_none()).then_some(fg);
    let saturation = saturation.unwrap_or(1.0).clamp(0.0, 1.0);
    let filter_key = element_id.to_string();
    ImageSlot {
        key: slot_key,
        window_id,
        url,
        is_remote: is_remote && tinted.is_none(),
        resource,
        tinted,
        template_color,
        width,
        height,
        aspect,
        covers,
        win_size,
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

    #[test]
    fn decode_max_and_downsampling_enforce_1x_physical_cap_without_upscaling() {
        use super::{
            AssetLru, DownsampledResource, MAX_DECODE_SIDE_PX, compute_decode_max_px,
            decoded_bytes_max, downsample_dimensions,
        };
        use image::{ImageEncoder, codecs::png::PngEncoder};

        // 48pt avatar @ 2x -> 96px; 4K window cover @ 2x -> hard-capped at 1920px.
        assert_eq!(
            compute_decode_max_px(Some(48.0), Some(48.0), None, false, (1440.0, 900.0), 2.0),
            96
        );
        assert_eq!(
            compute_decode_max_px(None, None, None, true, (2560.0, 1440.0), 2.0),
            MAX_DECODE_SIDE_PX
        );

        // Downsample-only invariant: never upscales smaller images, preserves aspect ratio.
        assert_eq!(downsample_dimensions(64, 32, 256), (64, 32));
        assert_eq!(downsample_dimensions(3840, 2160, 1920), (1920, 1080));
        assert_eq!(downsample_dimensions(1000, 500, 200), (200, 100));

        // Actual PNG decode downsamples oversized inputs and keeps small inputs intact.
        let big_rgba = vec![128u8; 240 * 120 * 4];
        let mut big_png = Vec::new();
        PngEncoder::new(&mut big_png)
            .write_image(&big_rgba, 240, 120, image::ExtendedColorType::Rgba8)
            .unwrap();
        let down = decoded_bytes_max("mem:big-downsample", &big_png, 64).expect("downsampled");
        assert_eq!(down.size(0).width.0, 64);
        assert_eq!(down.size(0).height.0, 32);

        let small_rgba = vec![200u8; 8 * 4 * 4];
        let mut small_png = Vec::new();
        PngEncoder::new(&mut small_png)
            .write_image(&small_rgba, 8, 4, image::ExtendedColorType::Rgba8)
            .unwrap();
        let kept = decoded_bytes_max("mem:small-no-upscale", &small_png, 128).expect("kept");
        assert_eq!(kept.size(0).width.0, 8);
        assert_eq!(kept.size(0).height.0, 4);

        // AssetLru evicts oldest loaded asset by byte budget for remove_asset + drop_image.
        let mut index = AssetLru::new(8, 12_000);
        let k1 = DownsampledResource {
            resource: gpui::Resource::Uri("https://example.com/1.png".into()),
            max_px: 64,
        };
        let k2 = DownsampledResource {
            resource: gpui::Resource::Uri("https://example.com/2.png".into()),
            max_px: 64,
        };
        // `down` is 64*32*4 = 8192 bytes; inserting two exceeds 12_000 bytes -> evicts k1.
        assert!(index.touch_or_insert(k1.clone(), down.clone()).is_empty());
        let evicted = index.touch_or_insert(k2, down);
        assert_eq!(evicted.len(), 1);
        assert_eq!(evicted[0].0, k1);
    }
}
