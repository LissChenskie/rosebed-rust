// PORT-STUB: stands in for the generated `assets` module (`src/assets/root.zig`)
// that `explosion.zig` and `interact.zig` import for `assets.Sound` and the
// `assets.sounds...` tables.
//!
//! `Sound` keeps the same `key` field the Zig tests read; only the sounds the
//! two ported files name are declared. The real `Sound` also carries the
//! decoded audio data, which nothing here touches.

#![allow(non_upper_case_globals)]

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sound {
    pub key: &'static str,
}

pub mod sounds {
    pub mod fire {
        use crate::shim::assets::Sound;

        pub const ignite: Sound = Sound { key: "fire/ignite" };
    }

    pub mod random {
        use crate::shim::assets::Sound;

        pub const explode: Sound = Sound {
            key: "random/explode",
        };
        pub const bow: Sound = Sound { key: "random/bow" };
    }
}
