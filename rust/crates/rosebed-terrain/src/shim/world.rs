//! PORT-STUB: minimal `World`, extracted from `src/world/World.zig`.
//!
//! The real `World` lives in `rosebed-world`, but it cannot be used here: this
//! crate is below it in the dependency graph (`rosebed-world` ->
//! `rosebed-light`/`rosebed-save` -> `rosebed-terrain`), so depending on it
//! would be a cycle. For the same reason the lighting (`rosebed-light`) and
//! persistence (`rosebed-save`) crates are out of reach from here. Only the
//! chunk storage and the block access / generation seam `TerrainGenerator.zig`,
//! `generator.zig` and their tests use are included. Lighting, neighbor
//! notifications, scheduled updates, entities and persistence are applied by
//! the crates above.

use std::collections::HashMap;

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;

use super::GenResult;
use super::chunk::{Chunk, HEIGHT, WIDTH};

/// `generator: anytype` in the original: anything the world can generate
/// through.
pub trait ShapeGenerator {
    fn generate_shape(&mut self, chunk: &mut Chunk);
}

#[derive(Default)]
pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
}

impl World {
    pub fn new() -> World {
        World::default()
    }

    fn floor_div(value: i32, divisor: i32) -> i32 {
        value.div_euclid(divisor)
    }

    fn floor_mod(value: i32, divisor: i32) -> i32 {
        value.rem_euclid(divisor)
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_or_generate_chunk<G: ShapeGenerator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) -> &mut Chunk {
        if !self.chunks.contains_key(&(chunk_x, chunk_z)) {
            // PORT-STUB: `World.loadChunk` (persistence) is not run here:
            // `rosebed-save` depends on this crate, so
            // `rosebed_save::save::Save::read_chunk` cannot be called from
            // below it; `rosebed-world` loads stored chunks before generating.
            let chunk = self
                .chunks
                .entry((chunk_x, chunk_z))
                .or_insert_with(|| Chunk::new(chunk_x, chunk_z));
            generator.generate_shape(chunk);
            // PORT-STUB: `light.generateSkylightMap` is not run here:
            // `rosebed-light` depends on this crate, so
            // `rosebed_light::light::generate_skylight_map` cannot be called
            // from below it; `rosebed-world` relights the chunk after the
            // shape pass.
        }
        self.chunks.get_mut(&(chunk_x, chunk_z)).unwrap()
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return Block::air;
        };
        chunk.get_block(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) -> GenResult<()> {
        self.set_block_and_metadata_with_notify(pos, id, 0)
    }

    /// The block and metadata half of `World.setBlockAndMetadataWithNotify`.
    ///
    /// The block and metadata are written exactly as in the original. The
    /// notification chain it runs afterwards is kept as a stub because none
    /// of the hook owners can run against this container: `rosebed-redstone`
    /// drives the real `rosebed_world::world::World` and sits above this
    /// crate; `rosebed-leaf-decay`, `rosebed-block-update` and
    /// `rosebed-bed-tnt` each drive their own concrete `World` shim with no
    /// shared trait to implement; and `rosebed-fluid`'s `FluidWorld` trait
    /// needs scheduled-tick, update-queue, random and dropped-item state this
    /// generation container does not have. The full chain lives in
    /// `rosebed-world`, above this crate.
    pub fn set_block_and_metadata_with_notify(
        &mut self,
        pos: BlockPos,
        id: Block,
        meta: u8,
    ) -> GenResult<()> {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Ok(());
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return Ok(());
        };
        let local_x = Self::floor_mod(pos.x, WIDTH as i32) as u32;
        let local_y = pos.y as u32;
        let local_z = Self::floor_mod(pos.z, WIDTH as i32) as u32;
        let _previous = chunk.get_block(local_x, local_y, local_z);
        let _previous_meta = chunk.get_block_metadata(local_x, local_y, local_z);
        chunk.set_block(local_x, local_y, local_z, id);
        // PORT-STUB: `redstone.onBlockRemoved(self, pos, previous,
        // previous_meta)` would run here when `previous != id`;
        // `rosebed-redstone` drives `rosebed_world::world::World`, which is
        // above this crate.
        chunk.set_block_metadata(local_x, local_y, local_z, meta);
        // PORT-STUB: `leaf_decay.onBlockRemoved(self, pos, previous)` would run
        // here when `previous != id`; `rosebed-leaf-decay` drives its own
        // concrete `World` shim.
        // PORT-STUB: `onBlockAdded` and `notifyBlockChange` (fluid, falling
        // blocks, TNT, redstone and neighbor updates) are not run; each hook
        // owner needs world state this container does not carry (see above).
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_block_with_notify_places_the_block_and_resets_metadata() {
        let mut world = World::new();
        let chunk = world.create_chunk(0, 0);
        chunk.set_block(3, 70, 4, Block::stone);
        chunk.set_block_metadata(3, 70, 4, 7);

        world
            .set_block_with_notify(BlockPos::new(3, 70, 4), Block::snow_layer)
            .unwrap();

        let chunk = world.get_chunk(0, 0).unwrap();
        assert_eq!(Block::snow_layer, chunk.get_block(3, 70, 4));
        assert_eq!(0, chunk.get_block_metadata(3, 70, 4));
    }

    #[test]
    fn set_block_and_metadata_with_notify_keeps_the_given_metadata() {
        let mut world = World::new();
        world.create_chunk(0, 0);

        world
            .set_block_and_metadata_with_notify(BlockPos::new(8, 64, 8), Block::leaves, 3)
            .unwrap();

        let chunk = world.get_chunk(0, 0).unwrap();
        assert_eq!(Block::leaves, chunk.get_block(8, 64, 8));
        assert_eq!(3, chunk.get_block_metadata(8, 64, 8));
    }

    #[test]
    fn a_write_outside_a_loaded_chunk_is_dropped_without_creating_one() {
        let mut world = World::new();
        world.create_chunk(0, 0);

        world
            .set_block_and_metadata_with_notify(BlockPos::new(40, 64, 8), Block::stone, 2)
            .unwrap();

        assert!(world.get_chunk(2, 0).is_none());
    }
}
