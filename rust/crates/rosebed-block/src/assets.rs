//! Adapter over the generated `rosebed-assets` registry.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! `block.rs` and the crates downstream of it still read a step sound through
//! the historical tuple field (`Sound.0`), so this module keeps that tuple
//! wrapper and fills it from the generated registry. Only the key is carried;
//! the generated audio variants are not exposed through it yet.

#![allow(non_upper_case_globals)]

pub use rosebed_assets::{Asset, IS_STUB};

/// A sound handle carrying the generated sound key in field `0`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Sound(pub &'static str);

impl Sound {
    /// Adapt a generated [`rosebed_assets::Sound`] to the tuple shape.
    pub const fn from_asset(asset: rosebed_assets::Sound) -> Sound {
        Sound(asset.key)
    }
}

impl From<rosebed_assets::Sound> for Sound {
    fn from(asset: rosebed_assets::Sound) -> Sound {
        Sound(asset.key)
    }
}

pub mod sounds {
    pub mod step {
        use crate::assets::Sound;

        pub const stone: Sound = Sound::from_asset(rosebed_assets::sounds::step::stone);
        pub const wood: Sound = Sound::from_asset(rosebed_assets::sounds::step::wood);
        pub const gravel: Sound = Sound::from_asset(rosebed_assets::sounds::step::gravel);
        pub const grass: Sound = Sound::from_asset(rosebed_assets::sounds::step::grass);
        pub const cloth: Sound = Sound::from_asset(rosebed_assets::sounds::step::cloth);
        pub const sand: Sound = Sound::from_asset(rosebed_assets::sounds::step::sand);
    }

    pub mod random {
        use crate::assets::Sound;

        pub const glass: Sound = Sound::from_asset(rosebed_assets::sounds::random::glass);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_sounds_come_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::step::stone.key,
            sounds::step::stone.0
        );
        assert_eq!(rosebed_assets::sounds::step::wood.key, sounds::step::wood.0);
        assert_eq!(
            rosebed_assets::sounds::step::gravel.key,
            sounds::step::gravel.0
        );
        assert_eq!(
            rosebed_assets::sounds::step::grass.key,
            sounds::step::grass.0
        );
        assert_eq!(
            rosebed_assets::sounds::step::cloth.key,
            sounds::step::cloth.0
        );
        assert_eq!(rosebed_assets::sounds::step::sand.key, sounds::step::sand.0);
        assert_eq!(
            rosebed_assets::sounds::random::glass.key,
            sounds::random::glass.0
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::step::grass;
        assert_eq!(generated.key, Sound::from(generated).0);
    }
}
