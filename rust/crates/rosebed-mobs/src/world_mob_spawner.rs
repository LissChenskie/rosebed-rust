//! Port of `src/world/mob_spawner.zig`: the MobSpawner tile entity (state,
//! spin animation and NBT round trip).
//!
//! Rust adaptations:
//! - `std.mem.Allocator` is the zero-sized [`Gpa`]; the NBT compounds of
//!   rosebed-core are owned `BTreeMap`s, so `store`/`load` free nothing.
//! - Zig's `nbt.Compound` is a by-value view; the port takes `&Compound`.
//! - `src/world/tile.zig` is not ported yet; the three helpers used here live
//!   in [`crate::shim::world::tile`] as `// PORT-STUB:`s.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{self, Compound, Tag};

use crate::shim::world::tile;
use crate::shim::{Gpa, MobResult};

pub const ID_KEY: &str = "MobSpawner";
pub const DEFAULT_MOB: &str = "Pig";
pub const MAX_MOB_NAME: usize = 32;
pub const INITIAL_DELAY: i32 = 20;
pub const IDLE_DELAY: i32 = -1;
pub const DELAY_FLOOR: i32 = 200;
pub const DELAY_SPREAD: i32 = 600;
pub const SPIN_NUMERATOR: f64 = 1000.0;
pub const SPIN_DENOMINATOR: f64 = 200.0;

fn name_buffer(name: &str) -> [u8; MAX_MOB_NAME] {
    let mut out = [0u8; MAX_MOB_NAME];
    out[..name.len()].copy_from_slice(name.as_bytes());
    out
}

#[derive(Clone, Debug)]
pub struct MobSpawner {
    pub mob: [u8; MAX_MOB_NAME],
    pub mob_length: u8,
    pub delay: i32,
    pub yaw: f64,
    pub prev_yaw: f64,
}

impl Default for MobSpawner {
    fn default() -> MobSpawner {
        MobSpawner {
            mob: name_buffer(DEFAULT_MOB),
            mob_length: DEFAULT_MOB.len() as u8,
            delay: INITIAL_DELAY,
            yaw: 0.0,
            prev_yaw: 0.0,
        }
    }
}

impl MobSpawner {
    pub fn mob_name(&self) -> &[u8] {
        &self.mob[..self.mob_length as usize]
    }

    pub fn set_mob_name(&mut self, name: &[u8]) {
        let kept = name.len().min(MAX_MOB_NAME);
        self.mob[..kept].copy_from_slice(&name[..kept]);
        self.mob_length = kept as u8;
    }

    pub fn spin(&mut self) {
        self.prev_yaw = self.yaw;
        self.yaw += SPIN_NUMERATOR / (self.delay as f64 + SPIN_DENOMINATOR);
        while self.yaw > 360.0 {
            self.yaw -= 360.0;
            self.prev_yaw -= 360.0;
        }
    }

    pub fn render_yaw(&self, partial_ticks: f64) -> f64 {
        self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks
    }
}

pub fn store(_gpa: Gpa, pos: BlockPos, state: MobSpawner) -> MobResult<Tag> {
    let mut compound: Compound = Compound::new();

    tile::header(_gpa, &mut compound, ID_KEY.as_bytes(), pos)?;
    nbt::put_duped(
        &mut compound,
        b"EntityId",
        Tag::String(state.mob_name().to_vec()),
    );
    nbt::put_duped(
        &mut compound,
        b"Delay",
        Tag::Short(state.delay.clamp(i16::MIN as i32, i16::MAX as i32) as i16),
    );

    Ok(Tag::Compound(compound))
}

pub struct Placed {
    pub pos: BlockPos,
    pub state: MobSpawner,
}

pub fn is_mob_spawner(compound: &Compound) -> bool {
    tile::is_kind(compound, ID_KEY.as_bytes())
}

fn string_field<'a>(compound: &'a Compound, key: &[u8]) -> Option<&'a [u8]> {
    match compound.get(key)? {
        Tag::String(value) => Some(value),
        _ => None,
    }
}

fn short_field(compound: &Compound, key: &[u8]) -> Option<i16> {
    match compound.get(key)? {
        Tag::Short(value) => Some(*value),
        _ => None,
    }
}

pub fn load(compound: &Compound) -> Option<Placed> {
    if !is_mob_spawner(compound) {
        return None;
    }

    let mut state: MobSpawner = MobSpawner {
        delay: short_field(compound, b"Delay")
            .map(|value| value as i32)
            .unwrap_or(INITIAL_DELAY),
        ..MobSpawner::default()
    };
    state.set_mob_name(string_field(compound, b"EntityId").unwrap_or(DEFAULT_MOB.as_bytes()));

    Some(Placed {
        pos: tile::position(compound)?,
        state,
    })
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
