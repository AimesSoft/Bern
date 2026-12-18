//! `Canvas`: shapes, data series and patterns drawn in semantic colors, in
//! the canvas's own coordinates (points from its top-left corner), with
//! GPUI's paths.

use crate::ctx::Ctx;
use crate::layout::{Len, color};
use crate::{Color, El};
use gpui::{
    Background, Bounds, Hsla, IntoElement, Path, PathBuilder, Pixels, Point, Rgba, Styled, canvas,
    linear_color_stop, linear_gradient, point, px,
};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

const MAX_PATH_CACHE_ENTRIES: usize = 256;
const IDLE_PATH_CACHE_ENTRIES: usize = 64;

/// Compact 128-bit geometry fingerprint for cached [`gpui::Path`] entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GeomFingerprint(u64, u64);

struct DualFnv {
    h1: u64,
    h2: u64,
}

impl DualFnv {
    fn new(tag: u64) -> Self {
        let mut s = Self {
            h1: 0xcbf29ce484222325,
            h2: 0x84222325cbf29ce4,
        };
        s.write_u64(tag);
        s
    }

    fn write_u8(&mut self, v: u8) {
        self.h1 ^= u64::from(v);
        self.h1 = self.h1.wrapping_mul(0x100000001b3);
        self.h2 = self.h2.rotate_left(7) ^ u64::from(v).wrapping_mul(0x9e3779b97f4a7c15);
    }

    fn write_u32(&mut self, v: u32) {
        for b in v.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_u64(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_f32(&mut self, v: f32) {
        // Canonicalize -0.0 to +0.0 for stable keys.
        let canonical = if v == 0.0 { 0.0f32 } else { v };
        self.write_u32(canonical.to_bits());
    }

    fn write_f64(&mut self, v: f64) {
        let canonical = if v == 0.0 { 0.0f64 } else { v };
        self.write_u64(canonical.to_bits());
    }

    fn write_bounds(&mut self, bounds: Bounds<Pixels>) {
        self.write_f32(f32::from(bounds.origin.x));
        self.write_f32(f32::from(bounds.origin.y));
        self.write_f32(f32::from(bounds.size.width));
        self.write_f32(f32::from(bounds.size.height));
    }

    fn finish(self) -> GeomFingerprint {
        GeomFingerprint(self.h1, self.h2)
    }
}

struct PathLruEntry<V> {
    value: V,
    last_used: u64,
}

/// Bounded LRU cache for pre-tessellated [`gpui::Path`] geometry.
pub(crate) struct BoundedPathCache<K, V> {
    entries: HashMap<K, PathLruEntry<V>>,
    order: VecDeque<(K, u64)>,
    clock: u64,
    max_entries: usize,
}

impl<K: Eq + Hash + Clone, V: Clone> BoundedPathCache<K, V> {
    pub(crate) fn new(max_entries: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            clock: 0,
            max_entries: max_entries.max(1),
        }
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<V> {
        let entry = self.entries.get_mut(key)?;
        self.clock = self.clock.wrapping_add(1);
        entry.last_used = self.clock;
        let value = entry.value.clone();
        self.order.push_back((key.clone(), self.clock));
        self.compact();
        Some(value)
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        self.clock = self.clock.wrapping_add(1);
        self.entries.insert(
            key.clone(),
            PathLruEntry {
                value,
                last_used: self.clock,
            },
        );
        self.order.push_back((key, self.clock));
        self.evict_to(self.max_entries);
        self.compact();
    }

    pub(crate) fn trim_to(&mut self, max_entries: usize) {
        self.evict_to(max_entries);
        self.compact();
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    fn evict_to(&mut self, limit: usize) {
        while self.entries.len() > limit {
            let Some((key, stamp)) = self.order.pop_front() else {
                break;
            };
            if self
                .entries
                .get(&key)
                .is_some_and(|entry| entry.last_used == stamp)
            {
                self.entries.remove(&key);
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

#[derive(Clone)]
enum CachedGeom {
    Shape {
        fill: Option<Path>,
        stroke: Option<Path>,
    },
    Series {
        area: Option<Path>,
        stroke: Option<Path>,
    },
    Pattern {
        bands: Rc<Vec<(Path, usize)>>,
        twill: Rc<Vec<Path>>,
    },
}

thread_local! {
    static PATH_CACHE: RefCell<BoundedPathCache<GeomFingerprint, CachedGeom>> =
        RefCell::new(BoundedPathCache::new(MAX_PATH_CACHE_ENTRIES));
}

/// Trim cached canvas paths when the application becomes idle.
pub(crate) fn trim_idle() {
    PATH_CACHE.with(|cache| cache.borrow_mut().trim_to(IDLE_PATH_CACHE_ENTRIES));
}

#[allow(dead_code)]
fn _assert_hasher_used<T: Hash>(value: &T) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// The outline of a `Shape`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Rect,
    Rounded,
    Capsule,
    Ellipse,
}

/// The edge a shape's fill fades out toward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fade {
    Up,
    Down,
    Left,
    Right,
}

/// A `Shape`: where it is (filling the canvas without a size), its fill
/// and stroke.
#[derive(Clone, Debug)]
pub struct ShapeOp {
    pub kind: ShapeKind,
    pub x: f32,
    pub y: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub corner: f32,
    pub fill: Option<Color>,
    /// Filled with the average color of the picture at this address
    /// (`fill_from`).
    pub picture: Option<String>,
    pub fade: Option<Fade>,
    /// Color and width.
    pub stroke: Option<(Color, f32)>,
    /// Dash and gap lengths of the stroke.
    pub dash: Option<(f32, f32)>,
    pub opacity: f32,
}

/// A `Series`: numbers across the canvas width, as an area or a line.
#[derive(Clone, Debug)]
pub struct SeriesOp {
    pub values: Vec<f64>,
    pub area: bool,
    pub max: Option<f64>,
    pub fill: Option<Color>,
    pub stroke: Option<(Color, f32)>,
    pub opacity: f32,
}

/// A band of a woven pattern: its width, and its color at an opacity, or
/// a gap.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub width: f32,
    pub color: Option<Color>,
    pub opacity: f32,
}

/// A `Pattern` of `style!`: its bands across and down, and fine diagonal
/// lines with `twill`.
#[derive(Clone, Debug)]
pub struct PatternOp {
    pub bands: &'static [Band],
    pub twill: bool,
    pub opacity: f32,
}

/// One drawing element of a canvas.
#[derive(Clone, Debug)]
pub enum Op {
    Shape(ShapeOp),
    Series(SeriesOp),
    Pattern(PatternOp),
}

fn faded(color: Rgba, opacity: f32) -> Hsla {
    let mut color: Hsla = color.into();
    color.a *= opacity;
    color
}

/// A resolved drawing element: its colors in the canvas's appearance.
enum Paint {
    Shape(ShapeOp, Option<Hsla>, Option<(Hsla, f32)>),
    Series(SeriesOp, Option<Hsla>, Option<(Hsla, f32)>),
    Pattern(Vec<(f32, Option<Hsla>)>, bool, Hsla),
}

pub(crate) fn outline(
    kind: ShapeKind,
    bounds: Bounds<Pixels>,
    corner: f32,
    builder: &mut PathBuilder,
) {
    let (x, y) = (bounds.origin.x, bounds.origin.y);
    let (w, h) = (bounds.size.width, bounds.size.height);
    let radius = match kind {
        ShapeKind::Rect => px(0.0),
        ShapeKind::Rounded => px(corner).min(w / 2.0).min(h / 2.0),
        ShapeKind::Capsule => (w / 2.0).min(h / 2.0),
        ShapeKind::Ellipse => {
            let (rx, ry) = (w / 2.0, h / 2.0);
            builder.move_to(point(x, y + ry));
            builder.arc_to(point(rx, ry), px(0.0), false, true, point(x + w, y + ry));
            builder.arc_to(point(rx, ry), px(0.0), false, true, point(x, y + ry));
            builder.close();
            return;
        }
    };
    let r = radius;
    builder.move_to(point(x + r, y));
    builder.line_to(point(x + w - r, y));
    if r > px(0.0) {
        builder.arc_to(point(r, r), px(0.0), false, true, point(x + w, y + r));
    }
    builder.line_to(point(x + w, y + h - r));
    if r > px(0.0) {
        builder.arc_to(point(r, r), px(0.0), false, true, point(x + w - r, y + h));
    }
    builder.line_to(point(x + r, y + h));
    if r > px(0.0) {
        builder.arc_to(point(r, r), px(0.0), false, true, point(x, y + h - r));
    }
    builder.line_to(point(x, y + r));
    if r > px(0.0) {
        builder.arc_to(point(r, r), px(0.0), false, true, point(x + r, y));
    }
    builder.close();
}

/// A point of a polygon, in window pixels.
type Pt = (f32, f32);

/// `bounds` with the corners `round` as a convex polygon, each rounded
/// corner a quarter circle in eight steps, clockwise on the screen.
fn rounded_outline(bounds: Bounds<Pixels>, round: crate::ctx::Corners) -> Vec<Pt> {
    let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let limit = w.min(h).max(0.0) / 2.0;
    let r = round.map(|radius| radius.clamp(0.0, limit));
    let mut points = Vec::new();
    for (radius, (cx, cy), start) in [
        (r[0], (x + r[0], y + r[0]), 180.0_f32),
        (r[1], (x + w - r[1], y + r[1]), 270.0),
        (r[2], (x + w - r[2], y + h - r[2]), 0.0),
        (r[3], (x + r[3], y + h - r[3]), 90.0),
    ] {
        if radius <= 0.0 {
            points.push((cx, cy));
            continue;
        }
        for step in 0..=8 {
            let angle = (start + 90.0 * step as f32 / 8.0).to_radians();
            points.push((cx + radius * angle.cos(), cy + radius * angle.sin()));
        }
    }
    points
}

/// The part of the convex polygon `subject` inside the convex polygon
/// `clip` (Sutherland–Hodgman).
fn clip_polygon(subject: &[Pt], clip: &[Pt]) -> Vec<Pt> {
    let area: f32 = (0..clip.len())
        .map(|i| {
            let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    let side = area.signum();
    let cross = |a: Pt, b: Pt, p: Pt| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let mut output = subject.to_vec();
    for i in 0..clip.len() {
        if output.is_empty() {
            break;
        }
        let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
        let input = std::mem::take(&mut output);
        let crossing = |s: Pt, e: Pt| {
            let (ds, de) = (cross(a, b, s), cross(a, b, e));
            let t = ds / (ds - de);
            (s.0 + (e.0 - s.0) * t, s.1 + (e.1 - s.1) * t)
        };
        for j in 0..input.len() {
            let (s, e) = (input[(j + input.len() - 1) % input.len()], input[j]);
            let (s_in, e_in) = (cross(a, b, s) * side >= 0.0, cross(a, b, e) * side >= 0.0);
            if e_in {
                if !s_in {
                    output.push(crossing(s, e));
                }
                output.push(e);
            } else if s_in {
                output.push(crossing(s, e));
            }
        }
    }
    output
}

/// Build a clipped polygon [`Path`], if any area remains.
fn build_clipped_path(polygon: &[Pt], clip: &[Pt]) -> Option<Path> {
    let points = clip_polygon(polygon, clip);
    if points.len() < 3 {
        return None;
    }
    let mut builder = PathBuilder::fill();
    builder.move_to(point(px(points[0].0), px(points[0].1)));
    for at in &points[1..] {
        builder.line_to(point(px(at.0), px(at.1)));
    }
    builder.close();
    builder.build().ok()
}

/// A shape's fill: its color, fading toward one edge with `fade`.
fn background(shape: &ShapeOp, fill: Hsla) -> Background {
    match shape.fade {
        Some(edge) => {
            let angle = match edge {
                Fade::Up => 0.0,
                Fade::Right => 90.0,
                Fade::Down => 180.0,
                Fade::Left => 270.0,
            };
            let mut clear = fill;
            clear.a = 0.0;
            linear_gradient(
                angle,
                linear_color_stop(fill, 0.0),
                linear_color_stop(clear, 1.0),
            )
        }
        None => fill.into(),
    }
}

fn rect_polygon(bounds: Bounds<Pixels>) -> Vec<Pt> {
    rounded_outline(bounds, [0.0; 4])
}

fn shape_fingerprint(
    shape: &ShapeOp,
    has_fill: bool,
    stroke_width: Option<f32>,
    canvas: Bounds<Pixels>,
    round: crate::ctx::Corners,
) -> GeomFingerprint {
    let mut h = DualFnv::new(1);
    h.write_bounds(canvas);
    for r in round {
        h.write_f32(r);
    }
    h.write_u8(match shape.kind {
        ShapeKind::Rect => 0,
        ShapeKind::Rounded => 1,
        ShapeKind::Capsule => 2,
        ShapeKind::Ellipse => 3,
    });
    h.write_f32(shape.x);
    h.write_f32(shape.y);
    h.write_u8(u8::from(shape.width.is_some()));
    if let Some(w) = shape.width {
        h.write_f32(w);
    }
    h.write_u8(u8::from(shape.height.is_some()));
    if let Some(ht) = shape.height {
        h.write_f32(ht);
    }
    h.write_f32(shape.corner);
    h.write_u8(u8::from(has_fill));
    h.write_u8(u8::from(stroke_width.is_some()));
    if let Some(w) = stroke_width {
        h.write_f32(w);
    }
    h.write_u8(u8::from(shape.dash.is_some()));
    if let Some((d, g)) = shape.dash {
        h.write_f32(d);
        h.write_f32(g);
    }
    h.finish()
}

fn build_shape_paths(
    shape: &ShapeOp,
    has_fill: bool,
    stroke_width: Option<f32>,
    canvas: Bounds<Pixels>,
    clip: Option<&[Pt]>,
) -> (Option<Path>, Option<Path>) {
    let origin: Point<Pixels> = canvas.origin + point(px(shape.x), px(shape.y));
    let size = gpui::size(
        shape.width.map(px).unwrap_or(canvas.size.width),
        shape.height.map(px).unwrap_or(canvas.size.height),
    );
    let bounds = Bounds { origin, size };
    let fill_path = if has_fill {
        let polygon = match (clip, shape.kind) {
            (Some(clip), ShapeKind::Rect | ShapeKind::Rounded) => {
                Some((rounded_outline(bounds, [shape.corner; 4]), clip))
            }
            _ => None,
        };
        if let Some((polygon, clip)) = polygon {
            build_clipped_path(&polygon, clip)
        } else {
            let mut builder = PathBuilder::fill();
            outline(shape.kind, bounds, shape.corner, &mut builder);
            builder.build().ok()
        }
    } else {
        None
    };
    let stroke_path = stroke_width.and_then(|width| {
        let builder = PathBuilder::stroke(px(width));
        let mut builder = match shape.dash {
            Some((dash, gap)) => builder.dash_array(&[px(dash), px(gap)]),
            None => builder,
        };
        // The stroke runs inside the shape's edge.
        let inset = px(width / 2.0);
        let inner = Bounds {
            origin: bounds.origin + point(inset, inset),
            size: gpui::size(
                (bounds.size.width - inset * 2.0).max(px(0.0)),
                (bounds.size.height - inset * 2.0).max(px(0.0)),
            ),
        };
        outline(
            shape.kind,
            inner,
            (shape.corner - width / 2.0).max(0.0),
            &mut builder,
        );
        builder.build().ok()
    });
    (fill_path, stroke_path)
}

fn paint_shape(
    shape: &ShapeOp,
    fill: Option<Hsla>,
    stroke: Option<(Hsla, f32)>,
    canvas: Bounds<Pixels>,
    round: crate::ctx::Corners,
    clip: Option<&[Pt]>,
    window: &mut gpui::Window,
) {
    let key = shape_fingerprint(shape, fill.is_some(), stroke.map(|(_, w)| w), canvas, round);
    let (fill_path, stroke_path) = match PATH_CACHE.with(|cache| cache.borrow_mut().get(&key)) {
        Some(CachedGeom::Shape { fill, stroke }) => (fill, stroke),
        _ => {
            let (fill_path, stroke_path) =
                build_shape_paths(shape, fill.is_some(), stroke.map(|(_, w)| w), canvas, clip);
            PATH_CACHE.with(|cache| {
                cache.borrow_mut().insert(
                    key,
                    CachedGeom::Shape {
                        fill: fill_path.clone(),
                        stroke: stroke_path.clone(),
                    },
                )
            });
            (fill_path, stroke_path)
        }
    };
    if let (Some(fill), Some(path)) = (fill, fill_path) {
        window.paint_path(path, background(shape, fill));
    }
    if let (Some((color, _)), Some(path)) = (stroke, stroke_path) {
        window.paint_path(path, color);
    }
}

fn series_fingerprint(
    series: &SeriesOp,
    has_area: bool,
    stroke_width: Option<f32>,
    canvas: Bounds<Pixels>,
) -> GeomFingerprint {
    let mut h = DualFnv::new(2);
    h.write_bounds(canvas);
    h.write_u8(u8::from(has_area));
    h.write_u8(u8::from(stroke_width.is_some()));
    if let Some(w) = stroke_width {
        h.write_f32(w);
    }
    h.write_u8(u8::from(series.max.is_some()));
    if let Some(m) = series.max {
        h.write_f64(m);
    }
    h.write_u64(series.values.len() as u64);
    for &v in &series.values {
        h.write_f64(v);
    }
    h.finish()
}

fn paint_series(
    series: &SeriesOp,
    fill: Option<Hsla>,
    stroke: Option<(Hsla, f32)>,
    canvas: Bounds<Pixels>,
    window: &mut gpui::Window,
) {
    let count = series.values.len();
    if count < 2 {
        return;
    }
    let effective_stroke = stroke.or(if series.area {
        None
    } else {
        fill.map(|fill| (fill, 2.0))
    });
    let has_area = series.area && fill.is_some();
    let key = series_fingerprint(series, has_area, effective_stroke.map(|(_, w)| w), canvas);
    let (area_path, stroke_path) = match PATH_CACHE.with(|cache| cache.borrow_mut().get(&key)) {
        Some(CachedGeom::Series { area, stroke }) => (area, stroke),
        _ => {
            let peak = series
                .max
                .unwrap_or_else(|| series.values.iter().copied().fold(0.0, f64::max));
            let peak = if peak > 0.0 { peak } else { 1.0 };
            let (x, y) = (canvas.origin.x, canvas.origin.y);
            let (w, h) = (canvas.size.width, canvas.size.height);
            let points: Vec<Point<Pixels>> = series
                .values
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    let along = index as f32 / (count - 1) as f32;
                    let up = (value / peak).clamp(0.0, 1.0) as f32;
                    point(x + w * along, y + h - h * up)
                })
                .collect();
            let area_path = if has_area {
                let mut builder = PathBuilder::fill();
                builder.move_to(point(x, y + h));
                for at in &points {
                    builder.line_to(*at);
                }
                builder.line_to(point(x + w, y + h));
                builder.close();
                builder.build().ok()
            } else {
                None
            };
            let stroke_path = effective_stroke.and_then(|(_, width)| {
                let mut builder = PathBuilder::stroke(px(width));
                builder.move_to(points[0]);
                for at in &points[1..] {
                    builder.line_to(*at);
                }
                builder.build().ok()
            });
            PATH_CACHE.with(|cache| {
                cache.borrow_mut().insert(
                    key,
                    CachedGeom::Series {
                        area: area_path.clone(),
                        stroke: stroke_path.clone(),
                    },
                )
            });
            (area_path, stroke_path)
        }
    };
    if let (Some(fill), Some(path)) = (fill, area_path) {
        window.paint_path(path, fill);
    }
    if let (Some((color, _)), Some(path)) = (effective_stroke, stroke_path) {
        window.paint_path(path, color);
    }
}

fn pattern_fingerprint(
    bands: &[(f32, Option<Hsla>)],
    twill: bool,
    canvas: Bounds<Pixels>,
    round: crate::ctx::Corners,
) -> GeomFingerprint {
    let mut h = DualFnv::new(3);
    h.write_bounds(canvas);
    for r in round {
        h.write_f32(r);
    }
    h.write_u8(u8::from(twill));
    h.write_u64(bands.len() as u64);
    for (width, color) in bands {
        h.write_f32(*width);
        h.write_u8(u8::from(color.is_some()));
    }
    h.finish()
}

fn paint_pattern(
    bands: &[(f32, Option<Hsla>)],
    twill: bool,
    line: Hsla,
    canvas: Bounds<Pixels>,
    round: crate::ctx::Corners,
    clip: Option<&[Pt]>,
    window: &mut gpui::Window,
) {
    let repeat: f32 = bands.iter().map(|(width, _)| width).sum();
    if repeat <= 0.0 {
        return;
    }
    let key = pattern_fingerprint(bands, twill, canvas, round);
    let (band_paths, twill_paths) = match PATH_CACHE.with(|cache| cache.borrow_mut().get(&key)) {
        Some(CachedGeom::Pattern { bands, twill }) => (bands, twill),
        _ => {
            let (x0, y0) = (canvas.origin.x, canvas.origin.y);
            let (w, h) = (f32::from(canvas.size.width), f32::from(canvas.size.height));
            let mut built_bands: Vec<(Path, usize)> = Vec::new();
            // Bands down the canvas, then across it, so where two cross both show.
            for across in [false, true] {
                let length = if across { w } else { h };
                let mut at = 0.0;
                while at < length {
                    for (band_idx, (width, color)) in bands.iter().enumerate() {
                        if color.is_some() {
                            let start = at.min(length);
                            let end = (at + width).min(length);
                            if end > start {
                                let bounds = if across {
                                    Bounds::new(
                                        point(x0 + px(start), y0),
                                        gpui::size(px(end - start), px(h)),
                                    )
                                } else {
                                    Bounds::new(
                                        point(x0, y0 + px(start)),
                                        gpui::size(px(w), px(end - start)),
                                    )
                                };
                                let built = match clip {
                                    Some(clip) => build_clipped_path(&rect_polygon(bounds), clip),
                                    None => {
                                        let mut builder = PathBuilder::fill();
                                        outline(ShapeKind::Rect, bounds, 0.0, &mut builder);
                                        builder.build().ok()
                                    }
                                };
                                if let Some(path) = built {
                                    built_bands.push((path, band_idx));
                                }
                            }
                        }
                        at += width;
                    }
                }
            }
            let mut built_twill: Vec<Path> = Vec::new();
            if twill {
                if let Some(clip) = clip {
                    let (x0, y0) = (f32::from(x0), f32::from(y0));
                    let half = 0.25 * std::f32::consts::SQRT_2;
                    let mut offset = -h;
                    while offset < w {
                        let line_polygon = [
                            (x0 + offset - half, y0 + h),
                            (x0 + offset + h - half, y0),
                            (x0 + offset + h + half, y0),
                            (x0 + offset + half, y0 + h),
                        ];
                        if let Some(path) = build_clipped_path(&line_polygon, clip) {
                            built_twill.push(path);
                        }
                        offset += 4.0;
                    }
                } else {
                    let mut builder = PathBuilder::stroke(px(0.5));
                    let mut offset = -h;
                    while offset < w {
                        builder.move_to(point(x0 + px(offset), y0 + px(h)));
                        builder.line_to(point(x0 + px(offset + h), y0));
                        offset += 4.0;
                    }
                    if let Ok(path) = builder.build() {
                        built_twill.push(path);
                    }
                }
            }
            let bands_rc = Rc::new(built_bands);
            let twill_rc = Rc::new(built_twill);
            PATH_CACHE.with(|cache| {
                cache.borrow_mut().insert(
                    key,
                    CachedGeom::Pattern {
                        bands: Rc::clone(&bands_rc),
                        twill: Rc::clone(&twill_rc),
                    },
                )
            });
            (bands_rc, twill_rc)
        }
    };
    for (path, band_idx) in band_paths.iter() {
        if let Some((_, Some(color))) = bands.get(*band_idx) {
            window.paint_path(path.clone(), *color);
        }
    }
    for path in twill_paths.iter() {
        window.paint_path(path.clone(), line);
    }
}

/// `Canvas`: its drawing elements in order, at its size, or filling the
/// space its container gives without asking for any.
pub fn canvas_element(c: &Ctx, width: Len, height: Len, ops: Vec<Op>) -> El {
    // Inside a scene, the drawing is in the scene's scale too.
    let factor = crate::units::scale();
    let paints: Vec<Paint> = ops
        .into_iter()
        .map(|op| match op {
            Op::Shape(shape) => {
                let shape = ShapeOp {
                    x: shape.x * factor,
                    y: shape.y * factor,
                    width: shape.width.map(|width| width * factor),
                    height: shape.height.map(|height| height * factor),
                    corner: shape.corner * factor,
                    stroke: shape.stroke.map(|(color, width)| (color, width * factor)),
                    dash: shape.dash.map(|(dash, gap)| (dash * factor, gap * factor)),
                    ..shape
                };
                let fill = match &shape.picture {
                    Some(url) => crate::pictures::average_for_window(url, &c.win().id)
                        .map(|average| faded(average, shape.opacity)),
                    None => shape.fill.map(|fill| faded(color(c, fill), shape.opacity)),
                };
                let stroke = shape
                    .stroke
                    .map(|(stroke, width)| (faded(color(c, stroke), shape.opacity), width));
                Paint::Shape(shape, fill, stroke)
            }
            Op::Series(series) => {
                let fill = series
                    .fill
                    .map(|fill| faded(color(c, fill), series.opacity));
                let stroke = series
                    .stroke
                    .map(|(stroke, width)| (faded(color(c, stroke), series.opacity), width));
                Paint::Series(series, fill, stroke)
            }
            Op::Pattern(pattern) => {
                let bands = pattern
                    .bands
                    .iter()
                    .map(|band| {
                        (
                            band.width,
                            band.color.map(|band_color| {
                                faded(color(c, band_color), band.opacity * pattern.opacity)
                            }),
                        )
                    })
                    .collect();
                Paint::Pattern(
                    bands,
                    pattern.twill,
                    faded(c.color("text.primary"), 0.08 * pattern.opacity),
                )
            }
        })
        .collect();
    let round = c.round().map(|radius| radius * factor);
    let element = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // What it draws stays on the canvas, cut to the rounded corners
            // it lies on.
            let clip = round
                .iter()
                .any(|radius| *radius > 0.0)
                .then(|| rounded_outline(bounds, round));
            let clip = clip.as_deref();
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                for paint in &paints {
                    match paint {
                        Paint::Shape(shape, fill, stroke) => {
                            paint_shape(shape, *fill, *stroke, bounds, round, clip, window)
                        }
                        Paint::Series(series, fill, stroke) => {
                            paint_series(series, *fill, *stroke, bounds, window)
                        }
                        Paint::Pattern(bands, twill, line) => {
                            paint_pattern(bands, *twill, *line, bounds, round, clip, window)
                        }
                    }
                }
            });
        },
    );
    let element = match width {
        Len::Fixed(width) => element.w(crate::units::px(width)).flex_none(),
        Len::Auto => element.w_full(),
    };
    let element = match height {
        Len::Fixed(height) => element.h(crate::units::px(height)),
        Len::Auto => element.h_full(),
    };
    element.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_path_cache_hits_evicts_lru_and_trims() {
        let mut cache: BoundedPathCache<u32, u32> = BoundedPathCache::new(2);
        cache.insert(1, 10);
        cache.insert(2, 20);
        assert_eq!(cache.get(&1), Some(10));
        cache.insert(3, 30);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&1), Some(10));
        assert_eq!(cache.get(&2), None);
        assert_eq!(cache.get(&3), Some(30));

        cache.trim_to(1);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&3), Some(30));
    }

    #[test]
    fn shape_paths_cache_reuses_tessellated_geometry_for_identical_bounds() {
        let bounds = Bounds::new(point(px(10.0), px(20.0)), gpui::size(px(120.0), px(48.0)));
        let shape = ShapeOp {
            kind: ShapeKind::Rounded,
            x: 0.0,
            y: 0.0,
            width: None,
            height: None,
            corner: 8.0,
            fill: Some(Color::Role("accent.fill")),
            picture: None,
            fade: None,
            stroke: Some((Color::Role("border.default"), 1.5)),
            dash: None,
            opacity: 1.0,
        };
        let key1 = shape_fingerprint(&shape, true, Some(1.5), bounds, [0.0; 4]);
        let key2 = shape_fingerprint(&shape, true, Some(1.5), bounds, [0.0; 4]);
        assert_eq!(key1, key2);
        let (fill, stroke) = build_shape_paths(&shape, true, Some(1.5), bounds, None);
        assert!(fill.is_some());
        assert!(stroke.is_some());

        let moved = Bounds::new(point(px(12.0), px(20.0)), gpui::size(px(120.0), px(48.0)));
        assert_ne!(
            key1,
            shape_fingerprint(&shape, true, Some(1.5), moved, [0.0; 4])
        );
    }
}
