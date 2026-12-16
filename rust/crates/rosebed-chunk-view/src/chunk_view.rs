//! Port of `src/world/ChunkView.zig`.
//!
//! A `ChunkView` is a 3x3 window of chunks around a chunk coordinate plus a
//! small per-position light cache. `ChunkView.zig` imports `block.zig`,
//! `Chunk.zig`, `light.zig` and `World.zig`, which are being ported in
//! parallel, so this file carries minimal local shims for exactly the pieces
//! `ChunkView.zig` and `testing.zig` touch. Every shim is marked `PORT-STUB`
//! and can be swapped for the real crate once it lands.
//!
//! Zig's `u4` becomes `u8` (always kept in `0..=15`).

use std::collections::HashMap;

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

// ---------------------------------------------------------------------------
// PORT-STUB: minimal stand-in for `src/world/block.zig`.
// ---------------------------------------------------------------------------

/// The subset of Zig's non-exhaustive `Block = enum(u8)` that the two ported
/// modules name. Tags keep the Zig names and backing values.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Block {
    air = 0,
    stone = 1,
    stationary_water = 9,
    leaves = 18,
    glass = 20,
    slab = 44,
    stairs_wood = 53,
    stairs_cobblestone = 67,
}

/// The subset of `block.Material` needed by the shimmed block ids.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material {
    Air,
    Rock,
    Wood,
    Leaves,
    Glass,
    Water,
}

impl Material {
    /// `Material.blocksGrass`. Of the non-blocking materials (`air`, `fire`,
    /// `portal`, `plants`, `snow`, `circuits`) only `air` is in the shimmed
    /// subset.
    pub fn blocks_grass(self) -> bool {
        !matches!(self, Material::Air)
    }
}

impl Block {
    /// `Block.material`, via the vanilla material table.
    pub fn material(self) -> Material {
        match self {
            Block::air => Material::Air,
            Block::stone | Block::slab | Block::stairs_cobblestone => Material::Rock,
            Block::leaves => Material::Leaves,
            Block::glass => Material::Glass,
            Block::stationary_water => Material::Water,
            Block::stairs_wood => Material::Wood,
        }
    }

    /// `Block.isOpaque`.
    pub fn is_opaque(self) -> bool {
        self.material().blocks_grass()
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: minimal stand-in for `src/world/Chunk.zig`, with the nibble
// storage of `src/world/NibbleArray.zig` inlined.
// ---------------------------------------------------------------------------

const CHUNK_WIDTH: u32 = 16;
const CHUNK_HEIGHT: u32 = 128;
const CHUNK_VOLUME: usize = (CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH) as usize;

/// `NibbleArray`: two 4-bit entries per byte.
struct NibbleArray {
    data: [u8; CHUNK_VOLUME / 2],
}

impl Default for NibbleArray {
    fn default() -> NibbleArray {
        NibbleArray {
            data: [0; CHUNK_VOLUME / 2],
        }
    }
}

impl NibbleArray {
    fn index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    fn get(&self, x: u32, y: u32, z: u32) -> u8 {
        let i = Self::index(x, y, z);
        let byte = self.data[i >> 1];
        if i & 1 == 0 { byte & 0xF } else { byte >> 4 }
    }

    fn set(&mut self, x: u32, y: u32, z: u32, value: u8) {
        let i = Self::index(x, y, z);
        let b = i >> 1;
        if i & 1 == 0 {
            self.data[b] = (self.data[b] & 0xF0) | (value & 0xF);
        } else {
            self.data[b] = (self.data[b] & 0x0F) | ((value & 0xF) << 4);
        }
    }
}

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: [Block; CHUNK_VOLUME],
    metadata: NibbleArray,
    sky_light: NibbleArray,
    block_light: NibbleArray,
}

impl Chunk {
    pub const WIDTH: u32 = CHUNK_WIDTH;
    pub const HEIGHT: u32 = CHUNK_HEIGHT;
    pub const VOLUME: usize = CHUNK_VOLUME;

    /// `Chunk.init`.
    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: [Block::air; CHUNK_VOLUME],
            metadata: NibbleArray::default(),
            sky_light: NibbleArray::default(),
            block_light: NibbleArray::default(),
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
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata.get(x, y, z)
    }

    pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.sky_light.get(x, y, z)
    }

    pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.sky_light.set(x, y, z, value);
    }

    pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.block_light.get(x, y, z)
    }

    pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.block_light.set(x, y, z, value);
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: minimal stand-in for `src/world/World.zig`.
// ---------------------------------------------------------------------------

pub struct World {
    chunks: HashMap<(i32, i32), Box<Chunk>>,
    pub skylight_subtracted: u8,
    pub brightness: [f32; 16],
}

impl World {
    /// `World.init`. The allocator argument disappears: the shim owns its
    /// chunks through the `HashMap`, and `Drop` replaces `World.deinit`.
    pub fn new() -> World {
        World {
            chunks: HashMap::new(),
            skylight_subtracted: 0,
            brightness: light::brightness_table(light::BRIGHTNESS_AMBIENT),
        }
    }

    /// `World.getChunk`.
    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z)).map(|chunk| &**chunk)
    }

    /// `World.createChunk`.
    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        &mut **self
            .chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Box::new(Chunk::init(chunk_x, chunk_z)))
    }
}

impl Default for World {
    fn default() -> World {
        World::new()
    }
}

/// `World.SoundSink`.
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(context: *mut (), sound: Sound, at: Vec3, volume: f32, pitch: f32),
    pub play_record: fn(context: *mut (), name: Option<&str>, pos: BlockPos),
}

// ---------------------------------------------------------------------------
// PORT-STUB: minimal stand-in for the generated `assets` module
// (`src/assets/root.zig`).
// ---------------------------------------------------------------------------

/// `assets.Sound`. The real one also carries the decoded audio variants;
/// nothing in these two modules touches them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sound {
    pub key: &'static str,
}

// ---------------------------------------------------------------------------
// PORT-STUB: minimal stand-in for the parts of `src/world/light.zig` that
// `ChunkView.zig` uses (`levelAt` with its helpers, and the brightness table
// `World` defaults to).
// ---------------------------------------------------------------------------

pub mod light {
    use rosebed_core::world::block_pos::BlockPos;

    use super::{Block, ChunkView};

    /// The ambient term of `light.brightness_table` (`brightnessTable(0.05)`).
    pub const BRIGHTNESS_AMBIENT: f32 = 0.05;

    /// `light.brightnessTable`.
    pub fn brightness_table(ambient: f32) -> [f32; 16] {
        let mut table = [0.0f32; 16];
        for (level, entry) in table.iter_mut().enumerate() {
            let darkness = 1.0 - level as f32 / 15.0;
            *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
        }
        table
    }

    fn borrows_neighbor_light(id: Block) -> bool {
        matches!(
            id,
            Block::slab | Block::stairs_wood | Block::stairs_cobblestone
        )
    }

    fn stored_level_at(view: &ChunkView<'_>, pos: BlockPos) -> u8 {
        let sky = view
            .get_sky_light(pos)
            .saturating_sub(view.skylight_subtracted);
        sky.max(view.get_block_light(pos))
    }

    /// `light.levelAt`. Zig's `anytype` world map is narrowed to
    /// [`ChunkView`], the only caller in these two modules.
    pub fn level_at(view: &ChunkView<'_>, pos: BlockPos) -> u8 {
        if !borrows_neighbor_light(view.get_block(pos)) {
            return stored_level_at(view, pos);
        }
        let mut level = stored_level_at(view, pos.offset(0, 1, 0));
        level = level.max(stored_level_at(view, pos.offset(1, 0, 0)));
        level = level.max(stored_level_at(view, pos.offset(-1, 0, 0)));
        level = level.max(stored_level_at(view, pos.offset(0, 0, 1)));
        level = level.max(stored_level_at(view, pos.offset(0, 0, -1)));
        level
    }
}

// ---------------------------------------------------------------------------
// ChunkView (`src/world/ChunkView.zig`)
// ---------------------------------------------------------------------------

pub const SPAN: usize = 3;

const LIGHT_CACHE_WIDTH: usize = Chunk::WIDTH as usize + 2;
const LIGHT_CACHE_HEIGHT: usize = Chunk::HEIGHT as usize + 2;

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
            x.div_euclid(Chunk::WIDTH as i32),
            z.div_euclid(Chunk::WIDTH as i32),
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
        self.get_chunk(
            x.div_euclid(Chunk::WIDTH as i32),
            z.div_euclid(Chunk::WIDTH as i32),
        )
    }

    /// `ChunkView.getBlock`.
    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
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
        if pos.y >= Chunk::HEIGHT as i32 {
            return 15;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return 0;
        };
        chunk.get_sky_light(local_x(pos.x), pos.y as u32, local_z(pos.z))
    }

    /// `ChunkView.getBlockLight`.
    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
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
        let x = pos.x - (self.base_x + 1) * Chunk::WIDTH as i32 + 1;
        let z = pos.z - (self.base_z + 1) * Chunk::WIDTH as i32 + 1;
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
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.chunk_for(pos.x, pos.z) else {
            return 0;
        };
        chunk.get_block_metadata(local_x(pos.x), pos.y as u32, local_z(pos.z))
    }
}

/// `ChunkView.localX`: Zig's `@mod`, i.e. a floor modulo.
fn local_x(x: i32) -> u32 {
    x.rem_euclid(Chunk::WIDTH as i32) as u32
}

/// `ChunkView.localZ`.
fn local_z(z: i32) -> u32 {
    z.rem_euclid(Chunk::WIDTH as i32) as u32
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
                for x in 0..Chunk::WIDTH {
                    for y in 0..Chunk::HEIGHT {
                        for z in 0..Chunk::WIDTH {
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
            while x <= Chunk::WIDTH as i32 + 1 {
                let mut z: i32 = -2;
                while z <= Chunk::WIDTH as i32 + 1 {
                    let mut y: i32 = -2;
                    while y <= Chunk::HEIGHT as i32 + 1 {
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
