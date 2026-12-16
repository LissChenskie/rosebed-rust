// PORT-STUB: fluid-behaviour adapter around the real `rosebed_world::World`.
//
// `rosebed-world` is the real port of `World.zig`, but its `fluid` behaviour
// module is still a no-op stub, and it cannot depend on `rosebed-fluid`
// without creating a dependency cycle. This module therefore keeps only the
// part of `World` that `fluid.zig` needs in order to be driven at all: the
// block/metadata setters that call `onBlockAdded` and the neighbour
// notifications, and the scheduled-update loop that ticks fluids. Everything
// else - chunk storage, block access, the scheduling queue, randomness and
// dropped items - is `rosebed_world::world::World`, reached through `Deref`.

use std::ops::{Deref, DerefMut};

use rosebed_block::block::{Block, Id, Stack};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_world::block_shim as world_block;
use rosebed_world::world::{DroppedBlock, ScheduledTickKey, World as RealWorld};

/// From `World.load_radius` (`LOAD_RADIUS` is private in `rosebed-world`).
const LOAD_RADIUS: i32 = 8;

/// The real [`RealWorld`] with `rosebed-block` ids at the boundary.
///
/// The inherent methods below shadow the ones reached through `Deref`, so
/// fluid code keeps seeing `rosebed_block::block::Block` while the storage and
/// bookkeeping stay in the real world crate.
pub struct World(RealWorld);

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

impl Deref for World {
    type Target = RealWorld;

    fn deref(&self) -> &RealWorld {
        &self.0
    }
}

impl DerefMut for World {
    fn deref_mut(&mut self) -> &mut RealWorld {
        &mut self.0
    }
}

/// Converts a `rosebed-block` id into the world crate's block id.
pub fn to_world_block(id: Block) -> world_block::Block {
    world_block::Block::from_u8(id.id())
}

/// Converts the world crate's block id into a `rosebed-block` id.
pub fn from_world_block(id: world_block::Block) -> Block {
    Block::from_id(id.numeric())
}

impl World {
    /// From `World.init`; everything else comes from the real world.
    pub fn new() -> World {
        World(RealWorld::new())
    }

    // -- block access -------------------------------------------------------

    /// From `World.getBlock`.
    pub fn get_block(&self, pos: BlockPos) -> Block {
        from_world_block(self.0.get_block(pos))
    }

    /// From `World.setBlock`.
    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        self.0.set_block(pos, to_world_block(id));
    }

    /// From `World.getBlockMetadata`.
    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        self.0.get_block_metadata(pos)
    }

    /// From `World.setBlockMetadata`.
    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        self.0.set_block_metadata(pos, value);
    }

    // -- notifications with the fluid callbacks wired back in ----------------

    /// From `World.setBlockWithNotify`.
    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    /// From `World.setBlockAndMetadataWithNotify`. The real world performs the
    /// storage update and the non-fluid behaviours; the fluid ones are run
    /// here because the world crate's own `fluid` module is a no-op.
    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        self.0
            .set_block_and_metadata_with_notify(pos, to_world_block(id), meta);
        crate::fluid::on_block_added(self, pos);
        self.notify_fluid_neighbours(pos);
    }

    /// From `World.setBlockMetadataWithNotify`.
    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        self.0.set_block_metadata_with_notify(pos, meta);
        self.notify_fluid_neighbours(pos);
    }

    /// From `World.notifyBlocksOfNeighborChange`.
    pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
        self.0
            .notify_blocks_of_neighbor_change(pos, to_world_block(source));
        self.notify_fluid_neighbours(pos);
    }

    /// The fluid branch of `World.onNeighborBlockChange`.
    fn notify_fluid_neighbours(&mut self, pos: BlockPos) {
        if self.0.editing_blocks {
            return;
        }
        for offset in [
            [-1, 0, 0],
            [1, 0, 0],
            [0, -1, 0],
            [0, 1, 0],
            [0, 0, -1],
            [0, 0, 1],
        ] {
            let neighbour = pos.offset(offset[0], offset[1], offset[2]);
            if self.0.get_block(neighbour).is_liquid() {
                crate::fluid::on_neighbor_change(self, neighbour);
            }
        }
    }

    // -- drops --------------------------------------------------------------

    /// Pushes a `rosebed-block` drop into the real world's dropped list.
    pub fn drop_block(&mut self, pos: BlockPos, stack: Stack) {
        self.0.dropped.push(DroppedBlock {
            pos,
            stack: world_block::Stack {
                id: world_block::Id::from_numeric(stack.id.numeric()),
                count: stack.count,
                meta: stack.meta,
            },
        });
    }

    /// The real world's drops converted back to `rosebed-block` stacks.
    pub fn dropped_stacks(&self) -> Vec<Stack> {
        self.0
            .dropped
            .iter()
            .map(|drop| Stack {
                id: Id::from_numeric(drop.stack.id.numeric()),
                count: drop.stack.count,
                meta: drop.stack.meta,
            })
            .collect()
    }

    // -- scheduled updates ---------------------------------------------------

    /// From `World.scheduleBlockUpdate`.
    pub fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
        self.0.schedule_block_update(pos, to_world_block(id), delay);
    }

    /// PORT-STUB: only the fluid branch of `World.tickUpdates` is re-driven;
    /// the other branches stay in `rosebed-world`'s own `tick_updates`, which
    /// cannot be used here because it drains the queue before the fluid
    /// callback could see the entries.
    pub fn tick_updates(&mut self) {
        self.0
            .scheduled
            .sort_unstable_by(|a, b| a.time.cmp(&b.time));

        let mut count: usize = 0;
        while count < self.0.scheduled.len() && count < RealWorld::MAX_TICKS_PER_UPDATE {
            if self.0.scheduled[count].time > self.0.time {
                break;
            }
            count += 1;
        }
        if count == 0 {
            return;
        }

        self.0.due.clear();
        self.0.due.extend_from_slice(&self.0.scheduled[..count]);
        self.0.scheduled.drain(..count);
        for index in 0..self.0.due.len() {
            let entry = self.0.due[index];
            self.0.scheduled_keys.remove(&ScheduledTickKey {
                pos: entry.pos,
                id: entry.id,
            });
        }

        let due = std::mem::take(&mut self.0.due);
        for entry in due {
            let pos = entry.pos;
            if !self.0.chunks_exist(
                pos.x - LOAD_RADIUS,
                pos.y - LOAD_RADIUS,
                pos.z - LOAD_RADIUS,
                pos.x + LOAD_RADIUS,
                pos.y + LOAD_RADIUS,
                pos.z + LOAD_RADIUS,
            ) {
                continue;
            }
            if self.0.get_block(pos) != entry.id {
                continue;
            }
            if entry.id.is_liquid() {
                crate::fluid::tick(self, pos);
            }
        }
    }
}
