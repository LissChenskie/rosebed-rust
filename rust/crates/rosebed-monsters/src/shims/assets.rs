//! PORT-STUB: minimal stand-in for `src/assets/root.zig`.
//!
//! The generated asset catalogue is not part of this checkout. Only the
//! `Sound` values the four monster files reference exist here; each is just
//! the stable key the Zig code compares against.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub key: &'static str,
}

impl Sound {
    pub const fn new(key: &'static str) -> Sound {
        Sound { key }
    }
}

pub mod sounds {
    use super::Sound;

    pub mod mob {
        use super::Sound;

        pub const CREEPER: Sound = Sound::new("mob.creeper");
        pub const CREEPERDEATH: Sound = Sound::new("mob.creeperdeath");
        pub const SKELETON: Sound = Sound::new("mob.skeleton");
        pub const SKELETONHURT: Sound = Sound::new("mob.skeletonhurt");
        pub const SPIDER: Sound = Sound::new("mob.spider");
        pub const SPIDERDEATH: Sound = Sound::new("mob.spiderdeath");
        pub const ZOMBIE: Sound = Sound::new("mob.zombie");
        pub const ZOMBIEHURT: Sound = Sound::new("mob.zombiehurt");
        pub const ZOMBIEDEATH: Sound = Sound::new("mob.zombiedeath");
    }

    pub mod random {
        use super::Sound;

        pub const EXPLODE: Sound = Sound::new("random.explode");
        pub const FIZZ: Sound = Sound::new("random.fizz");
        pub const FUSE: Sound = Sound::new("random.fuse");
        pub const HURT: Sound = Sound::new("random.hurt");
    }
}
