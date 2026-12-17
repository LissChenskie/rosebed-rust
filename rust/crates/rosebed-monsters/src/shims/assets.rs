//! Adapter over the generated `rosebed-assets` registry for the monster code.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! The monster code and `rosebed_world`'s sound sink share the key-only
//! [`Sound`] handle from `rosebed_world::assets_shim`, so every constant below
//! keeps the Zig-era upper-case name but is filled from the generated registry.
//! Every name the four monster files use exists in the tree, so nothing here is
//! a `PORT-STUB` any more. Only the key is carried through [`Sound`]; the
//! generated audio variants stay reachable via [`rosebed_assets`] itself.

pub use rosebed_assets::{Asset, IS_STUB};
pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod mob {
        use crate::shims::assets::Sound;

        pub const CREEPER: Sound = Sound::from_asset(rosebed_assets::sounds::mob::creeper);
        pub const CREEPERDEATH: Sound =
            Sound::from_asset(rosebed_assets::sounds::mob::creeperdeath);
        pub const SKELETON: Sound = Sound::from_asset(rosebed_assets::sounds::mob::skeleton);
        pub const SKELETONHURT: Sound =
            Sound::from_asset(rosebed_assets::sounds::mob::skeletonhurt);
        pub const SPIDER: Sound = Sound::from_asset(rosebed_assets::sounds::mob::spider);
        pub const SPIDERDEATH: Sound = Sound::from_asset(rosebed_assets::sounds::mob::spiderdeath);
        pub const ZOMBIE: Sound = Sound::from_asset(rosebed_assets::sounds::mob::zombie);
        pub const ZOMBIEHURT: Sound = Sound::from_asset(rosebed_assets::sounds::mob::zombiehurt);
        pub const ZOMBIEDEATH: Sound = Sound::from_asset(rosebed_assets::sounds::mob::zombiedeath);
    }

    pub mod random {
        use crate::shims::assets::Sound;

        pub const EXPLODE: Sound = Sound::from_asset(rosebed_assets::sounds::random::explode);
        pub const FIZZ: Sound = Sound::from_asset(rosebed_assets::sounds::random::fizz);
        pub const FUSE: Sound = Sound::from_asset(rosebed_assets::sounds::random::fuse);
        pub const HURT: Sound = Sound::from_asset(rosebed_assets::sounds::random::hurt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_keys_come_from_the_generated_registry() {
        let pairs: [(&str, Sound); 13] = [
            (
                rosebed_assets::sounds::mob::creeper.key,
                sounds::mob::CREEPER,
            ),
            (
                rosebed_assets::sounds::mob::creeperdeath.key,
                sounds::mob::CREEPERDEATH,
            ),
            (
                rosebed_assets::sounds::mob::skeleton.key,
                sounds::mob::SKELETON,
            ),
            (
                rosebed_assets::sounds::mob::skeletonhurt.key,
                sounds::mob::SKELETONHURT,
            ),
            (rosebed_assets::sounds::mob::spider.key, sounds::mob::SPIDER),
            (
                rosebed_assets::sounds::mob::spiderdeath.key,
                sounds::mob::SPIDERDEATH,
            ),
            (rosebed_assets::sounds::mob::zombie.key, sounds::mob::ZOMBIE),
            (
                rosebed_assets::sounds::mob::zombiehurt.key,
                sounds::mob::ZOMBIEHURT,
            ),
            (
                rosebed_assets::sounds::mob::zombiedeath.key,
                sounds::mob::ZOMBIEDEATH,
            ),
            (
                rosebed_assets::sounds::random::explode.key,
                sounds::random::EXPLODE,
            ),
            (
                rosebed_assets::sounds::random::fizz.key,
                sounds::random::FIZZ,
            ),
            (
                rosebed_assets::sounds::random::fuse.key,
                sounds::random::FUSE,
            ),
            (
                rosebed_assets::sounds::random::hurt.key,
                sounds::random::HURT,
            ),
        ];

        for (generated, local) in pairs {
            assert_eq!(generated, local.key);
        }
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::random::fizz;
        assert_eq!(generated.key, Sound::from(generated).key);
    }
}
