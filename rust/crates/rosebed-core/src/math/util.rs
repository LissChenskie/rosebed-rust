//! Port of `src/math/util.zig`.
//!
//! The sine table is the fixed-point approximation the original game uses:
//! a 65536-entry table indexed by `angle * 10430.378` (a full turn maps to
//! 65536), with the index taken from the low 16 bits of the float's bitcast
//! truncation. Matching the indexing exactly matters more than the table's
//! precision.

use std::sync::OnceLock;

/// 65536-entry sine table, computed once on first use.
///
/// Stored in a heap `Vec` on purpose: a 256 KB array built inside the
/// `OnceLock` initializer would live on the caller's stack, and on Android the
/// SDL thread's stack overflows during app init (the table is first touched
/// from `TextureFx::init`).
static SIN_TABLE: OnceLock<Vec<f32>> = OnceLock::new();

fn sin_table() -> &'static [f32] {
    SIN_TABLE.get_or_init(|| {
        (0..65536)
            .map(|i| ((i as f64) * std::f64::consts::PI * 2.0 / 65536.0).sin() as f32)
            .collect()
    })
}

/// `std.math.lossyCast(i32, x)` in the original: a saturating float-to-int
/// cast (NaN becomes 0), bitcast to `u32`, then truncated to `u16`.
fn table_index(x: f32) -> u16 {
    let raw = x as i32;
    (raw as u32) as u16
}

pub fn sin(x: f32) -> f32 {
    sin_table()[table_index(x * 10430.378) as usize]
}

pub fn cos(x: f32) -> f32 {
    sin_table()[table_index(x * 10430.378 + 16384.0) as usize]
}

pub fn sqrt_f(x: f64) -> f32 {
    x.sqrt() as f32
}

pub fn floor_float(x: f32) -> i32 {
    x.floor() as i32
}

pub fn floor_double(x: f64) -> i32 {
    x.floor() as i32
}

/// Saturating truncation toward zero, the way a Java `(int)` cast behaves.
pub fn truncate_double(x: f64) -> i32 {
    if x.is_nan() {
        return 0;
    }
    if x >= i32::MAX as f64 {
        return i32::MAX;
    }
    if x <= i32::MIN as f64 {
        return i32::MIN;
    }
    x as i32
}

pub fn abs_max(a: f64, b: f64) -> f64 {
    a.abs().max(b.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_cos_track_the_real_functions_across_a_wide_sweep() {
        let mut x: f32 = -100.0;
        while x <= 100.0 {
            assert!((x.sin() - sin(x)).abs() < 1.0e-4);
            assert!((x.cos() - cos(x)).abs() < 1.0e-4);
            assert!((sin(x) * sin(x) + cos(x) * cos(x) - 1.0).abs() < 1.0e-4);
            x += 0.12;
        }
    }

    #[test]
    fn the_tables_quarter_turn_anchors_are_exact() {
        assert_eq!(sin(0.0), 0.0);
        assert_eq!(cos(0.0), 1.0);
        assert_eq!(sin(std::f32::consts::FRAC_PI_2), 1.0);
        assert_eq!(cos(std::f32::consts::PI), -1.0);
    }

    #[test]
    fn the_table_wraps_rather_than_trapping_on_extreme_arguments() {
        for x in [
            1.0e9f32,
            -1.0e9,
            3.0e38,
            -3.0e38,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            assert!(sin(x).abs() <= 1.0);
            assert!(cos(x).abs() <= 1.0);
        }

        assert_eq!(sin(f32::NAN), 0.0);
        assert_eq!(cos(f32::NAN), 0.0);
    }

    #[test]
    fn abs_max_picks_the_larger_magnitude_whatever_the_signs() {
        assert_eq!(abs_max(-5.0, 3.0), 5.0);
        assert_eq!(abs_max(3.0, -5.0), 5.0);
        assert_eq!(abs_max(-5.0, -3.0), 5.0);
        assert_eq!(abs_max(0.0, -0.0), 0.0);
    }

    #[test]
    fn sqrt_f_rounds_to_the_float_precision_the_reference_works_in() {
        assert_eq!(sqrt_f(25.0), 5.0);
        assert_eq!(sqrt_f(2.0), (2.0f64.sqrt()) as f32);
    }

    #[test]
    fn truncate_double_saturates_instead_of_wrapping_the_way_a_java_int_cast_does() {
        assert_eq!(truncate_double(3.75), 3);
        assert_eq!(truncate_double(-3.75), -3);
        assert_eq!(truncate_double(3.0e9), i32::MAX);
        assert_eq!(truncate_double(-3.0e9), i32::MIN);
        assert_eq!(truncate_double(f64::NAN), 0);
    }

    #[test]
    fn floor_float_and_floor_double_round_toward_negative_infinity() {
        assert_eq!(floor_float(1.5), 1);
        assert_eq!(floor_float(-1.5), -2);
        assert_eq!(floor_double(-0.5), -1);
    }

    #[test]
    fn floor_float_and_floor_double_leave_exact_integers_and_zero_alone() {
        assert_eq!(floor_float(3.0), 3);
        assert_eq!(floor_float(-3.0), -3);
        assert_eq!(floor_double(0.0), 0);
        assert_eq!(floor_double(-0.0), 0);
        assert_eq!(floor_double(-0.000001), -1);
    }
}
