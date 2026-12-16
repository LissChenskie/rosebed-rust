//! Minimal local shims for the `Chunk`, `World`, `light`, `chest`,
//! `mob_spawner` and item APIs the ported modules use.
//!
//! The full ports live elsewhere (or are being ported in parallel), so this
//! module extracts only the pieces `caves.zig`, `lakes.zig`, `springs.zig` and
//! `dungeons.zig` touch from their Zig dependencies.

use std::collections::HashMap;

use rosebed_block::block::{Block, Stack};
use rosebed_core::world::block_pos::BlockPos;

pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

// PORT-STUB: minimal `Chunk`, extracted from `src/world/Chunk.zig`. Only the
// block storage and accessors the ported modules use are included; metadata,
// lighting, the height map and climate are left out.
#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: [Block; VOLUME],
    pub modified: bool,
}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: [Block::air; VOLUME],
            modified: false,
        }
    }

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[Self::block_index(x, y, z)] = id;
        self.modified = true;
    }
}

// PORT-STUB: minimal `World.ScheduledTick`, extracted from `src/world/World.zig`.
// The ported code only observes the queue's length, so the payload is a
// faithful but unprocessed record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledTick {
    pub pos: BlockPos,
    pub id: Block,
    pub time: i64,
}

// PORT-STUB: minimal `World`, extracted from `src/world/World.zig`. Chunks,
// chests and mob spawners are plain maps; the scheduled-tick queue exists so
// callers can observe it, but no tick processing is modelled.
#[derive(Default)]
pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
    chests: HashMap<BlockPos, Chest>,
    mob_spawners: HashMap<BlockPos, MobSpawner>,
    pub scheduled: Vec<ScheduledTick>,
    pub scheduled_updates_are_immediate: bool,
    pub time: i64,
}

fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

impl World {
    /// Stands in for `World.init(allocator)`; Rust has no allocator argument.
    pub fn new() -> World {
        World::default()
    }

    /// Stands in for `World.deinit()`; Rust frees on drop.
    pub fn deinit(&mut self) {}

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)) else {
            return Block::air;
        };
        chunk.get_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)))
        else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
    }

    // PORT-STUB: `World.setBlockWithNotify` runs the block-added hooks (fluid,
    // redstone, falling blocks, ...) and neighbour notifications. None of
    // those systems are ported here, so this only places the block; tests
    // that need real fluid spreading are ignored with that reason.
    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block(pos, id);
    }

    pub fn add_chest(&mut self, pos: BlockPos) -> &mut Chest {
        self.chests.entry(pos).or_default()
    }

    pub fn chest_at(&mut self, pos: BlockPos) -> Option<&mut Chest> {
        self.chests.get_mut(&pos)
    }

    pub fn add_mob_spawner(&mut self, pos: BlockPos) -> &mut MobSpawner {
        self.mob_spawners.entry(pos).or_default()
    }
}

// PORT-STUB: `light.opacity` and `light.columnSkyLight`, extracted from
// `src/world/light.zig`.
pub mod light {
    use super::*;

    pub fn opacity(id: Block) -> u8 {
        match id {
            Block::flowing_water | Block::stationary_water | Block::ice => 3,
            Block::leaves | Block::web => 1,
            Block::flowing_lava | Block::stationary_lava => 255,
            Block::stairs_wood | Block::stairs_cobblestone | Block::slab | Block::farmland => 255,
            _ => {
                if id.is_opaque_cube() {
                    255
                } else {
                    0
                }
            }
        }
    }

    pub fn column_sky_light(world_map: &World, pos: BlockPos) -> i32 {
        let mut value: i32 = 15;
        let mut above: i32 = 127;
        while above > pos.y {
            value -= opacity(world_map.get_block(BlockPos::new(pos.x, above, pos.z))) as i32;
            if value <= 0 {
                return 0;
            }
            above -= 1;
        }
        value
    }
}

// PORT-STUB: minimal `chest.Chest`, extracted from `src/world/chest.zig`.
pub const SLOT_COUNT: usize = 27;

#[derive(Clone, Default)]
pub struct Chest {
    pub items: [Option<Stack>; SLOT_COUNT],
}

impl Chest {
    pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
        &mut self.items[index]
    }

    pub fn is_empty(&self) -> bool {
        self.items.iter().all(|maybe_stack| maybe_stack.is_none())
    }
}

// PORT-STUB: minimal `mob_spawner.MobSpawner`, extracted from
// `src/world/mob_spawner.zig`. Only the mob name is modelled.
pub const MAX_MOB_NAME: usize = 32;
pub const DEFAULT_MOB: &str = "Pig";

#[derive(Clone)]
pub struct MobSpawner {
    mob: [u8; MAX_MOB_NAME],
    mob_length: u8,
}

impl Default for MobSpawner {
    fn default() -> MobSpawner {
        let mut spawner = MobSpawner {
            mob: [0; MAX_MOB_NAME],
            mob_length: 0,
        };
        spawner.set_mob_name(DEFAULT_MOB);
        spawner
    }
}

impl MobSpawner {
    pub fn mob_name(&self) -> &str {
        std::str::from_utf8(&self.mob[..self.mob_length as usize]).unwrap_or("")
    }

    pub fn set_mob_name(&mut self, name: &str) {
        let bytes = name.as_bytes();
        let kept = bytes.len().min(MAX_MOB_NAME);
        self.mob[..kept].copy_from_slice(&bytes[..kept]);
        self.mob_length = kept as u8;
    }
}

// PORT-STUB: monster ids from `src/world/entity_nbt.zig`, used by the dungeon
// spawner.
pub const SKELETON_ID: &str = "Skeleton";
pub const ZOMBIE_ID: &str = "Zombie";
pub const SPIDER_ID: &str = "Spider";
