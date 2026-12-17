//! Adapter onto the real `rosebed-block` registry.
//!
//! `Block`, `Material`, `Shape`, `Side`, `StepSound`, `Id`, `Item`, `Stack`
//! and the `rosebed-assets` `Sound` type are the workspace ports of
//! `src/world/block.zig`, `src/world/item.zig` and `src/world/assets.zig`.
//!
//! Only the behavior hook table stays local. The registry's `Def` slots take
//! `&mut dyn WorldAccess` callbacks and are currently filled with
//! `rosebed-block`'s own no-op `random_tick`/`farming` stubs -- this crate is
//! the real port of those callbacks -- so the hooks are keyed by block id here
//! instead of being registered globally.

use rosebed_core::world::block_pos::BlockPos;

pub use rosebed_assets::Sound;
pub use rosebed_block::block::{
    crops_ripe as CROPS_RIPE, Block, Id, Material, Shape, Side, Stack, StepSound,
};
pub use rosebed_block::item::Item;

use crate::shims::world::World;
use crate::{farming, random_tick};

pub type BlockHook = fn(&mut World, BlockPos, Block);

/// PORT-STUB: the two hook slots of `block.Def` this crate reaches. The real
/// registry's slots take `&mut dyn WorldAccess` callbacks and currently hold
/// `rosebed-block`'s no-op `random_tick`/`farming` stubs, so the behavior
/// hooks are kept in this local table, keyed by block id.
#[derive(Clone, Copy)]
pub struct Def {
    pub on_random_tick: Option<BlockHook>,
    pub on_neighbor_change: Option<BlockHook>,
}

pub fn behavior_def(id: Block) -> Def {
    Def {
        on_random_tick: random_tick_hook(id),
        on_neighbor_change: neighbor_change_hook(id),
    }
}

fn random_tick_hook(id: Block) -> Option<BlockHook> {
    Some(match id {
        Block::grass => random_tick::tick_grass,
        Block::sapling => random_tick::tick_sapling,
        Block::cactus | Block::reed => random_tick::tick_stalk,
        Block::mushroom_brown | Block::mushroom_red => random_tick::tick_mushroom,
        Block::dandelion | Block::rose | Block::tall_grass | Block::dead_bush => {
            random_tick::tick_plant
        }
        Block::ice => random_tick::melt_ice,
        Block::snow_layer | Block::snow_block => random_tick::melt_snow,
        Block::crops => farming::tick_crops,
        Block::farmland => farming::tick_farmland,
        Block::locked_chest => rot_away,
        _ => return None,
    })
}

fn neighbor_change_hook(id: Block) -> Option<BlockHook> {
    match id {
        Block::farmland => Some(farming::on_farmland_neighbor_change),
        _ => None,
    }
}

/// `block.zig`'s `rotAway`, the random-tick hook of the locked chest.
fn rot_away(world: &mut World, pos: BlockPos, _id: Block) {
    world.set_block_with_notify(pos, Block::air);
}
