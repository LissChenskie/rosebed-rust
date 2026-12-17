//! Port of `src/world/farming.zig`.
//!
//! Crop growth, farmland wetting/drying, tilling, planting and bone meal,
//! with the exact draw order and metadata transitions of the original.

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::{self, Block, Material, Side, Sound};
use crate::shims::block_update;
use crate::shims::light;
use crate::shims::world::World;
use crate::random_tick;

const GROWTH_LIGHT_LEVEL: u8 = 9;
const GROWTH_DENOMINATOR: f32 = 100.0;
const DRY_ODDS: i32 = 5;
const TRAMPLE_ODDS: i32 = 4;
const WATER_RADIUS: i32 = 4;
const WET_METADATA: u8 = 7;

fn growth_rate(world: &World, pos: BlockPos) -> f32 {
    let mut rate: f32 = 1.0;

    let mut soil_x = pos.x - 1;
    while soil_x <= pos.x + 1 {
        let mut soil_z = pos.z - 1;
        while soil_z <= pos.z + 1 {
            let mut share: f32 = 0.0;
            if world.get_block(BlockPos::new(soil_x, pos.y - 1, soil_z)) == Block::farmland {
                share = if world.get_block_metadata(BlockPos::new(soil_x, pos.y - 1, soil_z)) > 0 {
                    3.0
                } else {
                    1.0
                };
            }
            if soil_x != pos.x || soil_z != pos.z {
                share /= 4.0;
            }
            rate += share;
            soil_z += 1;
        }
        soil_x += 1;
    }

    let west = world.get_block(pos.offset(-1, 0, 0)) == Block::crops;
    let east = world.get_block(pos.offset(1, 0, 0)) == Block::crops;
    let north = world.get_block(pos.offset(0, 0, -1)) == Block::crops;
    let south = world.get_block(pos.offset(0, 0, 1)) == Block::crops;
    let diagonal = world.get_block(pos.offset(-1, 0, -1)) == Block::crops
        || world.get_block(pos.offset(1, 0, -1)) == Block::crops
        || world.get_block(pos.offset(1, 0, 1)) == Block::crops
        || world.get_block(pos.offset(-1, 0, 1)) == Block::crops;

    if diagonal || ((west || east) && (north || south)) {
        rate /= 2.0;
    }
    rate
}

pub fn tick_crops(world: &mut World, pos: BlockPos, id: Block) {
    block_update::pop_if_unsupported(world, pos, id);
    if world.get_block(pos) != id {
        return;
    }

    if light::level_at(world, pos.offset(0, 1, 0)) < GROWTH_LIGHT_LEVEL {
        return;
    }

    let metadata = world.get_block_metadata(pos);
    if metadata >= block::CROPS_RIPE {
        return;
    }

    let bound: i32 = (GROWTH_DENOMINATOR / growth_rate(world, pos)) as i32;
    if world.rand.next_int_bound(bound) != 0 {
        return;
    }
    world.set_block_metadata_with_notify(pos, metadata + 1);
}

fn water_nearby(world: &World, pos: BlockPos) -> bool {
    let mut at_x = pos.x - WATER_RADIUS;
    while at_x <= pos.x + WATER_RADIUS {
        let mut at_y = pos.y;
        while at_y <= pos.y + 1 {
            let mut at_z = pos.z - WATER_RADIUS;
            while at_z <= pos.z + WATER_RADIUS {
                if world.get_block(BlockPos::new(at_x, at_y, at_z)).material() == Material::Water {
                    return true;
                }
                at_z += 1;
            }
            at_y += 1;
        }
        at_x += 1;
    }
    false
}

pub fn tick_farmland(world: &mut World, pos: BlockPos, _id: Block) {
    if world.rand.next_int_bound(DRY_ODDS) != 0 {
        return;
    }

    if water_nearby(world, pos) || world.can_block_be_rained_on(pos.offset(0, 1, 0)) {
        world.set_block_metadata_with_notify(pos, WET_METADATA);
        return;
    }

    let metadata = world.get_block_metadata(pos);
    if metadata > 0 {
        world.set_block_metadata_with_notify(pos, metadata - 1);
    } else if world.get_block(pos.offset(0, 1, 0)) != Block::crops {
        world.set_block_with_notify(pos, Block::dirt);
    }
}

pub fn on_farmland_neighbor_change(world: &mut World, pos: BlockPos, _id: Block) {
    if !world.get_block(pos.offset(0, 1, 0)).material().is_solid() {
        return;
    }
    world.set_block_with_notify(pos, Block::dirt);
}

pub fn trample(world: &mut World, pos: BlockPos) {
    if world.get_block(pos) != Block::farmland {
        return;
    }
    if world.rand.next_int_bound(TRAMPLE_ODDS) != 0 {
        return;
    }
    world.set_block_with_notify(pos, Block::dirt);
}

pub const BONE_MEAL_ATTEMPTS: usize = 128;
pub const BONE_MEAL_STEPS_PER: usize = 16;
const TALL_GRASS_ODDS: i32 = 10;
const DANDELION_ODDS: i32 = 3;
const TALL_GRASS_METADATA: u8 = 1;

pub fn apply_bone_meal(world: &mut World, pos: BlockPos) -> bool {
    match world.get_block(pos) {
        Block::sapling => random_tick::grow_tree(world, pos),
        Block::crops => world.set_block_metadata_with_notify(pos, block::CROPS_RIPE),
        Block::grass => scatter_over_grass(world, pos),
        _ => return false,
    }
    true
}

fn scatter_over_grass(world: &mut World, pos: BlockPos) {
    for attempt in 0..BONE_MEAL_ATTEMPTS {
        let mut at = pos.offset(0, 1, 0);
        let steps = attempt / BONE_MEAL_STEPS_PER;

        let mut wandered = true;
        let mut step: usize = 0;
        while step < steps {
            let dx = world.rand.next_int_bound(3) - 1;
            let dy = ((world.rand.next_int_bound(3) - 1) * world.rand.next_int_bound(3)) / 2;
            let dz = world.rand.next_int_bound(3) - 1;
            at = at.offset(dx, dy, dz);

            if world.get_block(at.offset(0, -1, 0)) != Block::grass {
                wandered = false;
                break;
            }
            if world.get_block(at).is_normal_cube() {
                wandered = false;
                break;
            }
            step += 1;
        }

        if !wandered {
            continue;
        }
        if world.get_block(at) != Block::air {
            continue;
        }

        if world.rand.next_int_bound(TALL_GRASS_ODDS) != 0 {
            world.set_block_and_metadata_with_notify(at, Block::tall_grass, TALL_GRASS_METADATA);
        } else if world.rand.next_int_bound(DANDELION_ODDS) != 0 {
            world.set_block_with_notify(at, Block::dandelion);
        } else {
            world.set_block_with_notify(at, Block::rose);
        }
    }
}

pub fn till(world: &mut World, pos: BlockPos, face: Side) -> bool {
    let target = world.get_block(pos);
    let tillable = target == Block::dirt
        || (target == Block::grass
            && face != Side::Down
            && world.get_block(pos.offset(0, 1, 0)) == Block::air);
    if !tillable {
        return false;
    }

    let step_sound = Block::farmland.step_sound();
    world.play_sound_effect(
        pos.center(),
        Sound::new(step_sound.walk().0),
        (step_sound.volume() + 1.0) / 2.0,
        step_sound.pitch() * 0.8,
    );
    world.set_block_with_notify(pos, Block::farmland);
    true
}

pub fn plant(world: &mut World, pos: BlockPos, face: Side) -> bool {
    if face != Side::Up {
        return false;
    }
    if world.get_block(pos) != Block::farmland {
        return false;
    }
    if world.get_block(pos.offset(0, 1, 0)) != Block::air {
        return false;
    }

    world.set_block_and_metadata_with_notify(pos.offset(0, 1, 0), Block::crops, 0);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::chunk::WIDTH;
    use crate::shims::testing;

    fn at(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::new(x, y, z)
    }

    fn assert_rate(expected: f32, actual: f32) {
        assert!(
            (expected - actual).abs() < 1.0e-6,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn crops_ripen_fastest_on_watered_soil_and_slow_down_when_they_crowd_each_other() {
        let mut w = testing::flat_world(12);

        w.set_block(at(8, 11, 8), Block::farmland);
        w.set_block(at(8, 12, 8), Block::crops);
        assert_rate(2.0, growth_rate(&w, at(8, 12, 8)));

        w.set_block_metadata(at(8, 11, 8), WET_METADATA);
        assert_rate(4.0, growth_rate(&w, at(8, 12, 8)));

        w.set_block(at(9, 11, 8), Block::farmland);
        assert_rate(4.25, growth_rate(&w, at(8, 12, 8)));

        w.set_block(at(9, 12, 8), Block::crops);
        w.set_block(at(8, 12, 9), Block::crops);
        assert_rate(2.125, growth_rate(&w, at(8, 12, 8)));
    }

    #[test]
    fn a_crop_steps_up_one_stage_at_a_time_and_stops_when_it_is_ripe() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::farmland);
        w.set_block(at(8, 12, 8), Block::crops);
        light::relight_chunk(&mut w, 0, 0);

        let mut grown = false;
        for _ in 0..4000 {
            tick_crops(&mut w, at(8, 12, 8), Block::crops);
            if w.get_block_metadata(at(8, 12, 8)) > 0 {
                grown = true;
                break;
            }
        }
        assert!(grown);
        assert_eq!(1, w.get_block_metadata(at(8, 12, 8)));

        w.set_block_metadata(at(8, 12, 8), block::CROPS_RIPE);
        for _ in 0..100 {
            tick_crops(&mut w, at(8, 12, 8), Block::crops);
        }
        assert_eq!(block::CROPS_RIPE, w.get_block_metadata(at(8, 12, 8)));
    }

    #[test]
    fn a_crop_in_the_dark_never_grows() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::farmland);
        w.set_block(at(8, 12, 8), Block::crops);
        w.set_block(at(8, 13, 8), Block::stone);
        light::relight_chunk(&mut w, 0, 0);

        for _ in 0..2000 {
            tick_crops(&mut w, at(8, 12, 8), Block::crops);
        }
        assert_eq!(0, w.get_block_metadata(at(8, 12, 8)));
    }

    #[test]
    fn farmland_soaks_up_nearby_water_and_dries_back_to_dirt_without_it() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::farmland);
        w.set_block(at(12, 11, 8), Block::stationary_water);

        for _ in 0..200 {
            tick_farmland(&mut w, at(8, 11, 8), Block::farmland);
        }
        assert_eq!(WET_METADATA, w.get_block_metadata(at(8, 11, 8)));

        w.set_block(at(12, 11, 8), Block::air);
        for _ in 0..2000 {
            tick_farmland(&mut w, at(8, 11, 8), Block::farmland);
        }
        assert_eq!(Block::dirt, w.get_block(at(8, 11, 8)));
    }

    #[test]
    fn rain_wets_farmland_that_can_see_the_sky() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::farmland);
        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_climate(8, 8, 0.8, 0.5);
        w.weather.raining = true;
        w.weather.rain_strength = 1.0;
        w.weather.prev_rain_strength = 1.0;

        let mut soaked = false;
        for _ in 0..200 {
            tick_farmland(&mut w, at(8, 11, 8), Block::farmland);
            if w.get_block_metadata(at(8, 11, 8)) == WET_METADATA {
                soaked = true;
                break;
            }
        }
        assert!(soaked);
    }

    #[test]
    fn tilling_is_heard_as_farmlands_own_footfall() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::dirt);

        let heard = testing::HeardSound::handle();
        w.sound_sink = Some(Box::new(testing::HeardSound::sink(&heard)));

        assert!(till(&mut w, at(8, 11, 8), Side::Up));

        let step_sound = Block::farmland.step_sound();
        assert_eq!(step_sound.walk().0, heard.borrow().key);
        assert!((heard.borrow().volume - (step_sound.volume() + 1.0) / 2.0).abs() < 1.0e-6);
        assert!((heard.borrow().pitch - step_sound.pitch() * 0.8).abs() < 1.0e-6);
    }

    #[test]
    fn a_hoe_tills_dirt_from_any_side_but_only_bare_grass() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::dirt);
        w.set_block(at(9, 11, 8), Block::grass);
        w.set_block(at(10, 11, 8), Block::grass);
        w.set_block(at(10, 12, 8), Block::stone);
        w.set_block(at(11, 11, 8), Block::stone);

        assert!(till(&mut w, at(8, 11, 8), Side::Down));
        assert_eq!(Block::farmland, w.get_block(at(8, 11, 8)));

        assert!(till(&mut w, at(9, 11, 8), Side::Up));
        assert_eq!(Block::farmland, w.get_block(at(9, 11, 8)));

        assert!(!till(&mut w, at(10, 11, 8), Side::Up));
        assert!(!till(&mut w, at(11, 11, 8), Side::Up));
    }

    #[test]
    fn seeds_only_go_into_the_top_of_farmland() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::farmland);
        w.set_block(at(9, 11, 8), Block::dirt);

        assert!(!plant(&mut w, at(8, 11, 8), Side::North));
        assert!(!plant(&mut w, at(9, 11, 8), Side::Up));

        assert!(plant(&mut w, at(8, 11, 8), Side::Up));
        assert_eq!(Block::crops, w.get_block(at(8, 12, 8)));
        assert_eq!(0, w.get_block_metadata(at(8, 12, 8)));

        assert!(!plant(&mut w, at(8, 11, 8), Side::Up));
    }

    fn bone_meal_world() -> World {
        let mut w = testing::flat_world(2);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..WIDTH as u32 {
                for z in 0..WIDTH as u32 {
                    chunk.set_block(x, 1, z, Block::grass);
                }
            }
        }
        light::relight_chunk(&mut w, 0, 0);
        w
    }

    #[test]
    fn bone_meal_ripens_a_crop_in_one_go() {
        let mut w = bone_meal_world();

        w.set_block(at(8, 1, 8), Block::farmland);
        w.set_block_and_metadata_with_notify(at(8, 2, 8), Block::crops, 2);

        assert!(apply_bone_meal(&mut w, at(8, 2, 8)));
        assert_eq!(block::CROPS_RIPE, w.get_block_metadata(at(8, 2, 8)));
    }

    #[test]
    fn bone_meal_turns_a_sapling_into_a_tree() {
        let mut w = bone_meal_world();

        w.set_block(at(8, 1, 8), Block::dirt);
        w.set_block_with_notify(at(8, 2, 8), Block::sapling);

        let mut grown = false;
        for _ in 0..64 {
            w.set_block(at(8, 2, 8), Block::sapling);
            w.set_block_metadata(at(8, 2, 8), 0);
            assert!(apply_bone_meal(&mut w, at(8, 2, 8)));
            if w.get_block(at(8, 2, 8)) == Block::log {
                grown = true;
                break;
            }
        }
        assert!(grown);
    }

    #[test]
    fn bone_meal_on_a_grass_block_scatters_tall_grass_and_flowers_over_it() {
        let mut w = bone_meal_world();

        assert!(apply_bone_meal(&mut w, at(8, 1, 8)));

        let mut tall_grass: usize = 0;
        let mut flowers: usize = 0;
        let chunk = w.get_chunk(0, 0).unwrap();
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                match chunk.get_block(x, 2, z) {
                    Block::tall_grass => tall_grass += 1,
                    Block::dandelion | Block::rose => flowers += 1,
                    _ => {}
                }
            }
        }

        assert!(tall_grass > 0);
        assert!(tall_grass > flowers);
    }

    #[test]
    fn the_scatter_never_plants_on_anything_but_grass_nor_into_a_filled_cell() {
        let mut w = bone_meal_world();

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..WIDTH as u32 {
                for z in 0..WIDTH as u32 {
                    if x % 2 != 0 {
                        chunk.set_block(x, 1, z, Block::stone);
                    }
                }
            }
            chunk.set_block(10, 2, 8, Block::cobblestone);
        }
        light::relight_chunk(&mut w, 0, 0);

        assert!(!apply_bone_meal(&mut w, at(9, 1, 8)));
        assert!(apply_bone_meal(&mut w, at(8, 1, 8)));

        assert_eq!(Block::cobblestone, w.get_block(at(10, 2, 8)));
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                if x % 2 == 0 {
                    continue;
                }
                assert_eq!(Block::air, w.get_chunk(0, 0).unwrap().get_block(x, 2, z));
            }
        }
    }
}
