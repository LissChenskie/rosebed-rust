//! Epoch time and calendar time, mirroring `sdl3.time`.
//!
//! [`Time`] is nanoseconds since the Unix epoch (`SDL_Time`). [`DateTime`]
//! mirrors `SDL_DateTime` with Rust enums for month and day of week.
//!
//! The UTC conversion is implemented in pure Rust and tested here. Local time
//! needs `SDL_TimeToDateTime`, so in no-link builds `from_time(_, true)`
//! deliberately falls back to UTC (see the `PORT-STUB` note in the source).

use crate::Result;

/// A point in time: nanoseconds since the Unix epoch (Zig: `sdl3.time.Time`,
/// a struct with a public `.value`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    pub value: i64,
}

impl Time {
    pub const ZERO: Time = Time { value: 0 };
    pub const NS_PER_MS: i64 = 1_000_000;

    pub fn from_nanos(nanos: i64) -> Time {
        Time { value: nanos }
    }

    pub fn from_millis(millis: i64) -> Time {
        Time { value: millis * Self::NS_PER_MS }
    }

    pub fn from_seconds(seconds: i64) -> Time {
        Time { value: seconds * 1_000_000_000 }
    }

    pub fn as_nanos(self) -> i64 {
        self.value
    }

    pub fn as_millis(self) -> i64 {
        self.value.div_euclid(Self::NS_PER_MS)
    }

    /// The current wall-clock time. Uses `std::time`, so it works with or
    /// without SDL linked.
    pub fn get_current() -> Result<Time> {
        match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(since) => Ok(Time { value: since.as_nanos() as i64 }),
            Err(before) => Ok(Time { value: -(before.duration().as_nanos() as i64) }),
        }
    }
}

/// Month of the year, mirroring `SDL_Month`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Month {
    #[default]
    January = 1,
    February = 2,
    March = 3,
    April = 4,
    May = 5,
    June = 6,
    July = 7,
    August = 8,
    September = 9,
    October = 10,
    November = 11,
    December = 12,
}

impl Month {
    pub fn number(self) -> u8 {
        self as u8
    }

    pub fn from_number(number: i32) -> Option<Month> {
        Some(match number {
            1 => Month::January,
            2 => Month::February,
            3 => Month::March,
            4 => Month::April,
            5 => Month::May,
            6 => Month::June,
            7 => Month::July,
            8 => Month::August,
            9 => Month::September,
            10 => Month::October,
            11 => Month::November,
            12 => Month::December,
            _ => return None,
        })
    }
}

/// Day of the week, mirroring `SDL_DateTime::day_of_week` (0 = Sunday).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum DayOfWeek {
    #[default]
    Sunday = 0,
    Monday = 1,
    Tuesday = 2,
    Wednesday = 3,
    Thursday = 4,
    Friday = 5,
    Saturday = 6,
}

impl DayOfWeek {
    pub fn number(self) -> u8 {
        self as u8
    }

    pub fn from_number(number: i32) -> Option<DayOfWeek> {
        Some(match number.rem_euclid(7) {
            0 => DayOfWeek::Sunday,
            1 => DayOfWeek::Monday,
            2 => DayOfWeek::Tuesday,
            3 => DayOfWeek::Wednesday,
            4 => DayOfWeek::Thursday,
            5 => DayOfWeek::Friday,
            6 => DayOfWeek::Saturday,
            _ => return None,
        })
    }
}

/// Broken-down calendar time, mirroring `SDL_DateTime` / `sdl3.time.DateTime`.
///
/// The Zig code reads `year`, `month`, `day`, `hour`, `minute`, `second`,
/// `nanosecond`, `day_of_week` and `utc_offset` directly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DateTime {
    pub year: i32,
    pub month: Month,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub nanosecond: u32,
    pub day_of_week: DayOfWeek,
    /// Seconds east of UTC.
    pub utc_offset: i32,
}

impl DateTime {
    /// Converts a [`Time`] to calendar time.
    ///
    /// `local` requests local time. That requires `SDL_TimeToDateTime`; in
    /// no-link builds it is ignored and UTC is returned instead.
    pub fn from_time(time: Time, local: bool) -> Result<DateTime> {
        #[cfg(feature = "runtime")]
        if local {
            return from_sdl(time, true);
        }
        // PORT-STUB: local timezone conversion needs SDL_TimeToDateTime, which is
        // only available with the `runtime` feature; this build returns UTC
        // (with `utc_offset` 0) for the same instant.
        let _ = local;
        Ok(Self::from_unix_nanos(time.value))
    }

    /// Pure UTC conversion from nanoseconds since the Unix epoch.
    pub fn from_unix_nanos(nanos: i64) -> DateTime {
        let seconds = nanos.div_euclid(1_000_000_000);
        let nanosecond = nanos.rem_euclid(1_000_000_000) as u32;
        let days = seconds.div_euclid(86_400);
        let secs_of_day = seconds.rem_euclid(86_400);

        let (year, month, day) = civil_from_days(days);
        let hour = (secs_of_day / 3_600) as u8;
        let minute = ((secs_of_day % 3_600) / 60) as u8;
        let second = (secs_of_day % 60) as u8;
        // 1970-01-01 was a Thursday (4).
        let day_of_week = DayOfWeek::from_number((days + 4).rem_euclid(7) as i32)
            .unwrap_or(DayOfWeek::Thursday);

        DateTime {
            year,
            month: Month::from_number(month as i32).unwrap_or(Month::January),
            day: day as u8,
            hour,
            minute,
            second,
            nanosecond,
            day_of_week,
            utc_offset: 0,
        }
    }

    /// Inverse of [`DateTime::from_unix_nanos`]: nanoseconds since the epoch,
    /// treating the fields as UTC.
    pub fn to_unix_nanos(self) -> i64 {
        let days = days_from_civil(self.year, self.month.number() as u32, self.day as u32);
        let seconds = days * 86_400
            + self.hour as i64 * 3_600
            + self.minute as i64 * 60
            + self.second as i64;
        seconds * 1_000_000_000 + self.nanosecond as i64
    }

    /// Builds from the raw SDL struct.
    pub fn from_raw(raw: sdl3_sys::time::SDL_DateTime) -> DateTime {
        DateTime {
            year: raw.year,
            month: Month::from_number(raw.month).unwrap_or(Month::January),
            day: raw.day.clamp(0, 255) as u8,
            hour: raw.hour.clamp(0, 255) as u8,
            minute: raw.minute.clamp(0, 255) as u8,
            second: raw.second.clamp(0, 255) as u8,
            nanosecond: raw.nanosecond.max(0) as u32,
            day_of_week: DayOfWeek::from_number(raw.day_of_week).unwrap_or(DayOfWeek::Sunday),
            utc_offset: raw.utc_offset,
        }
    }

    /// The raw SDL struct.
    pub fn to_raw(self) -> sdl3_sys::time::SDL_DateTime {
        sdl3_sys::time::SDL_DateTime {
            year: self.year,
            month: self.month.number() as i32,
            day: self.day as i32,
            hour: self.hour as i32,
            minute: self.minute as i32,
            second: self.second as i32,
            nanosecond: self.nanosecond as i32,
            day_of_week: self.day_of_week.number() as i32,
            utc_offset: self.utc_offset,
        }
    }
}

/// Converts through `SDL_TimeToDateTime`.
#[cfg(feature = "runtime")]
fn from_sdl(time: Time, local: bool) -> Result<DateTime> {
    let mut raw = sdl3_sys::time::SDL_DateTime::default();
    // SAFETY: `raw` is a valid out pointer.
    if unsafe { sdl3_sys::time::SDL_TimeToDateTime(time.value, &mut raw, local) } {
        Ok(DateTime::from_raw(raw))
    } else {
        Err(crate::last_error())
    }
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = year as i64 - if month <= 2 { 1 } else { 0 };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = month as i64;
    let day_of_year =
        (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day as i64 - 1;
    let day_of_era =
        year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Civil date for a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    ((year + (month <= 2) as i64) as i32, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_is_a_thursday() {
        let date = DateTime::from_unix_nanos(0);
        assert_eq!(date.year, 1970);
        assert_eq!(date.month, Month::January);
        assert_eq!(date.day, 1);
        assert_eq!(date.hour, 0);
        assert_eq!(date.day_of_week, DayOfWeek::Thursday);
    }

    #[test]
    fn matches_the_screenshot_test_date() {
        // 2010-06-30 09:05:03 UTC, the date used by the Zig screenshot test.
        let nanos = days_from_civil(2010, 6, 30) * 86_400 * 1_000_000_000
            + (9 * 3_600 + 5 * 60 + 3) * 1_000_000_000;
        let date = DateTime::from_unix_nanos(nanos);
        assert_eq!(date.year, 2010);
        assert_eq!(date.month, Month::June);
        assert_eq!(date.day, 30);
        assert_eq!((date.hour, date.minute, date.second), (9, 5, 3));
        assert_eq!(date.day_of_week, DayOfWeek::Wednesday);
        assert_eq!(date.to_unix_nanos(), nanos);
    }

    #[test]
    fn before_the_epoch_roundtrips() {
        let nanos = -1;
        let date = DateTime::from_unix_nanos(nanos);
        assert_eq!(date.year, 1969);
        assert_eq!(date.month, Month::December);
        assert_eq!(date.day, 31);
        assert_eq!((date.hour, date.minute, date.second), (23, 59, 59));
        assert_eq!(date.nanosecond, 999_999_999);
        assert_eq!(date.to_unix_nanos(), nanos);
    }

    #[test]
    fn leap_day_exists() {
        let nanos = days_from_civil(2024, 2, 29) * 86_400 * 1_000_000_000;
        let date = DateTime::from_unix_nanos(nanos);
        assert_eq!((date.year, date.month, date.day), (2024, Month::February, 29));
        assert_eq!(date.day_of_week, DayOfWeek::Thursday);
    }

    #[test]
    fn every_day_roundtrips() {
        // Walk ~40 years of days through both algorithms.
        let start = days_from_civil(1990, 1, 1);
        for offset in 0..14_600 {
            let days = start + offset;
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), days);
        }
    }

    #[test]
    fn month_and_weekday_numbers_roundtrip() {
        for number in 1..=12 {
            assert_eq!(Month::from_number(number).unwrap().number(), number as u8);
        }
        assert_eq!(Month::from_number(0), None);
        assert_eq!(Month::from_number(13), None);
        for number in 0..7 {
            assert_eq!(DayOfWeek::from_number(number).unwrap().number(), number as u8);
        }
    }

    #[test]
    fn time_constructors() {
        assert_eq!(Time::from_millis(2).as_nanos(), 2_000_000);
        assert_eq!(Time::from_seconds(3).as_millis(), 3_000);
        assert_eq!(Time::from_nanos(-1).as_millis(), -1);
    }

    #[test]
    fn raw_datetime_roundtrips() {
        let date = DateTime::from_unix_nanos(1_234_567_890_123_456_789);
        assert_eq!(DateTime::from_raw(date.to_raw()), date);
    }

    #[test]
    fn local_falls_back_to_utc_without_runtime() {
        #[cfg(not(feature = "runtime"))]
        {
            let time = Time::from_seconds(0);
            assert_eq!(
                DateTime::from_time(time, true).unwrap(),
                DateTime::from_time(time, false).unwrap()
            );
        }
    }
}
