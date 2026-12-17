//! Adapter over the generated `rosebed-assets` registry for `piston.zig`'s
//! `assets` import.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! `world_shim` only passes the key around, so [`Sound`] keeps the key-only
//! named-field shape. Every constant below is filled from the generated
//! registry; only the key is carried, not the generated audio variants.

#![allow(non_upper_case_globals)]

pub use rosebed_assets::{Asset, IS_STUB};

/// From `assets.Sound`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// From `assets.sounds`.
pub mod sounds {
    pub mod tile {
        pub mod piston {
            use crate::assets_shim::Sound;

            /// From `assets.sounds.tile.piston.out`.
            pub const OUT: Sound = Sound::from_asset(rosebed_assets::sounds::tile::piston::out);
            /// From `assets.sounds.tile.piston.in`.
            pub const IN: Sound = Sound::from_asset(rosebed_assets::sounds::tile::piston::r#in);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piston_sound_keys_come_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::tile::piston::out.key,
            sounds::tile::piston::OUT.key
        );
        assert_eq!(
            rosebed_assets::sounds::tile::piston::r#in.key,
            sounds::tile::piston::IN.key
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::tile::piston::out;
        assert_eq!(generated.key, Sound::from(generated).key);
    }
}
