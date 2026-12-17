//! Port of `src/world/random_tick.zig`.
//!
//! The random-tick handlers for grass, saplings, stalks, mushrooms and the
//! melting blocks, with the exact draw order and metadata transitions of the
//! original.

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::Block;
use crate::shims::block_update;
use crate::shims::chunk::WIDTH;
use crate::shims::decorate;
use crate::shims::light;
use crate::shims::world::World;

const GRASS_DEATH_LIGHT: u8 = 4;
const GRASS_DEATH_OPACITY: u8 = 2;
const GRASS_DEATH_ODDS: i32 = 4;
const GRASS_SPREAD_LIGHT: u8 = 9;
const GRASS_SEED_LIGHT: u8 = 4;

pub fn tick_grass(world: &mut World, pos: BlockPos, _id: Block) {
    let above = pos.offset(0, 1, 0);
    let overhead = light::level_at(world, above);

    if overhead < GRASS_DEATH_LIGHT && light::opacity(world.get_block(above)) > GRASS_DEATH_OPACITY {
        if world.rand.next_int_bound(GRASS_DEATH_ODDS) != 0 {
            return;
        }
        world.set_block_with_notify(pos, Block::dirt);
        return;
    }
    if overhead < GRASS_SPREAD_LIGHT {
        return;
    }

    let seed = BlockPos::new(
        pos.x + world.rand.next_int_bound(3) - 1,
        pos.y + world.rand.next_int_bound(5) - 3,
        pos.z + world.rand.next_int_bound(3) - 1,
    );
    let over_seed = seed.offset(0, 1, 0);
    if world.get_block(seed) != Block::dirt {
        return;
    }
    if light::level_at(world, over_seed) < GRASS_SEED_LIGHT {
        return;
    }
    if light::opacity(world.get_block(over_seed)) > GRASS_DEATH_OPACITY {
        return;
    }
    world.set_block_with_notify(seed, Block::grass);
}

const SAPLING_KIND_MASK: u8 = 3;
const SAPLING_READY: u8 = 8;
const SAPLING_GROWTH_LIGHT: u8 = 9;
const SAPLING_GROWTH_ODDS: i32 = 30;
const SAPLING_SPRUCE: u8 = 1;
const SAPLING_BIRCH: u8 = 2;
const BIG_TREE_ODDS: i32 = 10;

pub fn tick_sapling(world: &mut World, pos: BlockPos, id: Block) {
    tick_plant(world, pos, id);
    if world.get_block(pos) != id {
        return;
    }

    if light::level_at(world, pos.offset(0, 1, 0)) < SAPLING_GROWTH_LIGHT {
        return;
    }
    if world.rand.next_int_bound(SAPLING_GROWTH_ODDS) != 0 {
        return;
    }

    let metadata = world.get_block_metadata(pos);
    if metadata & SAPLING_READY == 0 {
        world.set_block_metadata_with_notify(pos, metadata | SAPLING_READY);
        return;
    }
    grow_tree(world, pos);
}

pub fn grow_tree(world: &mut World, pos: BlockPos) {
    let kind = world.get_block_metadata(pos) & SAPLING_KIND_MASK;
    world.set_block(pos, Block::air);

    let grown = match kind {
        SAPLING_SPRUCE => decorate::generate_spruce_tree(world, pos),
        SAPLING_BIRCH => decorate::generate_birch_tree(world, pos.x, pos.y, pos.z),
        _ => {
            if world.rand.next_int_bound(BIG_TREE_ODDS) == 0 {
                decorate::generate_big_tree(world, pos.x, pos.y, pos.z)
            } else {
                decorate::generate_tree(world, pos.x, pos.y, pos.z)
            }
        }
    };

    if !grown {
        world.set_block(pos, Block::sapling);
        world.set_block_metadata(pos, kind);
        return;
    }
    mark_tree_columns(world, pos);
}

fn mark_tree_columns(world: &mut World, pos: BlockPos) {
    let width = WIDTH as i32;
    let half = width / 2;
    let chunk_x = pos.x.div_euclid(width);
    let chunk_z = pos.z.div_euclid(width);

    for dx in -1..=1 {
        for dz in -1..=1 {
            world.mark_changed(BlockPos::new(
                (chunk_x + dx) * width + half,
                pos.y,
                (chunk_z + dz) * width + half,
            ));
        }
    }
}

const STALK_MAX_HEIGHT: i32 = 3;
pub const STALK_RIPE: u8 = 15;

pub fn tick_stalk(world: &mut World, pos: BlockPos, id: Block) {
    let above = pos.offset(0, 1, 0);
    if world.get_block(above) != Block::air {
        return;
    }

    let mut height: i32 = 1;
    while world.get_block(pos.offset(0, -height, 0)) == id {
        height += 1;
    }
    if height >= STALK_MAX_HEIGHT {
        return;
    }

    let metadata = world.get_block_metadata(pos);
    if metadata != STALK_RIPE {
        world.set_block_metadata_with_notify(pos, metadata + 1);
        return;
    }
    world.set_block_with_notify(above, id);
    world.set_block_metadata_with_notify(pos, 0);
}

const MUSHROOM_SPREAD_ODDS: i32 = 100;
const MUSHROOM_DISCARDED_DRAWS: usize = 2;

pub fn tick_mushroom(world: &mut World, pos: BlockPos, id: Block) {
    if world.rand.next_int_bound(MUSHROOM_SPREAD_ODDS) != 0 {
        return;
    }

    let to = BlockPos::new(
        pos.x + world.rand.next_int_bound(3) - 1,
        pos.y + world.rand.next_int_bound(2) - world.rand.next_int_bound(2),
        pos.z + world.rand.next_int_bound(3) - 1,
    );
    if world.get_block(to) != Block::air {
        return;
    }
    if !block_update::can_stay_at(world, to, id) {
        return;
    }

    for _ in 0..MUSHROOM_DISCARDED_DRAWS {
        let _ = world.rand.next_int_bound(3);
    }
    world.set_block_with_notify(to, id);
}

const MELT_LIGHT: u8 = 11;

fn melt_into(world: &mut World, pos: BlockPos, id: Block, becomes: Block) {
    if let Some(stack) = id.drop(world.get_block_metadata(pos), &mut world.rand) {
        world.dropped.push(crate::shims::world::DroppedBlock { pos, stack });
    }
    world.set_block_with_notify(pos, becomes);
}

pub fn melt_ice(world: &mut World, pos: BlockPos, id: Block) {
    if world.get_block_light(pos) <= MELT_LIGHT - light::opacity(Block::ice) {
        return;
    }
    melt_into(world, pos, id, Block::stationary_water);
}

pub fn melt_snow(world: &mut World, pos: BlockPos, id: Block) {
    if world.get_block_light(pos) <= MELT_LIGHT {
        return;
    }
    melt_into(world, pos, id, Block::air);
}

/// `pub const tickPlant = block_update.popIfUnsupported;` in the original.
pub fn tick_plant(world: &mut World, pos: BlockPos, id: Block) {
    block_update::pop_if_unsupported(world, pos, id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::block;
    use crate::shims::testing;
    use rosebed_core::world::java_random::JavaRandom;

    fn at(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::new(x, y, z)
    }

    #[test]
    fn grass_in_the_dark_under_a_solid_block_turns_back_to_dirt() {
        let mut w = testing::flat_world(1);

        w.set_block(at(8, 1, 8), Block::grass);
        w.set_block(at(8, 2, 8), Block::stone);
        light::relight_chunk(&mut w, 0, 0);

        let mut rolls: usize = 0;
        while rolls < 64 && w.get_block(at(8, 1, 8)) == Block::grass {
            tick_grass(&mut w, at(8, 1, 8), Block::grass);
            rolls += 1;
        }
        assert_eq!(Block::dirt, w.get_block(at(8, 1, 8)));
    }

    #[test]
    fn lit_grass_seeds_the_dirt_around_it() {
        let mut w = testing::flat_world(1);

        let mut x: i32 = 6;
        while x <= 10 {
            let mut z: i32 = 6;
            while z <= 10 {
                w.set_block(at(x, 1, z), Block::dirt);
                z += 1;
            }
            x += 1;
        }
        w.set_block(at(8, 1, 8), Block::grass);
        light::relight_chunk(&mut w, 0, 0);

        for _ in 0..256 {
            tick_grass(&mut w, at(8, 1, 8), Block::grass);
        }

        let mut spread: usize = 0;
        x = 6;
        while x <= 10 {
            let mut z: i32 = 6;
            while z <= 10 {
                if w.get_block(at(x, 1, z)) == Block::grass {
                    spread += 1;
                }
                z += 1;
            }
            x += 1;
        }
        assert!(spread > 1);
    }

    #[test]
    fn grass_never_seeds_dirt_that_is_roofed_over() {
        let mut w = testing::flat_world(1);

        w.set_block(at(8, 1, 8), Block::grass);
        w.set_block(at(9, 1, 8), Block::dirt);
        w.set_block(at(9, 2, 8), Block::stone);
        light::relight_chunk(&mut w, 0, 0);

        for _ in 0..256 {
            tick_grass(&mut w, at(8, 1, 8), Block::grass);
        }
        assert_eq!(Block::dirt, w.get_block(at(9, 1, 8)));
    }

    fn sapling_world() -> World {
        let mut w = testing::flat_world(3);

        w.set_block(at(8, 1, 8), Block::dirt);
        w.set_block_with_notify(at(8, 2, 8), Block::sapling);
        light::relight_chunk(&mut w, 0, 0);
        w
    }

    #[test]
    fn an_armed_sapling_grows_into_a_tree() {
        let mut w = sapling_world();

        w.set_block_metadata_with_notify(at(8, 2, 8), SAPLING_READY);

        let mut ticks: usize = 0;
        while ticks < 4096 && w.get_block(at(8, 2, 8)) == Block::sapling {
            tick_sapling(&mut w, at(8, 2, 8), Block::sapling);
            ticks += 1;
        }
        assert_eq!(Block::log, w.get_block(at(8, 2, 8)));

        let mut leaves: usize = 0;
        for x in 0..16u32 {
            for z in 0..16u32 {
                let mut y: u32 = 0;
                while y < 32 {
                    if w.get_chunk(0, 0).unwrap().get_block(x, y, z) == Block::leaves {
                        leaves += 1;
                    }
                    y += 1;
                }
            }
        }
        assert!(leaves > 0);
    }

    #[test]
    fn a_grown_tree_tells_the_world_about_every_column_it_could_have_reached() {
        let mut w = sapling_world();

        w.set_block_metadata_with_notify(at(8, 2, 8), SAPLING_READY);
        w.changed.clear();

        let mut ticks: usize = 0;
        while ticks < 4096 && w.get_block(at(8, 2, 8)) == Block::sapling {
            tick_sapling(&mut w, at(8, 2, 8), Block::sapling);
            ticks += 1;
        }
        assert_eq!(Block::log, w.get_block(at(8, 2, 8)));

        let mut columns = [[false; 3]; 3];
        for at in &w.changed {
            let dx = at.x.div_euclid(WIDTH as i32) + 1;
            let dz = at.z.div_euclid(WIDTH as i32) + 1;
            if !(0..=2).contains(&dx) || !(0..=2).contains(&dz) {
                continue;
            }
            columns[dx as usize][dz as usize] = true;
        }
        for row in columns {
            for seen in row {
                assert!(seen);
            }
        }
    }

    #[test]
    fn a_sapling_with_no_room_over_its_head_stays_a_sapling_keeping_the_kind_it_was() {
        let mut w = testing::flat_world(1);

        w.set_block(at(8, 125, 8), Block::dirt);
        w.set_block_and_metadata_with_notify(at(8, 126, 8), Block::sapling, SAPLING_READY | SAPLING_BIRCH);
        light::relight_chunk(&mut w, 0, 0);

        for _ in 0..256 {
            tick_sapling(&mut w, at(8, 126, 8), Block::sapling);
        }
        assert_eq!(Block::sapling, w.get_block(at(8, 126, 8)));
        assert_eq!(SAPLING_BIRCH, w.get_block_metadata(at(8, 126, 8)) & SAPLING_KIND_MASK);
    }

    #[test]
    fn a_sapling_lit_to_exactly_eight_holds_its_ground_without_growing() {
        let mut w = roofed_world(1, 6);

        w.set_block(at(8, 1, 8), Block::dirt);
        w.set_block_and_metadata_with_notify(at(8, 2, 8), Block::sapling, SAPLING_READY);
        light::relight_chunk(&mut w, 0, 0);
        w.set_block_light(at(8, 2, 8), 8);
        w.set_block_light(at(8, 3, 8), 8);

        for _ in 0..1024 {
            tick_sapling(&mut w, at(8, 2, 8), Block::sapling);
        }
        assert_eq!(Block::sapling, w.get_block(at(8, 2, 8)));
    }

    fn roofed_world(floor_height: u32, roof_y: u32) -> World {
        let mut w = testing::flat_world(floor_height);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..WIDTH as u32 {
                for z in 0..WIDTH as u32 {
                    chunk.set_block(x, roof_y, z, Block::stone);
                }
            }
        }
        w
    }

    fn stalk_world(id: Block, footing: Block) -> World {
        let mut w = testing::flat_world(1);

        w.set_block(at(8, 1, 8), footing);
        if id == Block::reed {
            w.set_block(at(7, 1, 8), Block::stationary_water);
        }
        w.set_block(at(8, 2, 8), id);
        w
    }

    #[test]
    fn a_cactus_ripens_through_its_metadata_and_then_puts_up_a_new_block() {
        let mut w = stalk_world(Block::cactus, Block::sand);

        let mut ticks: usize = 0;
        while ticks <= STALK_RIPE as usize {
            assert_eq!(ticks as u8, w.get_block_metadata(at(8, 2, 8)));
            assert_eq!(Block::air, w.get_block(at(8, 3, 8)));
            tick_stalk(&mut w, at(8, 2, 8), Block::cactus);
            ticks += 1;
        }
        assert_eq!(Block::cactus, w.get_block(at(8, 3, 8)));
        assert_eq!(0, w.get_block_metadata(at(8, 2, 8)));
    }

    #[test]
    fn a_stalk_stops_at_three_blocks_tall() {
        let mut w = stalk_world(Block::cactus, Block::sand);

        w.set_block(at(8, 3, 8), Block::cactus);
        w.set_block(at(8, 4, 8), Block::cactus);
        w.set_block_metadata(at(8, 4, 8), STALK_RIPE);

        for _ in 0..64 {
            tick_stalk(&mut w, at(8, 4, 8), Block::cactus);
        }
        assert_eq!(Block::air, w.get_block(at(8, 5, 8)));
        assert_eq!(STALK_RIPE, w.get_block_metadata(at(8, 4, 8)));
    }

    fn mushroom_world() -> World {
        let mut w = roofed_world(3, 8);

        w.set_block(at(8, 3, 8), Block::mushroom_brown);
        light::relight_chunk(&mut w, 0, 0);
        w
    }

    fn spread_next_to(world: &World, pos: BlockPos, id: Block) -> bool {
        let mut x = pos.x - 1;
        while x <= pos.x + 1 {
            let mut z = pos.z - 1;
            while z <= pos.z + 1 {
                if x == pos.x && z == pos.z {
                    z += 1;
                    continue;
                }
                if world.get_block(at(x, pos.y, z)) == id {
                    return true;
                }
                z += 1;
            }
            x += 1;
        }
        false
    }

    /// rosebed-core's `JavaRandom` keeps its seed private; replaying draws on
    /// two clones compares the same state the Zig test compares by seed.
    fn assert_same_rng(expected: &JavaRandom, actual: &JavaRandom) {
        let mut expected = expected.clone();
        let mut actual = actual.clone();
        for _ in 0..4 {
            assert_eq!(expected.next_int(), actual.next_int());
        }
    }

    #[test]
    fn a_spreading_mushroom_draws_the_two_offsets_block_mushroom_discards() {
        let mut w = mushroom_world();

        let mut spread = false;
        let mut ticks: usize = 0;
        while ticks < 4096 && !spread {
            let expected = w.rand.clone();
            tick_mushroom(&mut w, at(8, 3, 8), Block::mushroom_brown);
            ticks += 1;
            if !spread_next_to(&w, at(8, 3, 8), Block::mushroom_brown) {
                continue;
            }

            let mut expected = expected;
            let _ = expected.next_int_bound(MUSHROOM_SPREAD_ODDS);
            let _ = expected.next_int_bound(3);
            let _ = expected.next_int_bound(2);
            let _ = expected.next_int_bound(2);
            let _ = expected.next_int_bound(3);
            for _ in 0..MUSHROOM_DISCARDED_DRAWS {
                let _ = expected.next_int_bound(3);
            }
            assert_same_rng(&expected, &w.rand);
            spread = true;
        }
        assert!(spread);
    }

    #[test]
    fn ice_melts_into_still_water_once_the_block_light_passes_eight() {
        let mut w = testing::flat_world(1);

        w.set_block(at(8, 1, 8), Block::ice);
        w.set_block_light(at(8, 1, 8), 8);
        melt_ice(&mut w, at(8, 1, 8), Block::ice);
        assert_eq!(Block::ice, w.get_block(at(8, 1, 8)));

        w.set_block_light(at(8, 1, 8), 9);
        melt_ice(&mut w, at(8, 1, 8), Block::ice);
        assert_eq!(Block::stationary_water, w.get_block(at(8, 1, 8)));
        assert_eq!(0, w.dropped.len());
    }

    #[test]
    fn a_snow_layer_melts_away_leaving_nothing_behind() {
        let mut w = testing::flat_world(1);

        w.set_block(at(8, 1, 8), Block::snow_layer);
        w.set_block_light(at(8, 1, 8), 11);
        melt_snow(&mut w, at(8, 1, 8), Block::snow_layer);
        assert_eq!(Block::snow_layer, w.get_block(at(8, 1, 8)));

        w.set_block_light(at(8, 1, 8), 12);
        melt_snow(&mut w, at(8, 1, 8), Block::snow_layer);
        assert_eq!(Block::air, w.get_block(at(8, 1, 8)));
        assert_eq!(0, w.dropped.len());
    }

    #[test]
    fn a_melting_snow_block_leaves_its_four_snowballs() {
        let mut w = testing::flat_world(1);

        w.set_block(at(8, 1, 8), Block::snow_block);
        w.set_block_light(at(8, 1, 8), 12);
        melt_snow(&mut w, at(8, 1, 8), Block::snow_block);

        assert_eq!(Block::air, w.get_block(at(8, 1, 8)));
        assert_eq!(1, w.dropped.len());
        assert_eq!(block::Id::Item(block::Item::snowball), w.dropped[0].stack.id);
        assert_eq!(4, w.dropped[0].stack.count);
    }

    #[test]
    fn the_worlds_own_random_tick_seam_grows_grass_over_a_dirt_field() {
        let mut w = testing::flat_world(2);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..WIDTH as u32 {
                for z in 0..WIDTH as u32 {
                    chunk.set_block(x, 1, z, Block::dirt);
                }
            }
        }
        w.set_block(at(8, 1, 8), Block::grass);
        light::relight_chunk(&mut w, 0, 0);

        for _ in 0..512 {
            w.tick_random_blocks(0, 0);
        }

        let mut grass: usize = 0;
        {
            let chunk = w.get_chunk(0, 0).unwrap();
            for x in 0..WIDTH as u32 {
                for z in 0..WIDTH as u32 {
                    if chunk.get_block(x, 1, z) == Block::grass {
                        grass += 1;
                    }
                }
            }
        }
        assert!(grass > 1);
    }

    #[test]
    fn the_random_tick_registry_reaches_every_block_that_grows_or_melts() {
        for id in [
            Block::grass,
            Block::sapling,
            Block::cactus,
            Block::reed,
            Block::mushroom_brown,
            Block::mushroom_red,
            Block::dandelion,
            Block::rose,
            Block::tall_grass,
            Block::dead_bush,
            Block::ice,
            Block::snow_layer,
            Block::snow_block,
            Block::crops,
            Block::farmland,
            Block::locked_chest,
        ] {
            assert!(block::behavior_def(id).on_random_tick.is_some(), "{id:?}");
        }
        assert!(block::behavior_def(Block::stone).on_random_tick.is_none());
        assert!(block::behavior_def(Block::dirt).on_random_tick.is_none());
    }
}
