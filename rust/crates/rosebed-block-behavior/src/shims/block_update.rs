//! PORT-STUB: minimal local stand-in for `src/world/block_update.zig`.
//!
//! `canStayAt` and `popIfUnsupported` are extracted from the original along
//! with the support helpers they reach for the local block subset. The rest of
//! the file (doors, beds, torches, buckets, falling blocks, ...) is not
//! shimmed.

use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::{Block, Material};
use crate::shims::light;
use crate::shims::world::{DroppedBlock, World};

fn plant_grows_on(id: Block, below: Block) -> bool {
    match id {
        Block::DeadBush => below == Block::Sand,
        Block::MushroomBrown | Block::MushroomRed => below.is_opaque_cube(),
        Block::Crops => below == Block::Farmland,
        _ => below == Block::Grass || below == Block::Dirt || below == Block::Farmland,
    }
}

fn reed_can_stay(world: &World, pos: BlockPos) -> bool {
    let below = world.get_block(pos.offset(0, -1, 0));
    if below == Block::Reed {
        return true;
    }
    if below != Block::Grass && below != Block::Dirt {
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
    below == Block::Cactus || below == Block::Sand
}

pub fn can_stay_at(world: &World, pos: BlockPos, id: Block) -> bool {
    match id {
        Block::Sapling
        | Block::Dandelion
        | Block::Rose
        | Block::TallGrass
        | Block::DeadBush
        | Block::Crops => {
            (light::level_at(world, pos) >= 8 || world.can_block_see_the_sky(pos))
                && plant_grows_on(id, world.get_block(pos.offset(0, -1, 0)))
        }
        Block::MushroomBrown | Block::MushroomRed => {
            light::level_at(world, pos) <= 13
                && plant_grows_on(id, world.get_block(pos.offset(0, -1, 0)))
        }
        Block::Reed => reed_can_stay(world, pos),
        Block::Cactus => cactus_can_stay(world, pos),
        Block::SnowLayer => world.get_block(pos.offset(0, -1, 0)).is_opaque_cube(),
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
    // PORT-STUB: removeSign for sign blocks is not shimmed.
    world.set_block_with_notify(pos, Block::Air);
}

pub fn on_neighbor_change(world: &mut World, pos: BlockPos) {
    let id = world.get_block(pos);
    if let Some(hook) = id.def().on_neighbor_change {
        hook(world, pos, id);
        if world.get_block(pos) != id {
            return;
        }
    }

    pop_if_unsupported(world, pos, id);
}
