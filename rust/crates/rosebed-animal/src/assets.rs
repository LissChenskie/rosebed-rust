//! Adapter over the generated `rosebed-assets` registry for `Animal.zig`'s
//! `assets` import.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! `World::play_sound_effect` takes `rosebed-world`'s key-only adapter, which
//! is also the type `Spec` carries, so [`Sound`] stays that adapter type and
//! every constant below is filled from the generated registry. Only the key is
//! carried, not the generated audio variants.

#![allow(non_upper_case_globals)]

pub use rosebed_assets::{Asset, IS_STUB};
pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod random {
        use super::super::Sound;

        /// The generic hurt sound (`newsound/random/hurt.ogg`).
        pub const HURT: Sound = Sound::from_asset(rosebed_assets::sounds::random::hurt);
        /// The fire-extinguish sound (`newsound/random/fizz.ogg`).
        pub const FIZZ: Sound = Sound::from_asset(rosebed_assets::sounds::random::fizz);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_keys_come_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::random::hurt.key,
            sounds::random::HURT.key
        );
        assert_eq!(
            rosebed_assets::sounds::random::fizz.key,
            sounds::random::FIZZ.key
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::random::hurt;
        assert_eq!(generated.key, Sound::from(generated).key);
    }
}
