//! PORT-STUB: minimal `World` shim, extracted from `src/world/World.zig`.
//!
//! `rosebed-world` is the real port, but it cannot be depended on from here:
//! it depends on `rosebed-light`, which depends on `rosebed-terrain`, which
//! depends on this crate. So this shim keeps only the chunk storage, block
//! access, the neighbor-notification hooks `portal.zig` relies on, and the
//! generate/decorate seam the `NetherGenerator` tests use. Fluids, redstone,
//! entities, persistence and the remaining block-update hooks live in their
//! own crates and are not wired in here.

use std::collections::{HashMap, HashSet};

use rosebed_core::world::block_pos::BlockPos;

use crate::portal;
use crate::shim::block::Block;
use crate::shim::chunk::{Chunk, HEIGHT, WIDTH};
use crate::shim::light;

/// `generator: anytype` in the original: anything the world can generate and
/// decorate through.
pub trait Generator {
    fn generate_shape(&mut self, chunk: &mut Chunk);
    fn decorate_chunk(&mut self, world: &mut World, chunk_x: i32, chunk_z: i32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorateStep {
    Generated,
    Decorated,
    Done,
}

#[derive(Default)]
pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub decorated: HashSet<(i32, i32)>,
    pub editing_blocks: bool,
    pub scheduled_updates_are_immediate: bool,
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
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn get_or_generate_chunk<G: Generator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) -> &mut Chunk {
        if !self.chunks.contains_key(&(chunk_x, chunk_z)) {
            // PORT-STUB: World.loadChunk (persistence) lives in
            // `rosebed-world`/`rosebed-save`, which cannot be depended on from
            // here (dependency cycle); chunks are always freshly generated.
            let chunk = self
                .chunks
                .entry((chunk_x, chunk_z))
                .or_insert_with(|| Chunk::init(chunk_x, chunk_z));
            generator.generate_shape(chunk);
            light::generate_skylight_map(chunk);
        }
        self.chunks.get_mut(&(chunk_x, chunk_z)).unwrap()
    }

    pub fn is_decorated(&self, chunk_x: i32, chunk_z: i32) -> bool {
        self.decorated.contains(&(chunk_x, chunk_z))
    }

    pub fn mark_decorated(&mut self, chunk_x: i32, chunk_z: i32) {
        self.decorated.insert((chunk_x, chunk_z));
    }

    pub fn step_decorate<G: Generator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) -> DecorateStep {
        if self.is_decorated(chunk_x, chunk_z) {
            return DecorateStep::Done;
        }

        for dx in -1..=1 {
            for dz in -1..=1 {
                if self.get_chunk(chunk_x + dx, chunk_z + dz).is_some() {
                    continue;
                }
                self.get_or_generate_chunk(generator, chunk_x + dx, chunk_z + dz);
                return DecorateStep::Generated;
            }
        }

        generator.decorate_chunk(self, chunk_x, chunk_z);
        self.mark_decorated(chunk_x, chunk_z);
        light::relight_chunk(self, chunk_x, chunk_z);
        DecorateStep::Decorated
    }

    pub fn ensure_decorated<G: Generator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) {
        loop {
            let step = self.step_decorate(generator, chunk_x, chunk_z);
            if step != DecorateStep::Generated {
                return;
            }
        }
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

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_sky_light(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_sky_light(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_light(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_light(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let (chunk_x, chunk_z) = (
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        );
        let (local_x, local_z) = (
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
        );
        let Some(chunk) = self.chunks.get_mut(&(chunk_x, chunk_z)) else {
            return;
        };
        let previous = chunk.get_block(local_x, pos.y as u32, local_z);
        let _previous_meta = chunk.get_block_metadata(local_x, pos.y as u32, local_z);
        chunk.set_block(local_x, pos.y as u32, local_z, id);
        // PORT-STUB: redstone.onBlockRemoved is ported in `rosebed-redstone`,
        // but that crate is bound to its own world shim and the real
        // `rosebed-world` cannot be reached from here (dependency cycle).
        chunk.set_block_metadata(local_x, pos.y as u32, local_z, meta);
        // PORT-STUB: leaf_decay.onBlockRemoved is ported in
        // `rosebed-leaf-decay`, whose world seam is likewise a local shim.
        let _ = previous;

        self.on_block_added(pos, id);
        self.notify_block_change(pos);
    }

    fn on_block_added(&mut self, pos: BlockPos, id: Block) {
        if id == Block::fire && self.get_block(pos.offset(0, -1, 0)) == Block::obsidian {
            let _ = portal::try_create(self, pos);
        }
        // PORT-STUB: liquid, falling, dispenser, rail, tnt and redstone hooks
        // are ported in their own crates, but those crates are bound to local
        // world shims and the real `rosebed-world` is unreachable from here
        // (dependency cycle).
    }

    pub fn notify_block_change(&mut self, pos: BlockPos) {
        // PORT-STUB: World.markChanged lives in `rosebed-world`, which cannot
        // be depended on from here (dependency cycle).
        let source = self.get_block(pos);
        self.notify_blocks_of_neighbor_change(pos, source);
    }

    pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, _source: Block) {
        if self.editing_blocks {
            return;
        }
        for (dx, dy, dz) in [
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            self.on_neighbor_block_change(pos.offset(dx, dy, dz));
        }
    }

    fn on_neighbor_block_change(&mut self, pos: BlockPos) {
        let id = self.get_block(pos);
        // PORT-STUB: fluid, falling, tnt and redstone hooks are ported in
        // their own crates, but those are bound to local world shims.
        if id == Block::portal {
            portal::on_neighbor_change(self, pos);
            return;
        }
        // PORT-STUB: block_update.popIfUnsupported is ported in
        // `rosebed-block-update`, whose World seam is likewise a local shim.
    }
}
