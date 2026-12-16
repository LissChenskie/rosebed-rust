// PORT-STUB: stands in for the generated `assets` module (`src/assets/root.zig`).
//!
//! No asset registry is ported yet: `rosebed-block::assets` and
//! `rosebed-world::assets_shim` are both local stubs. This adapter reuses the
//! world stub's `Sound` (a key) so sounds can be passed to the real
//! `World.play_sound_effect`, and names the sounds Player.zig (and the block
//! step sounds it drags in) references. Replace it with the generated asset
//! registry once the asset pipeline is ported.

pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod random {
        pub use rosebed_world::assets_shim::sounds::random::fizz as FIZZ;

        use rosebed_world::assets_shim::Sound;

        pub const HURT: Sound = Sound { key: "random/hurt" };
    }
}

/// Adapt the `rosebed-block` step-sound handle (itself a PORT-STUB with only a
/// name) to this crate's sound adapter.
pub fn from_block(sound: rosebed_block::assets::Sound) -> Sound {
    Sound { key: sound.0 }
}
