//! PORT-STUB: local extension of `rosebed-world`'s asset stand-in.
//!
//! There is no real assets crate yet: the generated asset catalogue is not
//! part of this checkout. `Sound` is re-exported from `rosebed-world` so the
//! monster code and the world's sound sink speak the same type; this module
//! only adds the mob and random sound constants the four monster files name.

pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    use super::Sound;

    pub mod mob {
        use super::Sound;

        pub const CREEPER: Sound = Sound { key: "mob.creeper" };
        pub const CREEPERDEATH: Sound = Sound {
            key: "mob.creeperdeath",
        };
        pub const SKELETON: Sound = Sound {
            key: "mob.skeleton",
        };
        pub const SKELETONHURT: Sound = Sound {
            key: "mob.skeletonhurt",
        };
        pub const SPIDER: Sound = Sound { key: "mob.spider" };
        pub const SPIDERDEATH: Sound = Sound {
            key: "mob.spiderdeath",
        };
        pub const ZOMBIE: Sound = Sound { key: "mob.zombie" };
        pub const ZOMBIEHURT: Sound = Sound {
            key: "mob.zombiehurt",
        };
        pub const ZOMBIEDEATH: Sound = Sound {
            key: "mob.zombiedeath",
        };
    }

    pub mod random {
        use super::Sound;

        pub const EXPLODE: Sound = Sound {
            key: "random.explode",
        };
        pub const FIZZ: Sound = Sound { key: "random.fizz" };
        pub const FUSE: Sound = Sound { key: "random.fuse" };
        pub const HURT: Sound = Sound { key: "random.hurt" };
    }
}
