//! PORT-STUB: thin adapter onto the real workspace world crates.
//!
//! `World`, `Chunk`, `Block`, `Side` and the item id space come from
//! `rosebed-world`, `rosebed-chunk`, `rosebed-block` and `rosebed-item`. Only
//! what those crates cannot express for the entity renderer stays here, each
//! marked with the exact reason:
//!
//! - [`light::level_at`] / [`light::brightness_at`]: `rosebed-light` is the real
//!   port of `light.zig`, but it takes `rosebed_light::light::world::World`, a
//!   separate container that cannot hold `rosebed_world::world::World` (the
//!   dependency would cycle). Copying the 3x3 chunk neighbourhood per sample
//!   would be far too expensive for a per-entity brightness read, so the two
//!   small accessors stay here.
//! - [`ChunkView`]: `rosebed-chunk-view`'s view wraps its own shim world/chunk
//!   and its chunk has no climate accessors, so this view delegates straight to
//!   the real `World` instead.
//! - [`testing::flat_world`]: test plumbing only; `rosebed-chunk-view`'s
//!   testing helper builds its own shim world, so this one builds a real one.

#![allow(dead_code)]

pub use rosebed_block::block;
pub use rosebed_block::block::{Block, Side};
pub use rosebed_chunk::chunk::Chunk;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_item::item;
pub use rosebed_world::tile_shims::piston;
pub use rosebed_world::world::World;

pub const CHUNK_WIDTH: usize = rosebed_chunk::chunk::WIDTH;
pub const CHUNK_HEIGHT: usize = rosebed_chunk::chunk::HEIGHT;

// ---------------------------------------------------------------------------
// light
// ---------------------------------------------------------------------------

pub mod light {
    use super::{Block, BlockPos, ChunkView, World};

    pub const MAX_LEVEL: u8 = 15;

    /// The read-only cell interface both `World` and `ChunkView` expose.
    pub trait LightAccess {
        fn get_block(&self, pos: BlockPos) -> Block;
        fn get_sky_light(&self, pos: BlockPos) -> u8;
        fn get_block_light(&self, pos: BlockPos) -> u8;
        fn skylight_subtracted(&self) -> u8;
        fn brightness(&self) -> &[f32; 16];
    }

    impl LightAccess for World {
        fn get_block(&self, pos: BlockPos) -> Block {
            World::get_block(self, pos)
        }
        fn get_sky_light(&self, pos: BlockPos) -> u8 {
            World::get_sky_light(self, pos)
        }
        fn get_block_light(&self, pos: BlockPos) -> u8 {
            World::get_block_light(self, pos)
        }
        fn skylight_subtracted(&self) -> u8 {
            self.skylight_subtracted
        }
        fn brightness(&self) -> &[f32; 16] {
            &self.brightness
        }
    }

    impl LightAccess for ChunkView<'_> {
        fn get_block(&self, pos: BlockPos) -> Block {
            ChunkView::get_block(self, pos)
        }
        fn get_sky_light(&self, pos: BlockPos) -> u8 {
            ChunkView::get_sky_light(self, pos)
        }
        fn get_block_light(&self, pos: BlockPos) -> u8 {
            ChunkView::get_block_light(self, pos)
        }
        fn skylight_subtracted(&self) -> u8 {
            self.world_map.skylight_subtracted
        }
        fn brightness(&self) -> &[f32; 16] {
            &self.world_map.brightness
        }
    }

    fn stored_level_at<W: LightAccess + ?Sized>(world_map: &W, pos: BlockPos) -> u8 {
        let sky = world_map
            .get_sky_light(pos)
            .saturating_sub(world_map.skylight_subtracted());
        sky.max(world_map.get_block_light(pos))
    }

    fn borrows_neighbor_light(id: Block) -> bool {
        matches!(
            id,
            Block::slab | Block::stairs_wood | Block::stairs_cobblestone
        )
    }

    pub fn level_at<W: LightAccess + ?Sized>(world_map: &W, pos: BlockPos) -> u8 {
        if !borrows_neighbor_light(world_map.get_block(pos)) {
            return stored_level_at(world_map, pos);
        }
        let mut level = stored_level_at(world_map, pos.offset(0, 1, 0));
        level = level.max(stored_level_at(world_map, pos.offset(1, 0, 0)));
        level = level.max(stored_level_at(world_map, pos.offset(-1, 0, 0)));
        level = level.max(stored_level_at(world_map, pos.offset(0, 0, 1)));
        level = level.max(stored_level_at(world_map, pos.offset(0, 0, -1)));
        level
    }

    pub fn brightness_at<W: LightAccess + ?Sized>(
        world_map: &W,
        pos: BlockPos,
        minimum: u8,
    ) -> f32 {
        world_map.brightness()[level_at(world_map, pos).max(minimum) as usize]
    }

    /// Delegates to the real `rosebed-light` engine through
    /// `rosebed-world`'s chunk-state bridge.
    pub fn relight_chunk(world_map: &mut World, chunk_x: i32, chunk_z: i32) {
        rosebed_world::light_bridge::relight_chunk(world_map, chunk_x, chunk_z);
    }
}

// ---------------------------------------------------------------------------
// ChunkView
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct ChunkView<'a> {
    pub world_map: &'a World,
    pub x: i32,
    pub z: i32,
}

impl<'a> ChunkView<'a> {
    pub fn at(world_map: &'a World, x: i32, z: i32) -> ChunkView<'a> {
        ChunkView { world_map, x, z }
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&'a Chunk> {
        self.world_map.get_chunk(chunk_x, chunk_z)
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        self.world_map.get_block(pos)
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        self.world_map.get_sky_light(pos)
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        self.world_map.get_block_light(pos)
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        self.world_map.get_block_metadata(pos)
    }
}

// ---------------------------------------------------------------------------
// testing
// ---------------------------------------------------------------------------

pub mod testing {
    use super::{Block, CHUNK_WIDTH, World};

    pub fn flat_world(floor_height: u32) -> World {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x as u32, y, z as u32, Block::stone);
                    y += 1;
                }
            }
        }
        world_map
    }
}
