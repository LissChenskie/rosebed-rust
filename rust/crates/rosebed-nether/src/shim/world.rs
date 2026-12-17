//! PORT-STUB: minimal `World` shim, extracted from `src/world/World.zig`.
//!
//! `rosebed-world` is the real port, but it cannot be depended on from here:
//! it depends on `rosebed-light`, which depends on `rosebed-terrain`, which
//! depends on this crate. So this shim keeps only the chunk storage, block
//! access, the neighbor-notification hooks `portal.zig` relies on, the fluid
//! seam `rosebed-fluid` exposes as a trait, and the generate/decorate seam the
//! `NetherGenerator` tests use. Redstone, entities, persistence and the
//! remaining block-update hooks live in their own crates and are not wired in
//! here.

use std::collections::{HashMap, HashSet};

use rosebed_block::block::Stack;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_fluid::fluid::{self, BlockView, FluidWorld};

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

/// One entry of the scheduled-update queue, mirroring `World.ScheduledTick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledTick {
    pub pos: BlockPos,
    pub id: Block,
    pub time: i64,
}

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub decorated: HashSet<(i32, i32)>,
    pub editing_blocks: bool,
    pub scheduled_updates_are_immediate: bool,
    pub scheduled: Vec<ScheduledTick>,
    pub changed: Vec<BlockPos>,
    pub dropped: Vec<Stack>,
    pub rand: JavaRandom,
    pub time: i64,
    pub has_sky: bool,
}

impl Default for World {
    fn default() -> World {
        World {
            chunks: HashMap::new(),
            decorated: HashSet::new(),
            editing_blocks: false,
            scheduled_updates_are_immediate: false,
            scheduled: Vec::new(),
            changed: Vec::new(),
            dropped: Vec::new(),
            rand: JavaRandom::new(0),
            time: 0,
            // `Dimension.nether.hasSky()` is false.
            has_sky: false,
        }
    }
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

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_metadata(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_metadata(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }

    /// Whether every chunk in the box is loaded, as `World.chunksExist`.
    pub fn chunks_exist(
        &self,
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) -> bool {
        if max_y < 0 || min_y >= HEIGHT as i32 {
            return false;
        }
        let width = WIDTH as i32;
        let mut chunk_x = Self::floor_div(min_x, width);
        while chunk_x <= Self::floor_div(max_x, width) {
            let mut chunk_z = Self::floor_div(min_z, width);
            while chunk_z <= Self::floor_div(max_z, width) {
                if self.get_chunk(chunk_x, chunk_z).is_none() {
                    return false;
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        true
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
        // but that crate is built on `rosebed-world`, which cannot be reached
        // from here (dependency cycle through `rosebed-light`/`rosebed-terrain`).
        chunk.set_block_metadata(local_x, pos.y as u32, local_z, meta);
        // PORT-STUB: leaf_decay.onBlockRemoved is ported in
        // `rosebed-leaf-decay`, whose world seam is still a concrete local
        // test-double `World`, so it cannot take this world.
        let _ = previous;

        self.on_block_added(pos, id);
        self.notify_block_change(pos);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        if self
            .get_chunk(
                Self::floor_div(pos.x, WIDTH as i32),
                Self::floor_div(pos.z, WIDTH as i32),
            )
            .is_none()
        {
            return;
        }
        self.set_block_metadata(pos, meta);
        self.notify_block_change(pos);
    }

    fn on_block_added(&mut self, pos: BlockPos, id: Block) {
        if id == Block::fire && self.get_block(pos.offset(0, -1, 0)) == Block::obsidian {
            let _ = portal::try_create(self, pos);
        }
        if id.is_liquid() {
            fluid::on_block_added(self, pos);
        }
        // PORT-STUB: falling, dispenser, rail, tnt and redstone hooks are
        // ported in their own crates, but each is bound to its own concrete
        // `World` shim (`rosebed-block-update`, `rosebed-piston-rail`,
        // `rosebed-bed-tnt`, `rosebed-redstone`), so none can drive this
        // world; `rosebed-redstone` is additionally built on `rosebed-world`.
    }

    /// From `World.markChanged`; the renderer hook is not part of this shim.
    pub fn mark_changed(&mut self, pos: BlockPos) {
        self.changed.push(pos);
    }

    pub fn notify_block_change(&mut self, pos: BlockPos) {
        // PORT-STUB: World.markChanged lives in `rosebed-world`, which cannot
        // be depended on from here (dependency cycle); this records the
        // position for the fluid seam instead of pinging a renderer.
        self.mark_changed(pos);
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
        if id.is_liquid() {
            fluid::on_neighbor_change(self, pos);
        }
        if id == Block::portal {
            portal::on_neighbor_change(self, pos);
            return;
        }
        // PORT-STUB: falling, tnt and redstone hooks are ported in their own
        // crates, but those are bound to concrete local world shims;
        // `rosebed-redstone` is built on `rosebed-world`, which the dependency
        // cycle keeps out of reach.
        // PORT-STUB: block_update.popIfUnsupported is ported in
        // `rosebed-block-update`, whose World seam is likewise a local shim.
    }

    /// From `World.scheduleBlockUpdate`, reduced to the branches this shim can
    /// run: immediate fluid ticks, or queueing for [`World::tick_updates`].
    pub fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
        const LOAD_RADIUS: i32 = 8;
        if !self.chunks_exist(
            pos.x - LOAD_RADIUS,
            pos.y - LOAD_RADIUS,
            pos.z - LOAD_RADIUS,
            pos.x + LOAD_RADIUS,
            pos.y + LOAD_RADIUS,
            pos.z + LOAD_RADIUS,
        ) {
            return;
        }

        if self.scheduled_updates_are_immediate {
            if self.get_block(pos) != id {
                return;
            }
            if id.is_liquid() {
                fluid::tick(self, pos);
            }
            return;
        }

        if self
            .scheduled
            .iter()
            .any(|queued| queued.pos == pos && queued.id == id)
        {
            return;
        }
        self.scheduled.push(ScheduledTick {
            pos,
            id,
            time: self.time + delay as i64,
        });
    }

    /// From `World.tickUpdates`, reduced to the fluid entries this shim queues.
    pub fn tick_updates(&mut self) {
        self.scheduled.sort_unstable_by(|a, b| a.time.cmp(&b.time));

        let mut count: usize = 0;
        while count < self.scheduled.len() {
            if self.scheduled[count].time > self.time {
                break;
            }
            count += 1;
        }
        if count == 0 {
            return;
        }

        let due: Vec<ScheduledTick> = self.scheduled.drain(..count).collect();
        for entry in due {
            const LOAD_RADIUS: i32 = 8;
            if !self.chunks_exist(
                entry.pos.x - LOAD_RADIUS,
                entry.pos.y - LOAD_RADIUS,
                entry.pos.z - LOAD_RADIUS,
                entry.pos.x + LOAD_RADIUS,
                entry.pos.y + LOAD_RADIUS,
                entry.pos.z + LOAD_RADIUS,
            ) {
                continue;
            }
            if self.get_block(entry.pos) != entry.id {
                continue;
            }
            if entry.id.is_liquid() {
                fluid::tick(self, entry.pos);
            }
        }
    }
}

impl BlockView for World {
    fn get_block(&self, pos: BlockPos) -> Block {
        World::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        World::get_block_metadata(self, pos)
    }
}

impl FluidWorld for World {
    fn set_block(&mut self, pos: BlockPos, id: Block) {
        World::set_block(self, pos, id);
    }

    fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        World::set_block_metadata(self, pos, value);
    }

    fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        World::set_block_with_notify(self, pos, id);
    }

    fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        World::set_block_and_metadata_with_notify(self, pos, id, meta);
    }

    fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        World::set_block_metadata_with_notify(self, pos, meta);
    }

    fn mark_changed(&mut self, pos: BlockPos) {
        World::mark_changed(self, pos);
    }

    fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
        World::notify_blocks_of_neighbor_change(self, pos, source);
    }

    fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
        World::schedule_block_update(self, pos, id, delay);
    }

    fn drop_block(&mut self, _pos: BlockPos, stack: Stack) {
        self.dropped.push(stack);
    }

    fn rand(&mut self) -> &mut JavaRandom {
        &mut self.rand
    }

    fn has_sky(&self) -> bool {
        self.has_sky
    }

    fn play_fizz_at(&mut self, _pos: BlockPos) {}
}
