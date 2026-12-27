//! Full-screen panes that a phone swipes between.
//!
//! The pager keeps one pane on the screen and follows the finger while a
//! swipe is held, so the neighbouring pane slides in beside it. On release
//! it settles on a pane: the next one the way a quick flick went, or
//! otherwise the one nearest. Settling carries on the finger's speed and
//! slows to a stop without overshooting, so a pane never bounces past its
//! place. Past the first and last panes a drag moves a third as far as the
//! finger and springs back.
//!
//! It only does the arithmetic. The caller draws the panes at
//! [`Pager::position`], feeds it drags, releases and frame times, and
//! decides where a swipe may start.

/// How fast a release must be, in points per second, to count as a flick
/// to the next pane however short the drag was.
const FLICK_SPEED: f32 = 250.0;

/// How much of the next pane a slow drag must show for the release to go
/// on to it.
const GO_ON: f32 = 0.3;

/// The settling spring's angular frequency, per second. Critically damped,
/// it covers almost all of a pane in about a quarter of a second.
const SPRING: f32 = 20.0;

/// Past the first or last pane a drag moves this share of the finger.
const EDGE_RESISTANCE: f32 = 1.0 / 3.0;

/// Below this distance (points) and speed (points per second) the pager
/// stops moving and needs no more frames.
const REST_DISTANCE: f32 = 0.5;
const REST_SPEED: f32 = 5.0;

/// The longest step the spring takes at once, so a slow frame cannot make
/// it overshoot.
const MAX_STEP: f32 = 1.0 / 240.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Pager {
    count: usize,
    home: usize,
    pane: usize,
    /// How far the shown pane sits to the right of its place, in points.
    /// A finger moving right (towards the previous pane) makes it positive.
    offset: f32,
    /// The offset's speed while settling, in points per second.
    velocity: f32,
    dragging: bool,
}

impl Pager {
    /// A pager over `count` panes that starts on, and goes Back to, `home`.
    pub fn new(count: usize, home: usize) -> Self {
        let count = count.max(1);
        let home = home.min(count - 1);
        Self {
            count,
            home,
            pane: home,
            offset: 0.0,
            velocity: 0.0,
            dragging: false,
        }
    }

    /// The pane the pager is on, or settling towards.
    pub fn pane(&self) -> usize {
        self.pane
    }

    /// Where the panes are drawn, in panes: a whole number when still, and
    /// for example 1.25 when the pane after the second fills a quarter of
    /// a screen `width` points wide.
    pub fn position(&self, width: f32) -> f32 {
        if width <= 0.0 {
            return self.pane as f32;
        }
        self.pane as f32 - self.offset / width
    }

    /// Whether the pager still needs frames: a finger is down, or it is
    /// settling.
    pub fn moving(&self) -> bool {
        self.dragging || self.offset != 0.0
    }

    /// The finger moved `dx` points (right is positive) on a screen
    /// `width` points wide.
    pub fn drag(&mut self, dx: f32, width: f32) {
        self.dragging = true;
        self.velocity = 0.0;
        // Work in the finger's own distance, which past an end is three
        // times the pane's, so a drag back from beyond it is not slowed.
        let finger = if self.past_end(self.offset) {
            self.offset / EDGE_RESISTANCE
        } else {
            self.offset
        } + dx;
        let offset = if self.past_end(finger) {
            finger * EDGE_RESISTANCE
        } else {
            finger
        };
        // A drag shows at most the next pane, never one further.
        self.offset = offset.clamp(-width.max(0.0), width.max(0.0));
    }

    /// Whether `offset` drags the pager before its first pane or after its
    /// last.
    fn past_end(&self, offset: f32) -> bool {
        (self.pane == 0 && offset > 0.0) || (self.pane + 1 == self.count && offset < 0.0)
    }

    /// The finger lifted, moving at `velocity` points per second (right
    /// is positive), on a screen `width` points wide. A flick settles on
    /// the next pane the way the finger went, from wherever the panes are;
    /// a slower release settles on the nearest. The finger's speed carries
    /// into the settling.
    pub fn release(&mut self, velocity: f32, width: f32) {
        self.dragging = false;
        let at = self.position(width);
        let target = if velocity <= -FLICK_SPEED {
            at.floor() + 1.0
        } else if velocity >= FLICK_SPEED {
            at.ceil() - 1.0
        } else {
            // A drag shows at most the next pane either way.
            let from = self.pane as f32;
            if at >= from + GO_ON {
                from + 1.0
            } else if at <= from - GO_ON {
                from - 1.0
            } else {
                from
            }
        };
        let target = target.clamp(0.0, (self.count - 1) as f32) as usize;
        self.settle_on(target, width);
        // Faster than this towards its place, the spring would carry the
        // pane past it.
        let limit = SPRING * self.offset.abs();
        self.velocity = if velocity * self.offset < 0.0 {
            velocity.clamp(-limit, limit)
        } else if self.offset == 0.0 {
            0.0
        } else {
            velocity
        };
    }

    /// Settle on `pane` from where the panes are now, keeping their place
    /// on the screen so nothing jumps.
    fn settle_on(&mut self, pane: usize, width: f32) {
        let pane = pane.min(self.count - 1);
        // position = pane - offset / width stays the same.
        self.offset += (pane as f32 - self.pane as f32) * width.max(0.0);
        self.pane = pane;
    }

    /// Slide to `pane`, as a tap on the pane indicator does.
    pub fn go_to(&mut self, pane: usize, width: f32) {
        self.dragging = false;
        self.settle_on(pane, width);
    }

    /// Be on `pane` at once, with nothing sliding: for a screen that changed
    /// shape under the panes.
    pub fn jump(&mut self, pane: usize) {
        self.pane = pane.min(self.count - 1);
        self.offset = 0.0;
        self.velocity = 0.0;
        self.dragging = false;
    }

    /// Android's Back: slide home and return true, or return false on the
    /// home pane so the system handles it.
    pub fn back(&mut self, width: f32) -> bool {
        if self.pane == self.home {
            return false;
        }
        self.go_to(self.home, width);
        true
    }

    /// Advance the settling by `dt` seconds. Returns whether more frames
    /// are needed.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.dragging {
            return true;
        }
        let mut left = dt.max(0.0);
        while left > 0.0 && self.offset != 0.0 {
            let h = left.min(MAX_STEP);
            // A critically damped spring: the fastest settle that never
            // overshoots its place.
            let accel = -SPRING * SPRING * self.offset - 2.0 * SPRING * self.velocity;
            self.velocity += accel * h;
            self.offset += self.velocity * h;
            left -= h;
            if self.offset.abs() < REST_DISTANCE && self.velocity.abs() < REST_SPEED {
                self.offset = 0.0;
                self.velocity = 0.0;
            }
        }
        self.moving()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 400.0;

    fn settle(pager: &mut Pager) {
        for _ in 0..600 {
            if !pager.step(1.0 / 60.0) {
                return;
            }
        }
        panic!("the pager never came to rest: {pager:?}");
    }

    #[test]
    fn starts_still_on_its_home_pane() {
        let pager = Pager::new(4, 1);
        assert_eq!(pager.pane(), 1);
        assert_eq!(pager.position(WIDTH), 1.0);
        assert!(!pager.moving());
    }

    #[test]
    fn a_drag_follows_the_finger_exactly_between_the_ends() {
        let mut pager = Pager::new(4, 1);
        pager.drag(-30.0, WIDTH);
        pager.drag(-70.0, WIDTH);
        assert_eq!(pager.position(WIDTH), 1.25);
        pager.drag(100.0, WIDTH);
        assert_eq!(pager.position(WIDTH), 1.0);
    }

    #[test]
    fn a_slow_release_past_three_tenths_moves_on_and_before_springs_back() {
        let mut pager = Pager::new(4, 1);
        pager.drag(-130.0, WIDTH);
        pager.release(-50.0, WIDTH);
        assert_eq!(pager.pane(), 2);
        settle(&mut pager);
        assert_eq!(pager.position(WIDTH), 2.0);

        pager.drag(110.0, WIDTH);
        pager.release(50.0, WIDTH);
        assert_eq!(pager.pane(), 2);
        settle(&mut pager);
        assert_eq!(pager.position(WIDTH), 2.0);
    }

    #[test]
    fn a_short_flick_moves_one_pane_the_way_the_finger_went() {
        let mut pager = Pager::new(4, 1);
        pager.drag(-20.0, WIDTH);
        pager.release(-900.0, WIDTH);
        assert_eq!(pager.pane(), 2);
        settle(&mut pager);
        pager.drag(20.0, WIDTH);
        pager.release(900.0, WIDTH);
        assert_eq!(pager.pane(), 1);
    }

    #[test]
    fn a_flick_back_returns_to_the_pane_it_came_from() {
        let mut pager = Pager::new(4, 1);
        pager.drag(-300.0, WIDTH);
        pager.release(500.0, WIDTH);
        assert_eq!(pager.pane(), 1);
    }

    #[test]
    fn catching_a_settling_pane_with_a_flick_does_not_skip_one() {
        let mut pager = Pager::new(4, 1);
        pager.drag(-20.0, WIDTH);
        pager.release(-900.0, WIDTH);
        pager.step(1.0 / 60.0);
        pager.drag(-10.0, WIDTH);
        pager.release(-900.0, WIDTH);
        assert_eq!(pager.pane(), 2);
    }

    #[test]
    fn release_keeps_the_panes_where_the_finger_left_them() {
        let mut pager = Pager::new(4, 1);
        pager.drag(-260.0, WIDTH);
        let before = pager.position(WIDTH);
        pager.release(-100.0, WIDTH);
        assert!((pager.position(WIDTH) - before).abs() < 1e-4);
    }

    #[test]
    fn settling_never_overshoots_its_pane() {
        // An early flick, and a hard one when the pane is nearly there.
        for drag in [-50.0, -380.0] {
            let mut pager = Pager::new(4, 1);
            pager.drag(drag, WIDTH);
            pager.release(-5000.0, WIDTH);
            let mut furthest: f32 = 0.0;
            while pager.step(1.0 / 60.0) {
                furthest = furthest.max(pager.position(WIDTH));
            }
            assert!(furthest <= 2.0 + 1e-3, "went to {furthest} after {drag}");
            assert_eq!(pager.position(WIDTH), 2.0);
        }
    }

    #[test]
    fn a_long_frame_cannot_throw_the_spring_off() {
        let mut pager = Pager::new(4, 1);
        pager.drag(-50.0, WIDTH);
        pager.release(-900.0, WIDTH);
        pager.step(2.0);
        assert!(!pager.moving());
        assert_eq!(pager.position(WIDTH), 2.0);
    }

    #[test]
    fn the_ends_resist_and_spring_back() {
        let mut pager = Pager::new(4, 0);
        pager.drag(90.0, WIDTH);
        assert!((pager.position(WIDTH) + 30.0 / WIDTH).abs() < 1e-5);
        // Coming back is not slowed once past the end.
        pager.drag(-120.0, WIDTH);
        assert!((pager.position(WIDTH) - 30.0 / WIDTH).abs() < 1e-5);
        pager.drag(120.0, WIDTH);
        pager.release(900.0, WIDTH);
        assert_eq!(pager.pane(), 0);
        settle(&mut pager);
        assert_eq!(pager.position(WIDTH), 0.0);

        let mut pager = Pager::new(4, 3);
        pager.drag(-300.0, WIDTH);
        pager.release(-900.0, WIDTH);
        assert_eq!(pager.pane(), 3);
    }

    #[test]
    fn a_drag_never_shows_more_than_the_next_pane() {
        let mut pager = Pager::new(4, 1);
        pager.drag(-1000.0, WIDTH);
        assert_eq!(pager.position(WIDTH), 2.0);
    }

    #[test]
    fn back_goes_home_then_leaves_back_to_the_system() {
        let mut pager = Pager::new(4, 1);
        pager.go_to(3, WIDTH);
        settle(&mut pager);
        assert!(pager.back(WIDTH));
        assert_eq!(pager.pane(), 1);
        settle(&mut pager);
        assert!(!pager.back(WIDTH));
    }

    #[test]
    fn going_to_a_pane_slides_from_where_the_panes_are() {
        let mut pager = Pager::new(4, 1);
        pager.go_to(3, WIDTH);
        assert_eq!(pager.position(WIDTH), 1.0);
        assert!(pager.moving());
        settle(&mut pager);
        assert_eq!(pager.position(WIDTH), 3.0);
    }

    #[test]
    fn a_zero_width_or_single_pane_does_not_misbehave() {
        let mut pager = Pager::new(1, 5);
        assert_eq!(pager.pane(), 0);
        pager.drag(-50.0, WIDTH);
        pager.release(-900.0, WIDTH);
        assert_eq!(pager.pane(), 0);
        settle(&mut pager);
        assert_eq!(pager.position(0.0), 0.0);
    }
}
