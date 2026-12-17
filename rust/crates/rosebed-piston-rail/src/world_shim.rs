// PORT-STUB: Local extraction of `src/world/World.zig` covering exactly the
// block access, notification and piston-machinery paths that `piston.zig` and
// `rail.zig` (and their tests) drive. `rosebed-world` is the full port, but its
// `World` still routes rail, redstone, leaf-decay, portal and TNT through
// no-op behavior shims, and it depends on this crate for the moving-piston
// tile state (see `rosebed_world::tile_shims::piston`), so this crate cannot
// depend on it back. The piston and rail logic here therefore keeps its own
// minimal World. Lighting, entities, persistence, sound sinks and render
// hooks are not modelled.

use std::collections::{HashMap, HashSet};

use rosebed_core::math::Vec3;
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;

use crate::assets_shim::Sound;
use crate::block_shim::{self, Block, Side, Stack};
use crate::chunk_shim::{Chunk, HEIGHT, WIDTH};
use crate::piston::{self, Moving};
use crate::rail;
use crate::redstone_shim;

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

/// From `World.PistonShove`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PistonShove {
    pub pos: BlockPos,
    pub state: Moving,
    pub progress: f32,
    pub amount: f32,
}

/// PORT-STUB: subset of `World`. The allocator is dropped (Rust collections own
/// their storage), and the tile-entity maps keep only the `contains` lookups
/// `piston.hasTileEntity` performs (the full `World` keeps the typed furnace,
/// sign, chest, dispenser, ... states themselves).
pub struct World {
    pub chunks: HashMap<ChunkCoord, Box<Chunk>>,
    pub changed: Vec<BlockPos>,
    pub dropped: Vec<DroppedBlock>,
    pub rand: JavaRandom,
    pub editing_blocks: bool,
    pub furnaces: HashSet<BlockPos>,
    pub signs: HashSet<BlockPos>,
    pub pistons: HashMap<BlockPos, Moving>,
    pub piston_updates: Vec<BlockPos>,
    pub piston_shoves: Vec<PistonShove>,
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
            changed: Vec::new(),
            dropped: Vec::new(),
            rand: JavaRandom::new(0),
            editing_blocks: false,
            furnaces: HashSet::new(),
            signs: HashSet::new(),
            pistons: HashMap::new(),
            piston_updates: Vec::new(),
            piston_shoves: Vec::new(),
        }
    }

    /// From `World.deinit`. Rust collections release their storage on drop, so
    /// nothing is left to do.
    pub fn deinit(&mut self) {}

    /// From `World.createChunk`.
    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        let entry = self
            .chunks
            .entry(ChunkCoord {
                x: chunk_x,
                z: chunk_z,
            })
            .or_insert_with(|| Box::new(Chunk::init(chunk_x, chunk_z)));
        &mut **entry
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

    /// From `World.getBlock`.
    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH)) else {
            return Block::air;
        };
        chunk.get_block(
            floor_mod(pos.x, WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH) as u32,
        )
    }

    /// From `World.setBlock`.
    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH))
        else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH) as u32,
            id,
        );
    }

    /// From `World.getBlockMetadata`.
    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT {
            return 0;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH)) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH) as u32,
        )
    }

    /// From `World.setBlockMetadata`.
    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH))
        else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, WIDTH) as u32,
            value,
        );
    }

    /// From `World.playSoundEffect`. The sound sink is not part of the shim;
    /// callers still evaluate the pitch expression first, so `rand` advances
    /// exactly like the original.
    pub fn play_sound_effect(&self, _at: Vec3, _sound: Sound, _volume: f32, _pitch: f32) {}

    /// From `World.markChanged`.
    pub fn mark_changed(&mut self, pos: BlockPos) {
        self.changed.push(pos);
        // PORT-STUB: the render `access.markBlockNeedsUpdate` hook is omitted;
        // this shim has no renderer attached (`rosebed-world` carries an
        // optional `Access` sink for it).
    }

    /// From `World.setBlockWithNotify`.
    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    /// From `World.setBlockAndMetadataWithNotify`.
    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        let chunk_x = floor_div(pos.x, WIDTH);
        let chunk_z = floor_div(pos.z, WIDTH);
        if self.get_chunk(chunk_x, chunk_z).is_none() {
            return;
        }
        let local_x = floor_mod(pos.x, WIDTH) as u32;
        let local_z = floor_mod(pos.z, WIDTH) as u32;
        let y = pos.y as u32;

        let (previous, previous_meta) = {
            let chunk = self.get_chunk_mut(chunk_x, chunk_z).unwrap();
            let previous = chunk.get_block(local_x, y, local_z);
            let previous_meta = chunk.get_block_metadata(local_x, y, local_z);
            chunk.set_block(local_x, y, local_z, id);
            (previous, previous_meta)
        };
        if previous != id {
            redstone_shim::on_block_removed(self, pos, previous, previous_meta);
        }
        self.get_chunk_mut(chunk_x, chunk_z)
            .unwrap()
            .set_block_metadata(local_x, y, local_z, meta);
        // PORT-STUB: `leaf_decay.onBlockRemoved` is omitted; `rosebed-world`
        // calls its own no-op leaf-decay shim here, and the real port
        // (`rosebed-leaf-decay`) is typed to its local `World` double, not a
        // shared trait.
        self.on_block_added(pos, id);
        self.notify_block_change(pos);
    }

    /// From `World.setBlockMetadataWithNotify`.
    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT {
            return;
        }
        if self
            .get_chunk(floor_div(pos.x, WIDTH), floor_div(pos.z, WIDTH))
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

    /// From `World.onNeighborBlockChange` (only the redstone hook is kept).
    fn on_neighbor_block_change(&mut self, pos: BlockPos, source: Block) {
        // PORT-STUB: the fluid, falling-block, TNT and block_update hooks are
        // omitted. `rosebed-fluid` is trait-based (`FluidWorld`), but this shim
        // has no scheduled-update queue, sky flag or fizz sound to drive it
        // (`rosebed-world` runs it for real); `rosebed-block-update` and
        // `rosebed-bed-tnt` are bound to their own `World` containers.
        redstone_shim::on_neighbor_change(self, pos, source);
    }

    /// From `World.onBlockAdded` (only the dispenser, rail and redstone hooks
    /// are kept).
    fn on_block_added(&mut self, pos: BlockPos, id: Block) {
        // PORT-STUB: the fire/portal, liquid, falling block and TNT hooks are
        // omitted; `rosebed-nether`'s portal, `rosebed-block-update`'s falling
        // blocks and `rosebed-bed-tnt`'s TNT are bound to their own `World`
        // containers, and the liquid hook needs the scheduled-update queue
        // this shim does not have.
        if id == Block::dispenser {
            let facing = self.dispenser_default_facing(pos);
            self.set_block_metadata_with_notify(pos, facing);
        }
        if block_shim::is_rail(id) {
            rail::refresh_at(self, pos, true);
        }
        redstone_shim::on_block_added(self, pos, id);
    }

    /// From `World.dispenserDefaultFacing`.
    fn dispenser_default_facing(&self, pos: BlockPos) -> u8 {
        let north = self.get_block(pos.offset(0, 0, -1)).is_opaque_cube();
        let south = self.get_block(pos.offset(0, 0, 1)).is_opaque_cube();
        let west = self.get_block(pos.offset(-1, 0, 0)).is_opaque_cube();
        let east = self.get_block(pos.offset(1, 0, 0)).is_opaque_cube();

        let mut facing: u8 = Side::South as u8;
        if north && !south {
            facing = Side::South as u8;
        }
        if south && !north {
            facing = Side::North as u8;
        }
        if west && !east {
            facing = Side::East as u8;
        }
        if east && !west {
            facing = Side::West as u8;
        }
        facing
    }

    /// From `World.movingPistonAt`.
    pub fn moving_piston_at(&self, pos: BlockPos) -> Option<&Moving> {
        self.pistons.get(&pos)
    }

    /// From `World.addMovingPiston`.
    pub fn add_moving_piston(&mut self, pos: BlockPos, state: Moving) {
        self.pistons.insert(pos, state);
    }

    /// From `World.removeMovingPiston`.
    pub fn remove_moving_piston(&mut self, pos: BlockPos) -> Option<Moving> {
        self.pistons.remove(&pos)
    }

    /// From `World.finishMovingPiston`.
    pub fn finish_moving_piston(&mut self, pos: BlockPos) {
        let Some(state) = self.remove_moving_piston(pos) else {
            return;
        };
        if self.get_block(pos) != Block::piston_moving {
            return;
        }
        self.set_block_and_metadata_with_notify(pos, state.stored, state.stored_metadata);
    }

    /// From `World.tickPistons`. The original iterates an unordered hash map;
    /// the keys are sorted here only to keep the outcome deterministic.
    pub fn tick_pistons(&mut self) {
        self.piston_updates.clear();
        self.piston_shoves.clear();

        let mut keys: Vec<BlockPos> = self.pistons.keys().copied().collect();
        keys.sort_by_key(|pos| (pos.y, pos.x, pos.z));

        for pos in keys {
            if self.get_block(pos) != Block::piston_moving {
                self.piston_updates.push(pos);
                continue;
            }

            let (shove, finished) = {
                let state = self.pistons.get_mut(&pos).unwrap();
                state.prev_progress = state.progress;
                if state.prev_progress >= 1.0 {
                    (
                        Some(PistonShove {
                            pos,
                            state: *state,
                            progress: 1.0,
                            amount: piston::FINAL_SHOVE,
                        }),
                        true,
                    )
                } else {
                    state.progress = (state.progress + piston::PROGRESS_PER_TICK).min(1.0);
                    let shove = if state.extending {
                        Some(PistonShove {
                            pos,
                            state: *state,
                            progress: state.progress,
                            amount: state.progress - state.prev_progress + piston::SHOVE_LEAD,
                        })
                    } else {
                        None
                    };
                    (shove, false)
                }
            };
            if let Some(shove) = shove {
                self.piston_shoves.push(shove);
            }
            if finished {
                self.piston_updates.push(pos);
            }
        }

        let updates = std::mem::take(&mut self.piston_updates);
        for pos in &updates {
            self.finish_moving_piston(*pos);
            self.pistons.remove(pos);
        }
        self.piston_updates = updates;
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
