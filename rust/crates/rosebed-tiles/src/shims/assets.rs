//! PORT-STUB: stands in for the generated `assets` module that `note.zig`
//! imports for `assets.Sound` and the `assets.sounds.note` table.
//!
//! `Sound` keeps the `key` field; the real type also carries the decoded audio
//! handle, which nothing in the tile modules touches. Only the note sounds are
//! declared, and their keys are placeholders: no carried-over test reads them.

#![allow(non_upper_case_globals)]

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sound {
    pub key: &'static str,
}

pub mod sounds {
    use super::Sound;

    pub mod note {
        use super::Sound;

        pub const harp: Sound = Sound { key: "note/harp" };
        pub const bd: Sound = Sound {
            key: "note/bass_drum",
        };
        pub const snare: Sound = Sound { key: "note/snare" };
        pub const hat: Sound = Sound { key: "note/click" };
        pub const bassattack: Sound = Sound {
            key: "note/bass",
        };
    }
}
