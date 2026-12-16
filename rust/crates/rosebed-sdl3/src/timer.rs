//! Tick counters and delays, mirroring `sdl3.timer`.
//!
//! The elapsed-time helpers are pure Rust (and tested); the SDL queries are
//! compiled with the `runtime` feature.

/// Wrapping elapsed nanoseconds, matching the Zig code's `now -% started`.
pub fn elapsed_ns(start_ns: u64, now_ns: u64) -> u64 {
    now_ns.wrapping_sub(start_ns)
}

/// Wrapping elapsed milliseconds.
pub fn elapsed_ms(start_ms: u64, now_ms: u64) -> u64 {
    now_ms.wrapping_sub(start_ms)
}

/// Nanoseconds since SDL was initialized
/// (`sdl3.timer.getNanosecondsSinceInit`).
#[cfg(feature = "runtime")]
pub fn get_nanoseconds_since_init() -> u64 {
    // SAFETY: plain SDL query.
    unsafe { sdl3_sys::timer::SDL_GetTicksNS() }
}

/// Milliseconds since SDL was initialized
/// (`sdl3.timer.getMillisecondsSinceInit`).
#[cfg(feature = "runtime")]
pub fn get_milliseconds_since_init() -> u64 {
    // SAFETY: plain SDL query.
    unsafe { sdl3_sys::timer::SDL_GetTicks() }
}

/// High-resolution performance counter.
#[cfg(feature = "runtime")]
pub fn performance_counter() -> u64 {
    // SAFETY: plain SDL query.
    unsafe { sdl3_sys::timer::SDL_GetPerformanceCounter() }
}

/// Ticks per second of [`performance_counter`].
#[cfg(feature = "runtime")]
pub fn performance_frequency() -> u64 {
    // SAFETY: plain SDL query.
    unsafe { sdl3_sys::timer::SDL_GetPerformanceFrequency() }
}

/// Sleeps for the given number of nanoseconds.
#[cfg(feature = "runtime")]
pub fn delay_ns(ns: u64) {
    // SAFETY: plain SDL call.
    unsafe { sdl3_sys::timer::SDL_DelayNS(ns) }
}

/// Sleeps for the given number of milliseconds.
#[cfg(feature = "runtime")]
pub fn delay_ms(ms: u32) {
    // SAFETY: plain SDL call.
    unsafe { sdl3_sys::timer::SDL_Delay(ms) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_wraps_like_zig_wrapping_sub() {
        assert_eq!(elapsed_ns(100, 250), 150);
        assert_eq!(elapsed_ns(u64::MAX - 9, 5), 15);
        assert_eq!(elapsed_ms(1_000, 1_500), 500);
    }
}
