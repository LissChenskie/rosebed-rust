// PORT-STUB: Minimal extraction of `src/world/World.zig` covering exactly the
// world access, notification and block-update scheduling that `fluid.zig`
// needs. Redstone, falling blocks, tile entities, persistence, lighting,
// entities, sound sinks and render hooks are omitted; the full port will live
// in its own crate.

use std::collections::{HashMap, HashSet};

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::block_shim::{Block, Stack};
use crate::chunk_shim::{Chunk, HEIGHT, WIDTH};

/// From `World.load_radius`.
const LOAD_RADIUS: i32 = 8;

/// From `World.max_ticks_per_update`.
pub const MAX_TICKS_PER_UPDATE: usize = 1000;

/// From `World.ChunkCoord`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

/// From `World.DroppedBlock`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

/// From `World.ScheduledTick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledTick {
    pub pos: BlockPos,
    pub id: Block,
    pub time: i64,
}

impl ScheduledTick {
    fn key(self) -> Key {
        Key {
            pos: self.pos,
            id: self.id,
        }
    }

    /// From `ScheduledTick.soonestFirst`.
    fn soonest_first(a: &ScheduledTick, b: &ScheduledTick) -> std::cmp::Ordering {
        a.time.cmp(&b.time)
    }
}

/// From `ScheduledTick.Key`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub pos: BlockPos,
    pub id: Block,
}

/// PORT-STUB: subset of `World`. `allocator` is dropped (Rust collections own
/// their storage), as is the single-entry chunk cache (a lookup accelerator
/// with no observable effect).
pub struct World {
    pub chunks: HashMap<ChunkCoord, Box<Chunk>>,
    pub scheduled: Vec<ScheduledTick>,
    pub scheduled_keys: HashSet<Key>,
    pub due: Vec<ScheduledTick>,
    pub changed: Vec<BlockPos>,
    pub dropped: Vec<DroppedBlock>,
    pub rand: JavaRandom,
    pub time: i64,
    pub scheduled_updates_are_immediate: bool,
    pub editing_blocks: bool,
    pub has_sky: bool,
}

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

impl World {
    /// From `World.init` (`rand` keeps the original `JavaRandom.init(0)`).
    pub fn new() -> World {
        World {
            chunks: HashMap::new(),
            scheduled: Vec::new(),
            scheduled_keys: HashSet::new(),
            due: Vec::new(),
            changed: Vec::new(),
            dropped: Vec::new(),
            rand: JavaRandom::new(0),
            time: 0,
            scheduled_updates_are_immediate: false,
            editing_blocks: false,
            has_sky: true,
        }
    }

    /// From `World.getChunk`.
    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks
            .get(&ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            })
            .map(|chunk| &**chunk)
    }

    fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks
            .get_mut(&ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            })
            .map(|chunk| &mut **chunk)
    }

    /// From `World.createChunk`.
    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry(ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            })
            .or_insert_with(|| Box::new(Chunk::init(chunk_x, chunk_z)))
    }

    /// From `World.getBlock`.
    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::Air;
        }
        let chunk = match self.get_chunk(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return Block::Air,
        };
        chunk.get_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    /// From `World.setBlock`.
    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let chunk = match self.get_chunk_mut(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
    }

    /// From `World.getBlockMetadata`.
    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let chunk = match self.get_chunk(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    /// From `World.setBlockMetadata`.
    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let chunk = match self.get_chunk_mut(
            floor_div(pos.x, WIDTH as i32),
            floor_div(pos.z, WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }

    /// From `World.markChanged`.
    pub fn mark_changed(&mut self, pos: BlockPos) {
        self.changed.push(pos);
        // PORT-STUB: the render `access.markBlockNeedsUpdate` hook is omitted.
    }

    /// From `World.playFizzAt`. The sound sink is not part of the shim, but the
    /// two `nextFloat` draws are kept: the original evaluates the pitch
    /// expression (and therefore advances `rand`) even without a sink.
    pub fn play_fizz_at(&mut self, _pos: BlockPos) {
        let a = self.rand.next_float();
        let b = self.rand.next_float();
        let _pitch = 2.6 + (a - b) * 0.8;
    }

    /// From `World.setBlockWithNotify`.
    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    /// From `World.setBlockAndMetadataWithNotify`.
    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let chunk_x = floor_div(pos.x, WIDTH as i32);
        let chunk_z = floor_div(pos.z, WIDTH as i32);
        let local_x = floor_mod(pos.x, WIDTH as i32) as u32;
        let local_z = floor_mod(pos.z, WIDTH as i32) as u32;
        let y = pos.y as u32;

        {
            let chunk = match self.get_chunk_mut(chunk_x, chunk_z) {
                Some(chunk) => chunk,
                None => return,
            };
            let _previous = chunk.get_block(local_x, y, local_z);
            let _previous_meta = chunk.get_block_metadata(local_x, y, local_z);
            chunk.set_block(local_x, y, local_z, id);
            // PORT-STUB: `redstone.onBlockRemoved` is omitted.
            chunk.set_block_metadata(local_x, y, local_z, meta);
            // PORT-STUB: `leaf_decay.onBlockRemoved` is omitted.
        }

        self.on_block_added(pos, id);
        self.notify_block_change(pos);
    }

    /// From `World.setBlockMetadataWithNotify`.
    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        if self
            .get_chunk(
                floor_div(pos.x, WIDTH as i32),
                floor_div(pos.z, WIDTH as i32),
            )
            .is_none()
        {
            return;
        }
        self.set_block_metadata(pos, meta);
        self.notify_block_change(pos);
    }

    /// From `World.notifyBlockChange`.
    pub fn notify_block_change(&mut self, pos: BlockPos) {
        self.mark_changed(pos);
        let source = self.get_block(pos);
        self.notify_blocks_of_neighbor_change(pos, source);
    }

    /// From `World.notifyBlocksOfNeighborChange`.
    pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
        if self.editing_blocks {
            return;
        }
        self.on_neighbor_block_change(pos.offset(-1, 0, 0), source);
        self.on_neighbor_block_change(pos.offset(1, 0, 0), source);
        self.on_neighbor_block_change(pos.offset(0, -1, 0), source);
        self.on_neighbor_block_change(pos.offset(0, 1, 0), source);
        self.on_neighbor_block_change(pos.offset(0, 0, -1), source);
        self.on_neighbor_block_change(pos.offset(0, 0, 1), source);
    }

    /// From `World.onBlockAdded` (only the liquid branch is kept).
    fn on_block_added(&mut self, pos: BlockPos, id: Block) {
        // PORT-STUB: fire/portal, falling block, dispenser, rail, TNT and
        // redstone hooks from the original are omitted.
        if id.is_liquid() {
            crate::fluid::on_block_added(self, pos);
        }
    }

    /// From `World.onNeighborBlockChange` (only the liquid branch is kept).
    fn on_neighbor_block_change(&mut self, pos: BlockPos, _source: Block) {
        let id = self.get_block(pos);
        if id.is_liquid() {
            crate::fluid::on_neighbor_change(self, pos);
        }
        // PORT-STUB: falling block, TNT, block_update and redstone hooks are
        // omitted.
    }

    /// From `World.chunksExist`.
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
        let mut chunk_x = floor_div(min_x, width);
        while chunk_x <= floor_div(max_x, width) {
            let mut chunk_z = floor_div(min_z, width);
            while chunk_z <= floor_div(max_z, width) {
                if self.get_chunk(chunk_x, chunk_z).is_none() {
                    return false;
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        true
    }

    /// From `World.scheduleBlockUpdate`.
    pub fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
        let radius = LOAD_RADIUS;
        if !self.chunks_exist(
            pos.x - radius,
            pos.y - radius,
            pos.z - radius,
            pos.x + radius,
            pos.y + radius,
            pos.z + radius,
        ) {
            return;
        }

        if self.scheduled_updates_are_immediate {
            if self.get_block(pos) != id {
                return;
            }
            if id.is_liquid() {
                crate::fluid::tick(self, pos);
            }
            // PORT-STUB: falling-block and redstone immediate ticks omitted.
            return;
        }

        let entry = ScheduledTick {
            pos,
            id,
            time: self.time + i64::from(delay),
        };
        if !self.scheduled_keys.insert(entry.key()) {
            return;
        }
        self.scheduled.push(entry);
    }

    /// From `World.tickUpdates`.
    pub fn tick_updates(&mut self) {
        self.scheduled.sort_by(ScheduledTick::soonest_first);

        let mut count: usize = 0;
        while count < self.scheduled.len() && count < MAX_TICKS_PER_UPDATE {
            if self.scheduled[count].time > self.time {
                break;
            }
            count += 1;
        }
        if count == 0 {
            return;
        }

        self.due.clear();
        self.due.extend_from_slice(&self.scheduled[..count]);
        self.scheduled.drain(..count);
        for entry in &self.due {
            self.scheduled_keys.remove(&entry.key());
        }

        let due = std::mem::take(&mut self.due);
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
                crate::fluid::tick(self, pos);
            }
            // PORT-STUB: falling-block, redstone and per-block on_tick hooks
            // omitted.
        }
    }
}

/// From `World.floorDiv` (`@divFloor`; the divisor is always positive here).
fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

/// From `World.floorMod` (`@mod`; the divisor is always positive here).
fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}
