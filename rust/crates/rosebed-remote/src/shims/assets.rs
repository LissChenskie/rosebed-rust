//! PORT-STUB: adapter for the generated `assets` module (`src/assets/root.zig`).
//!
//! No asset registry is ported yet: the asset pipeline is not part of this
//! checkout, and both `rosebed-block::assets` and `rosebed-world::assets_shim`
//! are themselves local stubs. This adapter reuses the world stub's
//! `assets_shim::Sound` so its values can be passed to the real
//! `World::play_sound_effect`, and names the sounds `Connection.zig` uses that
//! the world stub does not declare. Replace it with the generated asset
//! registry once the asset pipeline is ported.

pub mod sounds {
    pub mod random {
        use rosebed_world::assets_shim::Sound;

        // PORT-STUB: these three sounds have no definition outside the
        // generated asset table; only their names are known.
        pub const POP: Sound = Sound { key: "random/pop" };
        pub const EXPLODE: Sound = Sound { key: "random/explode" };
        pub const HURT: Sound = Sound { key: "random/hurt" };
    }
}
