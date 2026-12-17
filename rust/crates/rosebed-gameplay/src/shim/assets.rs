//! Adapter over the generated `rosebed-assets` registry for `explosion.zig`
//! and `interact.zig`'s `assets` import.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! The ported code only passes the sound around and the tests read its `key`,
//! so [`Sound`] keeps the key-only shape with a named `key` field. Every
//! constant below is filled from the generated registry; only the key is
//! carried, not the generated audio variants.

#![allow(non_upper_case_globals)]

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sound {
    pub key: &'static str,
}

impl Sound {
    /// Adapt a generated [`rosebed_assets::Sound`] to the key-only shape.
    pub const fn from_asset(asset: rosebed_assets::Sound) -> Sound {
        Sound { key: asset.key }
    }
}

impl From<rosebed_assets::Sound> for Sound {
    fn from(asset: rosebed_assets::Sound) -> Sound {
        Sound { key: asset.key }
    }
}

pub mod sounds {
    pub mod fire {
        use crate::shim::assets::Sound;

        pub const ignite: Sound = Sound::from_asset(rosebed_assets::sounds::fire::ignite);
    }

    pub mod random {
        use crate::shim::assets::Sound;

        pub const explode: Sound = Sound::from_asset(rosebed_assets::sounds::random::explode);
        pub const bow: Sound = Sound::from_asset(rosebed_assets::sounds::random::bow);
        pub const fizz: Sound = Sound::from_asset(rosebed_assets::sounds::random::fizz);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_keys_come_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::fire::ignite.key,
            sounds::fire::ignite.key
        );
        assert_eq!(
            rosebed_assets::sounds::random::explode.key,
            sounds::random::explode.key
        );
        assert_eq!(
            rosebed_assets::sounds::random::bow.key,
            sounds::random::bow.key
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::random::explode;
        assert_eq!(generated.key, Sound::from(generated).key);
    }
}
