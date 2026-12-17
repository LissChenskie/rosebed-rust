//! A small in-memory world used by the fluid tests.
//!
//! It implements [`FluidWorld`] directly so the simulation can be exercised
//! without `rosebed-fluid` depending on `rosebed-world`. Storage, scheduled
//! updates, drops and notifications mirror the parts of `World.zig` the fluid
//! code touches; everything else (lighting, tile entities, saving, ...) is
//! left out on purpose.

use std::collections::HashMap;

use rosebed_block::block::{Block, Stack};
use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::fluid::{self, BlockView, FluidWorld};

/// From `World.load_radius`.
const LOAD_RADIUS: i32 = 8;

/// One entry of the scheduled-update queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledTick {
    pub pos: BlockPos,
    pub id: Block,
    pub time: i64,
}

/// A minimal stand-in for `rosebed_world::world::World`.
pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub scheduled: Vec<ScheduledTick>,
    pub changed: Vec<BlockPos>,
    pub dropped: Vec<Stack>,
    pub rand: JavaRandom,
    pub time: i64,
    pub has_sky: bool,
}

impl Default for World {
    fn default() -> Self {
        World {
            chunks: HashMap::new(),
            scheduled: Vec::new(),
            changed: Vec::new(),
            dropped: Vec::new(),
            rand: JavaRandom::new(0),
            time: 0,
            has_sky: true,
        }
    }
}

impl World {
    pub fn new() -> World {
        World::default()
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

    fn floor_div(value: i32, divisor: i32) -> i32 {
        value.div_euclid(divisor)
    }

    fn local(pos: i32) -> u32 {
        pos.rem_euclid(WIDTH as i32) as u32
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
        chunk.get_block(Self::local(pos.x), pos.y as u32, Self::local(pos.z))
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
        chunk.get_block_metadata(Self::local(pos.x), pos.y as u32, Self::local(pos.z))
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
        chunk.set_block(Self::local(pos.x), pos.y as u32, Self::local(pos.z), id);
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
        chunk.set_block_metadata(Self::local(pos.x), pos.y as u32, Self::local(pos.z), value);
    }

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

    /// From `World.notifyBlockChange`.
    fn notify_block_change(&mut self, pos: BlockPos) {
        self.mark_changed(pos);
        let id = self.get_block(pos);
        self.notify_blocks_of_neighbor_change(pos, id);
    }

    /// From `World.tickUpdates`, reduced to the scheduled entries the fluid
    /// tests produce.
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
            let pos = entry.pos;
            if !self.chunks_exist(
                pos.x - LOAD_RADIUS,
                pos.y - LOAD_RADIUS,
                pos.z - LOAD_RADIUS,
                pos.x + LOAD_RADIUS,
                pos.y + LOAD_RADIUS,
                pos.z + LOAD_RADIUS,
            ) {
                continue;
            }
            if self.get_block(pos) != entry.id {
                continue;
            }
            if entry.id.is_liquid() {
                fluid::tick(self, pos);
            }
        }
    }

    pub fn dropped_stacks(&self) -> Vec<Stack> {
        self.dropped.clone()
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
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        if self
            .get_chunk(
                World::floor_div(pos.x, WIDTH as i32),
                World::floor_div(pos.z, WIDTH as i32),
            )
            .is_none()
        {
            return;
        }
        World::set_block(self, pos, id);
        World::set_block_metadata(self, pos, meta);
        fluid::on_block_added(self, pos);
        self.notify_block_change(pos);
    }

    fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        if self
            .get_chunk(
                World::floor_div(pos.x, WIDTH as i32),
                World::floor_div(pos.z, WIDTH as i32),
            )
            .is_none()
        {
            return;
        }
        World::set_block_metadata(self, pos, meta);
        self.notify_block_change(pos);
    }

    fn mark_changed(&mut self, pos: BlockPos) {
        self.changed.push(pos);
    }

    fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, _source: Block) {
        for offset in [
            [-1, 0, 0],
            [1, 0, 0],
            [0, -1, 0],
            [0, 1, 0],
            [0, 0, -1],
            [0, 0, 1],
        ] {
            let neighbour = pos.offset(offset[0], offset[1], offset[2]);
            if self.get_block(neighbour).is_liquid() {
                fluid::on_neighbor_change(self, neighbour);
            }
        }
    }

    fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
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
        if self
            .scheduled
            .iter()
            .any(|entry| entry.pos == pos && entry.id == id)
        {
            return;
        }
        self.scheduled.push(ScheduledTick {
            pos,
            id,
            time: self.time + delay as i64,
        });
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
