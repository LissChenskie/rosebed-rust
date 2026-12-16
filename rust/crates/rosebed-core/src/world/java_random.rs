//! Port of `src/world/JavaRandom.zig`: a bit-exact reimplementation of
//! `java.util.Random` (48-bit LCG), including the Gaussian spare value.

const MULTIPLIER: i64 = 0x5DEECE66D;
const ADDEND: i64 = 0xB;
const MASK: i64 = (1 << 48) - 1;

#[derive(Clone, Debug)]
pub struct JavaRandom {
    seed: i64,
    spare_gaussian: Option<f64>,
}

impl JavaRandom {
    pub fn new(seed: i64) -> JavaRandom {
        JavaRandom {
            seed: (seed ^ MULTIPLIER) & MASK,
            spare_gaussian: None,
        }
    }

    pub fn set_seed(&mut self, seed: i64) {
        self.seed = (seed ^ MULTIPLIER) & MASK;
        self.spare_gaussian = None;
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.seed = (self.seed.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND)) & MASK;
        let shifted = self.seed >> (48 - bits);
        shifted as i32
    }

    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    pub fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        if (bound & bound.wrapping_neg()) == bound {
            return (((bound as i64) * (self.next(31) as i64)) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % bound;
            if bits.wrapping_sub(val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }

    pub fn next_double(&mut self) -> f64 {
        let hi = self.next(26) as i64;
        let lo = self.next(27) as i64;
        let combined = (hi << 27).wrapping_add(lo);
        combined as f64 / (1i64 << 53) as f64
    }

    pub fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1i32 << 24) as f32
    }

    pub fn next_gaussian(&mut self) -> f64 {
        if let Some(spare) = self.spare_gaussian.take() {
            return spare;
        }

        loop {
            let v1 = 2.0 * self.next_double() - 1.0;
            let v2 = 2.0 * self.next_double() - 1.0;
            let s = v1 * v1 + v2 * v2;
            if s >= 1.0 || s == 0.0 {
                continue;
            }

            let multiplied = (-2.0 * s.ln() / s).sqrt();
            self.spare_gaussian = Some(v2 * multiplied);
            return v1 * multiplied;
        }
    }

    pub fn next_long(&mut self) -> i64 {
        let hi = self.next(32) as i64;
        let lo = self.next(32) as i64;
        (hi << 32).wrapping_add(lo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f64, actual: f64) {
        assert!(
            (expected - actual).abs() < 1.0e-15,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn next_int_matches_java_util_random_12345_next_int() {
        let mut r = JavaRandom::new(12345);
        let expected = [1553932502, -2090749135, -287790814, -355989640, -716867186];
        for e in expected {
            assert_eq!(e, r.next_int());
        }
    }

    #[test]
    fn next_double_matches_java_util_random_12345_next_double() {
        let mut r = JavaRandom::new(12345);
        let expected = [
            0.3618031071604718,
            0.932993485288541,
            0.8330913489710237,
            0.32647575623792624,
            0.2355237906476252,
        ];
        for e in expected {
            approx(e, r.next_double());
        }
    }

    #[test]
    fn next_int_bound_100_matches_java_util_random_12345_next_int_100() {
        let mut r = JavaRandom::new(12345);
        let expected = [51, 80, 41, 28, 55];
        for e in expected {
            assert_eq!(e, r.next_int_bound(100));
        }
    }

    #[test]
    fn next_int_bound_37_matches_java_util_random_12345_next_int_37_non_power_of_2_rejection_path() {
        let mut r = JavaRandom::new(12345);
        let expected = [32, 33, 20, 29, 7];
        for e in expected {
            assert_eq!(e, r.next_int_bound(37));
        }
    }

    #[test]
    fn next_long_matches_java_util_random_12345_next_long() {
        let mut r = JavaRandom::new(12345);
        let expected: [i64; 5] = [
            6674089274190705457,
            -1236052134575208584,
            -3078921119283744887,
            6022414958441676900,
            4344647195749500666,
        ];
        for e in expected {
            assert_eq!(e, r.next_long());
        }
    }

    #[test]
    fn next_gaussian_matches_java_util_random_12345_next_gaussian() {
        let mut r = JavaRandom::new(12345);
        let expected = [
            -0.187808989658912,
            0.5884363051154796,
            0.9488047804400426,
            -0.49428072062604445,
            -1.223411937180115,
            -0.6979609783968826,
        ];
        for e in expected {
            approx(e, r.next_gaussian());
        }
    }

    #[test]
    fn the_gaussian_held_back_from_a_pair_survives_an_unrelated_draw_in_between() {
        let mut r = JavaRandom::new(1);
        approx(1.561581040188955, r.next_gaussian());
        approx(0.20771484130971707, r.next_double());
        approx(-0.6081826070068602, r.next_gaussian());
        approx(-0.0542290976338066, r.next_gaussian());
    }

    #[test]
    fn set_seed_on_an_existing_instance_matches_a_freshly_initialized_one() {
        let mut r = JavaRandom::new(1);
        let _ = r.next_int();
        let _ = r.next_int();
        r.set_seed(12345);

        let mut expected = JavaRandom::new(12345);
        assert_eq!(expected.next_int(), r.next_int());
        assert_eq!(expected.next_int(), r.next_int());
    }

    #[test]
    fn next_long_matches_java_util_random_negative_987654321_next_long() {
        let mut r = JavaRandom::new(-987654321);
        let expected: [i64; 3] = [
            -5646896605836454244,
            -7312776516532582084,
            -3244340451393990214,
        ];
        for e in expected {
            assert_eq!(e, r.next_long());
        }
    }
}
