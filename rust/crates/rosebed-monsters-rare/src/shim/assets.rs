//! PORT-STUB: sound descriptors.
//!
//! The generated asset manifest (`src/assets/root.zig`) is not part of this
//! checkout, so `Sound` is `rosebed-world`'s adapter type - the one
//! `World::play_sound_effect` accepts, and the same type `rosebed-animal`
//! carries in its `Spec`. Only the sounds the six ported monsters name are
//! declared.

pub use rosebed_world::assets_shim::Sound;

pub mod sounds {
    pub mod mob {
        pub mod ghast {
            use crate::shim::assets::Sound;

            pub const moan: Sound = Sound { key: "mob.ghast.moan" };
            pub const scream: Sound = Sound { key: "mob.ghast.scream" };
            pub const death: Sound = Sound { key: "mob.ghast.death" };
            pub const charge: Sound = Sound { key: "mob.ghast.charge" };
            pub const fireball: Sound = Sound { key: "mob.ghast.fireball" };
        }

        pub mod zombiepig {
            use crate::shim::assets::Sound;

            pub const zpig: Sound = Sound { key: "mob.zombiepig.zpig" };
            pub const zpighurt: Sound = Sound { key: "mob.zombiepig.zpighurt" };
            pub const zpigdeath: Sound = Sound { key: "mob.zombiepig.zpigdeath" };
            pub const zpigangry: Sound = Sound { key: "mob.zombiepig.zpigangry" };
        }

        pub mod slime {
            use crate::shim::assets::Sound;

            pub const slime: Sound = Sound { key: "mob.slime" };
            pub const slimeattack: Sound = Sound { key: "mob.slimeattack" };
        }

        pub mod wolf {
            use crate::shim::assets::Sound;

            pub const growl: Sound = Sound { key: "mob.wolf.growl" };
            pub const bark: Sound = Sound { key: "mob.wolf.bark" };
            pub const whine: Sound = Sound { key: "mob.wolf.whine" };
            pub const panting: Sound = Sound { key: "mob.wolf.panting" };
            pub const hurt: Sound = Sound { key: "mob.wolf.hurt" };
            pub const death: Sound = Sound { key: "mob.wolf.death" };
            pub const shake: Sound = Sound { key: "mob.wolf.shake" };
        }
    }

    pub mod random {
        use crate::shim::assets::Sound;

        pub const hurt: Sound = Sound { key: "random.hurt" };
        pub const fizz: Sound = rosebed_world::assets_shim::sounds::random::fizz;
    }
}
