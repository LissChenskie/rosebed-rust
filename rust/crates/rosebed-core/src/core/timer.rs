//! Port of `src/core/Timer.zig`.

const MAX_TICKS_PER_FRAME: i32 = 10;
const NS_PER_S: f64 = 1_000_000_000.0;

#[derive(Clone, Debug)]
pub struct Timer {
    pub ticks_per_second: f32,
    pub timer_speed: f32,
    pub last_time_ns: u64,
    pub elapsed_ticks: i32,
    pub elapsed_partial_ticks: f32,
    pub render_partial_ticks: f32,
}

impl Timer {
    pub fn new(ticks_per_second: f32, now_ns: u64) -> Timer {
        Timer {
            ticks_per_second,
            timer_speed: 1.0,
            last_time_ns: now_ns,
            elapsed_ticks: 0,
            elapsed_partial_ticks: 0.0,
            render_partial_ticks: 0.0,
        }
    }

    pub fn advance(&mut self, now_ns: u64) {
        let mut dt: f64 = (now_ns.wrapping_sub(self.last_time_ns)) as f64 / NS_PER_S;
        self.last_time_ns = now_ns;
        dt = dt.clamp(0.0, 1.0);

        let partial: f64 = self.elapsed_partial_ticks as f64
            + dt * self.timer_speed as f64 * self.ticks_per_second as f64;
        self.elapsed_partial_ticks = partial as f32;
        self.elapsed_ticks = self.elapsed_partial_ticks as i32;
        self.elapsed_partial_ticks -= self.elapsed_ticks as f32;
        if self.elapsed_ticks > MAX_TICKS_PER_FRAME {
            self.elapsed_ticks = MAX_TICKS_PER_FRAME;
        }
        self.render_partial_ticks = self.elapsed_partial_ticks;
    }

    pub fn advance_holding_partial(&mut self, now_ns: u64) {
        let held = self.render_partial_ticks;
        self.advance(now_ns);
        self.render_partial_ticks = held;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NS_PER_S_U64: u64 = 1_000_000_000;

    fn approx(expected: f32, actual: f32) {
        assert!(
            (expected - actual).abs() < 1.0e-4,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn advance_produces_one_tick_per_twentieth_of_a_second_at_20_ticks_per_second() {
        let mut t = Timer::new(20.0, 0);
        t.advance(NS_PER_S_U64 / 20);
        assert_eq!(t.elapsed_ticks, 1);
        approx(0.0, t.render_partial_ticks);
    }

    #[test]
    fn advance_accumulates_a_fractional_remainder() {
        let mut t = Timer::new(20.0, 0);
        t.advance(NS_PER_S_U64 / 40);
        assert_eq!(t.elapsed_ticks, 0);
        approx(0.5, t.render_partial_ticks);
    }

    #[test]
    fn advance_caps_ticks_per_frame_to_avoid_a_spiral_of_death() {
        let mut t = Timer::new(20.0, 0);
        t.advance(NS_PER_S_U64 * 5);
        assert_eq!(t.elapsed_ticks, 10);
    }

    #[test]
    fn a_held_partial_keeps_the_frame_interpolation_still_while_ticks_pile_up() {
        let mut t = Timer::new(20.0, 0);
        t.advance(NS_PER_S_U64 / 40);
        let frozen = t.render_partial_ticks;
        approx(0.5, frozen);

        let mut now: u64 = NS_PER_S_U64 / 40;
        for _ in 0..20 {
            now += NS_PER_S_U64 / 60;
            t.advance_holding_partial(now);
            assert_eq!(frozen, t.render_partial_ticks);
        }
    }

    #[test]
    fn the_hold_covers_the_frame_interpolation_only_not_the_tick_accumulator() {
        let mut t = Timer::new(20.0, 0);
        t.advance_holding_partial(NS_PER_S_U64 / 40);
        approx(0.0, t.render_partial_ticks);
        approx(0.5, t.elapsed_partial_ticks);

        t.advance(NS_PER_S_U64 / 40 + NS_PER_S_U64 / 80);
        approx(0.75, t.render_partial_ticks);
    }
}
