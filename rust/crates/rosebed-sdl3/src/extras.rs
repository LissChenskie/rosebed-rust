//! Frame pacing, mirroring `sdl3.extras.FramerateCapper`.
//!
//! The capper is pure logic over timestamps so it can be tested without a
//! clock; the `delay()` convenience that reads SDL's tick counter and sleeps
//! is compiled with the `runtime` feature.

/// Frame limit mode (Zig: `.unlimited` / `.limited`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Unlimited,
    /// Target frames per second.
    Limited(f32),
}

/// Decides how long to sleep after each frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct FramerateCapper {
    mode: Mode,
    next_deadline_ns: Option<u64>,
}

impl FramerateCapper {
    pub fn new(mode: Mode) -> Self {
        Self { mode, next_deadline_ns: None }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.next_deadline_ns = None;
        }
    }

    /// Nanoseconds one frame should take, or 0 when unlimited.
    pub fn frame_ns(&self) -> u64 {
        match self.mode {
            Mode::Unlimited => 0,
            Mode::Limited(fps) if fps > 0.0 => (1_000_000_000.0 / fps as f64) as u64,
            Mode::Limited(_) => 0,
        }
    }

    /// Feeds the current timestamp and returns how many nanoseconds to sleep.
    ///
    /// The first call after a mode change only establishes a baseline.
    pub fn delay_ns(&mut self, now_ns: u64) -> u64 {
        let frame = self.frame_ns();
        if frame == 0 {
            self.next_deadline_ns = Some(now_ns);
            return 0;
        }
        let Some(deadline) = self.next_deadline_ns else {
            self.next_deadline_ns = Some(now_ns + frame);
            return 0;
        };
        let sleep = deadline.saturating_sub(now_ns);
        // Advance by exactly one frame from the deadline, not from `now`, so
        // late frames do not cause a permanent drift.
        self.next_deadline_ns = Some(deadline + frame);
        sleep
    }

    /// Reads SDL's tick counter, sleeps as needed and returns the sleep time.
    #[cfg(feature = "runtime")]
    pub fn delay(&mut self) -> u64 {
        let sleep = self.delay_ns(crate::timer::get_nanoseconds_since_init());
        if sleep > 0 {
            crate::timer::delay_ns(sleep);
        }
        sleep
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_60: u64 = 1_000_000_000 / 60;

    #[test]
    fn unlimited_never_sleeps() {
        let mut capper = FramerateCapper::default();
        assert_eq!(capper.delay_ns(0), 0);
        assert_eq!(capper.delay_ns(1_000), 0);
        assert_eq!(capper.frame_ns(), 0);
    }

    #[test]
    fn limited_paces_to_the_target() {
        let mut capper = FramerateCapper::new(Mode::Limited(60.0));
        assert_eq!(capper.frame_ns(), FRAME_60);
        assert_eq!(capper.delay_ns(0), 0, "first frame only sets the baseline");
        assert_eq!(capper.delay_ns(5_000_000), FRAME_60 - 5_000_000);
        assert_eq!(capper.delay_ns(FRAME_60 + 5_000_000), FRAME_60 - 5_000_000);
    }

    #[test]
    fn a_late_frame_does_not_sleep_and_does_not_drift() {
        let mut capper = FramerateCapper::new(Mode::Limited(60.0));
        capper.delay_ns(0);
        // Two frames late: no sleep, and the deadline only moves one frame on.
        assert_eq!(capper.delay_ns(FRAME_60 * 2 + 100), 0);
        assert_eq!(capper.delay_ns(FRAME_60 * 2 + 200), 0);
    }

    #[test]
    fn changing_mode_resets_the_baseline() {
        let mut capper = FramerateCapper::new(Mode::Limited(60.0));
        capper.delay_ns(0);
        capper.set_mode(Mode::Unlimited);
        assert_eq!(capper.delay_ns(10), 0);
        capper.set_mode(Mode::Limited(60.0));
        assert_eq!(capper.delay_ns(20), 0, "new mode starts a new baseline");
        assert_eq!(capper.delay_ns(20 + FRAME_60 + 1), 0);
    }

    #[test]
    fn zero_fps_is_treated_as_unlimited() {
        let capper = FramerateCapper::new(Mode::Limited(0.0));
        assert_eq!(capper.frame_ns(), 0);
    }
}
