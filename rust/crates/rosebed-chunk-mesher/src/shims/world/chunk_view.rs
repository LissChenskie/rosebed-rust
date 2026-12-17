//! PORT-STUB: thin adapter for `src/world/ChunkView.zig`.
//!
//! `rosebed-chunk-view` is the real port of `ChunkView.zig`, but it is built
//! on its own local `Block`/`Chunk`/`World` shims, so its `ChunkView` cannot
//! read the real `rosebed-world` world the mesher is handed. This adapter
//! keeps only the view and light-cache plumbing, over the real
//! `rosebed-world`, `rosebed-chunk` and `rosebed-block` types.

use std::cell::Cell;

use rosebed_block::block::Block;
use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_world::world::World;

use super::light;
use super::{BlockSource, div_floor, floor_mod};

pub const SPAN: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellLight {
    pub level: u8,
    pub is_opaque: bool,
}

pub struct LightCache {
    cells: Box<[Cell<u8>]>,
}

impl LightCache {
    pub const WIDTH: usize = WIDTH + 2;
    pub const HEIGHT: usize = HEIGHT + 2;
    const UNKNOWN: u8 = 0xFF;
    const OPAQUE_BIT: u8 = 0x10;

    pub fn reset(&self) {
        for cell in self.cells.iter() {
            cell.set(Self::UNKNOWN);
        }
    }
}

impl Default for LightCache {
    fn default() -> LightCache {
        LightCache {
            cells: vec![
                Cell::new(0xFF);
                LightCache::WIDTH * LightCache::WIDTH * LightCache::HEIGHT
            ]
            .into_boxed_slice(),
        }
    }
}

pub struct ChunkView<'a> {
    pub world_map: &'a World,
    chunks: [Option<&'a Chunk>; SPAN * SPAN],
    base_x: i32,
    base_z: i32,
    skylight_subtracted: u8,
    pub brightness: [f32; 16],
    pub light_cache: Option<&'a LightCache>,
}

impl<'a> ChunkView<'a> {
    pub fn around(world_map: &'a World, chunk_x: i32, chunk_z: i32) -> ChunkView<'a> {
        let mut chunks: [Option<&Chunk>; SPAN * SPAN] = [None; SPAN * SPAN];
        let base_x = chunk_x - 1;
        let base_z = chunk_z - 1;
        for dz in 0..SPAN {
            for dx in 0..SPAN {
                chunks[dz * SPAN + dx] =
                    world_map.get_chunk(base_x + dx as i32, base_z + dz as i32);
            }
        }
        ChunkView {
            world_map,
            chunks,
            base_x,
            base_z,
            skylight_subtracted: world_map.skylight_subtracted,
            brightness: world_map.brightness,
            light_cache: None,
        }
    }

    pub fn at(world_map: &'a World, x: i32, z: i32) -> ChunkView<'a> {
        ChunkView::around(
            world_map,
            div_floor(x, WIDTH as i32),
            div_floor(z, WIDTH as i32),
        )
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&'a Chunk> {
        let dx = chunk_x - self.base_x;
        let dz = chunk_z - self.base_z;
        if dx < 0 || dx >= SPAN as i32 || dz < 0 || dz >= SPAN as i32 {
            return self.world_map.get_chunk(chunk_x, chunk_z);
        }
        self.chunks[(dz * SPAN as i32 + dx) as usize]
    }

    fn chunk_for(&self, x: i32, z: i32) -> Option<&'a Chunk> {
        self.get_chunk(div_floor(x, WIDTH as i32), div_floor(z, WIDTH as i32))
    }

    fn local_x(x: i32) -> u32 {
        floor_mod(x, WIDTH as i32) as u32
    }

    fn local_z(z: i32) -> u32 {
        floor_mod(z, WIDTH as i32) as u32
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return Block::air;
        };
        chunk.get_block(Self::local_x(pos.x), pos.y as u32, Self::local_z(pos.z))
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 {
            return 0;
        }
        if pos.y >= HEIGHT as i32 {
            return 15;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return 0;
        };
        chunk.get_sky_light(Self::local_x(pos.x), pos.y as u32, Self::local_z(pos.z))
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return 0;
        };
        chunk.get_block_light(Self::local_x(pos.x), pos.y as u32, Self::local_z(pos.z))
    }

    fn light_cache_slot(&self, pos: BlockPos) -> Option<&Cell<u8>> {
        let cache = self.light_cache?;
        let x = pos.x - (self.base_x + 1) * WIDTH as i32 + 1;
        let z = pos.z - (self.base_z + 1) * WIDTH as i32 + 1;
        let y = pos.y + 1;
        if x < 0
            || x >= LightCache::WIDTH as i32
            || z < 0
            || z >= LightCache::WIDTH as i32
            || y < 0
            || y >= LightCache::HEIGHT as i32
        {
            return None;
        }
        Some(
            &cache.cells
                [(x as usize * LightCache::WIDTH + z as usize) * LightCache::HEIGHT + y as usize],
        )
    }

    pub fn cell_light(&self, pos: BlockPos) -> CellLight {
        let Some(slot) = self.light_cache_slot(pos) else {
            return CellLight {
                level: light::level_at(self, pos),
                is_opaque: self.get_block(pos).is_opaque(),
            };
        };
        if slot.get() == LightCache::UNKNOWN {
            let level = light::level_at(self, pos);
            let flag: u8 = if self.get_block(pos).is_opaque() {
                LightCache::OPAQUE_BIT
            } else {
                0
            };
            slot.set(level | flag);
        }
        CellLight {
            level: slot.get() & 0xF,
            is_opaque: slot.get() & LightCache::OPAQUE_BIT != 0,
        }
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return 0;
        };
        chunk.get_block_metadata(Self::local_x(pos.x), pos.y as u32, Self::local_z(pos.z))
    }
}

impl BlockSource for ChunkView<'_> {
    fn get_block(&self, pos: BlockPos) -> Block {
        ChunkView::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        ChunkView::get_block_metadata(self, pos)
    }
}

/// The light engine's world surface, implemented read-only: the mesher only
/// samples light through a borrowed view, so the mutating methods are inert.
impl rosebed_light::light::LightWorld for ChunkView<'_> {
    fn get_block(&self, pos: BlockPos) -> Block {
        ChunkView::get_block(self, pos)
    }

    fn get_sky_light(&self, pos: BlockPos) -> u8 {
        ChunkView::get_sky_light(self, pos)
    }

    fn set_sky_light(&mut self, _pos: BlockPos, _value: u8) {}

    fn get_block_light(&self, pos: BlockPos) -> u8 {
        ChunkView::get_block_light(self, pos)
    }

    fn set_block_light(&mut self, _pos: BlockPos, _value: u8) {}

    fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        ChunkView::get_chunk(self, chunk_x, chunk_z)
    }

    fn get_chunk_mut(&mut self, _chunk_x: i32, _chunk_z: i32) -> Option<&mut Chunk> {
        None
    }

    fn skylight_subtracted(&self) -> u8 {
        self.skylight_subtracted
    }

    fn brightness(&self, level: u8) -> f32 {
        self.brightness[level as usize]
    }
}

/// `flowVector`/`flowAngle` in `fluid.zig` take an `anytype` world map; the
/// real `rosebed-fluid` port names that surface `BlockView`, so the mesher's
/// view plugs straight into it.
impl rosebed_fluid::fluid::BlockView for ChunkView<'_> {
    fn get_block(&self, pos: BlockPos) -> Block {
        ChunkView::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        ChunkView::get_block_metadata(self, pos)
    }
}
