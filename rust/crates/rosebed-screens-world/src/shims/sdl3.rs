//! PORT-STUB: minimal local stand-in for the `sdl3` module's `time` namespace.
//!
//! `select_world.zig` uses only `sdl3.time.Time` and
//! `sdl3.time.DateTime.fromTime`, so that is all that is extracted. The date
//! decomposition follows the proleptic Gregorian calendar SDL3 uses; the local
//! UTC offset is read from the C library's `localtime` when `local` is set.

pub mod time {
    /// Nanoseconds per unit of [`Time::value`].
    pub const NANOSECONDS_PER_SECOND: i64 = 1_000_000_000;

    const SECONDS_PER_DAY: i64 = 86_400;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Time {
        /// Nanoseconds since the Unix epoch.
        pub value: i64,
    }

    /// PORT-STUB: the SDL error set is reduced to one opaque error.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct TimeError;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct DateTime {
        pub year: i32,
        pub month: i32,
        pub day: i32,
        pub hour: i32,
        pub minute: i32,
        pub second: i32,
        pub nanosecond: i32,
        pub day_of_week: i32,
        /// Seconds east of UTC.
        pub utc_offset: i32,
    }

    impl DateTime {
        /// Breaks a [`Time`] down into calendar fields. Mirrors
        /// `SDL_TimeToDateTime`: when `local` is set the fields are the local
        /// wall clock and `utc_offset` holds the offset applied.
        pub fn from_time(time: Time, local: bool) -> Result<DateTime, TimeError> {
            let seconds = time.value.div_euclid(NANOSECONDS_PER_SECOND);
            let nanosecond = time.value.rem_euclid(NANOSECONDS_PER_SECOND);
            let utc_offset = if local {
                local_utc_offset_seconds(seconds)
            } else {
                0
            };
            let shown_seconds = seconds + i64::from(utc_offset);
            let days = shown_seconds.div_euclid(SECONDS_PER_DAY);
            let day_seconds = shown_seconds.rem_euclid(SECONDS_PER_DAY);
            let (year, month, day) = civil_from_days(days);
            Ok(DateTime {
                year,
                month,
                day,
                hour: (day_seconds / 3600) as i32,
                minute: (day_seconds % 3600 / 60) as i32,
                second: (day_seconds % 60) as i32,
                nanosecond: nanosecond as i32,
                // The Unix epoch was a Thursday; SDL numbers days from Sunday.
                day_of_week: ((days + 4).rem_euclid(7)) as i32,
                utc_offset,
            })
        }
    }

    /// Days since 1970-01-01 to a proleptic Gregorian date
    /// (Howard Hinnant's `civil_from_days`).
    fn civil_from_days(days: i64) -> (i32, i32, i32) {
        let z = days + 719_468;
        let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        ((y + i64::from(m <= 2)) as i32, m as i32, d as i32)
    }

    /// Proleptic Gregorian date to days since 1970-01-01
    /// (Howard Hinnant's `days_from_civil`).
    fn days_from_civil(y: i64, m: i32, d: i32) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = (if y >= 0 { y } else { y - 399 }) / 400;
        let yoe = y - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
        let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The UTC offset (seconds east) the local wall clock had at the given
    /// instant, derived by reading the local broken-down time and comparing it
    /// with the UTC instant.
    fn local_utc_offset_seconds(unix_seconds: i64) -> i32 {
        let Some((tm_year, tm_mon, tm_mday, hour, minute, second)) =
            local::broken_down_time(unix_seconds)
        else {
            return 0;
        };
        let days = days_from_civil(i64::from(tm_year) + 1900, tm_mon + 1, tm_mday);
        let wall = days * SECONDS_PER_DAY
            + i64::from(hour) * 3600
            + i64::from(minute) * 60
            + i64::from(second);
        (wall - unix_seconds) as i32
    }

    #[cfg(unix)]
    mod local {
        use std::os::raw::{c_char, c_int, c_long};

        // The C `struct tm` as glibc, musl, macOS and the BSDs lay it out; the
        // trailing fields only need to exist so `localtime_r` can write them.
        #[repr(C)]
        struct Tm {
            tm_sec: c_int,
            tm_min: c_int,
            tm_hour: c_int,
            tm_mday: c_int,
            tm_mon: c_int,
            tm_year: c_int,
            tm_wday: c_int,
            tm_yday: c_int,
            tm_isdst: c_int,
            tm_gmtoff: c_long,
            tm_zone: *const c_char,
        }

        unsafe extern "C" {
            fn localtime_r(time: *const c_long, result: *mut Tm) -> *mut Tm;
        }

        pub fn broken_down_time(unix_seconds: i64) -> Option<(i32, i32, i32, i32, i32, i32)> {
            let time = unix_seconds as c_long;
            let mut tm: Tm = unsafe { std::mem::zeroed() };
            let result = unsafe { localtime_r(&time, &mut tm) };
            if result.is_null() {
                return None;
            }
            Some((
                tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec,
            ))
        }
    }

    #[cfg(windows)]
    mod local {
        use std::os::raw::c_int;

        #[repr(C)]
        struct Tm {
            tm_sec: c_int,
            tm_min: c_int,
            tm_hour: c_int,
            tm_mday: c_int,
            tm_mon: c_int,
            tm_year: c_int,
            tm_wday: c_int,
            tm_yday: c_int,
            tm_isdst: c_int,
        }

        unsafe extern "C" {
            fn _localtime64_s(tm: *mut Tm, time: *const i64) -> c_int;
        }

        pub fn broken_down_time(unix_seconds: i64) -> Option<(i32, i32, i32, i32, i32, i32)> {
            let time = unix_seconds;
            let mut tm: Tm = unsafe { std::mem::zeroed() };
            let result = unsafe { _localtime64_s(&mut tm, &time) };
            if result != 0 {
                return None;
            }
            Some((
                tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec,
            ))
        }
    }

    #[cfg(not(any(unix, windows)))]
    mod local {
        pub fn broken_down_time(_unix_seconds: i64) -> Option<(i32, i32, i32, i32, i32, i32)> {
            None
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_epoch_breaks_down_to_thursday_january_first_1970() {
            let at = DateTime::from_time(Time { value: 0 }, false).unwrap();
            assert_eq!(
                (1970, 1, 1, 0, 0, 0),
                (at.year, at.month, at.day, at.hour, at.minute, at.second)
            );
            assert_eq!(4, at.day_of_week);
        }

        #[test]
        fn a_known_instant_breaks_down_like_sdl() {
            let at = DateTime::from_time(
                Time {
                    value: 1_700_000_000 * NANOSECONDS_PER_SECOND,
                },
                false,
            )
            .unwrap();
            assert_eq!(
                (2023, 11, 14, 22, 13, 20),
                (at.year, at.month, at.day, at.hour, at.minute, at.second)
            );
            assert_eq!(0, at.utc_offset);
        }

        #[test]
        fn the_local_offset_is_the_difference_between_wall_clock_and_utc() {
            // Only checkable when the process has a real timezone; the offset
            // itself is whatever the machine's zone says.
            let utc = DateTime::from_time(
                Time {
                    value: 1_700_000_000 * NANOSECONDS_PER_SECOND,
                },
                false,
            )
            .unwrap();
            let local = DateTime::from_time(
                Time {
                    value: 1_700_000_000 * NANOSECONDS_PER_SECOND,
                },
                true,
            )
            .unwrap();
            let wall = days_from_civil(i64::from(local.year), local.month, local.day)
                * SECONDS_PER_DAY
                + i64::from(local.hour) * 3600
                + i64::from(local.minute) * 60
                + i64::from(local.second);
            let utc_wall = days_from_civil(i64::from(utc.year), utc.month, utc.day)
                * SECONDS_PER_DAY
                + i64::from(utc.hour) * 3600
                + i64::from(utc.minute) * 60
                + i64::from(utc.second);
            assert_eq!(i64::from(local.utc_offset), wall - utc_wall);
        }
    }
}
