//! PORT-STUB: stands in for `src/world/World.zig`.
//!
//! The World surface `block_update.zig` touches is extracted here: chunk
//! storage with world-coordinate block/metadata/light access, the notify path
//! (`setBlock*WithNotify` -> neighbour changes), scheduled block updates and
//! the queues that updates fill (`dropped`, `falling`, `evaporated`), signs and
//! the random source. The rest of `World.zig` (entities, saving, fluids, TNT,
//! redstone, map data, sounds...) is not needed by this port.
//!
//! Allocation-error return values in the Zig signatures become infallible
//! here, matching the other Rust ports in this repository: Rust's `Vec`/`Box`
//! allocation failure aborts instead of returning an error.

use std::collections::{HashMap, HashSet};

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::JavaRandom;

use crate::block_update;
use crate::shims::block::{Block, Stack};
use crate::shims::chunk::{self, Chunk};

pub const LOAD_RADIUS: i32 = 8;
pub const MAX_TICKS_PER_UPDATE: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScheduledTickKey {
    pub pos: BlockPos,
    pub id: Block,
}

#[derive(Clone, Copy, Debug)]
pub struct ScheduledTick {
    pub pos: BlockPos,
    pub id: Block,
    pub time: i64,
}

impl ScheduledTick {
    pub fn key(self) -> ScheduledTickKey {
        ScheduledTickKey {
            pos: self.pos,
            id: self.id,
        }
    }

    fn soonest_first(a: &ScheduledTick, b: &ScheduledTick) -> std::cmp::Ordering {
        a.time.cmp(&b.time)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

#[derive(Clone, Copy, Debug)]
pub struct FallingBlock {
    pub pos: BlockPos,
    pub id: Block,
}

/// `sign.Sign`: the ported tests only add and remove the entry, never read it.
#[derive(Clone, Debug, Default)]
pub struct Sign;

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub scheduled: Vec<ScheduledTick>,
    scheduled_keys: HashSet<ScheduledTickKey>,
    due: Vec<ScheduledTick>,
    pub changed: Vec<BlockPos>,
    pub dropped: Vec<DroppedBlock>,
    pub falling: Vec<FallingBlock>,
    pub evaporated: Vec<BlockPos>,
    pub signs: HashMap<BlockPos, Sign>,
    pub rand: JavaRandom,
    pub time: i64,
    pub skylight_subtracted: u8,
    pub scheduled_updates_are_immediate: bool,
    pub editing_blocks: bool,
    pub has_sky: bool,
}

fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

impl World {
    pub fn init() -> World {
        World {
            chunks: HashMap::new(),
            scheduled: Vec::new(),
            scheduled_keys: HashSet::new(),
            due: Vec::new(),
            changed: Vec::new(),
            dropped: Vec::new(),
            falling: Vec::new(),
            evaporated: Vec::new(),
            signs: HashMap::new(),
            rand: JavaRandom::new(0),
            time: 0,
            skylight_subtracted: 0,
            scheduled_updates_are_immediate: false,
            editing_blocks: false,
            has_sky: true,
        }
    }

    /// PORT-STUB: Rust frees the collections on drop, so there is nothing to do.
    pub fn deinit(&mut self) {}

    // -- chunks -------------------------------------------------------------

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(Chunk::init)
    }

    // -- block access -------------------------------------------------------

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return Block::air;
        };
        chunk.get_block(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
            value,
        );
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 {
            return 0;
        }
        if pos.y >= chunk::HEIGHT as i32 {
            return 15;
        }
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_sky_light(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_sky_light(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
            value,
        );
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_light(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_light(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
            value,
        );
    }

    pub fn can_block_see_the_sky(&self, pos: BlockPos) -> bool {
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, chunk::WIDTH as i32),
            floor_div(pos.z, chunk::WIDTH as i32),
        ) else {
            return false;
        };
        let height = chunk.get_height_value(
            floor_mod(pos.x, chunk::WIDTH as i32) as u32,
            floor_mod(pos.z, chunk::WIDTH as i32) as u32,
        );
        pos.y >= height as i32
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
        if max_y < 0 || min_y >= chunk::HEIGHT as i32 {
            return false;
        }
        let width = chunk::WIDTH as i32;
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

    // -- notifications ------------------------------------------------------

    pub fn mark_changed(&mut self, pos: BlockPos) {
        self.changed.push(pos);
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return;
        }
        let chunk_x = floor_div(pos.x, chunk::WIDTH as i32);
        let chunk_z = floor_div(pos.z, chunk::WIDTH as i32);
        if self.get_chunk(chunk_x, chunk_z).is_none() {
            return;
        }
        let local_x = floor_mod(pos.x, chunk::WIDTH as i32) as u32;
        let local_z = floor_mod(pos.z, chunk::WIDTH as i32) as u32;
        let y = pos.y as u32;

        let (_previous, _previous_meta) = {
            let chunk = self.get_chunk_mut(chunk_x, chunk_z).unwrap();
            let previous = chunk.get_block(local_x, y, local_z);
            let previous_meta = chunk.get_block_metadata(local_x, y, local_z);
            chunk.set_block(local_x, y, local_z, id);
            (previous, previous_meta)
        };
        // PORT-STUB: `redstone.onBlockRemoved(self, pos, previous, previous_meta)`
        // would run here when `previous != id`; redstone is ported elsewhere.
        self.get_chunk_mut(chunk_x, chunk_z)
            .unwrap()
            .set_block_metadata(local_x, y, local_z, meta);
        // PORT-STUB: `leaf_decay.onBlockRemoved(self, pos, previous)` would run
        // here when `previous != id`; leaf decay is ported elsewhere.
        self.on_block_added(pos, id);
        self.notify_block_change(pos);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= chunk::HEIGHT as i32 {
            return;
        }
        if self
            .get_chunk(
                floor_div(pos.x, chunk::WIDTH as i32),
                floor_div(pos.z, chunk::WIDTH as i32),
            )
            .is_none()
        {
            return;
        }
        self.set_block_metadata(pos, meta);
        self.notify_block_change(pos);
    }

    fn on_block_added(&mut self, pos: BlockPos, id: Block) {
        // PORT-STUB: World.zig also runs the fire/portal, fluid, dispenser,
        // rail, TNT and redstone added-block hooks here. `block_update.zig`
        // only needs the falling-block schedule.
        if id.is_falling() {
            self.schedule_block_update(pos, id, id.tick_rate());
        }
    }

    pub fn notify_block_change(&mut self, pos: BlockPos) {
        self.mark_changed(pos);
        let id = self.get_block(pos);
        self.notify_blocks_of_neighbor_change(pos, id);
    }

    pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
        if self.editing_blocks {
            return;
        }
        for offset in [
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            self.on_neighbor_block_change(pos.offset(offset.0, offset.1, offset.2), source);
        }
    }

    fn on_neighbor_block_change(&mut self, pos: BlockPos, _source: Block) {
        let id = self.get_block(pos);
        // PORT-STUB: fluid, TNT and redstone neighbour hooks are omitted.
        if id.is_falling() {
            self.schedule_block_update(pos, id, id.tick_rate());
        }
        block_update::on_neighbor_change(self, pos);
    }

    // -- scheduled updates --------------------------------------------------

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
            // PORT-STUB: `fluid.tick` for liquids is omitted.
            if id.is_falling() {
                block_update::tick_falling(self, pos);
            }
            // PORT-STUB: `redstone.tick` is omitted.
            return;
        }

        let entry = ScheduledTick {
            pos: BlockPos::new(pos.x, pos.y, pos.z),
            id,
            time: self.time + delay as i64,
        };
        if !self.scheduled_keys.insert(entry.key()) {
            return;
        }
        self.scheduled.push(entry);
    }

    pub fn tick_updates(&mut self) {
        self.scheduled
            .sort_unstable_by(ScheduledTick::soonest_first);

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
        self.due.extend_from_slice(&self.scheduled[0..count]);
        self.scheduled.drain(0..count);
        for entry in &self.due {
            self.scheduled_keys.remove(&entry.key());
        }

        let radius = LOAD_RADIUS;
        let due = std::mem::take(&mut self.due);
        for entry in due {
            let pos = entry.pos;
            if !self.chunks_exist(
                pos.x - radius,
                pos.y - radius,
                pos.z - radius,
                pos.x + radius,
                pos.y + radius,
                pos.z + radius,
            ) {
                continue;
            }
            if self.get_block(pos) != entry.id {
                continue;
            }
            // PORT-STUB: `fluid.tick` and `redstone.tick` are omitted.
            if entry.id.is_falling() {
                block_update::tick_falling(self, pos);
            }
            if let Some(hook) = entry.id.def().on_tick {
                hook(self, pos, entry.id);
            }
        }
    }

    // -- sounds -------------------------------------------------------------

    /// PORT-STUB: the aux-sfx sink is not part of this shim.
    pub fn play_door_toggle(&self, _pos: BlockPos) {}

    /// PORT-STUB: no sound sink here, but the two random draws the real
    /// `playFizzAt` makes are kept so the RNG stays in step.
    pub fn play_fizz_at(&mut self, _pos: BlockPos) {
        let _pitch = 2.6 + (self.rand.next_float() - self.rand.next_float()) * 0.8;
    }

    // -- tile entities ------------------------------------------------------

    pub fn sign_at(&mut self, pos: BlockPos) -> Option<&mut Sign> {
        self.signs.get_mut(&pos)
    }

    pub fn add_sign(&mut self, pos: BlockPos) -> &mut Sign {
        self.signs.entry(pos).or_default()
    }

    pub fn remove_sign(&mut self, pos: BlockPos) -> Option<Sign> {
        self.signs.remove(&pos)
    }
}
