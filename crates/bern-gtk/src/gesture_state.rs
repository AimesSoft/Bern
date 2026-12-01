//! Input arbitration independent of GTK, exercised by host-side regressions.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tap {
    None,
    Single,
    Pending,
    Double,
}

#[derive(Default)]
pub(crate) struct Taps {
    pub generation: u64,
    down: bool,
    second: bool,
    pending: bool,
    at: u64,
    x: f64,
    y: f64,
}

impl Taps {
    /// Returns whether an earlier, unrelated single click must be delivered.
    pub fn press(&mut self, now: u64, x: f64, y: f64, interval: u64, distance: f64) -> bool {
        let second = self.pending
            && now.saturating_sub(self.at) <= interval
            && (x - self.x).abs() <= distance
            && (y - self.y).abs() <= distance;
        let flush = self.pending && !second;
        self.generation += 1;
        self.pending = false;
        self.down = true;
        self.second = second;
        self.at = now;
        self.x = x;
        self.y = y;
        flush
    }

    pub fn moved(&mut self, x: f64, y: f64, threshold: f64) -> bool {
        if self.down && ((x - self.x).abs() > threshold || (y - self.y).abs() > threshold) {
            self.cancel();
            return true;
        }
        false
    }

    pub fn click(&mut self) -> Tap {
        if !self.down {
            return Tap::None;
        }
        self.down = false;
        if self.second {
            self.second = false;
            Tap::Double
        } else {
            self.pending = true;
            Tap::Pending
        }
    }

    pub fn expire(&mut self, generation: u64) -> Tap {
        if self.generation == generation && self.pending {
            self.pending = false;
            Tap::Single
        } else {
            Tap::None
        }
    }

    pub fn cancel(&mut self) {
        self.generation += 1;
        self.down = false;
        self.pending = false;
        self.second = false;
    }
}

#[derive(Default)]
pub(crate) struct Drag {
    pub moving: bool,
    tracking: bool,
    start_pos: (f64, f64),
    from: f64,
    last: f64,
}

pub(crate) fn swipe_track_value(
    pos: (f64, f64),
    size: (f64, f64),
    vertical: bool,
    rtl: bool,
    min: f64,
    max: f64,
) -> f64 {
    let (x, y) = pos;
    let (width, height) = size;
    let span = if vertical { height } else { width };
    let fraction = if span.is_finite() && span > 0.0 {
        if vertical {
            (1.0 - y / span).clamp(0.0, 1.0)
        } else {
            let raw = (x / span).clamp(0.0, 1.0);
            if rtl { 1.0 - raw } else { raw }
        }
    } else {
        0.0
    };
    (min + fraction * (max - min)).clamp(min, max)
}

impl Drag {
    pub fn begin(&mut self, value: f64) {
        self.tracking = true;
        self.moving = false;
        self.start_pos = (0.0, 0.0);
        self.from = value;
        self.last = value;
    }

    pub fn begin_track(
        &mut self,
        start: (f64, f64),
        size: (f64, f64),
        vertical: bool,
        rtl: bool,
        min: f64,
        max: f64,
    ) -> f64 {
        let value = swipe_track_value(start, size, vertical, rtl, min, max);
        self.tracking = true;
        self.moving = true;
        self.start_pos = start;
        self.from = value;
        self.last = value;
        value
    }

    pub fn update_track(
        &mut self,
        offset: (f64, f64),
        size: (f64, f64),
        vertical: bool,
        rtl: bool,
        min: f64,
        max: f64,
    ) -> Option<f64> {
        if !self.tracking || !self.moving {
            return None;
        }
        let value = swipe_track_value(
            (self.start_pos.0 + offset.0, self.start_pos.1 + offset.1),
            size,
            vertical,
            rtl,
            min,
            max,
        );
        if value == self.last {
            return None;
        }
        self.last = value;
        Some(value)
    }

    pub fn update(
        &mut self,
        offset: (f64, f64),
        vertical: bool,
        threshold: f64,
        reach: f64,
        min: f64,
        max: f64,
    ) -> Option<f64> {
        if !self.tracking {
            return None;
        }
        let (x, y) = offset;
        let (along, across) = if vertical { (-y, x) } else { (x, y) };
        if !self.moving {
            if across.abs() > threshold && across.abs() > along.abs() {
                self.tracking = false;
                return None;
            }
            if along.abs() <= threshold || along.abs() <= across.abs() {
                return None;
            }
            self.moving = true;
        }
        let value = (self.from + along / reach.max(1.0) * (max - min))
            .max(min)
            .min(max);
        if value == self.last {
            return None;
        }
        self.last = value;
        Some(value)
    }

    pub fn end(&mut self) -> bool {
        let moved = self.moving;
        self.tracking = false;
        self.moving = false;
        moved
    }

    pub fn cancel(&mut self) {
        self.end();
    }
}

/// The presses of a double click or tap on content that keeps its single
/// presses: a press close in time and place to the one before completes
/// it, unless the pointer travelled while it was down.
#[derive(Default)]
pub(crate) struct Presses {
    first: Option<(u64, f64, f64)>,
    down: Option<(f64, f64)>,
}

impl Presses {
    /// Whether this press completes a double click or tap.
    pub fn press(&mut self, now: u64, x: f64, y: f64, interval: u64, distance: f64) -> bool {
        // A second finger, or a press whose release never came.
        if self.down.is_some() {
            self.first = None;
        }
        let double = self.first.is_some_and(|(at, from_x, from_y)| {
            now.saturating_sub(at) <= interval
                && (x - from_x).abs() <= distance
                && (y - from_y).abs() <= distance
        });
        self.first = (!double).then_some((now, x, y));
        self.down = Some((x, y));
        double
    }

    pub fn moved(&mut self, x: f64, y: f64, distance: f64) {
        if let Some((from_x, from_y)) = self.down
            && ((x - from_x).abs() > distance || (y - from_y).abs() > distance)
        {
            self.first = None;
        }
    }

    pub fn release(&mut self) {
        self.down = None;
    }

    pub fn cancel(&mut self) {
        self.first = None;
        self.down = None;
    }
}

/// Wheel turns from scroll deltas in notches: a discrete step is one, and
/// smooth deltas add up to one before it turns. A change of direction
/// starts over.
#[derive(Default)]
pub(crate) struct Notches {
    total: f64,
}

impl Notches {
    /// The notches `delta` completes: negative upward, positive downward.
    pub fn scroll(&mut self, delta: f64) -> i32 {
        if !delta.is_finite() || delta == 0.0 {
            return 0;
        }
        if self.total != 0.0 && self.total.signum() != delta.signum() {
            self.total = 0.0;
        }
        self.total += delta;
        // Smooth deltas such as tenths may sum to just under a notch.
        let whole = (self.total + self.total.signum() * 1e-9).trunc();
        self.total -= whole;
        if self.total.abs() < 1e-9 {
            self.total = 0.0;
        }
        whole as i32
    }

    pub fn reset(&mut self) {
        self.total = 0.0;
    }
}

/// Where `x` stands along a slider's trough, from 0 at its minimum to 1 at
/// its maximum: the knob's centre travels between half a knob in from each
/// end of the trough.
pub(crate) fn track_fraction(x: f64, start: f64, length: f64, knob: f64, flipped: bool) -> f64 {
    let travel = length - knob.max(0.0);
    let fraction = if travel > 0.0 {
        (x - start - knob.max(0.0) / 2.0) / travel
    } else if length > 0.0 {
        (x - start) / length
    } else {
        0.0
    };
    let fraction = if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    };
    if flipped { 1.0 - fraction } else { fraction }
}

/// Keep `active` true through both actions: clearing it may synchronously
/// rebuild a Watch that writes the engine's old value into the draft.
/// The guard also releases the gesture if any callback unwinds.
pub(crate) fn finish_swipe(
    continuous: bool,
    prepare: impl FnOnce() -> bool,
    action: impl FnOnce(),
    commit: impl FnOnce(),
    cleanup: impl FnOnce(),
) {
    struct Finally<F: FnOnce()>(Option<F>);
    impl<F: FnOnce()> Drop for Finally<F> {
        fn drop(&mut self) {
            if let Some(cleanup) = self.0.take() {
                cleanup();
            }
        }
    }
    let _finally = Finally(Some(cleanup));
    if prepare() {
        if !continuous {
            action();
        }
        commit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swipe_commit_precedes_active_observer_and_cleanup_survives_failure() {
        use std::cell::Cell;
        for continuous in [false, true] {
            let active = Cell::new(true);
            let draft = Cell::new(0.2);
            let actions = Cell::new(0);
            let committed = Cell::new(0.0);
            finish_swipe(
                continuous,
                || {
                    draft.set(0.8);
                    true
                },
                || {
                    assert!(active.get());
                    assert_eq!(draft.get(), 0.8);
                    actions.set(actions.get() + 1);
                },
                || {
                    assert!(active.get());
                    committed.set(draft.get());
                },
                || {
                    active.set(false);
                    draft.set(0.2);
                }, // synchronous Watch of old engine state
            );
            assert_eq!(committed.get(), 0.8);
            assert_eq!(actions.get(), if continuous { 0 } else { 1 });
            assert!(!active.get());
            assert_eq!(draft.get(), 0.2);
            active.set(true);
            finish_swipe(
                continuous,
                || false,
                || panic!("canceled action"),
                || panic!("canceled commit"),
                || active.set(false),
            );
            assert!(!active.get());
        }
        for failure in 0..3 {
            let cleaned = Cell::new(false);
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                finish_swipe(
                    false,
                    || {
                        assert_ne!(failure, 0, "final update failed");
                        true
                    },
                    || assert_ne!(failure, 1, "action failed"),
                    || assert_ne!(failure, 2, "commit failed"),
                    || cleaned.set(true),
                );
            }));
            assert!(result.is_err());
            assert!(cleaned.get());
        }
    }

    #[test]
    fn single_double_drag_cancel_and_stale_timer() {
        let mut t = Taps::default();
        assert!(!t.press(10, 0.0, 0.0, 400, 5.0));
        assert_eq!(t.click(), Tap::Pending);
        let first = t.generation;
        assert!(!t.press(200, 1.0, 1.0, 400, 5.0));
        assert_eq!(t.expire(first), Tap::None);
        assert_eq!(t.click(), Tap::Double);
        assert_eq!(t.expire(t.generation), Tap::None);
        t.press(700, 0.0, 0.0, 400, 5.0);
        assert_eq!(t.click(), Tap::Pending);
        assert_eq!(t.expire(t.generation), Tap::Single);
        assert_eq!(t.expire(t.generation), Tap::None);
        t.press(900, 0.0, 0.0, 400, 5.0);
        t.click();
        assert!(t.press(950, 20.0, 0.0, 400, 5.0));
        t.moved(40.0, 0.0, 8.0);
        assert_eq!(t.click(), Tap::None);
        assert_eq!(t.expire(t.generation), Tap::None);
        t.press(1100, 0.0, 0.0, 400, 5.0);
        t.click();
        t.cancel(); // unmount/capture loss/keyboard activation
        assert_eq!(t.expire(t.generation), Tap::None);
    }

    #[test]
    fn double_presses_need_time_place_and_no_travel() {
        let mut p = Presses::default();
        assert!(!p.press(10, 0.0, 0.0, 400, 5.0));
        p.release();
        assert!(p.press(200, 2.0, 1.0, 400, 5.0));
        p.release();
        // A third press starts over.
        assert!(!p.press(300, 2.0, 1.0, 400, 5.0));
        p.release();
        // Too late, then too far.
        assert!(!p.press(900, 2.0, 1.0, 400, 5.0));
        p.release();
        assert!(!p.press(1000, 20.0, 1.0, 400, 5.0));
        p.release();
        // A drag on the first press, such as moving a slider, is no tap.
        assert!(!p.press(2000, 0.0, 0.0, 400, 5.0));
        p.moved(30.0, 0.0, 5.0);
        p.release();
        assert!(!p.press(2100, 0.0, 0.0, 400, 5.0));
        p.release();
        // Motion without a press changes nothing.
        p.moved(100.0, 100.0, 5.0);
        assert!(p.press(2200, 0.0, 0.0, 400, 5.0));
        // A second finger while the first is down.
        assert!(!p.press(3000, 0.0, 0.0, 400, 5.0));
        assert!(!p.press(3050, 1.0, 0.0, 400, 5.0));
        p.cancel();
        assert!(!p.press(3100, 1.0, 0.0, 400, 5.0));
    }

    #[test]
    fn wheel_steps_turn_once_and_smooth_deltas_add_up() {
        let mut n = Notches::default();
        assert_eq!(n.scroll(1.0), 1);
        assert_eq!(n.scroll(1.0), 1);
        assert_eq!(n.scroll(-1.0), -1);
        assert_eq!(n.scroll(0.0), 0);
        assert_eq!(n.scroll(f64::NAN), 0);
        let mut turned = 0;
        for _ in 0..10 {
            turned += n.scroll(0.1);
        }
        assert_eq!(turned, 1);
        assert_eq!(n.scroll(0.6), 0);
        // Turning back drops what had gathered the other way.
        assert_eq!(n.scroll(-0.6), 0);
        assert_eq!(n.scroll(-0.5), -1);
        assert_eq!(n.scroll(3.0), 3);
        n.scroll(0.9);
        n.reset();
        assert_eq!(n.scroll(0.2), 0);
    }

    #[test]
    fn hovering_a_track_reads_from_knob_centre_to_knob_centre() {
        // A trough from 10 to 110 with a 20 wide knob: its centre runs
        // from 20 to 100.
        assert_eq!(track_fraction(20.0, 10.0, 100.0, 20.0, false), 0.0);
        assert_eq!(track_fraction(60.0, 10.0, 100.0, 20.0, false), 0.5);
        assert_eq!(track_fraction(100.0, 10.0, 100.0, 20.0, false), 1.0);
        assert_eq!(track_fraction(0.0, 10.0, 100.0, 20.0, false), 0.0);
        assert_eq!(track_fraction(200.0, 10.0, 100.0, 20.0, false), 1.0);
        assert_eq!(track_fraction(40.0, 10.0, 100.0, 20.0, true), 0.75);
        assert_eq!(track_fraction(35.0, 10.0, 50.0, 60.0, false), 0.5);
        assert_eq!(track_fraction(5.0, 0.0, 0.0, 0.0, false), 0.0);
    }

    #[test]
    fn swipe_threshold_axis_clamp_cancel_and_rebase() {
        let mut d = Drag::default();
        d.begin(0.5);
        assert_eq!(d.update((4.0, 2.0), false, 8.0, 300.0, 0.0, 1.0), None);
        assert!(!d.end()); // a click is never a drag
        d.begin(0.5);
        d.update((9.0, 20.0), false, 8.0, 300.0, 0.0, 1.0);
        d.update((50.0, 20.0), false, 8.0, 300.0, 0.0, 1.0);
        assert!(!d.end()); // perpendicular scrolling cannot later be stolen
        d.begin(0.5);
        assert_eq!(
            d.update((30.0, 3.0), false, 8.0, 300.0, 0.0, 1.0),
            Some(0.6)
        );
        assert!(d.moving);
        assert_eq!(
            d.update((600.0, 300.0), false, 8.0, 300.0, 0.0, 1.0),
            Some(1.0)
        );
        assert_eq!(d.update((700.0, 300.0), false, 8.0, 300.0, 0.0, 1.0), None);
        assert!(d.end());
        d.begin(0.2); // the next gesture starts at the externally synchronized value
        assert_eq!(
            d.update((0.0, -30.0), true, 8.0, 300.0, 0.0, 1.0),
            Some(0.2 + 0.1)
        );
        d.cancel();
        assert!(!d.end());
    }

    #[test]
    fn swipe_track_claims_immediately_maps_bounds_rtl_vertical_and_cancels() {
        assert!(
            (swipe_track_value((50.0, 10.0), (200.0, 40.0), false, false, 0.0, 100.0) - 25.0).abs()
                < 1e-9
        );
        assert!(
            (swipe_track_value((50.0, 10.0), (200.0, 40.0), false, true, 0.0, 100.0) - 75.0).abs()
                < 1e-9
        );
        assert!(
            (swipe_track_value((50.0, 10.0), (200.0, 40.0), true, false, 0.0, 100.0) - 75.0).abs()
                < 1e-9
        );
        assert_eq!(
            swipe_track_value((-50.0, 0.0), (200.0, 40.0), false, false, 10.0, 20.0),
            10.0
        );
        assert_eq!(
            swipe_track_value((250.0, 0.0), (200.0, 40.0), false, false, 10.0, 20.0),
            20.0
        );
        assert_eq!(
            swipe_track_value((50.0, 10.0), (0.0, 0.0), false, false, 10.0, 20.0),
            10.0
        );

        let mut d = Drag::default();
        let v0 = d.begin_track((50.0, 10.0), (200.0, 40.0), false, false, 0.0, 100.0);
        assert!((v0 - 25.0).abs() < 1e-9 && d.moving);
        // Pure click without drag still completes.
        assert!(d.end());
        assert!(!d.end());

        let v1 = d.begin_track((50.0, 10.0), (200.0, 40.0), false, false, 0.0, 100.0);
        assert!((v1 - 25.0).abs() < 1e-9);
        assert_eq!(
            d.update_track((50.0, 0.0), (200.0, 40.0), false, false, 0.0, 100.0),
            Some(50.0)
        );
        assert_eq!(
            d.update_track((50.0, 0.0), (200.0, 40.0), false, false, 0.0, 100.0),
            None
        );
        assert_eq!(
            d.update_track((400.0, 0.0), (200.0, 40.0), false, false, 0.0, 100.0),
            Some(100.0)
        );
        d.cancel();
        assert!(!d.end());
    }
}
