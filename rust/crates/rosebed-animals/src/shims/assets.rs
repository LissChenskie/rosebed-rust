//! Adapter over the generated `rosebed-assets` registry.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! The generated mob entries are re-exported as-is
//! (`sounds::mob::chicken`, `sounds::mob::cowhurt`, ...). `Animal.Spec` still
//! carries [`rosebed_world::assets_shim::Sound`] (key only), so the upper-case
//! constants the ported animal modules were written against remain as thin
//! aliases over that type. Every name the animal modules use has a counterpart
//! in the generated tree, so no `PORT-STUB` constants are needed here.

#![allow(non_upper_case_globals)]

pub use rosebed_assets::{Asset, IS_STUB};
pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod mob {
        pub use rosebed_assets::sounds::mob::*;

        use super::super::Sound;

        pub const CHICKEN: Sound = Sound::from_asset(rosebed_assets::sounds::mob::chicken);
        pub const CHICKEN_HURT: Sound = Sound::from_asset(rosebed_assets::sounds::mob::chickenhurt);
        pub const CHICKEN_PLOP: Sound = Sound::from_asset(rosebed_assets::sounds::mob::chickenplop);
        pub const COW: Sound = Sound::from_asset(rosebed_assets::sounds::mob::cow);
        pub const COW_HURT: Sound = Sound::from_asset(rosebed_assets::sounds::mob::cowhurt);
        pub const PIG: Sound = Sound::from_asset(rosebed_assets::sounds::mob::pig);
        pub const PIG_DEATH: Sound = Sound::from_asset(rosebed_assets::sounds::mob::pigdeath);
        pub const SHEEP: Sound = Sound::from_asset(rosebed_assets::sounds::mob::sheep);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mob_sound_keys_come_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::mob::chicken.key,
            sounds::mob::CHICKEN.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::chickenhurt.key,
            sounds::mob::CHICKEN_HURT.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::chickenplop.key,
            sounds::mob::CHICKEN_PLOP.key
        );
        assert_eq!(rosebed_assets::sounds::mob::cow.key, sounds::mob::COW.key);
        assert_eq!(
            rosebed_assets::sounds::mob::cowhurt.key,
            sounds::mob::COW_HURT.key
        );
        assert_eq!(rosebed_assets::sounds::mob::pig.key, sounds::mob::PIG.key);
        assert_eq!(
            rosebed_assets::sounds::mob::pigdeath.key,
            sounds::mob::PIG_DEATH.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::sheep.key,
            sounds::mob::SHEEP.key
        );
    }

    #[test]
    fn generated_mob_sounds_embed_real_audio() {
        for (key, variants) in [
            ("mob.chicken", rosebed_assets::sounds::mob::chicken.variants),
            (
                "mob.chickenhurt",
                rosebed_assets::sounds::mob::chickenhurt.variants,
            ),
            (
                "mob.chickenplop",
                rosebed_assets::sounds::mob::chickenplop.variants,
            ),
            ("mob.cow", rosebed_assets::sounds::mob::cow.variants),
            ("mob.cowhurt", rosebed_assets::sounds::mob::cowhurt.variants),
            ("mob.pig", rosebed_assets::sounds::mob::pig.variants),
            (
                "mob.pigdeath",
                rosebed_assets::sounds::mob::pigdeath.variants,
            ),
            ("mob.sheep", rosebed_assets::sounds::mob::sheep.variants),
        ] {
            assert!(!variants.is_empty(), "{key} has no variants");
            assert!(
                variants.iter().all(|variant| !variant.bytes.is_empty()),
                "{key} embeds an empty file"
            );
        }
    }
}
