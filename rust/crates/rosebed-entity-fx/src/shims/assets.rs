// PORT-STUB: `assets` package - only the sound handles referenced by the
// ported modules, with no audio backend attached.
#![allow(dead_code)]

/// PORT-STUB: `assets.Sound`.
#[derive(Clone, Copy, Debug)]
pub struct Sound {
    pub key: &'static str,
}

pub mod sounds {
    pub mod random {
        use super::super::Sound;

        /// PORT-STUB: `assets.sounds.random.splash`.
        #[allow(non_upper_case_globals)]
        pub const splash: Sound = Sound { key: "random.splash" };
    }
}
