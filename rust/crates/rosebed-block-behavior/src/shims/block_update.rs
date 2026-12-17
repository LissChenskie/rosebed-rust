//! PORT-STUB: the parts of `src/world/block_update.zig` this crate reaches.
//!
//! `canStayAt` and `popIfUnsupported` are extracted from the original along
//! with the support helpers they reach for the local block subset. The rest of
//! the file (doors, beds, torches, buckets, falling blocks, ...) is not
//! shimmed. `rosebed-block-update` is the full port, but it drives its own
//! concrete `World`/`Block`/`Chunk` shim types rather than a shared trait this
//! crate's `World` could implement, so it cannot be wired in here without
//! copying the whole world state in and out per call.

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::{self, Block, Material};
use crate::shims::light;
use crate::shims::world::{DroppedBlock, World};

fn plant_grows_on(id: Block, below: Block) -> bool {
    match id {
        Block::dead_bush => below == Block::sand,
        Block::mushroom_brown | Block::mushroom_red => below.is_opaque_cube(),
        Block::crops => below == Block::farmland,
        _ => below == Block::grass || below == Block::dirt || below == Block::farmland,
    }
}

fn reed_can_stay(world: &World, pos: BlockPos) -> bool {
    let below = world.get_block(pos.offset(0, -1, 0));
    if below == Block::reed {
        return true;
    }
    if below != Block::grass && below != Block::dirt {
        return false;
    }
    world.get_block(pos.offset(-1, -1, 0)).material() == Material::Water
        || world.get_block(pos.offset(1, -1, 0)).material() == Material::Water
        || world.get_block(pos.offset(0, -1, -1)).material() == Material::Water
        || world.get_block(pos.offset(0, -1, 1)).material() == Material::Water
}

fn cactus_can_stay(world: &World, pos: BlockPos) -> bool {
    if world.get_block(pos.offset(-1, 0, 0)).is_solid() {
        return false;
    }
    if world.get_block(pos.offset(1, 0, 0)).is_solid() {
        return false;
    }
    if world.get_block(pos.offset(0, 0, -1)).is_solid() {
        return false;
    }
    if world.get_block(pos.offset(0, 0, 1)).is_solid() {
        return false;
    }

    let below = world.get_block(pos.offset(0, -1, 0));
    below == Block::cactus || below == Block::sand
}

/// PORT-STUB: the subset of `canStayAt` the random-tick and farming paths
/// reach. The full table lives in `rosebed-block-update`, which is bound to
/// its own `World` container.
pub fn can_stay_at(world: &World, pos: BlockPos, id: Block) -> bool {
    match id {
        Block::sapling
        | Block::dandelion
        | Block::rose
        | Block::tall_grass
        | Block::dead_bush
        | Block::crops => {
            (light::level_at(world, pos) >= 8 || world.can_block_see_the_sky(pos))
                && plant_grows_on(id, world.get_block(pos.offset(0, -1, 0)))
        }
        Block::mushroom_brown | Block::mushroom_red => {
            light::level_at(world, pos) <= 13
                && plant_grows_on(id, world.get_block(pos.offset(0, -1, 0)))
        }
        Block::reed => reed_can_stay(world, pos),
        Block::cactus => cactus_can_stay(world, pos),
        Block::snow_layer => world.get_block(pos.offset(0, -1, 0)).is_opaque_cube(),
        _ => true,
    }
}

pub fn pop_if_unsupported(world: &mut World, pos: BlockPos, id: Block) {
    if can_stay_at(world, pos, id) {
        return;
    }

    if let Some(stack) = id.drop(world.get_block_metadata(pos), &mut world.rand) {
        world.dropped.push(DroppedBlock { pos, stack });
    }
    if id == Block::sign_post || id == Block::wall_sign {
        let _ = world.remove_sign(pos);
    }
    world.set_block_with_notify(pos, Block::air);
}

pub fn on_neighbor_change(world: &mut World, pos: BlockPos) {
    let id = world.get_block(pos);
    if let Some(hook) = block::behavior_def(id).on_neighbor_change {
        hook(world, pos, id);
        if world.get_block(pos) != id {
            return;
        }
    }

    pop_if_unsupported(world, pos, id);
}
