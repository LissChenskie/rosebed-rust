//! PORT-STUB: `assets` (the generated asset manifest of the Zig build).
//!
//! Only the sound descriptors the six ported monsters name are extracted.
//! The real manifest also embeds the sound bytes and their variants; here a
//! sound is reduced to the key tests and logs inspect.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub key: &'static str,
}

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
        pub const fizz: Sound = Sound { key: "random.fizz" };
    }
}
