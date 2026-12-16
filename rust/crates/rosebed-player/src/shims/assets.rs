// PORT-STUB: minimal stand-in for the `assets` package.
//!
//! Only `assets.Sound` and the sounds Player.zig (and the block step sounds it
//! drags in) names are kept; the key survives, the sample data does not.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub key: &'static str,
}

pub mod sounds {
    pub mod random {
        use super::super::Sound;

        pub const HURT: Sound = Sound { key: "random.hurt" };
        pub const FIZZ: Sound = Sound { key: "random.fizz" };
    }

    pub mod step {
        use super::super::Sound;

        pub const STONE: Sound = Sound { key: "step.stone" };
        pub const WOOD: Sound = Sound { key: "step.wood" };
        pub const GRAVEL: Sound = Sound { key: "step.gravel" };
        pub const GRASS: Sound = Sound { key: "step.grass" };
        pub const CLOTH: Sound = Sound { key: "step.cloth" };
        pub const SAND: Sound = Sound { key: "step.sand" };
    }
}
