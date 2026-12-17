//! Adapter over the generated `rosebed-assets` registry for `Connection.zig`'s
//! `assets` import.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`).
//!
//! The connection passes sounds to `rosebed_world::World::play_sound_effect`,
//! which takes [`Sound`] from `rosebed_world::assets_shim` (a key-only view of
//! the generated type), so this module reuses that adapter and fills its
//! constants from the generated registry. The upper-case names are the ones
//! `Connection.zig` used; each aliases the generated lower-case entry.

pub use rosebed_world::assets_shim::{Asset, IS_STUB, Sound};

pub mod sounds {
    pub mod random {
        use rosebed_world::assets_shim::Sound;

        pub const POP: Sound = Sound::from_asset(rosebed_assets::sounds::random::pop);
        pub const EXPLODE: Sound = Sound::from_asset(rosebed_assets::sounds::random::explode);
        pub const HURT: Sound = Sound::from_asset(rosebed_assets::sounds::random::hurt);
        pub const FIZZ: Sound = Sound::from_asset(rosebed_assets::sounds::random::fizz);
        pub const DRR: Sound = Sound::from_asset(rosebed_assets::sounds::random::drr);
    }

    pub mod ambient {
        pub mod weather {
            use rosebed_world::assets_shim::Sound;

            pub const THUNDER: Sound =
                Sound::from_asset(rosebed_assets::sounds::ambient::weather::thunder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_keys_come_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::random::pop.key,
            sounds::random::POP.key
        );
        assert_eq!(
            rosebed_assets::sounds::random::explode.key,
            sounds::random::EXPLODE.key
        );
        assert_eq!(
            rosebed_assets::sounds::random::hurt.key,
            sounds::random::HURT.key
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::random::pop;
        assert_eq!(generated.key, Sound::from(generated).key);
    }
}
