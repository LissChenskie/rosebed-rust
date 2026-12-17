//! Adapter over the generated `rosebed-assets` registry for `World.zig`'s
//! `assets` import.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! World code only passes the key around, and several crates share this shim
//! by constructing `Sound { key }` directly, so [`Sound`] keeps that named
//! field shape. Every constant below is filled from the generated registry;
//! only the key is carried, not the generated audio variants.

#![allow(non_upper_case_globals)]

pub use rosebed_assets::{Asset, IS_STUB};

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
        use crate::assets_shim::Sound;

        pub const ignite: Sound = Sound::from_asset(rosebed_assets::sounds::fire::ignite);
    }

    pub mod random {
        use crate::assets_shim::Sound;

        pub const fizz: Sound = Sound::from_asset(rosebed_assets::sounds::random::fizz);
        pub const click: Sound = Sound::from_asset(rosebed_assets::sounds::random::click);
    }

    pub mod ambient {
        pub mod cave {
            use crate::assets_shim::Sound;

            pub const cave: Sound = Sound::from_asset(rosebed_assets::sounds::ambient::cave::cave);
        }
    }

    pub mod note {
        use crate::assets_shim::Sound;

        pub const harp: Sound = Sound::from_asset(rosebed_assets::sounds::note::harp);
        pub const bd: Sound = Sound::from_asset(rosebed_assets::sounds::note::bd);
        pub const snare: Sound = Sound::from_asset(rosebed_assets::sounds::note::snare);
        pub const hat: Sound = Sound::from_asset(rosebed_assets::sounds::note::hat);
        pub const bassattack: Sound = Sound::from_asset(rosebed_assets::sounds::note::bassattack);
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
            rosebed_assets::sounds::random::fizz.key,
            sounds::random::fizz.key
        );
        assert_eq!(
            rosebed_assets::sounds::random::click.key,
            sounds::random::click.key
        );
        assert_eq!(
            rosebed_assets::sounds::ambient::cave::cave.key,
            sounds::ambient::cave::cave.key
        );
        assert_eq!(
            rosebed_assets::sounds::note::harp.key,
            sounds::note::harp.key
        );
        assert_eq!(rosebed_assets::sounds::note::bd.key, sounds::note::bd.key);
        assert_eq!(
            rosebed_assets::sounds::note::snare.key,
            sounds::note::snare.key
        );
        assert_eq!(rosebed_assets::sounds::note::hat.key, sounds::note::hat.key);
        assert_eq!(
            rosebed_assets::sounds::note::bassattack.key,
            sounds::note::bassattack.key
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::random::fizz;
        assert_eq!(generated.key, Sound::from(generated).key);
    }
}
