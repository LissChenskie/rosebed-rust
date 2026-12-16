//! Port of `src/world/Weather.zig`.

use crate::world::java_random::JavaRandom;

pub const RAIN_THRESHOLD: f32 = 0.2;
pub const THUNDER_THRESHOLD: f32 = 0.9;
pub const STRENGTH_STEP: f64 = 0.01;
pub const FLASH_TICKS: i32 = 2;

pub const CLEAR_SPELL: i32 = 168000;
pub const WET_SPELL: i32 = 12000;
pub const STORM_SPELL: i32 = 12000;
pub const STORM_FLOOR: i32 = 3600;
pub const SPELL_FLOOR: i32 = 12000;

#[derive(Clone, Debug, Default)]
pub struct Weather {
    pub raining: bool,
    pub rain_time: i32,
    pub thundering: bool,
    pub thunder_time: i32,
    pub rain_strength: f32,
    pub prev_rain_strength: f32,
    pub thunder_strength: f32,
    pub prev_thunder_strength: f32,
    pub flash: i32,
}

fn countdown(
    time: &mut i32,
    active: &mut bool,
    rand: &mut JavaRandom,
    quiet_spell: i32,
    busy_spell: i32,
    floor: i32,
) {
    if *time <= 0 {
        *time = rand.next_int_bound(if *active { busy_spell } else { quiet_spell }) + floor;
        return;
    }
    *time -= 1;
    if *time <= 0 {
        *active = !*active;
    }
}

fn ease(strength: &mut f32, active: bool) {
    let step: f64 = if active { STRENGTH_STEP } else { -STRENGTH_STEP };
    *strength = ((*strength as f64 + step) as f32).clamp(0.0, 1.0);
}

impl Weather {
    pub fn tick(&mut self, rand: &mut JavaRandom) {
        countdown(
            &mut self.thunder_time,
            &mut self.thundering,
            rand,
            CLEAR_SPELL,
            STORM_SPELL,
            STORM_FLOOR,
        );
        countdown(
            &mut self.rain_time,
            &mut self.raining,
            rand,
            CLEAR_SPELL,
            WET_SPELL,
            SPELL_FLOOR,
        );
        self.tick_strength();
    }

    pub fn tick_strength(&mut self) {
        if self.flash > 0 {
            self.flash -= 1;
        }

        self.prev_rain_strength = self.rain_strength;
        ease(&mut self.rain_strength, self.raining);

        self.prev_thunder_strength = self.thunder_strength;
        ease(&mut self.thunder_strength, self.thundering);
    }

    pub fn rain_strength(&self, partial_ticks: f32) -> f32 {
        self.prev_rain_strength + (self.rain_strength - self.prev_rain_strength) * partial_ticks
    }

    pub fn thunder_strength(&self, partial_ticks: f32) -> f32 {
        (self.prev_thunder_strength
            + (self.thunder_strength - self.prev_thunder_strength) * partial_ticks)
            * self.rain_strength(partial_ticks)
    }

    pub fn is_raining(&self) -> bool {
        self.rain_strength(1.0) > RAIN_THRESHOLD
    }

    pub fn is_thundering(&self) -> bool {
        self.thunder_strength(1.0) > THUNDER_THRESHOLD
    }

    pub fn settle(&mut self) {
        if !self.raining {
            return;
        }
        self.rain_strength = 1.0;
        self.prev_rain_strength = 1.0;
        if !self.thundering {
            return;
        }
        self.thunder_strength = 1.0;
        self.prev_thunder_strength = 1.0;
    }

    pub fn clear(&mut self) {
        self.rain_time = 0;
        self.raining = false;
        self.thunder_time = 0;
        self.thundering = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f32, actual: f32) {
        assert!(
            (expected - actual).abs() < 1.0e-4,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn a_dry_spell_is_rolled_long_and_a_wet_one_short() {
        let mut rand = JavaRandom::new(7);
        let mut weather = Weather::default();

        weather.tick(&mut rand);
        assert!(weather.rain_time >= SPELL_FLOOR);
        assert!(weather.rain_time < SPELL_FLOOR + CLEAR_SPELL);
        assert!(!weather.raining);

        weather.rain_time = 1;
        weather.tick(&mut rand);
        assert!(weather.raining);

        weather.tick(&mut rand);
        assert!(weather.rain_time >= SPELL_FLOOR);
        assert!(weather.rain_time < SPELL_FLOOR + WET_SPELL);
    }

    #[test]
    fn rain_fades_in_and_out_a_hundredth_at_a_time() {
        let mut rand = JavaRandom::new(1);
        let mut weather = Weather {
            raining: true,
            rain_time: 10000,
            ..Weather::default()
        };

        for _ in 0..50 {
            weather.tick(&mut rand);
        }
        approx(0.5, weather.rain_strength);

        weather.raining = false;
        for _ in 0..25 {
            weather.tick(&mut rand);
        }
        approx(0.25, weather.rain_strength);

        for _ in 0..100 {
            weather.tick(&mut rand);
        }
        assert_eq!(weather.rain_strength, 0.0);
    }

    #[test]
    fn a_storm_needs_the_rain_behind_it_to_count_as_thunder() {
        let mut weather = Weather::default();
        weather.thunder_strength = 1.0;
        weather.prev_thunder_strength = 1.0;
        assert!(!weather.is_thundering());

        weather.rain_strength = 1.0;
        weather.prev_rain_strength = 1.0;
        assert!(weather.is_thundering());

        weather.rain_strength = 0.5;
        weather.prev_rain_strength = 0.5;
        assert!(!weather.is_thundering());
    }
}
