// PORT-STUB: minimal local stand-in for `src/world/World.zig` and
// `src/world/Chunk.zig`.
//!
//! Only the block accessors, chunk bookkeeping, clock, difficulty, sound sink
//! and piston map the ported `player`/`entity`/`physics`/`raycast` modules (and
//! their tests) reach are extracted here. The chunk is a plain flat array
//! instead of the original's fixed `[volume]Block` plus `NibbleArray`s, and
//! the notification paths of `setBlockAndMetadataWithNotify` are not ported.

use std::cell::RefCell;
use std::collections::HashMap;

use rosebed_core::math::Vec3;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;

use super::assets::Sound;
use super::block::{Block, Metadata};

/// PORT-STUB: `world.Dimension` (`src/world/gen/generator.zig`), reduced to
/// the variants Player.zig compares against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Overworld,
    Nether,
}

/// PORT-STUB: `src/world/World.zig`'s `Difficulty`, copied whole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful,
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    pub fn scale_hostile_damage(self, amount: i32) -> i32 {
        match self {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => amount / 3 + 1,
            Difficulty::Normal => amount,
            Difficulty::Hard => amount * 3 / 2,
        }
    }
}

/// PORT-STUB: a recorded `World.playSoundEffect` call.
#[derive(Clone, Copy, Debug)]
pub struct PlayedSound {
    pub sound: Sound,
    pub at: Vec3,
    pub volume: f32,
    pub pitch: f32,
}

/// PORT-STUB: `World.SoundSink`. The Zig sink is a context pointer plus
/// callbacks; the Rust shim records calls in a `RefCell` so `playSoundEffect`
/// can stay a `&self` method like the original.
#[derive(Default)]
pub struct SoundSink {
    pub played: RefCell<Vec<PlayedSound>>,
}

fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Vec<Block>,
    metadata: Vec<u8>,
}

impl Chunk {
    pub const WIDTH: u32 = 16;
    pub const HEIGHT: u32 = 128;
    pub const VOLUME: usize = (Self::WIDTH as usize) * (Self::HEIGHT as usize) * (Self::WIDTH as usize);

    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::Air; Self::VOLUME],
            metadata: vec![0; Self::VOLUME],
        }
    }

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        let index = Self::block_index(x, y, z);
        self.blocks[index] = id;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> Metadata {
        self.metadata[Self::block_index(x, y, z)]
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: Metadata) {
        let index = Self::block_index(x, y, z);
        self.metadata[index] = value & 0xF;
    }
}

#[derive(Default)]
pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
    pub time: i64,
    pub skylight_subtracted: Metadata,
    pub difficulty: Difficulty,
    pub remote: bool,
    pub sound_sink: Option<SoundSink>,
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
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return Block::Air;
        }
        let chunk = match self.get_chunk(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return Block::Air,
        };
        chunk.get_block(
            floor_mod(pos.x, Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block(
            floor_mod(pos.x, Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH as i32) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> Metadata {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return 0;
        }
        let chunk = match self.get_chunk(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: Metadata) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH as i32) as u32,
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
        if max_y < 0 || min_y >= Chunk::HEIGHT as i32 {
            return false;
        }
        let width = Chunk::WIDTH as i32;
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

    /// PORT-STUB: the original notifies redstone, leaf decay and block updates
    /// (`redstone.onBlockRemoved`, `onBlockAdded`, `notifyBlockChange`). Those
    /// subsystems are not ported here; only the block/metadata write is kept.
    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: Metadata) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH as i32), floor_div(pos.z, Chunk::WIDTH as i32)) {
            Some(chunk) => chunk,
            None => return,
        };
        let local_x = floor_mod(pos.x, Chunk::WIDTH as i32) as u32;
        let local_z = floor_mod(pos.z, Chunk::WIDTH as i32) as u32;
        chunk.set_block(local_x, pos.y as u32, local_z, id);
        chunk.set_block_metadata(local_x, pos.y as u32, local_z, meta);
    }

    /// PORT-STUB: `metadata` write only; the original's `notifyBlockChange`
    /// path is not ported.
    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, value: Metadata) {
        self.set_block_metadata(pos, value);
    }

    pub fn is_daytime(&self) -> bool {
        self.skylight_subtracted < 4
    }

    /// PORT-STUB: the original consults the weather, sky visibility, the
    /// height map and the biome. The shim world has no weather or height map,
    /// and `flatWorld` never rains, so nothing can be rained on here.
    pub fn can_block_be_rained_on(&self, _pos: BlockPos) -> bool {
        false
    }

    pub fn play_sound_effect(&self, at: Vec3, sound: Sound, volume: f32, pitch: f32) {
        if let Some(sink) = &self.sound_sink {
            sink.played.borrow_mut().push(PlayedSound {
                sound,
                at,
                volume,
                pitch,
            });
        }
    }
}

pub mod testing {
    //! PORT-STUB: `flatWorld` from `src/world/testing.zig`.

    use super::{Block, Chunk, World};

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..Chunk::WIDTH {
            for z in 0..Chunk::WIDTH {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x, y, z, Block::Stone);
                    y += 1;
                }
            }
        }
        w
    }
}
