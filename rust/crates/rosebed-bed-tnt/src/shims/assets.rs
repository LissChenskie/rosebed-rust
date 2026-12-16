// PORT-STUB: stands in for the generated `assets` module (`src/assets/root.zig`)
// that `tnt.zig` imports for `assets.Sound` and `assets.sounds.random.fuse`.
// `Sound` keeps the `key` field the Zig sources read; the embedded audio bytes
// and variants are not needed by the ported files.

// The generated table keeps the Minecraft resource names (lowercase).
#![allow(non_upper_case_globals)]

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sound {
    pub key: &'static str,
}

pub mod sounds {
    pub mod random {
        use crate::shims::assets::Sound;

        pub const fuse: Sound = Sound { key: "random/fuse" };
    }
}
