//! Port of `src/world/ChunkView.zig`.
//!
//! A `ChunkView` is a 3x3 window of chunks around a chunk coordinate plus a
//! small per-position light cache. It is built on the real workspace ports of
//! the modules `ChunkView.zig` imports: `rosebed-block` (`block.zig`),
//! `rosebed-chunk` (`Chunk.zig` with `NibbleArray.zig`), `rosebed-world`
//! (`World.zig`) and `rosebed-light` (`light.zig`).
//!
//! Zig's `u4` becomes `u8` (always kept in `0..=15`).

pub use rosebed_block::block::Block;
use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_light::light;

/// `assets.Sound`, as carried by [`SoundSink`]: `rosebed-world`'s key-only
/// adapter over the generated `rosebed-assets` registry.
pub use rosebed_world::assets_shim::Sound;
pub use rosebed_world::world::{SoundSink, World};

// ---------------------------------------------------------------------------
// ChunkView (`src/world/ChunkView.zig`)
// ---------------------------------------------------------------------------

pub const SPAN: usize = 3;

const LIGHT_CACHE_WIDTH: usize = WIDTH + 2;
const LIGHT_CACHE_HEIGHT: usize = HEIGHT + 2;

pub struct LightCache {
    pub cells: [u8; LIGHT_CACHE_WIDTH * LIGHT_CACHE_WIDTH * LIGHT_CACHE_HEIGHT],
}

impl LightCache {
    pub const WIDTH: usize = LIGHT_CACHE_WIDTH;
    pub const HEIGHT: usize = LIGHT_CACHE_HEIGHT;
    const UNKNOWN: u8 = 0xFF;
    const OPAQUE_BIT: u8 = 0x10;

    /// `LightCache.reset`.
    pub fn reset(&mut self) {
        self.cells.fill(Self::UNKNOWN);
    }
}

impl Default for LightCache {
    /// The Zig code allocates the cache and calls `reset`; `Default` is the
    /// Rust equivalent of that freshly reset storage.
    fn default() -> LightCache {
        LightCache {
            cells: [Self::UNKNOWN; LIGHT_CACHE_WIDTH * LIGHT_CACHE_WIDTH * LIGHT_CACHE_HEIGHT],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CellLight {
    pub level: u8,
    pub is_opaque: bool,
}

/// The Zig struct's `*const World` and `?*Chunk` become shared references; the
/// light cache stays a raw pointer because `cellLight` mutates it through a
/// `*const ChunkView`, exactly like the original.
#[derive(Clone, Copy)]
pub struct ChunkView<'a> {
    pub world_map: &'a World,
    pub chunks: [Option<&'a Chunk>; SPAN * SPAN],
    pub base_x: i32,
    pub base_z: i32,
    pub skylight_subtracted: u8,
    pub brightness: [f32; 16],
    pub light_cache: Option<*mut LightCache>,
}

impl<'a> ChunkView<'a> {
    /// `ChunkView.around`.
    pub fn around(world_map: &'a World, chunk_x: i32, chunk_z: i32) -> ChunkView<'a> {
        let mut view = ChunkView {
            world_map,
            chunks: [None; SPAN * SPAN],
            base_x: chunk_x - 1,
            base_z: chunk_z - 1,
            skylight_subtracted: world_map.skylight_subtracted,
            brightness: world_map.brightness,
            light_cache: None,
        };
        for dz in 0..SPAN {
            for dx in 0..SPAN {
                let x = view.base_x + dx as i32;
                let z = view.base_z + dz as i32;
                view.chunks[dz * SPAN + dx] = world_map.get_chunk(x, z);
            }
        }
        view
    }

    /// `ChunkView.at`.
    pub fn at(world_map: &'a World, x: i32, z: i32) -> ChunkView<'a> {
        ChunkView::around(
            world_map,
            x.div_euclid(WIDTH as i32),
            z.div_euclid(WIDTH as i32),
        )
    }

    /// `ChunkView.getChunk`.
    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        let dx = chunk_x - self.base_x;
        let dz = chunk_z - self.base_z;
        if dx < 0 || dx >= SPAN as i32 || dz < 0 || dz >= SPAN as i32 {
            return self.world_map.get_chunk(chunk_x, chunk_z);
        }
        self.chunks[(dz * SPAN as i32 + dx) as usize]
    }

    /// `ChunkView.chunkFor`.
    fn chunk_for(&self, x: i32, z: i32) -> Option<&Chunk> {
        self.get_chunk(x.div_euclid(WIDTH as i32), z.div_euclid(WIDTH as i32))
    }

    /// `ChunkView.getBlock`.
    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return Block::air;
        };
        chunk.get_block(local_x(pos.x), pos.y as u32, local_z(pos.z))
    }

    /// `ChunkView.getSkyLight`.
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
        chunk.get_sky_light(local_x(pos.x), pos.y as u32, local_z(pos.z))
    }

    /// `ChunkView.getBlockLight`.
    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return 0;
        };
        chunk.get_block_light(local_x(pos.x), pos.y as u32, local_z(pos.z))
    }

    /// `ChunkView.lightCacheSlot`.
    fn light_cache_slot(&self, pos: BlockPos) -> Option<*mut u8> {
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
        let index = ((x * LightCache::WIDTH as i32 + z) * LightCache::HEIGHT as i32 + y) as usize;
        // The cache is reached through the raw pointer the Zig code stores, so
        // it can be shared between views exactly like the original.
        Some(unsafe { std::ptr::addr_of_mut!((*cache).cells) as *mut u8 }.wrapping_add(index))
    }

    /// `ChunkView.cellLight`.
    pub fn cell_light(&self, pos: BlockPos) -> CellLight {
        let Some(slot) = self.light_cache_slot(pos) else {
            return CellLight {
                level: light::level_at(self, pos),
                is_opaque: self.get_block(pos).is_opaque(),
            };
        };
        // The slot is written through the raw pointer, exactly like the Zig
        // original (`cellLight` takes `*const ChunkView` but the cache is
        // shared mutable state).
        unsafe {
            if *slot == LightCache::UNKNOWN {
                let level = light::level_at(self, pos);
                let flag: u8 = if self.get_block(pos).is_opaque() {
                    LightCache::OPAQUE_BIT
                } else {
                    0
                };
                *slot = level | flag;
            }
            CellLight {
                level: *slot & 0x0F,
                is_opaque: *slot & LightCache::OPAQUE_BIT != 0,
            }
        }
    }

    /// `ChunkView.getBlockMetadata`.
    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return 0;
        };
        chunk.get_block_metadata(local_x(pos.x), pos.y as u32, local_z(pos.z))
    }
}

/// The view is read-only (`*const ChunkView` in Zig), so the light engine's
/// world surface is implemented read-only: `level_at` only reads, the
/// mutating methods are inert and `get_chunk_mut` has nothing to hand out.
impl light::LightWorld for ChunkView<'_> {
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

/// `ChunkView.localX`: Zig's `@mod`, i.e. a floor modulo.
fn local_x(x: i32) -> u32 {
    x.rem_euclid(WIDTH as i32) as u32
}

/// `ChunkView.localZ`.
fn local_z(z: i32) -> u32 {
    z.rem_euclid(WIDTH as i32) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic stand-in for Zig's `std.Random.DefaultPrng`.
    ///
    /// `std`'s exact Xoshiro256 stream is not reproduced (the test only needs
    /// a reproducible world to compare cached against uncached lookups over
    /// the same blocks), so this is SplitMix64.
    struct DefaultPrng(u64);

    impl DefaultPrng {
        fn init(seed: u64) -> DefaultPrng {
            DefaultPrng(seed)
        }

        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn uint_less_than(&mut self, upper: usize) -> usize {
            (self.next_u64() % upper as u64) as usize
        }

        fn int_u4(&mut self) -> u8 {
            (self.next_u64() & 0xF) as u8
        }
    }

    #[test]
    fn the_light_cache_answers_exactly_like_an_uncached_lookup() {
        let mut world_map = World::new();

        let mut prng = DefaultPrng::init(1);
        let palette = [
            Block::air,
            Block::air,
            Block::stone,
            Block::glass,
            Block::slab,
            Block::stairs_wood,
            Block::leaves,
            Block::stationary_water,
        ];

        let mut chunk_z: i32 = -1;
        while chunk_z <= 1 {
            let mut chunk_x: i32 = -1;
            while chunk_x <= 1 {
                let chunk = world_map.create_chunk(chunk_x, chunk_z);
                for x in 0..WIDTH as u32 {
                    for y in 0..HEIGHT as u32 {
                        for z in 0..WIDTH as u32 {
                            chunk.set_block(x, y, z, palette[prng.uint_less_than(palette.len())]);
                            chunk.set_sky_light(x, y, z, prng.int_u4());
                            chunk.set_block_light(x, y, z, prng.int_u4());
                        }
                    }
                }
                chunk_x += 1;
            }
            chunk_z += 1;
        }
        world_map.skylight_subtracted = 4;

        let plain = ChunkView::around(&world_map, 0, 0);
        let mut cached = plain;
        let mut cache = Box::new(LightCache::default());
        cache.reset();
        cached.light_cache = Some(&mut *cache as *mut LightCache);

        for _ in 0..2 {
            let mut x: i32 = -2;
            while x <= WIDTH as i32 + 1 {
                let mut z: i32 = -2;
                while z <= WIDTH as i32 + 1 {
                    let mut y: i32 = -2;
                    while y <= HEIGHT as i32 + 1 {
                        let pos = BlockPos::new(x, y, z);
                        assert_eq!(plain.cell_light(pos), cached.cell_light(pos));
                        y += 1;
                    }
                    z += 1;
                }
                x += 1;
            }
        }
    }
}
