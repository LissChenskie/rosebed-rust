// PORT-STUB: Minimal extraction of the `assets` module covering exactly the
// sound handles `piston.zig` plays. The real `assets` module is generated from
// the game resources; only the two piston sounds are named here.

/// From `assets.Sound`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub key: &'static str,
}

/// From `assets.sounds`.
pub mod sounds {
    pub mod tile {
        pub mod piston {
            use crate::assets_shim::Sound;

            /// From `assets.sounds.tile.piston.out`.
            pub const OUT: Sound = Sound {
                key: "tile.piston.out",
            };
            /// From `assets.sounds.tile.piston.in`.
            pub const IN: Sound = Sound {
                key: "tile.piston.in",
            };
        }
    }
}
