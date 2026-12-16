//! PORT-STUB: stands in for the generated `assets` module (`src/assets/root.zig`).
//!
//! `Sound` is the real adapter type from `rosebed-world` (the one
//! `World::play_sound_effect` accepts). The generated asset table itself is
//! still absent from this checkout - it is produced at build time from the
//! Minecraft client jar - so the mob sound identities the ported animal
//! modules name are declared here by hand.

pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod mob {
        use super::super::Sound;

        pub const CHICKEN: Sound = Sound { key: "mob.chicken" };
        pub const CHICKEN_HURT: Sound = Sound {
            key: "mob.chickenhurt",
        };
        pub const CHICKEN_PLOP: Sound = Sound {
            key: "mob.chickenplop",
        };
        pub const COW: Sound = Sound { key: "mob.cow" };
        pub const COW_HURT: Sound = Sound { key: "mob.cowhurt" };
        pub const PIG: Sound = Sound { key: "mob.pig" };
        pub const PIG_DEATH: Sound = Sound {
            key: "mob.pigdeath",
        };
        pub const SHEEP: Sound = Sound { key: "mob.sheep" };
    }
}
