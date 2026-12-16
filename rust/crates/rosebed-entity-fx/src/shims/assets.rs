// PORT-STUB: the generated `assets` registry (`src/assets/root.zig`) is not
// ported. `Sound` is `rosebed-world`'s asset-shim handle - the exact type
// `World.play_sound_effect` takes - and only the one sound the ported
// FishHook plays is declared.
#![allow(dead_code, non_upper_case_globals)]

pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod random {
        use rosebed_world::assets_shim::Sound;

        /// PORT-STUB: `assets.sounds.random.splash`, which
        /// `rosebed-world`'s asset shim does not declare.
        pub const splash: Sound = Sound {
            key: "random/splash",
        };
    }
}
