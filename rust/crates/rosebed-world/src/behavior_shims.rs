//! Stands in for the block-behavior modules `World.zig` calls into:
//! `block_update.zig`, `redstone.zig`, `fluid.zig`, `leaf_decay.zig`,
//! `portal.zig`, `rail.zig` and `tnt.zig`.
//!
//! `fluid` is the real port: `rosebed-fluid` no longer depends on this crate,
//! so its simulation is driven here through the `FluidWorld` trait this
//! crate's `World` implements. The remaining real ports
//! (`rosebed-block-update`, `rosebed-redstone`, `rosebed-block-behavior`,
//! `rosebed-nether`, `rosebed-mobs`) each drive their own concrete `World`
//! shim, not a shared trait this `World` could implement, so wiring them in
//! would mean copying the whole world state in and out of each crate per call.
//! `block_update.onNeighborChange` is kept faithful for the part World tests
//! rely on (the registered `on_neighbor_change` hook, the early return when
//! the hook replaces its own block, and the unsupported-block pop). Every
//! other module here is a no-op: their logic lives in separate, much larger
//! files that are being ported elsewhere.

use rosebed_block::block::Block;
use crate::world::World;
use rosebed_core::world::block_pos::BlockPos;

pub mod redstone {
    use super::*;

    pub fn on_block_added(_world: &mut World, _pos: BlockPos, _id: Block) {}

    pub fn on_block_removed(_world: &mut World, _pos: BlockPos, _id: Block, _metadata: u8) {}

    pub fn on_neighbor_change(_world: &mut World, _pos: BlockPos, _source: Block) {}

    pub fn handles_tick(_id: Block) -> bool {
        false
    }

    pub fn tick(_world: &mut World, _pos: BlockPos, _id: Block) {}
}

pub mod fluid {
    use super::*;
    use rosebed_core::world::java_random::JavaRandom;
    use rosebed_fluid::fluid as sim;

    impl sim::BlockView for World {
        fn get_block(&self, pos: BlockPos) -> Block {
            World::get_block(self, pos)
        }

        fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            World::get_block_metadata(self, pos)
        }
    }

    impl sim::FluidWorld for World {
        fn set_block(&mut self, pos: BlockPos, id: Block) {
            World::set_block(self, pos, id);
        }

        fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
            World::set_block_metadata(self, pos, value);
        }

        fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
            World::set_block_with_notify(self, pos, id);
        }

        fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
            World::set_block_and_metadata_with_notify(self, pos, id, meta);
        }

        fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
            World::set_block_metadata_with_notify(self, pos, meta);
        }

        fn mark_changed(&mut self, pos: BlockPos) {
            World::mark_changed(self, pos);
        }

        fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
            World::notify_blocks_of_neighbor_change(self, pos, source);
        }

        fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
            World::schedule_block_update(self, pos, id, delay);
        }

        fn drop_block(&mut self, pos: BlockPos, stack: rosebed_block::block::Stack) {
            self.dropped.push(crate::world::DroppedBlock {
                pos,
                stack: crate::stack_shim::Stack {
                    id: crate::stack_shim::Id::from_numeric(stack.id.numeric()),
                    count: stack.count,
                    meta: stack.meta,
                },
            });
        }

        fn rand(&mut self) -> &mut JavaRandom {
            &mut self.rand
        }

        fn has_sky(&self) -> bool {
            self.has_sky
        }

        fn play_fizz_at(&mut self, pos: BlockPos) {
            World::play_fizz_at(self, pos);
        }
    }

    pub fn on_block_added(world: &mut World, pos: BlockPos) {
        sim::on_block_added(world, pos);
    }

    pub fn on_neighbor_change(world: &mut World, pos: BlockPos) {
        sim::on_neighbor_change(world, pos);
    }

    pub fn tick(world: &mut World, pos: BlockPos) {
        sim::tick(world, pos);
    }
}

pub mod leaf_decay {
    use super::*;

    pub fn on_block_removed(_world: &mut World, _pos: BlockPos, _removed: Block) {}

    pub fn tick(_world: &mut World, _pos: BlockPos) {}
}

pub mod portal {
    use super::*;

    pub fn try_create(_world: &mut World, _origin: BlockPos) -> bool {
        false
    }

    pub fn on_neighbor_change(_world: &mut World, _pos: BlockPos) {}
}

pub mod rail {
    use super::*;

    pub fn refresh_at(_world: &mut World, _pos: BlockPos, _force: bool) {}

    pub fn can_stay(_world: &World, _pos: BlockPos) -> bool {
        true
    }
}

pub mod tnt {
    use super::*;

    pub fn on_block_added(_world: &mut World, _pos: BlockPos) {}

    pub fn on_neighbor_change(_world: &mut World, _pos: BlockPos, _source: Block) {}
}

pub mod block_update {
    use super::*;
    use crate::world::FallingBlock;

    const FALL_CHECK_RADIUS: i32 = 32;

    /// Ported from `block_update.zig`: the self-contained falling-block step
    /// `World.tickUpdates` calls.
    pub fn tick_falling(world: &mut World, pos: BlockPos) {
        if pos.y < 0 {
            return;
        }
        if !world.get_block(pos.offset(0, -1, 0)).can_fall_into() {
            return;
        }
        let id = world.get_block(pos);

        if !world.scheduled_updates_are_immediate
            && world.chunks_exist(
                pos.x - FALL_CHECK_RADIUS,
                pos.y - FALL_CHECK_RADIUS,
                pos.z - FALL_CHECK_RADIUS,
                pos.x + FALL_CHECK_RADIUS,
                pos.y + FALL_CHECK_RADIUS,
                pos.z + FALL_CHECK_RADIUS,
            )
        {
            world.falling.push(FallingBlock {
                pos: BlockPos::new(pos.x, pos.y, pos.z),
                id,
            });
            world.set_block_with_notify(pos, Block::air);
            return;
        }

        world.set_block_with_notify(pos, Block::air);
        let mut rest = pos.y;
        while rest > 0 && world.get_block(BlockPos::new(pos.x, rest - 1, pos.z)).can_fall_into() {
            rest -= 1;
        }
        if rest > 0 {
            world.set_block_with_notify(BlockPos::new(pos.x, rest, pos.z), id);
        }
    }

    /// `block_update.zig`'s `canPlaceAt`, reduced to the support checks whose
    /// dependencies exist in this shim.
    pub fn can_place_at(world: &World, pos: BlockPos, id: Block) -> bool {
        if id == Block::snow_layer {
            return world.get_block(pos.offset(0, -1, 0)).is_opaque_cube();
        }
        can_stay_at(world, pos, id)
    }

    /// The subset of `canStayAt` that only needs block/material queries.
    pub fn can_stay_at(world: &World, pos: BlockPos, id: Block) -> bool {
        let below = world.get_block(pos.offset(0, -1, 0));
        match id {
            Block::snow_layer => below.is_opaque_cube(),
            Block::redstone_wire | Block::pressure_plate_stone | Block::pressure_plate_planks => {
                below.is_normal_cube()
            }
            Block::repeater_off | Block::repeater_on => below.is_normal_cube(),
            Block::cake | Block::sign_post => below.material().is_solid(),
            _ => true,
        }
    }

    pub fn on_neighbor_change(world: &mut World, pos: BlockPos) {
        let id = world.get_block(pos);
        if id == Block::portal {
            portal::on_neighbor_change(world, pos);
            return;
        }
        if let Some(hook) = id.def().on_neighbor_change {
            hook(world, pos, id);
            if world.get_block(pos) != id {
                return;
            }
        }

        pop_if_unsupported(world, pos, id);
    }

    pub fn pop_if_unsupported(world: &mut World, pos: BlockPos, id: Block) {
        if can_stay_at(world, pos, id) {
            return;
        }

        // `block.zig`'s `drop` is fully ported in `rosebed-block`, so the pop
        // hands back exactly what the block would drop, metadata and random
        // rolls included.
        if let Some(stack) = id.drop(world.get_block_metadata(pos), &mut world.rand) {
            world.dropped.push(crate::world::DroppedBlock {
                pos: BlockPos::new(pos.x, pos.y, pos.z),
                stack: crate::stack_shim::Stack {
                    id: crate::stack_shim::Id::from_numeric(stack.id.numeric()),
                    count: stack.count,
                    meta: stack.meta,
                },
            });
        }
        if id.is_sign() {
            let _ = world.remove_sign(pos);
        }
        world.set_block_with_notify(pos, Block::air);
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::stack_shim::Id;

        #[test]
        fn an_unsupported_block_pops_and_drops_itself() {
            let mut world = World::new();
            world.create_chunk(0, 0);

            let at = BlockPos::new(8, 5, 8);
            // A redstone wire with nothing under it cannot stay.
            world.set_block(at, Block::redstone_wire);
            pop_if_unsupported(&mut world, at, Block::redstone_wire);

            assert_eq!(Block::air, world.get_block(at));
            assert_eq!(1, world.dropped.len());
            let dropped = world.dropped[0];
            assert_eq!(at, dropped.pos);
            match dropped.stack.id {
                Id::Item(item) => assert_eq!(rosebed_item::item::Item::redstone, item),
                other => panic!("expected a redstone item, got {other:?}"),
            }
            assert_eq!(1, dropped.stack.count);
        }

        #[test]
        fn a_supported_block_stays_put_and_drops_nothing() {
            let mut world = World::new();
            world.create_chunk(0, 0);

            let at = BlockPos::new(8, 5, 8);
            world.set_block(BlockPos::new(8, 4, 8), Block::stone);
            world.set_block(at, Block::redstone_wire);
            pop_if_unsupported(&mut world, at, Block::redstone_wire);

            assert_eq!(Block::redstone_wire, world.get_block(at));
            assert!(world.dropped.is_empty());
        }
    }
}
