//! `blur` and `glow`, which GPUI does not draw itself.
//!
//! - A picture is blurred on the CPU: placed in its box as `fit` has it,
//!   then a Gaussian (three box passes over premultiplied colors) with
//!   transparency beyond the box, so its edges fade as on the web. Large
//!   radii are worked at a lower resolution, which a blur loses nothing to;
//!   the result is painted within the box and its corners.
//! - Text and icons in a blurred element are drawn as copies spread over a
//!   Gaussian (a spiral of offsets), each faint enough that a stroke comes
//!   out as strong as a real blur of it would.
//! - The light of `glow` is a radial picture centered on the pointer,
//!   painted within the element's box and corners.

use crate::El;
use crate::ctx::Ctx;
use gpui::{
    Bounds, Corners, DevicePixels, IntoElement, ParentElement, Pixels, Point, RenderImage, Styled,
    SvgSize, div, point, px, size,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::rc::Rc;
use std::sync::Arc;

// MARK: - Gaussian

/// The widths of three box blurs that together approximate a Gaussian of
/// standard deviation `sigma`.
fn boxes(sigma: f32) -> [usize; 3] {
    let n = 3.0;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut lower = ideal.floor() as i64;
    if lower % 2 == 0 {
        lower -= 1;
    }
    let lower = lower.max(1);
    let upper = lower + 2;
    let lower_f = lower as f32;
    let m = ((12.0 * sigma * sigma - n * lower_f * lower_f - 4.0 * n * lower_f - 3.0 * n)
        / (-4.0 * lower_f - 4.0))
        .round() as i64;
    std::array::from_fn(|i| {
        if (i as i64) < m {
            lower as usize
        } else {
            upper as usize
        }
    })
}

/// One box pass along rows (`step` 1) or columns, of `width` (the box's
/// full width, odd); what lies beyond the edges is transparent.
fn box_pass(
    from: &[[f32; 4]],
    to: &mut [[f32; 4]],
    lines: usize,
    length: usize,
    along: usize,
    across: usize,
    width: usize,
) {
    let radius = width / 2;
    let scale = 1.0 / width as f32;
    for line in 0..lines {
        let at = |i: usize| line * across + i * along;
        let mut sum = [0.0f32; 4];
        // The window around the first pixel.
        for i in 0..=radius.min(length - 1) {
            let pixel = from[at(i)];
            for k in 0..4 {
                sum[k] += pixel[k];
            }
        }
        for i in 0..length {
            to[at(i)] = sum.map(|channel| channel * scale);
            let enter = i + radius + 1;
            if enter < length {
                let pixel = from[at(enter)];
                for k in 0..4 {
                    sum[k] += pixel[k];
                }
            }
            if i >= radius {
                let pixel = from[at(i - radius)];
                for k in 0..4 {
                    sum[k] -= pixel[k];
                }
            }
        }
    }
}

/// `pixels` (four channels, straight alpha, `width` by `height`) blurred
/// with standard deviation `sigma` pixels.
pub(crate) fn gaussian(pixels: &mut [u8], width: usize, height: usize, sigma: f32) {
    if sigma < 0.2 || width == 0 || height == 0 {
        return;
    }
    // Premultiplied, so transparent pixels lend no color.
    let mut a: Vec<[f32; 4]> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let alpha = f32::from(p[3]) / 255.0;
            [
                f32::from(p[0]) * alpha,
                f32::from(p[1]) * alpha,
                f32::from(p[2]) * alpha,
                f32::from(p[3]),
            ]
        })
        .collect();
    let mut b = vec![[0.0f32; 4]; a.len()];
    for width_of_box in boxes(sigma) {
        box_pass(&a, &mut b, height, width, 1, width, width_of_box);
        box_pass(&b, &mut a, width, height, width, 1, width_of_box);
    }
    for (pixel, out) in a.iter().zip(pixels.as_chunks_mut::<4>().0.iter_mut()) {
        let alpha = pixel[3];
        let unmultiply = if alpha > 0.0 { 255.0 / alpha } else { 0.0 };
        out[0] = (pixel[0] * unmultiply).round().clamp(0.0, 255.0) as u8;
        out[1] = (pixel[1] * unmultiply).round().clamp(0.0, 255.0) as u8;
        out[2] = (pixel[2] * unmultiply).round().clamp(0.0, 255.0) as u8;
        out[3] = alpha.round().clamp(0.0, 255.0) as u8;
    }
}

/// Adjust the saturation of straight-alpha BGRA `pixels` in place
/// (`0.0` grayscale, `1.0` unchanged), using Rec. 709 luminance.
pub(crate) fn desaturate(pixels: &mut [u8], saturation: f32) {
    let s = saturation.clamp(0.0, 1.0);
    if s >= 0.999 {
        return;
    }
    for p in pixels.as_chunks_mut::<4>().0 {
        let b = f32::from(p[0]);
        let g = f32::from(p[1]);
        let r = f32::from(p[2]);
        let luma = 0.0722 * b + 0.7152 * g + 0.2126 * r;
        p[0] = (luma + (b - luma) * s).round().clamp(0.0, 255.0) as u8;
        p[1] = (luma + (g - luma) * s).round().clamp(0.0, 255.0) as u8;
        p[2] = (luma + (r - luma) * s).round().clamp(0.0, 255.0) as u8;
    }
}

// MARK: - Bounded RenderImage LRU

/// Estimated uncompressed CPU/GPU byte footprint of a [`RenderImage`].
pub(crate) fn render_image_bytes(image: &RenderImage) -> usize {
    let frames = image.frame_count().max(1);
    let sz = image.size(0);
    let w = sz.width.0.max(0) as usize;
    let h = sz.height.0.max(0) as usize;
    w.saturating_mul(h).saturating_mul(4).saturating_mul(frames)
}

struct ImageLruEntry<V> {
    image: Arc<RenderImage>,
    value: V,
    bytes: usize,
    last_used: u64,
}

/// Byte- and entry-bounded LRU cache for [`RenderImage`] entries.
/// Every replacement, eviction, or trim returns the displaced `Arc<RenderImage>`s
/// so the caller can release them from the GPU sprite atlas via `window.drop_image`
/// or `cx.drop_image`.
pub(crate) struct ImageLru<K, V = ()> {
    entries: HashMap<K, ImageLruEntry<V>>,
    order: VecDeque<(K, u64)>,
    total_bytes: usize,
    clock: u64,
    max_entries: usize,
    max_bytes: usize,
}

impl<K: Eq + Hash + Clone, V> ImageLru<K, V> {
    pub(crate) fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            total_bytes: 0,
            clock: 0,
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1),
        }
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<(Arc<RenderImage>, &V)> {
        let entry = self.entries.get_mut(key)?;
        self.clock = self.clock.wrapping_add(1);
        entry.last_used = self.clock;
        let image = entry.image.clone();
        self.order.push_back((key.clone(), self.clock));
        self.compact_order();
        let entry = self.entries.get(key)?;
        Some((image, &entry.value))
    }

    pub(crate) fn insert(
        &mut self,
        key: K,
        image: Arc<RenderImage>,
        value: V,
    ) -> Vec<Arc<RenderImage>> {
        let mut evicted = Vec::new();
        let bytes = render_image_bytes(&image);
        if let Some(prev) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(prev.bytes);
            if !Arc::ptr_eq(&prev.image, &image) {
                evicted.push(prev.image);
            }
        }
        // Always admit the newly requested image (even if a single large frame
        // exceeds `max_bytes`, evicting everything else first) so callers never
        // thrash in an infinite miss loop.
        self.clock = self.clock.wrapping_add(1);
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.entries.insert(
            key.clone(),
            ImageLruEntry {
                image,
                value,
                bytes,
                last_used: self.clock,
            },
        );
        self.order.push_back((key, self.clock));
        self.evict_to(self.max_entries, self.max_bytes, &mut evicted);
        self.compact_order();
        evicted
    }

    pub(crate) fn trim_to(
        &mut self,
        max_entries: usize,
        max_bytes: usize,
    ) -> Vec<Arc<RenderImage>> {
        let mut evicted = Vec::new();
        self.evict_to(max_entries, max_bytes, &mut evicted);
        self.compact_order();
        evicted
    }

    pub(crate) fn retain_and_collect(
        &mut self,
        mut keep: impl FnMut(&K, &V) -> bool,
    ) -> Vec<Arc<RenderImage>> {
        let mut evicted = Vec::new();
        self.entries.retain(|k, entry| {
            if keep(k, &entry.value) {
                true
            } else {
                self.total_bytes = self.total_bytes.saturating_sub(entry.bytes);
                evicted.push(entry.image.clone());
                false
            }
        });
        self.compact_order();
        evicted
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(crate) fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    fn evict_to(
        &mut self,
        target_entries: usize,
        target_bytes: usize,
        evicted: &mut Vec<Arc<RenderImage>>,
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
                evicted.push(removed.image);
            }
        }
        if target_entries == 0 || target_bytes == 0 {
            for (_, removed) in self.entries.drain() {
                evicted.push(removed.image);
            }
            self.total_bytes = 0;
            self.order.clear();
        }
    }

    fn compact_order(&mut self) {
        let threshold = self.entries.len().max(32) * 2;
        if self.order.len() <= threshold {
            return;
        }
        let entries = &self.entries;
        self.order.retain(|(key, stamp)| {
            entries
                .get(key)
                .is_some_and(|entry| entry.last_used == *stamp)
        });
    }
}

// MARK: - Pictures

/// A picture to filter: from a file or an address, or already decoded.
#[derive(Clone)]
pub(crate) enum Picture {
    Source(gpui::Resource),
    Rendered(Arc<RenderImage>),
}

/// Key of a filtered picture's rendered output.
type FilteredKey = (usize, u32, u32, u32, u16, u8);

const MAX_FILTERED_PICTURES: usize = 24;
const MAX_FILTERED_PICTURE_BYTES: usize = 4 * 1024 * 1024;
const IDLE_FILTERED_PICTURES: usize = 8;
const IDLE_FILTERED_PICTURE_BYTES: usize = 1024 * 1024;

thread_local! {
    static PICTURES: RefCell<ImageLru<String, FilteredKey>> =
        RefCell::new(ImageLru::new(MAX_FILTERED_PICTURES, MAX_FILTERED_PICTURE_BYTES));
}

fn fit_code(fit: crate::content::Fit) -> u8 {
    match fit {
        crate::content::Fit::Contain => 0,
        crate::content::Fit::Cover => 1,
        crate::content::Fit::Fill => 2,
    }
}

/// `picture` placed in a box of `width` by `height` pixels by `fit`
/// (four channels, as the picture keeps them), transparent where it does
/// not reach.
fn placed(
    picture: &RenderImage,
    width: u32,
    height: u32,
    fit: crate::content::Fit,
) -> Option<Vec<u8>> {
    use image::imageops::{FilterType, resize};
    let bytes = picture.as_bytes(0)?;
    let full = picture.size(0);
    let (iw, ih) = (full.width.0.max(1) as u32, full.height.0.max(1) as u32);
    let source = image::ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(iw, ih, bytes)?;
    let (sx, sy) = (width as f32 / iw as f32, height as f32 / ih as f32);
    let mut canvas = image::RgbaImage::new(width, height);
    match fit {
        crate::content::Fit::Fill => {
            canvas = resize(&source, width, height, FilterType::Triangle);
        }
        crate::content::Fit::Cover => {
            // The part of the picture the box shows.
            let scale = sx.max(sy);
            let (cw, ch) = (
                ((width as f32 / scale).round() as u32).clamp(1, iw),
                ((height as f32 / scale).round() as u32).clamp(1, ih),
            );
            let view = image::imageops::crop_imm(&source, (iw - cw) / 2, (ih - ch) / 2, cw, ch);
            canvas = resize(&*view, width, height, FilterType::Triangle);
        }
        crate::content::Fit::Contain => {
            let scale = sx.min(sy);
            let (dw, dh) = (
                ((iw as f32 * scale).round() as u32).clamp(1, width),
                ((ih as f32 * scale).round() as u32).clamp(1, height),
            );
            let shown = resize(&source, dw, dh, FilterType::Triangle);
            image::imageops::replace(
                &mut canvas,
                &shown,
                i64::from((width - dw) / 2),
                i64::from((height - dh) / 2),
            );
        }
    }
    Some(canvas.into_raw())
}

/// A picture filtered with `radius` blur points and `saturation` (0…1),
/// painting the box it is laid out in, cut to `corners`. `key` tells it apart
/// from the other filtered pictures of the window.
pub(crate) fn filtered_picture(
    key: String,
    picture: Picture,
    fit: crate::content::Fit,
    radius: f32,
    saturation: f32,
    corners: [f32; 4],
) -> impl IntoElement {
    let saturation = saturation.clamp(0.0, 1.0);
    gpui::canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let scale = window.scale_factor();
            let (bw, bh) = (
                f32::from(bounds.size.width) * scale,
                f32::from(bounds.size.height) * scale,
            );
            if bw < 1.0 || bh < 1.0 {
                return;
            }
            // A wide blur keeps no detail: worked smaller, by as much.
            let sigma = if radius > 0.05 { radius * scale } else { 0.0 };
            let reduce = (sigma / 2.5).floor().max(1.0);
            let largest = if sigma > 0.2 { 1024.0 } else { 1920.0 };
            let reduce = reduce.max((bw.max(bh) / largest).ceil());
            let (w, h) = ((bw / reduce).ceil() as u32, (bh / reduce).ceil() as u32);
            let sigma = sigma / reduce;
            let original = match &picture {
                Picture::Rendered(image) => image.clone(),
                Picture::Source(resource) => {
                    let decode_max = w.max(h).clamp(64, largest as u32);
                    match crate::content::use_downsampled_asset(window, cx, resource, decode_max) {
                        Some(Ok(image)) => image,
                        // A canvas is not drawn again when it arrives:
                        // look again next frame while it loads. Between
                        // tries nothing can arrive, and each try redraws.
                        None => {
                            let waits = matches!(resource, gpui::Resource::Uri(url)
                                if crate::pictures::paused(url.as_ref()));
                            if !waits {
                                window.request_animation_frame();
                            }
                            return;
                        }
                        Some(Err(_)) => return,
                    }
                }
            };
            let wanted: FilteredKey = (
                original.id.0,
                w,
                h,
                (sigma * 20.0).round() as u32,
                (saturation * 1000.0).round() as u16,
                fit_code(fit),
            );
            let held = PICTURES.with(|pictures| {
                let mut pictures = pictures.borrow_mut();
                pictures
                    .get(&key)
                    .filter(|(_, cached_key)| **cached_key == wanted)
                    .map(|(image, _)| image)
            });
            let image = match held {
                Some(image) => image,
                None => {
                    let Some(mut pixels) = placed(&original, w, h, fit) else {
                        return;
                    };
                    if saturation < 0.999 {
                        desaturate(&mut pixels, saturation);
                    }
                    if sigma >= 0.2 {
                        gaussian(&mut pixels, w as usize, h as usize, sigma);
                    }
                    let Some(buffer) = image::RgbaImage::from_raw(w, h, pixels) else {
                        return;
                    };
                    let image = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
                        buffer
                    )]));
                    let evicted = PICTURES.with(|pictures| {
                        pictures
                            .borrow_mut()
                            .insert(key.clone(), image.clone(), wanted)
                    });
                    for old in evicted {
                        let _ = window.drop_image(old);
                    }
                    image
                }
            };
            let _ = window.paint_image(bounds, bounds, corners_of(corners), image, 0, false);
        },
    )
    .absolute()
    .inset_0()
}

fn corners_of(corners: [f32; 4]) -> Corners<Pixels> {
    Corners {
        top_left: px(corners[0]),
        top_right: px(corners[1]),
        bottom_right: px(corners[2]),
        bottom_left: px(corners[3]),
    }
}

// MARK: - Text and icons

const MAX_BLUR_TAPS: f32 = 12.0;
const MIN_BLUR_TAPS: f32 = 6.0;
const MAX_TAP_CACHE_ENTRIES: usize = 64;
const MAX_BLURRED_TEXT_ENTRIES: usize = 64;
const MAX_BLURRED_ICON_ENTRIES: usize = 64;
const MAX_BLURRED_ICON_BYTES: usize = 1024 * 1024;
const IDLE_BLURRED_ICON_ENTRIES: usize = 16;
const IDLE_BLURRED_ICON_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct BlurredTextKey {
    content: String,
    wrap_tenths: Option<u32>,
    font_family: String,
    size_tenths: u32,
    weight_bits: u32,
    rgba: u32,
    radius_tenths: u32,
    lines: Option<usize>,
}

struct CachedBlurredText {
    shaped: Rc<smallvec::SmallVec<[gpui::WrappedLine; 1]>>,
    last_used: u64,
}

#[derive(Default)]
struct BlurredTextCache {
    entries: HashMap<BlurredTextKey, CachedBlurredText>,
    order: VecDeque<(BlurredTextKey, u64)>,
    clock: u64,
}

impl BlurredTextCache {
    fn get(
        &mut self,
        key: &BlurredTextKey,
    ) -> Option<Rc<smallvec::SmallVec<[gpui::WrappedLine; 1]>>> {
        let entry = self.entries.get_mut(key)?;
        self.clock = self.clock.wrapping_add(1);
        entry.last_used = self.clock;
        let shaped = Rc::clone(&entry.shaped);
        self.order.push_back((key.clone(), self.clock));
        self.compact();
        Some(shaped)
    }

    fn insert(
        &mut self,
        key: BlurredTextKey,
        shaped: Rc<smallvec::SmallVec<[gpui::WrappedLine; 1]>>,
    ) {
        self.clock = self.clock.wrapping_add(1);
        self.entries.insert(
            key.clone(),
            CachedBlurredText {
                shaped,
                last_used: self.clock,
            },
        );
        self.order.push_back((key, self.clock));
        while self.entries.len() > MAX_BLURRED_TEXT_ENTRIES {
            let Some((old_key, stamp)) = self.order.pop_front() else {
                break;
            };
            if self
                .entries
                .get(&old_key)
                .is_some_and(|entry| entry.last_used == stamp)
            {
                self.entries.remove(&old_key);
            }
        }
        self.compact();
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct BlurredIconKey {
    name: String,
    icon_px: u32,
    radius_tenths: u32,
    rgba: u32,
}

thread_local! {
    static TAP_CACHE: RefCell<HashMap<u32, Rc<Vec<Point<Pixels>>>>> =
        RefCell::new(HashMap::new());
    static BLURRED_TEXT_CACHE: RefCell<BlurredTextCache> =
        RefCell::new(BlurredTextCache::default());
    static BLURRED_ICONS: RefCell<ImageLru<BlurredIconKey, f32>> =
        RefCell::new(ImageLru::new(MAX_BLURRED_ICON_ENTRIES, MAX_BLURRED_ICON_BYTES));
}

fn rgba_u32(color: gpui::Rgba) -> u32 {
    u32::from_be_bytes([
        (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ])
}

/// Offsets, in points, spread as a Gaussian of `sigma` points: a compact
/// golden-angle spiral bounded to 6–12 samples so multi-pass text blur never
/// explodes draw calls on HiDPI displays.
pub(crate) fn taps(sigma: f32, _scale: f32) -> Vec<Point<Pixels>> {
    (*cached_taps(sigma)).clone()
}

fn cached_taps(sigma: f32) -> Rc<Vec<Point<Pixels>>> {
    let key = (sigma.max(0.0) * 10.0).round() as u32;
    TAP_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(found) = cache.get(&key) {
            return Rc::clone(found);
        }
        let s = key as f32 / 10.0;
        let count = (MIN_BLUR_TAPS + s * 1.2)
            .round()
            .clamp(MIN_BLUR_TAPS, MAX_BLUR_TAPS) as usize;
        let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
        let points: Vec<Point<Pixels>> = (0..count)
            .map(|i| {
                let u = (i as f32 + 0.5) / count as f32;
                let distance = s * (-2.0 * (1.0 - u).ln()).sqrt();
                let angle = i as f32 * golden;
                point(px(distance * angle.cos()), px(distance * angle.sin()))
            })
            .collect();
        let rc = Rc::new(points);
        if cache.len() >= MAX_TAP_CACHE_ENTRIES {
            cache.clear();
        }
        cache.insert(key, Rc::clone(&rc));
        rc
    })
}

/// The error function (Abramowitz and Stegun 7.1.26).
fn erf(x: f32) -> f32 {
    let sign = x.signum();
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let y = 1.0
        - (((((1.061_405_4 * t - 1.453_152_1) * t) + 1.421_413_8) * t - 0.284_496_74) * t
            + 0.254_829_6)
            * t
            * (-x * x).exp();
    sign * y
}

/// How opaque each of `count` copies is, so that the middle of a stroke
/// `stroke` points wide comes out as strong as a Gaussian of `sigma` makes
/// it: copies overlap by the share of them the stroke covers there.
pub(crate) fn tap_alpha(sigma: f32, stroke: f32, count: usize) -> f32 {
    let peak = erf(stroke / (2.0 * std::f32::consts::SQRT_2 * sigma.max(0.01))).clamp(0.01, 0.999);
    let together = 1.0 - (1.0 - peak).powf(1.0 / peak);
    1.0 - (1.0 - together).powf(1.0 / count as f32)
}

/// `content` drawn blurred with `radius` points in `color`, laid out as the
/// text around it is (its font, size and lines), in the box of that text.
/// Shaped lines and spiral offsets are cached in bounded LRUs so steady frames
/// never re-shape text or blow up into 40-pass draws.
pub(crate) fn blurred_text(
    content: String,
    color: gpui::Rgba,
    radius: f32,
    lines: Option<usize>,
) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let style = window.text_style();
            let size = style.font_size.to_pixels(window.rem_size());
            let line_height = style.line_height_in_pixels(window.rem_size());
            let offsets = cached_taps(radius);
            let wrap = (lines != Some(1)).then_some(bounds.size.width);
            let cache_key = BlurredTextKey {
                content: content.clone(),
                wrap_tenths: wrap.map(|w| (f32::from(w).max(0.0) * 10.0).round() as u32),
                font_family: style.font_family.to_string(),
                size_tenths: (f32::from(size).max(0.0) * 10.0).round() as u32,
                weight_bits: style.font_weight.0.to_bits(),
                rgba: rgba_u32(color),
                radius_tenths: (radius.max(0.0) * 10.0).round() as u32,
                lines,
            };
            let shaped = BLURRED_TEXT_CACHE
                .with(|cache| cache.borrow_mut().get(&cache_key))
                .or_else(|| {
                    // Strokes about a tenth of the size, a little more when bold.
                    let stroke = f32::from(size) * (0.06 + 0.06 * (style.font_weight.0 / 700.0));
                    let alpha = tap_alpha(radius, stroke, offsets.len()) * color.a;
                    let mut run = style.to_run(content.len());
                    run.color = gpui::Rgba { a: alpha, ..color }.into();
                    let shaped = window
                        .text_system()
                        .shape_text(content.clone().into(), size, &[run], wrap, lines)
                        .ok()?;
                    let rc = Rc::new(shaped);
                    BLURRED_TEXT_CACHE
                        .with(|cache| cache.borrow_mut().insert(cache_key, Rc::clone(&rc)));
                    Some(rc)
                });
            let Some(shaped) = shaped else {
                return;
            };
            for offset in offsets.iter() {
                let mut origin = bounds.origin + *offset;
                for line in shaped.iter() {
                    let _ = line.paint(
                        origin,
                        line_height,
                        style.text_align,
                        Some(bounds),
                        window,
                        cx,
                    );
                    origin.y += line.size(line_height).height;
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

thread_local! {
    /// The blur of the element being built, for icons, which are built
    /// without a context.
    static BUILDING: Cell<f32> = const { Cell::new(0.0) };
}

/// Build `body` blurred with `radius` points: in `c.blurred(radius)`, and
/// with the icons built meanwhile blurred as much.
pub fn blur_scope(c: &Ctx, radius: f32, body: impl FnOnce(&Ctx) -> El) -> El {
    let c = c.blurred(radius);
    let before = BUILDING.with(|building| building.replace(c.blur()));
    let element = body(&c);
    BUILDING.with(|building| building.set(before));
    element
}

/// The blur icons built now take.
pub fn building_blur() -> f32 {
    BUILDING.with(Cell::get)
}

/// Rasterize an icon's alpha mask into a padded BGRA buffer, tint it to `color`,
/// and run a single offscreen Gaussian blur pass.
fn rasterize_blurred_icon(
    raster: &RenderImage,
    color: gpui::Rgba,
    sigma_px: f32,
) -> Option<(Arc<RenderImage>, u32)> {
    let src_bytes = raster.as_bytes(0)?;
    let src_size = raster.size(0);
    let sw = src_size.width.0.max(1) as u32;
    let sh = src_size.height.0.max(1) as u32;
    let pad = (sigma_px * 2.5).ceil().clamp(1.0, 64.0) as u32;
    let out_w = sw.saturating_add(pad * 2);
    let out_h = sh.saturating_add(pad * 2);
    let mut pixels = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
    let [r, g, b] =
        [color.r, color.g, color.b].map(|ch| (ch.clamp(0.0, 1.0) * 255.0).round() as u8);
    let a = color.a.clamp(0.0, 1.0);
    for y in 0..sh {
        for x in 0..sw {
            let src_idx = ((y * sw + x) as usize) * 4;
            if src_idx + 3 >= src_bytes.len() {
                continue;
            }
            let alpha = (f32::from(src_bytes[src_idx + 3]) * a).round() as u8;
            if alpha == 0 {
                continue;
            }
            let dst_idx = (((y + pad) * out_w + (x + pad)) as usize) * 4;
            pixels[dst_idx] = b;
            pixels[dst_idx + 1] = g;
            pixels[dst_idx + 2] = r;
            pixels[dst_idx + 3] = alpha;
        }
    }
    gaussian(&mut pixels, out_w as usize, out_h as usize, sigma_px);
    let buffer = image::RgbaImage::from_raw(out_w, out_h, pixels)?;
    let image = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        buffer
    )]));
    Some((image, pad))
}

/// An icon blurred with `radius` points: rasterized and Gaussian-blurred once
/// offscreen into a single cached [`RenderImage`], replacing 8–40 stacked SVG
/// elements with a single textured quad.
pub fn blurred_icon(name: &str, side: f32, color: gpui::Rgba, radius: f32) -> El {
    let name_owned = name.to_string();
    let path = format!("icons/{name}.svg");
    gpui::canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let scale = window.scale_factor().max(1.0);
            let icon_px = (side.max(1.0) * scale).round().clamp(1.0, 512.0) as u32;
            let sigma_px = (radius.max(0.0) * scale).min(48.0);
            let reduce = (sigma_px / 2.5).floor().max(1.0);
            let work_px = ((icon_px as f32 / reduce).ceil() as u32).max(1);
            let work_sigma = sigma_px / reduce;
            let key = BlurredIconKey {
                name: name_owned.clone(),
                icon_px: work_px,
                radius_tenths: (radius.max(0.0) * 10.0).round() as u32,
                rgba: rgba_u32(color),
            };
            let cached = BLURRED_ICONS.with(|cache| {
                cache
                    .borrow_mut()
                    .get(&key)
                    .map(|(img, &pad_pt)| (img, pad_pt))
            });
            let (image, pad_pt) = match cached {
                Some(hit) => hit,
                None => {
                    let Ok(Some(bytes)) = cx.asset_source().load(&path) else {
                        return;
                    };
                    let renderer = cx.svg_renderer();
                    let Ok(parsed) = renderer.parse_svg(&bytes) else {
                        return;
                    };
                    let Ok(raster) = renderer.render_parsed(
                        &parsed,
                        SvgSize::Size(size(
                            DevicePixels(work_px as i32),
                            DevicePixels(work_px as i32),
                        )),
                    ) else {
                        return;
                    };
                    let Some((blurred, pad_work_px)) =
                        rasterize_blurred_icon(&raster, color, work_sigma)
                    else {
                        return;
                    };
                    let pad_pt = (pad_work_px as f32 * reduce) / scale;
                    let evicted = BLURRED_ICONS
                        .with(|cache| cache.borrow_mut().insert(key, blurred.clone(), pad_pt));
                    for old in evicted {
                        let _ = window.drop_image(old);
                    }
                    (blurred, pad_pt)
                }
            };
            let pad = px(pad_pt);
            let target = Bounds::new(
                point(bounds.origin.x - pad, bounds.origin.y - pad),
                size(
                    bounds.size.width + pad * 2.0,
                    bounds.size.height + pad * 2.0,
                ),
            );
            let _ = window.paint_image(target, target, Corners::default(), image, 0, false);
        },
    )
    .flex_none()
    .size(px(side))
    .into_any_element()
}

// MARK: - Glow

/// How lit an element is, fading in and out over 0.18 s, and where the
/// pointer last was over it.
#[derive(Default)]
struct Light {
    level: f32,
    at: Option<Point<Pixels>>,
    inside: bool,
    time: Option<std::time::Instant>,
}

thread_local! {
    static LIGHTS: RefCell<HashMap<String, Light>> = RefCell::new(HashMap::new());
    /// The light's picture, white, by how opaque its middle is (64ths).
    static SPOTS: RefCell<HashMap<u32, Arc<RenderImage>>> = RefCell::new(HashMap::new());
}

const FADE: f32 = 0.18;
const SPOT: u32 = 128;

/// A white spot, `peak` opaque in the middle, a fifth of that 55 % of the
/// way out and nothing at the edge.
fn spot(peak: u32) -> Arc<RenderImage> {
    if let Some(found) = SPOTS.with(|spots| spots.borrow().get(&peak).cloned()) {
        return found;
    }
    let middle = peak as f32 / 64.0;
    let mut buffer = image::RgbaImage::new(SPOT, SPOT);
    let half = SPOT as f32 / 2.0;
    for (x, y, pixel) in buffer.enumerate_pixels_mut() {
        let dx = (x as f32 + 0.5 - half) / half;
        let dy = (y as f32 + 0.5 - half) / half;
        let r = (dx * dx + dy * dy).sqrt();
        let share = if r <= 0.55 {
            1.0 - 0.8 * (r / 0.55)
        } else if r < 1.0 {
            0.2 * (1.0 - (r - 0.55) / 0.45)
        } else {
            0.0
        };
        let alpha = (share * middle * 255.0).round().clamp(0.0, 255.0) as u8;
        *pixel = image::Rgba([255, 255, 255, alpha]);
    }
    let image = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        buffer
    )]));
    SPOTS.with(|spots| spots.borrow_mut().insert(peak, image.clone()));
    image
}

/// `glow`: the element `build` makes, lit by a white light that follows
/// the pointer while it is over the element (over what lies on it too),
/// `factor` times the element's shorter side in radius and `opacity` at
/// its middle, within the element's box and `corner`s.
pub fn glow(
    c: &Ctx,
    id: &str,
    build: &dyn Fn(&Ctx) -> El,
    factor: f32,
    opacity: f32,
    corner: Option<f32>,
) -> El {
    let key = format!("{}/{}#glow", c.win().id, c.key(id));
    let grow = c.grow();
    let element = build(&c.grown(crate::Grow {
        flex: false,
        width: grow.width || grow.flex,
        height: grow.height || grow.flex,
        keep: false,
    }));
    let corners = c.effective_corners(corner);
    let light = gpui::canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let pointer = window.mouse_position();
            let inside = bounds.contains(&pointer);
            let now = std::time::Instant::now();
            let (level, at) = LIGHTS.with(|lights| {
                let mut lights = lights.borrow_mut();
                if lights.len() > 128 {
                    lights.retain(|k, l| k == &key || l.inside || l.level > 0.0);
                }
                let light = lights.entry(key.clone()).or_default();
                let elapsed = light
                    .time
                    .map_or(0.0, |time| now.duration_since(time).as_secs_f32());
                light.time = Some(now);
                let step = elapsed / FADE;
                light.level = if inside {
                    (light.level + step).min(1.0)
                } else {
                    (light.level - step).max(0.0)
                };
                if inside {
                    light.at = Some(pointer);
                }
                light.inside = inside;
                (light.level, light.at)
            });
            if (inside && level < 1.0) || (!inside && level > 0.0) {
                window.request_animation_frame();
            }
            // Moving over it moves the light; leaving it fades it out.
            let watched = key.clone();
            window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, _| {
                if phase != gpui::DispatchPhase::Bubble {
                    return;
                }
                let was = LIGHTS.with(|lights| {
                    lights
                        .borrow()
                        .get(&watched)
                        .is_some_and(|light| light.inside)
                });
                if was || bounds.contains(&event.position) {
                    window.refresh();
                }
            });
            let Some(at) = at.filter(|_| level > 0.0) else {
                return;
            };
            let radius = f32::from(bounds.size.width.min(bounds.size.height)) * factor;
            if radius <= 0.0 {
                return;
            }
            let peak = (opacity * level * 64.0).round().clamp(0.0, 64.0) as u32;
            if peak == 0 {
                return;
            }
            let area = Bounds::new(
                point(at.x - px(radius), at.y - px(radius)),
                size(px(radius * 2.0), px(radius * 2.0)),
            );
            let _ = window.paint_image(bounds, area, corners_of(corners), spot(peak), 0, false);
        },
    )
    .absolute()
    .inset_0();
    let wrapper = div()
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .child(element)
        .child(light);
    c.grow().apply(wrapper).into_any_element()
}

/// Release per-window filtered picture textures and glow state when a window closes.
pub(crate) fn forget_window(window_id: &str, cx: &mut gpui::App) {
    let prefix = format!("{window_id}/");
    let evicted = PICTURES.with(|pictures| {
        pictures
            .borrow_mut()
            .retain_and_collect(|k, _| !k.starts_with(&prefix))
    });
    for image in evicted {
        cx.drop_image(image, None);
    }
    LIGHTS.with(|lights| {
        lights.borrow_mut().retain(|k, _| !k.starts_with(&prefix));
    });
}

/// Trim filtered picture, blurred icon, blurred text, and glow spot caches when
/// the application becomes idle or backgrounded, releasing GPU textures.
pub(crate) fn trim_idle(cx: &mut gpui::App) {
    let mut dropped = PICTURES.with(|pictures| {
        pictures
            .borrow_mut()
            .trim_to(IDLE_FILTERED_PICTURES, IDLE_FILTERED_PICTURE_BYTES)
    });
    dropped.extend(BLURRED_ICONS.with(|icons| {
        icons
            .borrow_mut()
            .trim_to(IDLE_BLURRED_ICON_ENTRIES, IDLE_BLURRED_ICON_BYTES)
    }));
    SPOTS.with(|spots| {
        for (_, image) in spots.borrow_mut().drain() {
            dropped.push(image);
        }
    });
    BLURRED_TEXT_CACHE.with(|cache| cache.borrow_mut().clear());
    LIGHTS.with(|lights| {
        lights
            .borrow_mut()
            .retain(|_, light| light.inside || light.level > 0.0);
    });
    for image in dropped {
        cx.drop_image(image, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_boxes_approach_the_deviation() {
        for sigma in [1.0f32, 2.5, 6.0, 20.0] {
            let widths = boxes(sigma);
            // Each box of width w has variance (w² - 1) / 12.
            let variance: f32 = widths.iter().map(|&w| ((w * w) as f32 - 1.0) / 12.0).sum();
            assert!((variance.sqrt() - sigma).abs() < 0.6, "{sigma}: {widths:?}");
        }
    }

    #[test]
    fn a_blur_keeps_color_and_fades_the_edges() {
        let (w, h) = (40usize, 40usize);
        let mut pixels = vec![0u8; w * h * 4];
        for pixel in pixels.as_chunks_mut::<4>().0.iter_mut() {
            pixel.copy_from_slice(&[200, 100, 50, 255]);
        }
        gaussian(&mut pixels, w, h, 3.0);
        let at = |x: usize, y: usize| &pixels[(y * w + x) * 4..(y * w + x) * 4 + 4];
        // The middle stays as it was; the corner fades, keeping its color.
        assert_eq!(at(20, 20), &[200, 100, 50, 255]);
        assert!(at(0, 0)[3] < 120, "{:?}", at(0, 0));
        assert_eq!(&at(0, 0)[..3], &[200, 100, 50]);
    }

    #[test]
    fn copies_spread_as_far_as_the_radius_says() {
        let offsets = taps(4.0, 2.0);
        let mean_square: f32 = offsets
            .iter()
            .map(|offset| f32::from(offset.x).powi(2) + f32::from(offset.y).powi(2))
            .sum::<f32>()
            / offsets.len() as f32;
        // Two dimensions: twice the variance.
        assert!((mean_square / 2.0).sqrt() > 3.0 && (mean_square / 2.0).sqrt() < 5.0);
        // Compact tap budget: bounded to 6..=12 even on HiDPI with wide blur.
        let wide = taps(24.0, 3.0);
        assert!(wide.len() >= 6 && wide.len() <= 12, "len={}", wide.len());
        // A thin stroke under a wide blur: faint copies; under none, solid.
        assert!(tap_alpha(6.0, 1.5, 24) < 0.05);
        assert!(tap_alpha(0.1, 2.0, 24) > 0.15);
    }

    #[test]
    fn image_lru_enforces_entry_and_byte_limits_and_returns_evicted_images() {
        let make_img = |w: u32, h: u32| {
            Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
                image::RgbaImage::new(w, h)
            )]))
        };
        // Each 10x10 RGBA frame is 400 bytes; limit to 3 entries and 1000 bytes (fits 2).
        let mut lru: ImageLru<String, u32> = ImageLru::new(3, 1000);
        let a = make_img(10, 10);
        let b = make_img(10, 10);
        let c = make_img(10, 10);
        assert!(lru.insert("w1/a".into(), a.clone(), 1).is_empty());
        assert!(lru.insert("w1/b".into(), b.clone(), 2).is_empty());
        assert_eq!(lru.len(), 2);
        assert_eq!(lru.total_bytes(), 800);

        // Touch `a` so `b` becomes LRU, then insert `c` (exceeds 1000 bytes -> evicts `b`).
        assert!(lru.get(&"w1/a".to_string()).is_some());
        let evicted = lru.insert("w2/c".into(), c.clone(), 3);
        assert_eq!(evicted.len(), 1);
        assert!(Arc::ptr_eq(&evicted[0], &b));
        assert_eq!(lru.len(), 2);
        assert_eq!(lru.total_bytes(), 800);

        // Window cleanup drops only w1 entries and returns them for `drop_image`.
        let dropped = lru.retain_and_collect(|k, _| !k.starts_with("w1/"));
        assert_eq!(dropped.len(), 1);
        assert!(Arc::ptr_eq(&dropped[0], &a));
        assert_eq!(lru.len(), 1);
        assert_eq!(lru.total_bytes(), 400);

        // Idle trim to 0 drops remaining entry.
        let idle = lru.trim_to(0, 0);
        assert_eq!(idle.len(), 1);
        assert!(Arc::ptr_eq(&idle[0], &c));
        assert_eq!(lru.len(), 0);
        assert_eq!(lru.total_bytes(), 0);
    }

    #[test]
    fn offscreen_blurred_icon_rasterizes_single_tinted_padded_image() {
        let mut src = image::RgbaImage::new(8, 8);
        for p in src.pixels_mut() {
            *p = image::Rgba([0, 0, 0, 255]);
        }
        let raster = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
            src
        )]));
        let tint = gpui::Rgba {
            r: 0.2,
            g: 0.4,
            b: 0.8,
            a: 1.0,
        };
        let (blurred, pad) = rasterize_blurred_icon(&raster, tint, 2.0).expect("blurred icon");
        assert!(pad >= 5);
        let sz = blurred.size(0);
        assert_eq!(sz.width.0 as u32, 8 + pad * 2);
        assert_eq!(sz.height.0 as u32, 8 + pad * 2);
        let bytes = blurred.as_bytes(0).unwrap();
        let center_idx = (((pad + 4) * (8 + pad * 2) + (pad + 4)) as usize) * 4;
        assert!(bytes[center_idx + 3] > 180, "center should stay visible");
        assert!(bytes[3] < 40, "outer padded corner should fade out");
    }
}
