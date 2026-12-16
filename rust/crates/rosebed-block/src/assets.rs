//! PORT-STUB: stands in for the generated `assets` module
//! (`src/assets/root.zig`, produced for the `fetch-assets` step) that
//! `block.zig` imports for `assets.Sound` and the `assets.sounds...` tables.
//!
//! Only the sound handles used by `StepSound.walk`/`StepSound.destroy` are
//! provided. Replace this module with the real generated asset registry once
//! the asset pipeline is ported; the real `Sound` type carries the decoded
//! audio data, not just a name.

#![allow(non_upper_case_globals)]

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Sound(pub &'static str);

pub mod sounds {
    use crate::assets::Sound;

    pub mod step {
        use crate::assets::Sound;

        pub const stone: Sound = Sound("step/stone");
        pub const wood: Sound = Sound("step/wood");
        pub const gravel: Sound = Sound("step/gravel");
        pub const grass: Sound = Sound("step/grass");
        pub const cloth: Sound = Sound("step/cloth");
        pub const sand: Sound = Sound("step/sand");
    }

    pub mod random {
        use crate::assets::Sound;

        pub const glass: Sound = Sound("random/glass");
    }
}
