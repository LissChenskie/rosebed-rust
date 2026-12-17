//! Minimal local shims for the `World`, `light` and `mob_spawner` APIs the
//! ported modules use.
//!
//! `Chunk`, `Chest` and the fluid simulation come from their real workspace
//! ports (`rosebed-chunk`, `rosebed-tiles`, `rosebed-fluid`). The `World`,
//! `light` and `MobSpawner` shims cannot: this crate sits below
//! `rosebed-terrain` in the dependency graph, so depending on
//! `rosebed-world`/`rosebed-light`/`rosebed-mobs` would be a cycle. Each
//! remaining shim documents that reason.

use std::collections::HashMap;

use rosebed_block::block::Block;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

pub use rosebed_chunk::chunk::{Chunk, HEIGHT, VOLUME, WIDTH};
pub use rosebed_tiles::chest::Chest;

pub const SLOT_COUNT: usize = rosebed_tiles::chest::slot_count;

// PORT-STUB (kept): the real record is `rosebed_world::world::ScheduledTick`
// (same `pos`/`id`/`time` fields). It stays local because this crate cannot
// depend on `rosebed-world`: rosebed-world -> rosebed-light ->
// rosebed-terrain -> rosebed-worldgen-features is a dependency cycle. The
// payload mirrors the real record so callers can observe the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledTick {
    pub pos: BlockPos,
    pub id: Block,
    pub time: i64,
}

// PORT-STUB (kept): `rosebed_world::world::World` is the real port, but the
// same cycle (rosebed-world -> rosebed-light -> rosebed-terrain ->
// rosebed-worldgen-features) makes it unreachable from here. This keeps only
// what the ported modules touch: real `rosebed-chunk` columns, real
// `rosebed-tiles` chests, the `rosebed-fluid` `BlockView`/`FluidWorld` hooks,
// and the scheduled-tick queue.
pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
    chests: HashMap<BlockPos, Chest>,
    mob_spawners: HashMap<BlockPos, MobSpawner>,
    pub scheduled: Vec<ScheduledTick>,
    pub scheduled_updates_are_immediate: bool,
    pub time: i64,
    pub rand: JavaRandom,
    pub changed: Vec<BlockPos>,
    pub has_sky: bool,
}

impl Default for World {
    fn default() -> World {
        World {
            chunks: HashMap::new(),
            chests: HashMap::new(),
            mob_spawners: HashMap::new(),
            scheduled: Vec::new(),
            scheduled_updates_are_immediate: false,
            time: 0,
            rand: JavaRandom::new(0),
            changed: Vec::new(),
            has_sky: true,
        }
    }
}

fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

impl World {
    /// Stands in for `World.init(allocator)`; Rust has no allocator argument.
    pub fn new() -> World {
        World::default()
    }

    /// Stands in for `World.deinit()`; Rust frees on drop.
    pub fn deinit(&mut self) {}

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)) else {
            return Block::air;
        };
        chunk.get_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)))
        else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self
            .chunks
            .get_mut(&(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32)))
        else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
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

    /// From `World.setBlockWithNotify`.
    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    /// From `World.setBlockAndMetadataWithNotify`, carrying the block-added and
    /// neighbour hooks that have a port here. The redstone, leaf-decay and
    /// block-update hooks live in `rosebed-world` and are not reproduced; the
    /// fluid hook is the real `rosebed-fluid` simulation, which is why the
    /// spring tests run.
    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        if self
            .get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32))
            .is_none()
        {
            return;
        }
        self.set_block(pos, id);
        self.set_block_metadata(pos, meta);
        self.on_block_added(pos, id);
        self.notify_block_change(pos);
    }

    /// From `World.onBlockAdded`, reduced to the fluid hook.
    fn on_block_added(&mut self, pos: BlockPos, id: Block) {
        if id.is_liquid() {
            rosebed_fluid::fluid::on_block_added(self, pos);
        }
    }

    /// From `World.setBlockMetadataWithNotify`.
    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        if self
            .get_chunk(floor_div(pos.x, WIDTH as i32), floor_div(pos.z, WIDTH as i32))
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
        let id = self.get_block(pos);
        self.notify_blocks_of_neighbor_change(pos, id);
    }

    /// From `World.notifyBlocksOfNeighborChange`, reduced to the fluid hook.
    pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, _source: Block) {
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
                rosebed_fluid::fluid::on_neighbor_change(self, neighbour);
            }
        }
    }

    /// From `World.markChanged`; the renderer hook is not part of this shim.
    pub fn mark_changed(&mut self, pos: BlockPos) {
        self.changed.push(pos);
    }

    /// From `World.scheduleBlockUpdate`, reduced to the fluid branch: with
    /// immediate updates on (as during spring generation) the tick runs now,
    /// otherwise it is queued for [`World::tick_updates`].
    pub fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
        let radius = 8;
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
                rosebed_fluid::fluid::tick(self, pos);
            }
            return;
        }

        let entry = ScheduledTick {
            pos,
            id,
            time: self.time + delay as i64,
        };
        if self
            .scheduled
            .iter()
            .any(|queued| queued.pos == entry.pos && queued.id == entry.id)
        {
            return;
        }
        self.scheduled.push(entry);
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
            let pos = entry.pos;
            if !self.chunks_exist(
                pos.x - 8,
                pos.y - 8,
                pos.z - 8,
                pos.x + 8,
                pos.y + 8,
                pos.z + 8,
            ) {
                continue;
            }
            if self.get_block(pos) != entry.id {
                continue;
            }
            if entry.id.is_liquid() {
                rosebed_fluid::fluid::tick(self, pos);
            }
        }
    }

    pub fn add_chest(&mut self, pos: BlockPos) -> &mut Chest {
        self.chests.entry(pos).or_default()
    }

    pub fn chest_at(&mut self, pos: BlockPos) -> Option<&mut Chest> {
        self.chests.get_mut(&pos)
    }

    pub fn add_mob_spawner(&mut self, pos: BlockPos) -> &mut MobSpawner {
        self.mob_spawners.entry(pos).or_default()
    }
}

impl rosebed_fluid::fluid::BlockView for World {
    fn get_block(&self, pos: BlockPos) -> Block {
        World::get_block(self, pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        World::get_block_metadata(self, pos)
    }
}

impl rosebed_fluid::fluid::FluidWorld for World {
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

    /// The item-drop half of `flow_into` has no entity layer in this shim.
    fn drop_block(&mut self, _pos: BlockPos, _stack: rosebed_block::block::Stack) {}

    fn rand(&mut self) -> &mut JavaRandom {
        &mut self.rand
    }

    fn has_sky(&self) -> bool {
        self.has_sky
    }

    /// The sound sink lives in `rosebed-world`; there is none here.
    fn play_fizz_at(&mut self, _pos: BlockPos) {}
}

// PORT-STUB (kept): `rosebed_light::light::{opacity, column_sky_light}` are
// the real ports (`column_sky_light` is generic over `LightWorld`). They stay
// local because this crate cannot depend on `rosebed-light`: rosebed-light ->
// rosebed-terrain -> rosebed-worldgen-features is a dependency cycle. Both
// functions below mirror the real implementations.
pub mod light {
    use super::*;

    pub fn opacity(id: Block) -> u8 {
        match id {
            Block::flowing_water | Block::stationary_water | Block::ice => 3,
            Block::leaves | Block::web => 1,
            Block::flowing_lava | Block::stationary_lava => 255,
            Block::stairs_wood | Block::stairs_cobblestone | Block::slab | Block::farmland => 255,
            _ => {
                if id.is_opaque_cube() {
                    255
                } else {
                    0
                }
            }
        }
    }

    pub fn column_sky_light(world_map: &World, pos: BlockPos) -> i32 {
        let mut value: i32 = 15;
        let mut above: i32 = 127;
        while above > pos.y {
            value -= opacity(world_map.get_block(BlockPos::new(pos.x, above, pos.z))) as i32;
            if value <= 0 {
                return 0;
            }
            above -= 1;
        }
        value
    }
}

// PORT-STUB (kept): the real state type is
// `rosebed_world::tile_shims::mob_spawner::MobSpawner`, re-exported by
// `rosebed-mobs`, but the same cycle through rosebed-light and rosebed-terrain
// makes it unreachable here. This models only the mob name, the field dungeon
// generation touches, using the real `rosebed-entity-nbt` monster ids.
pub const MAX_MOB_NAME: usize = 32;
pub const DEFAULT_MOB: &[u8] = b"Pig";

#[derive(Clone)]
pub struct MobSpawner {
    mob: [u8; MAX_MOB_NAME],
    mob_length: u8,
}

impl Default for MobSpawner {
    fn default() -> MobSpawner {
        let mut spawner = MobSpawner {
            mob: [0; MAX_MOB_NAME],
            mob_length: 0,
        };
        spawner.set_mob_name(DEFAULT_MOB);
        spawner
    }
}

impl MobSpawner {
    pub fn mob_name(&self) -> &[u8] {
        &self.mob[..self.mob_length as usize]
    }

    pub fn set_mob_name(&mut self, name: &[u8]) {
        let kept = name.len().min(MAX_MOB_NAME);
        self.mob[..kept].copy_from_slice(&name[..kept]);
        self.mob_length = kept as u8;
    }
}
