//! Port of `src/world/leaf_decay.zig`.
//!
//! Removing a log or a leaf flags the leaves around it with [`CHECK_BIT`].
//! A flagged leaf then decays on its next tick unless a log is within
//! [`REACH`] blocks, found by a breadth-first spread over a `9 x 9 x 9` cell
//! grid exactly as in the original.
//!
//! The Zig `tick` returns `!void` because appending a drop and notifying the
//! world can fail. Both are infallible in the local world double, so the port
//! returns `()`.

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;

use crate::shims::world::{DroppedBlock, World};

/// Metadata bit that marks a leaf for a decay check.
pub const CHECK_BIT: u8 = 8;
const REACH: i32 = 4;
const SIDE: usize = (REACH * 2 + 1) as usize;

pub fn on_block_removed(world_map: &mut World, pos: BlockPos, removed: Block) {
    let radius: i32 = match removed {
        Block::log => REACH,
        Block::leaves => 1,
        _ => return,
    };
    if !world_map.chunks_exist(
        pos.x - radius - 1,
        pos.y - radius - 1,
        pos.z - radius - 1,
        pos.x + radius + 1,
        pos.y + radius + 1,
        pos.z + radius + 1,
    ) {
        return;
    }

    let mut dx = -radius;
    while dx <= radius {
        let mut dy = -radius;
        while dy <= radius {
            let mut dz = -radius;
            while dz <= radius {
                let at = pos.offset(dx, dy, dz);
                if world_map.get_block(at) == Block::leaves {
                    let meta = world_map.get_block_metadata(at);
                    world_map.set_block_metadata(at, meta | CHECK_BIT);
                }
                dz += 1;
            }
            dy += 1;
        }
        dx += 1;
    }
}

pub fn tick(world_map: &mut World, pos: BlockPos) {
    if world_map.get_block(pos) != Block::leaves {
        return;
    }
    let meta = world_map.get_block_metadata(pos);
    if meta & CHECK_BIT == 0 {
        return;
    }
    if !world_map.chunks_exist(
        pos.x - REACH - 1,
        pos.y - REACH - 1,
        pos.z - REACH - 1,
        pos.x + REACH + 1,
        pos.y + REACH + 1,
        pos.z + REACH + 1,
    ) {
        return;
    }

    if has_log_in_reach(world_map, pos) {
        world_map.set_block_metadata(pos, meta & !CHECK_BIT);
        return;
    }

    if let Some(stack) = Block::leaves.drop(meta, &mut world_map.rand) {
        world_map.dropped.push(DroppedBlock { pos, stack });
    }
    world_map.set_block_with_notify(pos, Block::air);
}

fn has_log_in_reach(world_map: &World, pos: BlockPos) -> bool {
    let mut cells = [[[0i8; SIDE]; SIDE]; SIDE];
    for ix in 0..SIDE {
        for iy in 0..SIDE {
            for iz in 0..SIDE {
                cells[ix][iy][iz] = match world_map.get_block(BlockPos::new(
                    pos.x + ix as i32 - REACH,
                    pos.y + iy as i32 - REACH,
                    pos.z + iz as i32 - REACH,
                )) {
                    Block::log => 0,
                    Block::leaves => -2,
                    _ => -1,
                };
            }
        }
    }

    let mut step: i8 = 1;
    while step <= REACH as i8 {
        for ix in 0..SIDE {
            for iy in 0..SIDE {
                for iz in 0..SIDE {
                    if cells[ix][iy][iz] != step - 1 {
                        continue;
                    }
                    spread_from(&mut cells, ix, iy, iz, step);
                }
            }
        }
        step += 1;
    }

    let center: usize = REACH as usize;
    cells[center][center][center] >= 0
}

fn spread_from(cells: &mut [[[i8; SIDE]; SIDE]; SIDE], ix: usize, iy: usize, iz: usize, step: i8) {
    const OFFSETS: [[i32; 3]; 6] = [
        [-1, 0, 0],
        [1, 0, 0],
        [0, -1, 0],
        [0, 1, 0],
        [0, 0, -1],
        [0, 0, 1],
    ];
    for offset in OFFSETS {
        let nx = ix as i32 + offset[0];
        let ny = iy as i32 + offset[1];
        let nz = iz as i32 + offset[2];
        if nx < 0 || ny < 0 || nz < 0 {
            continue;
        }
        if nx >= SIDE as i32 || ny >= SIDE as i32 || nz >= SIDE as i32 {
            continue;
        }
        let cell = &mut cells[nx as usize][ny as usize][nz as usize];
        if *cell == -2 {
            *cell = step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::{Block, Id};
    use crate::shims::world::World;

    fn test_world() -> World {
        let mut w = World::new();
        w.create_chunk(0, 0);
        w
    }

    #[test]
    fn removing_a_log_flags_the_leaves_around_it_for_a_decay_check() {
        let mut w = test_world();

        w.set_block(BlockPos::new(8, 20, 8), Block::log);
        w.set_block(BlockPos::new(8, 24, 8), Block::leaves);
        w.set_block(BlockPos::new(12, 20, 12), Block::leaves);
        w.set_block(BlockPos::new(8, 20, 13), Block::leaves);

        w.set_block_with_notify(BlockPos::new(8, 20, 8), Block::air);

        assert!(w.get_block_metadata(BlockPos::new(8, 24, 8)) & CHECK_BIT != 0);
        assert!(w.get_block_metadata(BlockPos::new(12, 20, 12)) & CHECK_BIT != 0);
        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 20, 13)) & CHECK_BIT);
    }

    #[test]
    fn harvesting_leaves_flags_only_the_directly_neighbouring_leaves() {
        let mut w = test_world();

        w.set_block(BlockPos::new(8, 20, 8), Block::leaves);
        w.set_block(BlockPos::new(9, 20, 8), Block::leaves);
        w.set_block(BlockPos::new(11, 20, 8), Block::leaves);

        w.set_block_with_notify(BlockPos::new(8, 20, 8), Block::air);

        assert!(w.get_block_metadata(BlockPos::new(9, 20, 8)) & CHECK_BIT != 0);
        assert_eq!(0, w.get_block_metadata(BlockPos::new(11, 20, 8)) & CHECK_BIT);
    }

    #[test]
    fn a_flagged_leaf_within_reach_of_a_log_keeps_its_foliage() {
        let mut w = test_world();

        w.set_block(BlockPos::new(8, 20, 8), Block::log);
        let mut y: i32 = 21;
        while y <= 24 {
            w.set_block(BlockPos::new(8, y, 8), Block::leaves);
            y += 1;
        }
        w.set_block_metadata(BlockPos::new(8, 24, 8), CHECK_BIT);

        tick(&mut w, BlockPos::new(8, 24, 8));

        assert_eq!(Block::leaves, w.get_block(BlockPos::new(8, 24, 8)));
        assert_eq!(0, w.get_block_metadata(BlockPos::new(8, 24, 8)));
    }

    #[test]
    fn a_flagged_leaf_out_of_reach_of_any_log_decays_away() {
        let mut w = test_world();

        w.set_block(BlockPos::new(8, 20, 8), Block::log);
        let mut y: i32 = 21;
        while y <= 25 {
            w.set_block(BlockPos::new(8, y, 8), Block::leaves);
            y += 1;
        }
        w.set_block_metadata(BlockPos::new(8, 25, 8), CHECK_BIT);

        tick(&mut w, BlockPos::new(8, 25, 8));

        assert_eq!(Block::air, w.get_block(BlockPos::new(8, 25, 8)));
        assert!(w.get_block_metadata(BlockPos::new(8, 24, 8)) & CHECK_BIT != 0);
    }

    #[test]
    fn an_unflagged_leaf_is_left_alone() {
        let mut w = test_world();

        w.set_block(BlockPos::new(8, 30, 8), Block::leaves);

        tick(&mut w, BlockPos::new(8, 30, 8));

        assert_eq!(Block::leaves, w.get_block(BlockPos::new(8, 30, 8)));
    }

    #[test]
    fn decayed_pine_leaves_occasionally_drop_a_pine_sapling() {
        let mut w = test_world();

        for x in 0..16 {
            for z in 0..16 {
                w.set_block(BlockPos::new(x, 40, z), Block::leaves);
                w.set_block_metadata(BlockPos::new(x, 40, z), 1 | CHECK_BIT);
            }
        }

        for x in 0..16 {
            for z in 0..16 {
                tick(&mut w, BlockPos::new(x, 40, z));
            }
        }

        assert!(!w.dropped.is_empty());
        for entry in &w.dropped {
            assert_eq!(Id::Block(Block::sapling), entry.stack.id);
            assert_eq!(1, entry.stack.meta);
        }
    }

    #[test]
    fn random_ticks_eventually_decay_a_flagged_floating_canopy() {
        let mut w = test_world();

        for x in 0..16 {
            for z in 0..16 {
                w.set_block(BlockPos::new(x, 64, z), Block::leaves);
                w.set_block_metadata(BlockPos::new(x, 64, z), CHECK_BIT);
            }
        }

        let mut decayed: usize = 0;
        let mut ticks: usize = 0;
        while ticks < 2000 && decayed == 0 {
            w.tick_random_blocks(0, 0);
            for x in 0..16 {
                for z in 0..16 {
                    if w.get_block(BlockPos::new(x, 64, z)) == Block::air {
                        decayed += 1;
                    }
                }
            }
            ticks += 1;
        }

        assert!(decayed > 0);
    }
}
