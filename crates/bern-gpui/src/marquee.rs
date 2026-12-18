//! `Marquee`: a clipped horizontal scrolling line owned by the renderer's
//! clock and pause state.

use crate::El;
use crate::ctx::Ctx;
use crate::units::px;
use gpui::{
    ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Styled, Window, canvas,
    div,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

/// Scrolling behavior of a `Marquee`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarqueeMode {
    /// Continuous ticker pass across the strip.
    #[default]
    Ticker,
    /// Ping-pong scroll only when content overflows its viewport.
    Overflow,
}

/// Static alignment used by `MarqueeMode::Overflow` when content fits without overflowing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarqueeAlign {
    #[default]
    Leading,
    Center,
    Trailing,
}

/// Properties of a `Marquee`.
#[derive(Clone, Debug)]
pub struct MarqueeProps {
    /// Seconds for one full horizontal pass across the content.
    pub duration: f32,
    /// Starting phase offset in `0.0..1.0`.
    pub phase: f32,
    /// Pause scrolling while true.
    pub paused: bool,
    /// Opacity of the scrolling content (`0.0..=1.0`).
    pub opacity: f32,
    /// Scrolling mode (`Ticker` by default, or `Overflow`).
    pub mode: MarqueeMode,
    /// Static alignment when `mode == MarqueeMode::Overflow` and content fits.
    pub align: MarqueeAlign,
    /// Optional key whose change resets scroll progress to the start.
    pub reset_key: Option<String>,
}

impl MarqueeProps {
    pub const MODE_TICKER: MarqueeMode = MarqueeMode::Ticker;
    pub const MODE_OVERFLOW: MarqueeMode = MarqueeMode::Overflow;
    pub const ALIGN_LEADING: MarqueeAlign = MarqueeAlign::Leading;
    pub const ALIGN_CENTER: MarqueeAlign = MarqueeAlign::Center;
    pub const ALIGN_TRAILING: MarqueeAlign = MarqueeAlign::Trailing;
}

impl Default for MarqueeProps {
    fn default() -> Self {
        Self {
            duration: 12.0,
            phase: 0.0,
            paused: false,
            opacity: 1.0,
            mode: MarqueeMode::Ticker,
            align: MarqueeAlign::Leading,
            reset_key: None,
        }
    }
}

struct Clock {
    viewport: f32,
    content: f32,
    offset: f32,
    elapsed: f32,
    was_overflowing: bool,
    last_reset_key: Option<String>,
    last: Instant,
}

thread_local! {
    static CLOCKS: RefCell<HashMap<String, Clock>> = RefCell::new(HashMap::new());
}

const GAP: f32 = 36.0;

#[derive(IntoElement)]
struct MarqueeEl {
    id: ElementId,
    key: String,
    reduced: bool,
    props: MarqueeProps,
    children: Vec<El>,
}

impl RenderOnce for MarqueeEl {
    fn render(self, window: &mut Window, _cx: &mut gpui::App) -> impl IntoElement {
        let now = Instant::now();
        let reduce = self.reduced;
        let (x, scrolling) = CLOCKS.with(|clocks| {
            let mut clocks = clocks.borrow_mut();
            let entry = clocks.entry(self.key.clone()).or_insert_with(|| Clock {
                viewport: 0.0,
                content: 0.0,
                offset: self.props.phase.rem_euclid(1.0),
                elapsed: 0.0,
                was_overflowing: false,
                last_reset_key: self.props.reset_key.clone(),
                last: now,
            });
            let mut dt = (now.saturating_duration_since(entry.last).as_secs_f32()).min(0.1);
            entry.last = now;
            if entry.last_reset_key != self.props.reset_key {
                entry.last_reset_key = self.props.reset_key.clone();
                entry.elapsed = 0.0;
                entry.offset = self.props.phase.rem_euclid(1.0);
                dt = 0.0;
            }
            match self.props.mode {
                MarqueeMode::Ticker => {
                    let duration = self.props.duration.max(0.5);
                    let overflows = entry.content > entry.viewport + 1.0 && entry.viewport > 1.0;
                    let active = overflows && !self.props.paused && !reduce;
                    if active {
                        entry.offset = (entry.offset + dt / duration).rem_euclid(1.0);
                    }
                    let span = if overflows { entry.content + GAP } else { 0.0 };
                    (-(entry.offset * span), active)
                }
                MarqueeMode::Overflow => {
                    let v = entry.viewport;
                    let c = entry.content;
                    let ov = c - v;
                    let overflows = ov > 1.0 && v > 1.0;
                    if overflows != entry.was_overflowing {
                        entry.was_overflowing = overflows;
                        entry.elapsed = 0.0;
                    }
                    if !overflows {
                        entry.elapsed = 0.0;
                        let slack = (v - c).max(0.0);
                        let pos_x = match self.props.align {
                            MarqueeAlign::Leading => 0.0,
                            MarqueeAlign::Center => slack * 0.5,
                            MarqueeAlign::Trailing => slack,
                        };
                        (pos_x, false)
                    } else if reduce {
                        (0.0, false)
                    } else {
                        let active = !self.props.paused;
                        if active {
                            entry.elapsed += dt;
                        }
                        let d = self.props.duration.max(1.0);
                        let hold = (d * 0.16).clamp(0.45, 1.2);
                        let budget = (d - 2.0 * hold).max(0.6);
                        let travel = (ov / 28.0).min(budget).max(0.5);
                        let cycle = 2.0 * hold + 2.0 * travel;
                        let pos = entry.elapsed.rem_euclid(cycle);
                        let u = if pos < hold {
                            0.0
                        } else if pos < hold + travel {
                            (pos - hold) / travel
                        } else if pos < 2.0 * hold + travel {
                            1.0
                        } else {
                            1.0 - (pos - 2.0 * hold - travel) / travel
                        };
                        let eased = u * u * (3.0 - 2.0 * u);
                        (-ov * eased, active)
                    }
                }
            }
        });
        if scrolling {
            window.request_animation_frame();
        }
        let key_vp = self.key.clone();
        let key_ct = self.key;
        let vp_probe = canvas(
            move |bounds, window, _| {
                let w = f32::from(bounds.size.width);
                let mut changed = false;
                CLOCKS.with(|clocks| {
                    if let Some(entry) = clocks.borrow_mut().get_mut(&key_vp)
                        && (entry.viewport - w).abs() > 0.5
                    {
                        entry.viewport = w;
                        changed = true;
                    }
                });
                if changed {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let ct_probe = canvas(
            move |bounds, window, _| {
                let w = f32::from(bounds.size.width);
                let mut changed = false;
                CLOCKS.with(|clocks| {
                    if let Some(entry) = clocks.borrow_mut().get_mut(&key_ct)
                        && (entry.content - w).abs() > 0.5
                    {
                        entry.content = w;
                        changed = true;
                    }
                });
                if changed {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .overflow_hidden()
            .opacity(self.props.opacity.clamp(0.0, 1.0))
            .child(vp_probe)
            .child(
                div()
                    .relative()
                    .left(px(x))
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_row()
                            .flex_none()
                            .items_center()
                            .child(ct_probe)
                            .children(self.children),
                    ),
            )
    }
}

/// `Marquee`: clipped horizontal scrolling strip.
pub fn marquee(c: &Ctx, id: &'static str, props: MarqueeProps, children: Vec<El>) -> El {
    let reduced = crate::motion::reduced(c) || crate::native::reduce_motion();
    c.grow()
        .apply(div().w_full().min_w(px(0.0)).child(MarqueeEl {
            id: c.element_id(id),
            key: c.key(id),
            reduced,
            props,
            children,
        }))
        .into_any_element()
}
