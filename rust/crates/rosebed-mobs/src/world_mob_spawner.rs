//! Port of `src/world/mob_spawner.zig`: the MobSpawner tile entity (state,
//! spin animation and NBT round trip).
//!
//! The state type and NBT codec are the real `rosebed_world::tile_shims::
//! mob_spawner` port; this module keeps the entry points the spawner ticker
//! uses and the allocator-shaped `Gpa` parameter of the Zig original.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{Compound, Tag};

use crate::shim::{Gpa, MobResult};

pub use rosebed_world::tile_shims::mob_spawner::{MobSpawner, Placed};

pub const ID_KEY: &str = "MobSpawner";
pub const DEFAULT_MOB: &str = "Pig";
pub const MAX_MOB_NAME: usize = rosebed_world::tile_shims::mob_spawner::max_mob_name;
pub const INITIAL_DELAY: i32 = rosebed_world::tile_shims::mob_spawner::initial_delay;
pub const IDLE_DELAY: i32 = rosebed_world::tile_shims::mob_spawner::idle_delay;
pub const DELAY_FLOOR: i32 = rosebed_world::tile_shims::mob_spawner::delay_floor;
pub const DELAY_SPREAD: i32 = rosebed_world::tile_shims::mob_spawner::delay_spread;
pub const SPIN_NUMERATOR: f64 = rosebed_world::tile_shims::mob_spawner::spin_numerator;
pub const SPIN_DENOMINATOR: f64 = rosebed_world::tile_shims::mob_spawner::spin_denominator;

pub fn store(_gpa: Gpa, pos: BlockPos, state: MobSpawner) -> MobResult<Tag> {
    Ok(rosebed_world::tile_shims::mob_spawner::store(pos, &state))
}

pub fn is_mob_spawner(compound: &Compound) -> bool {
    rosebed_world::tile_shims::mob_spawner::is_mob_spawner(compound)
}

pub fn load(compound: &Compound) -> Option<Placed> {
    rosebed_world::tile_shims::mob_spawner::load(compound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::GPA;

    #[test]
    fn a_spawner_keeps_its_mob_and_its_delay_across_a_round_trip() {
        let gpa = GPA;

        let mut state: MobSpawner = MobSpawner {
            delay: 417,
            ..MobSpawner::default()
        };
        state.set_mob_name(b"Skeleton");

        let stored = store(gpa, BlockPos::new(3, 40, -7), state).unwrap();
        let Tag::Compound(compound) = &stored else {
            panic!("a spawner stores a compound");
        };

        let placed = load(compound).unwrap();
        assert_eq!(3, placed.pos.x);
        assert_eq!(40, placed.pos.y);
        assert_eq!(-7, placed.pos.z);
        assert_eq!("Skeleton".as_bytes(), placed.state.mob_name());
        assert_eq!(417, placed.state.delay);
    }

    #[test]
    fn a_spawner_nbt_that_names_no_mob_loads_as_the_pig_the_field_defaults_to() {
        use rosebed_core::world::nbt;

        let mut compound: Compound = Compound::new();
        nbt::put_duped(&mut compound, b"id", Tag::String(ID_KEY.as_bytes().to_vec()));
        nbt::put_duped(&mut compound, b"x", Tag::Int(1));
        nbt::put_duped(&mut compound, b"y", Tag::Int(2));
        nbt::put_duped(&mut compound, b"z", Tag::Int(3));

        let placed = load(&compound).unwrap();
        assert_eq!(DEFAULT_MOB.as_bytes(), placed.state.mob_name());
        assert_eq!(INITIAL_DELAY, placed.state.delay);
    }

    #[test]
    fn the_spin_winds_up_faster_the_shorter_the_fuse_and_wraps_both_angles_together() {
        let mut slow: MobSpawner = MobSpawner {
            delay: 800,
            ..MobSpawner::default()
        };
        let mut fast: MobSpawner = MobSpawner {
            delay: 0,
            ..MobSpawner::default()
        };

        slow.spin();
        fast.spin();
        assert!(fast.yaw > slow.yaw);

        let mut wrapping: MobSpawner = MobSpawner {
            delay: 0,
            yaw: 359.0,
            prev_yaw: 359.0,
            ..MobSpawner::default()
        };
        wrapping.spin();
        assert!(wrapping.yaw <= 360.0);
        assert!(
            (wrapping.yaw - wrapping.prev_yaw - SPIN_NUMERATOR / SPIN_DENOMINATOR).abs() < 1.0e-9
        );
    }
}
