//! Adapter over the generated `rosebed-assets` registry for the sounds this
//! crate plays.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! World code passes sounds to `World::play_sound_effect`, which takes
//! `rosebed_world::assets_shim::Sound` (a key-only handle), so every constant
//! below is adapted from the generated registry through
//! [`Sound::from_asset`]. The paths (`sounds::random::splash`, ...) stay the
//! same as when this module was hand-written.

#![allow(dead_code, non_upper_case_globals)]

pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod random {
        use rosebed_world::assets_shim::Sound;

        pub const splash: Sound = Sound::from_asset(rosebed_assets::sounds::random::splash);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splash_comes_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::random::splash.key,
            sounds::random::splash.key
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::random::splash;
        assert_eq!(generated.key, Sound::from(generated).key);
    }
}
