//! PORT-STUB: stands in for the generated `assets` module (`src/assets/root.zig`).
//!
//! The real module is generated at build time from the Minecraft client jar,
//! which is not checked in, so only the sound identities the ported animal
//! modules refer to are represented here. `Sound` mirrors the generated
//! `pub const Sound = struct { key: []const u8, variants: []const Asset };`
//! minus the embedded audio variants, which have no Rust port yet.

/// A named sound. The `key` is the resource name the original plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sound {
    pub key: &'static str,
}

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

    pub mod random {
        use super::super::Sound;

        pub const HURT: Sound = Sound { key: "random.hurt" };
        pub const FIZZ: Sound = Sound { key: "random.fizz" };
    }
}
