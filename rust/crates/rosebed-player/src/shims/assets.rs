//! Adapter over the generated `rosebed-assets` registry.
//!
//! `rosebed-assets` embeds `rust/assets/` and generates the same nested module
//! tree the Zig build wrote to `src/assets/root.zig`, including the grouped
//! `sounds.<group>.<name>` entries of type [`rosebed_assets::Sound`]
//! (`Sound { key, variants }`). The real [`Asset`] registry is re-exported
//! alongside [`IS_STUB`].
//!
//! `Player.zig` hands sounds to `World.play_sound_effect`, whose
//! `SoundSink` callback still speaks the key-only
//! [`rosebed_world::assets_shim::Sound`] shape. [`Sound`] stays that adapter
//! type, and every constant below is filled from the generated registry
//! instead of a hand-written key. Only the key crosses this boundary; the
//! generated audio variants stay available through `rosebed-assets` itself.

pub use rosebed_assets::{Asset, IS_STUB};
pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod random {
        use crate::shims::assets::Sound;

        /// `newsound/random/fizz.ogg`.
        pub const FIZZ: Sound = Sound::from_asset(rosebed_assets::sounds::random::fizz);
        /// `newsound/random/hurt.ogg`.
        pub const HURT: Sound = Sound::from_asset(rosebed_assets::sounds::random::hurt);
    }
}

/// Adapt the `rosebed-block` step-sound handle (a key-only wrapper over the
/// generated registry) to this crate's sound adapter.
pub fn from_block(sound: rosebed_block::assets::Sound) -> Sound {
    Sound::from_asset(rosebed_assets::Sound::new(sound.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_keys_come_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::random::fizz.key,
            sounds::random::FIZZ.key
        );
        assert_eq!(
            rosebed_assets::sounds::random::hurt.key,
            sounds::random::HURT.key
        );
    }

    #[test]
    fn block_step_sounds_keep_their_generated_key() {
        let step = rosebed_block::assets::sounds::step::stone;
        assert_eq!(rosebed_assets::sounds::step::stone.key, from_block(step).key);
    }
}
