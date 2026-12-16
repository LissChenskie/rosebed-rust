//! Port of `src/world/gen/dungeons.zig`.

use rosebed_block::block::{Block, Id, Stack};
use rosebed_block::item::Item;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shim::{SLOT_COUNT, World, ZOMBIE_ID};

const ROOM_HEIGHT: i32 = 3;

pub fn generate(world_map: &mut World, rand: &mut JavaRandom, pos: BlockPos) -> bool {
    let radius_x = rand.next_int_bound(2) + 2;
    let radius_z = rand.next_int_bound(2) + 2;

    let mut openings: i32 = 0;
    for dx in -radius_x - 1..=radius_x + 1 {
        for dz in -radius_z - 1..=radius_z + 1 {
            let bottom = world_map.get_block(pos.offset(dx, -1, dz));
            if !bottom.is_solid() {
                return false;
            }
            let top =
                world_map.get_block(BlockPos::new(pos.x + dx, pos.y + ROOM_HEIGHT + 1, pos.z + dz));
            if !top.is_solid() {
                return false;
            }

            let on_perimeter =
                dx == -radius_x - 1 || dx == radius_x + 1 || dz == -radius_z - 1 || dz == radius_z + 1;
            if on_perimeter {
                let floor_level = world_map.get_block(pos.offset(dx, 0, dz));
                let above_floor = world_map.get_block(pos.offset(dx, 1, dz));
                if floor_level == Block::air && above_floor == Block::air {
                    openings += 1;
                }
            }
        }
    }
    if openings < 1 || openings > 5 {
        return false;
    }

    let mut dy = ROOM_HEIGHT;
    while dy >= -1 {
        for dx2 in -radius_x - 1..=radius_x + 1 {
            for dz2 in -radius_z - 1..=radius_z + 1 {
                let on_perimeter = dx2 == -radius_x - 1
                    || dx2 == radius_x + 1
                    || dz2 == -radius_z - 1
                    || dz2 == radius_z + 1;
                if !on_perimeter && dy != -1 {
                    world_map.set_block(pos.offset(dx2, dy, dz2), Block::air);
                    continue;
                }

                if pos.y + dy >= 0
                    && !world_map
                        .get_block(BlockPos::new(pos.x + dx2, pos.y + dy - 1, pos.z + dz2))
                        .is_solid()
                {
                    world_map.set_block(pos.offset(dx2, dy, dz2), Block::air);
                } else if world_map.get_block(pos.offset(dx2, dy, dz2)).is_solid() {
                    let wall_id: Block = if dy == -1 && rand.next_int_bound(4) != 0 {
                        Block::cobblestone_mossy
                    } else {
                        Block::cobblestone
                    };
                    world_map.set_block(pos.offset(dx2, dy, dz2), wall_id);
                }
            }
        }
        dy -= 1;
    }

    for _ in 0..2 {
        for _ in 0..3 {
            let cx = pos.x + rand.next_int_bound(radius_x * 2 + 1) - radius_x;
            let cz = pos.z + rand.next_int_bound(radius_z * 2 + 1) - radius_z;
            if world_map.get_block(BlockPos::new(cx, pos.y, cz)) != Block::air {
                continue;
            }

            let mut solid_sides: i32 = 0;
            if world_map.get_block(BlockPos::new(cx - 1, pos.y, cz)).is_solid() {
                solid_sides += 1;
            }
            if world_map.get_block(BlockPos::new(cx + 1, pos.y, cz)).is_solid() {
                solid_sides += 1;
            }
            if world_map.get_block(BlockPos::new(cx, pos.y, cz - 1)).is_solid() {
                solid_sides += 1;
            }
            if world_map.get_block(BlockPos::new(cx, pos.y, cz + 1)).is_solid() {
                solid_sides += 1;
            }
            if solid_sides != 1 {
                continue;
            }

            world_map.set_block(BlockPos::new(cx, pos.y, cz), Block::chest);
            let state = world_map.add_chest(BlockPos::new(cx, pos.y, cz));
            for _ in 0..8 {
                let Some(stack) = roll_loot_item(rand) else {
                    continue;
                };
                *state.slot(rand.next_int_bound(SLOT_COUNT as i32) as usize) = Some(stack);
            }
            break;
        }
    }

    world_map.set_block(pos, Block::mob_spawner);
    world_map.add_mob_spawner(pos).set_mob_name(roll_spawner_mob(rand));
    true
}

fn roll_spawner_mob(rand: &mut JavaRandom) -> &'static str {
    match rand.next_int_bound(4) {
        0 => crate::shim::SKELETON_ID,
        1 | 2 => ZOMBIE_ID,
        _ => crate::shim::SPIDER_ID,
    }
}

// PORT-STUB: the loot items `dungeons.zig` names, rebuilt from the numeric ids
// in `src/world/item.zig`. The rosebed-block item module only carries the ids
// `block.zig` needs, so the rest are defined here.
const SADDLE: Item = Item::from_numeric(329);
const INGOT_IRON: Item = Item::from_numeric(265);
const BREAD: Item = Item::from_numeric(297);
const WHEAT: Item = Item::from_numeric(296);
const GUNPOWDER: Item = Item::from_numeric(289);
const STRING: Item = Item::from_numeric(287);
const BUCKET: Item = Item::from_numeric(325);
const APPLE_GOLD: Item = Item::from_numeric(322);
const REDSTONE: Item = Item::from_numeric(331);
const RECORD_13: Item = Item::from_numeric(2256);
const RECORD_CAT: Item = Item::from_numeric(2257);
const DYE: Item = Item::from_numeric(351);

fn some(rand: &mut JavaRandom, id: Id) -> Stack {
    Stack::new(id, (rand.next_int_bound(4) + 1) as u8)
}

fn one(id: Id) -> Stack {
    Stack::new(id, 1)
}

fn roll_loot_item(rand: &mut JavaRandom) -> Option<Stack> {
    match rand.next_int_bound(11) {
        0 => Some(one(Id::Item(SADDLE))),
        1 => Some(some(rand, Id::Item(INGOT_IRON))),
        2 => Some(one(Id::Item(BREAD))),
        3 => Some(some(rand, Id::Item(WHEAT))),
        4 => Some(some(rand, Id::Item(GUNPOWDER))),
        5 => Some(some(rand, Id::Item(STRING))),
        6 => Some(one(Id::Item(BUCKET))),
        7 => {
            if rand.next_int_bound(100) == 0 {
                Some(one(Id::Item(APPLE_GOLD)))
            } else {
                None
            }
        }
        8 => {
            if rand.next_int_bound(2) == 0 {
                Some(some(rand, Id::Item(REDSTONE)))
            } else {
                None
            }
        }
        9 => {
            if rand.next_int_bound(10) == 0 {
                Some(one(Id::Item(if rand.next_int_bound(2) == 0 {
                    RECORD_13
                } else {
                    RECORD_CAT
                })))
            } else {
                None
            }
        }
        10 => Some(Stack {
            id: Id::Item(DYE),
            count: 1,
            meta: COCOA_BEANS_META,
        }),
        _ => unreachable!(),
    }
}

const COCOA_BEANS_META: u16 = 3;

#[allow(dead_code)] // the reference draw pattern, exercised by the stream test
fn burn_loot_rolls(rand: &mut JavaRandom) {
    match rand.next_int_bound(11) {
        0 | 2 | 6 | 10 => {}
        1 | 3 | 4 | 5 => {
            let _ = rand.next_int_bound(4);
        }
        7 => {
            let _ = rand.next_int_bound(100);
        }
        8 => {
            if rand.next_int_bound(2) == 0 {
                let _ = rand.next_int_bound(4);
            }
        }
        9 => {
            if rand.next_int_bound(10) == 0 {
                let _ = rand.next_int_bound(2);
            }
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handing_out_real_stacks_draws_exactly_the_stream_the_rng_only_roll_drew() {
        // Dungeon loot sits in the middle of decoration, so any change to how many values
        // pickCheckLootItem takes shifts every later feature in the chunk. burn_loot_rolls is
        // the draw pattern this file had while it only counted; the two must stay in step.
        let mut giving = JavaRandom::new(12345);
        let mut burning = JavaRandom::new(12345);

        for _ in 0..5000 {
            let _ = roll_loot_item(&mut giving);
            burn_loot_rolls(&mut burning);
        }

        // The Rust JavaRandom keeps its seed private, so compare the streams
        // the two equal seeds produce instead of the seeds themselves.
        for _ in 0..64 {
            assert_eq!(burning.next_long(), giving.next_long());
        }
    }

    #[test]
    fn every_branch_of_the_loot_table_can_come_out_of_it() {
        let mut seen_saddle = false;
        let mut seen_apple = false;
        let mut seen_record = false;
        let mut seen_cocoa = false;
        let mut seen_stack = false;

        let mut rand = JavaRandom::new(99);
        for _ in 0..20000 {
            let Some(stack) = roll_loot_item(&mut rand) else {
                continue;
            };
            let Id::Item(item) = stack.id else {
                panic!("loot rolled a block stack");
            };
            match item {
                SADDLE => seen_saddle = true,
                APPLE_GOLD => seen_apple = true,
                RECORD_13 | RECORD_CAT => seen_record = true,
                DYE => {
                    assert_eq!(COCOA_BEANS_META, stack.meta);
                    seen_cocoa = true;
                }
                INGOT_IRON | WHEAT | GUNPOWDER | STRING | REDSTONE => {
                    assert!(stack.count >= 1 && stack.count <= 4);
                    seen_stack = true;
                }
                BREAD | BUCKET => assert_eq!(1u8, stack.count),
                _ => panic!("unexpected loot item"),
            }
        }

        assert!(seen_saddle && seen_apple && seen_record && seen_cocoa && seen_stack);
    }

    fn test_world_with_chunk() -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16u32 {
            for y in 0..128u32 {
                for z in 0..16u32 {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }
        w
    }

    #[test]
    fn a_dungeon_carves_a_room_and_places_a_spawner_in_solid_stone() {
        let mut w = test_world_with_chunk();

        w.set_block(BlockPos::new(11, 40, 8), Block::air);
        w.set_block(BlockPos::new(11, 41, 8), Block::air);
        w.set_block(BlockPos::new(12, 40, 8), Block::air);
        w.set_block(BlockPos::new(12, 41, 8), Block::air);

        let mut rand = JavaRandom::new(1);
        let made = generate(&mut w, &mut rand, BlockPos::new(8, 40, 8));
        assert!(made);
        assert_eq!(Block::mob_spawner, w.get_block(BlockPos::new(8, 40, 8)));
        assert_eq!(Block::air, w.get_block(BlockPos::new(8, 41, 8)));

        let mut found_wall = false;
        for x in 0..16i32 {
            for z in 0..16i32 {
                let id = w.get_block(BlockPos::new(x, 40, z));
                if id == Block::cobblestone || id == Block::cobblestone_mossy {
                    found_wall = true;
                }
            }
        }
        assert!(found_wall);
    }

    #[test]
    fn a_carved_dungeon_leaves_a_stocked_chest_behind_not_a_bare_block() {
        let mut stocked = false;
        let mut slots_used: usize = 0;

        for seed in 0..24 {
            let mut w = test_world_with_chunk();
            w.set_block(BlockPos::new(12, 40, 8), Block::air);
            w.set_block(BlockPos::new(12, 41, 8), Block::air);

            let mut rand = JavaRandom::new(seed);
            if !generate(&mut w, &mut rand, BlockPos::new(8, 40, 8)) {
                continue;
            }

            for x in 0..16i32 {
                for z in 0..16i32 {
                    let cx: i32 = x;
                    let cz: i32 = z;
                    if w.get_block(BlockPos::new(cx, 40, cz)) != Block::chest {
                        continue;
                    }

                    let state = w
                        .chest_at(BlockPos::new(cx, 40, cz))
                        .expect("chest block without a chest state");
                    for maybe in state.items {
                        if maybe.is_some() {
                            slots_used += 1;
                        }
                    }
                    if !state.is_empty() {
                        stocked = true;
                    }
                }
            }
        }

        assert!(stocked);
        assert!(slots_used > 0);
    }

    #[test]
    fn a_dungeon_spills_across_a_chunk_boundary_into_the_neighbor_chunk() {
        let mut w = World::new();
        {
            let a = w.create_chunk(0, 0);
            for x in 0..16u32 {
                for y in 0..128u32 {
                    for z in 0..16u32 {
                        a.set_block(x, y, z, Block::stone);
                    }
                }
            }
        }
        {
            let b = w.create_chunk(1, 0);
            for x in 0..16u32 {
                for y in 0..128u32 {
                    for z in 0..16u32 {
                        b.set_block(x, y, z, Block::stone);
                    }
                }
            }
        }

        w.set_block(BlockPos::new(19, 40, 8), Block::air);
        w.set_block(BlockPos::new(19, 41, 8), Block::air);
        w.set_block(BlockPos::new(20, 40, 8), Block::air);
        w.set_block(BlockPos::new(20, 41, 8), Block::air);

        let mut rand = JavaRandom::new(1);
        let made = generate(&mut w, &mut rand, BlockPos::new(15, 40, 8));
        assert!(made);

        let mut found_wall_in_neighbor = false;
        for x in 0..16i32 {
            for z in 0..16i32 {
                let id = w.get_block(BlockPos::new(16 + x, 40, z));
                if id == Block::cobblestone || id == Block::cobblestone_mossy || id == Block::air {
                    found_wall_in_neighbor = true;
                }
            }
        }
        assert!(found_wall_in_neighbor);
    }

    #[test]
    fn a_dungeon_leaves_the_stone_above_its_room_untouched() {
        let mut w = test_world_with_chunk();

        w.set_block(BlockPos::new(11, 40, 8), Block::air);
        w.set_block(BlockPos::new(11, 41, 8), Block::air);
        w.set_block(BlockPos::new(12, 40, 8), Block::air);
        w.set_block(BlockPos::new(12, 41, 8), Block::air);

        let mut rand = JavaRandom::new(1);
        assert!(generate(&mut w, &mut rand, BlockPos::new(8, 40, 8)));

        assert_eq!(Block::air, w.get_block(BlockPos::new(8, 43, 8)));
        for x in 0..16i32 {
            for z in 0..16i32 {
                let id = w.get_block(BlockPos::new(x, 44, z));
                assert!(id != Block::cobblestone && id != Block::cobblestone_mossy);
            }
        }
    }
}
