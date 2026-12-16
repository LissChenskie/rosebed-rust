//! PORT-STUB: stands in for the generated `assets` module (`src/assets/root.zig`)
//! that `World.zig` imports for `assets.Sound` and the `assets.sounds...` tables.
//!
//! There is no real assets crate to consolidate onto: the asset pipeline
//! (`tools/fetch_assets.zig`) is not ported. `rosebed-audio` has an `assets`
//! module, but it is itself a reduced PORT-STUB declaring only three sound
//! groups (step/grass, ambient/cave/cave, note/bd) - it is missing the fire,
//! random, note and other sounds `World.zig` names.
//!
//! `Sound` keeps the same `key` field the Zig tests read
//! (`heard.key = sound.key`); only the sounds `World.zig` names are declared.
//! The real `Sound` also carries the decoded audio handle, which nothing in
//! `World.zig` touches.

#![allow(non_upper_case_globals)]

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sound {
    pub key: &'static str,
}

pub mod sounds {
    use super::Sound;

    pub mod fire {
        use super::Sound;

        pub const ignite: Sound = Sound {
            key: "fire/ignite",
        };
    }

    pub mod random {
        use super::Sound;

        pub const fizz: Sound = Sound {
            key: "random/fizz",
        };
        pub const click: Sound = Sound {
            key: "random/click",
        };
    }

    pub mod ambient {
        pub mod cave {
            use crate::assets_shim::Sound;

            pub const cave: Sound = Sound {
                key: "ambient/cave/cave",
            };
        }
    }

    pub mod note {
        use super::Sound;

        pub const harp: Sound = Sound { key: "note/harp" };
        pub const bd: Sound = Sound {
            key: "note/bass_drum",
        };
        pub const snare: Sound = Sound { key: "note/snare" };
        pub const hat: Sound = Sound { key: "note/click" };
        pub const bassattack: Sound = Sound { key: "note/bass" };
    }
}
