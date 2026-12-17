//! Adapter over the generated `rosebed-assets` registry for sound descriptors.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! The entity code only passes the key around: `rosebed-animal`'s `Spec` and
//! `World::play_sound_effect` both take `rosebed-world`'s key-only [`Sound`],
//! so every constant below is the generated registry value adapted through
//! [`Sound::from_asset`]. Only the key is carried, not the generated audio
//! variants.

#![allow(non_upper_case_globals)]

pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod mob {
        pub mod ghast {
            use crate::shim::assets::Sound;

            pub const moan: Sound = Sound::from_asset(rosebed_assets::sounds::mob::ghast::moan);
            pub const scream: Sound = Sound::from_asset(rosebed_assets::sounds::mob::ghast::scream);
            pub const death: Sound = Sound::from_asset(rosebed_assets::sounds::mob::ghast::death);
            pub const charge: Sound = Sound::from_asset(rosebed_assets::sounds::mob::ghast::charge);
            pub const fireball: Sound =
                Sound::from_asset(rosebed_assets::sounds::mob::ghast::fireball);
        }

        pub mod zombiepig {
            use crate::shim::assets::Sound;

            pub const zpig: Sound = Sound::from_asset(rosebed_assets::sounds::mob::zombiepig::zpig);
            pub const zpighurt: Sound =
                Sound::from_asset(rosebed_assets::sounds::mob::zombiepig::zpighurt);
            pub const zpigdeath: Sound =
                Sound::from_asset(rosebed_assets::sounds::mob::zombiepig::zpigdeath);
            pub const zpigangry: Sound =
                Sound::from_asset(rosebed_assets::sounds::mob::zombiepig::zpigangry);
        }

        /// The generated registry keeps both entries as flat constants
        /// (`sounds::mob::slime` and `sounds::mob::slimeattack`); this module
        /// keeps the crate's `mob.slime.*` call paths working.
        pub mod slime {
            use crate::shim::assets::Sound;

            pub const slime: Sound = Sound::from_asset(rosebed_assets::sounds::mob::slime);
            pub const slimeattack: Sound =
                Sound::from_asset(rosebed_assets::sounds::mob::slimeattack);
        }

        pub mod wolf {
            use crate::shim::assets::Sound;

            pub const growl: Sound = Sound::from_asset(rosebed_assets::sounds::mob::wolf::growl);
            pub const bark: Sound = Sound::from_asset(rosebed_assets::sounds::mob::wolf::bark);
            pub const whine: Sound = Sound::from_asset(rosebed_assets::sounds::mob::wolf::whine);
            pub const panting: Sound = Sound::from_asset(rosebed_assets::sounds::mob::wolf::panting);
            pub const hurt: Sound = Sound::from_asset(rosebed_assets::sounds::mob::wolf::hurt);
            pub const death: Sound = Sound::from_asset(rosebed_assets::sounds::mob::wolf::death);
            pub const shake: Sound = Sound::from_asset(rosebed_assets::sounds::mob::wolf::shake);
        }
    }

    pub mod random {
        use crate::shim::assets::Sound;

        pub const hurt: Sound = Sound::from_asset(rosebed_assets::sounds::random::hurt);
        pub const fizz: Sound = Sound::from_asset(rosebed_assets::sounds::random::fizz);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monster_sound_keys_come_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::mob::ghast::moan.key,
            sounds::mob::ghast::moan.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::ghast::scream.key,
            sounds::mob::ghast::scream.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::ghast::death.key,
            sounds::mob::ghast::death.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::ghast::charge.key,
            sounds::mob::ghast::charge.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::ghast::fireball.key,
            sounds::mob::ghast::fireball.key
        );

        assert_eq!(
            rosebed_assets::sounds::mob::zombiepig::zpig.key,
            sounds::mob::zombiepig::zpig.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::zombiepig::zpighurt.key,
            sounds::mob::zombiepig::zpighurt.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::zombiepig::zpigdeath.key,
            sounds::mob::zombiepig::zpigdeath.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::zombiepig::zpigangry.key,
            sounds::mob::zombiepig::zpigangry.key
        );

        assert_eq!(
            rosebed_assets::sounds::mob::slime.key,
            sounds::mob::slime::slime.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::slimeattack.key,
            sounds::mob::slime::slimeattack.key
        );

        assert_eq!(
            rosebed_assets::sounds::mob::wolf::growl.key,
            sounds::mob::wolf::growl.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::wolf::bark.key,
            sounds::mob::wolf::bark.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::wolf::whine.key,
            sounds::mob::wolf::whine.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::wolf::panting.key,
            sounds::mob::wolf::panting.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::wolf::hurt.key,
            sounds::mob::wolf::hurt.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::wolf::death.key,
            sounds::mob::wolf::death.key
        );
        assert_eq!(
            rosebed_assets::sounds::mob::wolf::shake.key,
            sounds::mob::wolf::shake.key
        );

        assert_eq!(
            rosebed_assets::sounds::random::hurt.key,
            sounds::random::hurt.key
        );
        assert_eq!(
            rosebed_assets::sounds::random::fizz.key,
            sounds::random::fizz.key
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::mob::ghast::moan;
        let adapted = Sound::from(generated);
        assert_eq!(generated.key, adapted.key);
        // Only the key is carried; the audio variants stay in the registry.
        assert!(!generated.variants.is_empty());
    }
}
