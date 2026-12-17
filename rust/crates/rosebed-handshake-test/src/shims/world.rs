//! Adapter for `src/world/` covering exactly what `handshake_test.zig` uses.
//!
//! The element types come from the real ports: `Block` (`rosebed-block`),
//! `Item` (`rosebed-item`), `Id`/`Stack` (`rosebed-inventory`), `Chunk`
//! (`rosebed-chunk`), `Dimension` (`rosebed-map`), `BlockPos`/`JavaRandom`/
//! `Weather`/`Vec3` (`rosebed-core`), the note and sign tiles (`rosebed-tiles`)
//! and `AuxSfx` (`rosebed-world`). The `World` container, the flat
//! deterministic generator, the chest/furnace records and the callback sinks
//! stay local because they compose several crates for the test's client+server
//! pair; each kept piece is marked `PORT-STUB:` with its reason.

use std::collections::HashMap;

use rosebed_core::math::Vec3;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_core::world::weather::Weather;

use crate::shims::Result;

pub const CHUNK_WIDTH: usize = rosebed_chunk::chunk::WIDTH;
pub const CHUNK_HEIGHT: usize = rosebed_chunk::chunk::HEIGHT;

pub fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

pub fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

// ---------------------------------------------------------------------------
// Dimensions
// ---------------------------------------------------------------------------

pub use rosebed_map::map::Dimension;

// ---------------------------------------------------------------------------
// Blocks, items and stacks
// ---------------------------------------------------------------------------

pub use rosebed_block::block::Block;

/// The Zig registry names blocks in upper case; the Rust port uses snake_case
/// associated constants. This trait keeps the test's names without wrapping
/// the real registry type (the same pattern `rosebed-server` uses).
pub trait BlockConsts {
    const AIR: Block = Block::air;
    const STONE: Block = Block::stone;
    const GRASS: Block = Block::grass;
    const DIRT: Block = Block::dirt;
    const BEDROCK: Block = Block::bedrock;
    const PLANKS: Block = Block::planks;
    const GLASS: Block = Block::glass;
    const WOOL: Block = Block::wool;
    const NOTE_BLOCK: Block = Block::note_block;
    const SIGN_POST: Block = Block::sign_post;
    const CHEST: Block = Block::chest;
    const FURNACE: Block = Block::furnace;
    const WORKBENCH: Block = Block::workbench;
    const LEVER: Block = Block::lever;
    const BLOCK_DIAMOND: Block = Block::block_diamond;
    const FIRE: Block = Block::fire;
    const ORE_IRON: Block = Block::ore_iron;
    const NETHERRACK: Block = Block::netherrack;

    /// `world.Block.raw`: the numeric id.
    fn raw(self) -> u8;
}

impl BlockConsts for Block {
    fn raw(self) -> u8 {
        self.id()
    }
}

pub use rosebed_item::item::Item;

/// Upper-case names for the real item registry constants.
pub trait ItemConsts {
    const DIAMOND: Item = Item::diamond;
    const STICK: Item = Item::stick;
    const SHEARS: Item = Item::shears;
    const SWORD_DIAMOND: Item = Item::sword_diamond;
    const HELMET_IRON: Item = Item::helmet_iron;
    const LEGGINGS_GOLD: Item = Item::leggings_gold;
    const PICKAXE_WOOD: Item = Item::pickaxe_wood;
    const RECORD_CAT: Item = Item::record_cat;
}

impl ItemConsts for Item {}

/// `world.Item.Id`: either a block or an item.
pub use rosebed_inventory::inventory::Id;

pub use rosebed_inventory::inventory::Stack;

// ---------------------------------------------------------------------------
// Chunks and nibble arrays
// ---------------------------------------------------------------------------

pub use rosebed_chunk::chunk::Chunk;

/// The Zig chunk names its size as associated constants; the Rust port keeps
/// them as module constants. This trait preserves `Chunk.WIDTH`/`Chunk.HEIGHT`.
pub trait ChunkDims {
    const WIDTH: usize = rosebed_chunk::chunk::WIDTH;
    const HEIGHT: usize = rosebed_chunk::chunk::HEIGHT;
}

impl ChunkDims for Chunk {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

// ---------------------------------------------------------------------------
// World generation
// ---------------------------------------------------------------------------

/// PORT-STUB: stand-in for `src/world/gen/generator.zig`.
///
/// The real terrain generator is ported in `rosebed-terrain`
/// (`Generator::new`, `generate_shape(&mut self, chunk)`, `decorate_chunk`).
/// It is not a drop-in for this test: it is typed to `rosebed-terrain`'s own
/// `shim::chunk::Chunk`/`shim::world::World` pair and has no per-height
/// `block_at` fallback for chunks that were never generated. This adapter
/// makes a flat, deterministic test world so the handshake tests have solid
/// ground under the spawn point; the seed is kept because the join handshake
/// reports it to the client.
#[derive(Clone, Debug)]
pub struct Generator {
    dimension: Dimension,
    seed: i64,
}

impl Generator {
    pub fn init(dimension: Dimension, seed: i64) -> Result<Generator> {
        Ok(Generator { dimension, seed })
    }

    pub fn world_seed(&self) -> i64 {
        self.seed
    }

    pub fn dimension(&self) -> Dimension {
        self.dimension
    }

    /// The flat column used by the stand-in generator.
    pub fn block_at(&self, y: i32) -> Block {
        match self.dimension {
            Dimension::Overworld => match y {
                0 => Block::BEDROCK,
                1..=60 => Block::STONE,
                61..=63 => Block::DIRT,
                64 => Block::GRASS,
                _ => Block::AIR,
            },
            Dimension::Nether => match y {
                0 => Block::BEDROCK,
                1..=63 => Block::NETHERRACK,
                _ => Block::AIR,
            },
        }
    }

    pub fn generate_chunk(&self, chunk_x: i32, chunk_z: i32) -> Chunk {
        let mut chunk = Chunk::init(chunk_x, chunk_z);
        for y in 0..CHUNK_HEIGHT {
            let block = self.block_at(y as i32);
            if block == Block::AIR {
                continue;
            }
            for z in 0..CHUNK_WIDTH {
                for x in 0..CHUNK_WIDTH {
                    chunk.set_block(x as u32, y as u32, z as u32, block);
                }
            }
        }
        chunk
    }
}

// ---------------------------------------------------------------------------
// Notes, signs, chests, furnaces
// ---------------------------------------------------------------------------

pub mod note {
    // The real note-block tile from `src/world/note.zig`, ported in
    // `rosebed-tiles`: the stored state is just pitch + powered bit, and the
    // instrument is derived from the block underneath when the note plays.
    pub use rosebed_tiles::note::{pitch_count, Instrument, Note};

    /// `@backingInt(instrument)` from `Session.zig`'s `sendNote`.
    pub fn instrument_raw(instrument: Instrument) -> u8 {
        instrument as u8
    }

    /// `@fromBackingInt` from `Connection.zig`'s `play_note_block` handler.
    /// Out-of-range wire values fall back to `harp` instead of trapping.
    pub fn instrument_from_raw(raw: u8) -> Instrument {
        match raw {
            0 => Instrument::Harp,
            1 => Instrument::BassDrum,
            2 => Instrument::Snare,
            3 => Instrument::Click,
            4 => Instrument::Bass,
            _ => Instrument::Harp,
        }
    }
}

pub mod sign {
    // The real sign tile from `src/world/sign.zig`, ported in `rosebed-tiles`:
    // four fixed 15-byte lines, exactly what the wire format carries.
    pub use rosebed_tiles::sign::Sign;
}

pub mod chest {
    /// `world.chest.slot_count`.
    pub const SLOT_COUNT: usize = 27;
}

#[derive(Clone, Debug)]
pub struct Chest {
    pub items: [Option<Stack>; chest::SLOT_COUNT],
}

impl Default for Chest {
    fn default() -> Chest {
        Chest {
            items: [None; chest::SLOT_COUNT],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Furnace {
    pub input: Option<Stack>,
    pub fuel: Option<Stack>,
    pub output: Option<Stack>,
    pub cook_time: i16,
    pub burn_time: i16,
    pub item_burn_time: i16,
}

impl Default for Furnace {
    fn default() -> Furnace {
        Furnace {
            input: None,
            fuel: None,
            output: None,
            cook_time: 0,
            burn_time: 0,
            item_burn_time: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Sounds and callback sinks
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub key: &'static str,
}

/// The real aux sound effect registry from `rosebed-world` (`World.zig`'s
/// `AuxSfx`), re-exported so the shim's sinks speak the same type.
pub use rosebed_world::world::AuxSfx;

#[derive(Clone, Copy)]
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(*mut (), Sound, Vec3, f32, f32),
    pub play_record: fn(*mut (), Option<&'static str>, BlockPos),
}

impl Default for SoundSink {
    fn default() -> SoundSink {
        SoundSink {
            context: std::ptr::null_mut(),
            play_sound: |_, _, _, _, _| {},
            play_record: |_, _, _| {},
        }
    }
}

#[derive(Clone, Copy)]
pub struct NoteSink {
    pub context: *mut (),
    pub play_note: fn(*mut (), BlockPos, note::Instrument, u8),
}

impl Default for NoteSink {
    fn default() -> NoteSink {
        NoteSink {
            context: std::ptr::null_mut(),
            play_note: |_, _, _, _| {},
        }
    }
}

#[derive(Clone, Copy)]
pub struct AuxSfxSink {
    pub context: *mut (),
    pub play: fn(*mut (), AuxSfx, BlockPos, i32),
}

impl Default for AuxSfxSink {
    fn default() -> AuxSfxSink {
        AuxSfxSink {
            context: std::ptr::null_mut(),
            play: |_, _, _, _| {},
        }
    }
}

/// `world.World.MapAccess`: the hooks a level installs so world edits can be
/// pushed to clients and renderers.
#[derive(Clone, Copy)]
pub struct Access {
    pub context: *mut (),
    pub mark_block_needs_update: fn(*mut (), BlockPos) -> Result<()>,
    pub update_all_renderers: fn(*mut ()),
}

impl Default for Access {
    fn default() -> Access {
        Access {
            context: std::ptr::null_mut(),
            mark_block_needs_update: |_, _| Ok(()),
            update_all_renderers: |_| {},
        }
    }
}

// ---------------------------------------------------------------------------
// The world map
// ---------------------------------------------------------------------------

// PORT-STUB: the test-level world container.
//
// `rosebed-world::world::World` is the real container (it even carries the
// client-mirror flag and the sound/note/aux sinks), but it is built on
// `rosebed_world::stack_shim::{Id, Stack}` and the `generator_shim::Generator`
// trait, while this test shares one `Level` between the server and client
// halves, drives `rosebed_inventory::inventory::Stack` through the packet
// codec and needs a flat per-height generator fallback for chunks that were
// never generated. The element types stored here (chunks, blocks, dimension,
// weather, RNG) are the real ones.
pub struct World {
    pub chunks: HashMap<ChunkCoord, Chunk>,
    pub rand: JavaRandom,
    pub weather: Weather,
    pub time: i64,
    pub remote: bool,
    pub pvp: bool,
    pub generator: Option<Generator>,
    pub access: Access,
    pub note_sink: NoteSink,
    pub sound_sink: SoundSink,
    pub aux_sfx_sink: AuxSfxSink,
    pub chests: HashMap<BlockPos, Chest>,
    pub furnaces: HashMap<BlockPos, Furnace>,
    pub signs: HashMap<BlockPos, sign::Sign>,
    pub notes: HashMap<BlockPos, note::Note>,
}

impl Default for World {
    fn default() -> World {
        World {
            chunks: HashMap::new(),
            rand: JavaRandom::new(0),
            weather: Weather::default(),
            time: 0,
            remote: false,
            pvp: true,
            generator: None,
            access: Access::default(),
            note_sink: NoteSink::default(),
            sound_sink: SoundSink::default(),
            aux_sfx_sink: AuxSfxSink::default(),
            chests: HashMap::new(),
            furnaces: HashMap::new(),
            signs: HashMap::new(),
            notes: HashMap::new(),
        }
    }
}

impl World {
    pub fn get_chunk(&self, x: i32, z: i32) -> Option<&Chunk> {
        self.chunks.get(&ChunkCoord { x, z })
    }

    pub fn get_chunk_mut(&mut self, x: i32, z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&ChunkCoord { x, z })
    }

    pub fn create_chunk(&mut self, x: i32, z: i32) -> Result<&mut Chunk> {
        if !self.chunks.contains_key(&ChunkCoord { x, z }) {
            let chunk = match &self.generator {
                Some(generator) => generator.generate_chunk(x, z),
                None => Chunk::init(x, z),
            };
            self.chunks.insert(ChunkCoord { x, z }, chunk);
        }
        Ok(self.chunks.get_mut(&ChunkCoord { x, z }).unwrap())
    }

    fn generated_block(&self, y: i32) -> Block {
        match &self.generator {
            Some(generator) => generator.block_at(y),
            None => Block::AIR,
        }
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return Block::AIR;
        }
        let coord = ChunkCoord {
            x: floor_div(pos.x, CHUNK_WIDTH as i32),
            z: floor_div(pos.z, CHUNK_WIDTH as i32),
        };
        match self.chunks.get(&coord) {
            Some(chunk) => chunk.get_block(
                floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
            ),
            None => self.generated_block(pos.y),
        }
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return 0;
        }
        let coord = ChunkCoord {
            x: floor_div(pos.x, CHUNK_WIDTH as i32),
            z: floor_div(pos.z, CHUNK_WIDTH as i32),
        };
        match self.chunks.get(&coord) {
            Some(chunk) => chunk.get_block_metadata(
                floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
            ),
            None => 0,
        }
    }

    pub fn set_block(&mut self, pos: BlockPos, block: Block) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return;
        }
        let (x, z) = (pos.x, pos.z);
        let chunk = self
            .create_chunk(
                floor_div(x, CHUNK_WIDTH as i32),
                floor_div(z, CHUNK_WIDTH as i32),
            )
            .expect("create_chunk cannot fail");
        chunk.set_block(
            floor_mod(x, CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(z, CHUNK_WIDTH as i32) as u32,
            block,
        );
        match block {
            Block::NOTE_BLOCK => {
                self.notes.entry(pos).or_default();
            }
            Block::AIR => {
                self.notes.remove(&pos);
            }
            _ => {}
        }
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, metadata: u8) {
        if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
            return;
        }
        let (x, z) = (pos.x, pos.z);
        let chunk = self
            .create_chunk(
                floor_div(x, CHUNK_WIDTH as i32),
                floor_div(z, CHUNK_WIDTH as i32),
            )
            .expect("create_chunk cannot fail");
        chunk.set_block_metadata(
            floor_mod(x, CHUNK_WIDTH as i32) as u32,
            pos.y as u32,
            floor_mod(z, CHUNK_WIDTH as i32) as u32,
            metadata,
        );
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, block: Block) {
        self.set_block(pos, block);
        let _ = (self.access.mark_block_needs_update)(self.access.context, pos);
    }

    pub fn set_block_and_metadata_with_notify(
        &mut self,
        pos: BlockPos,
        block: Block,
        metadata: u8,
    ) {
        self.set_block(pos, block);
        self.set_block_metadata(pos, metadata);
        let _ = (self.access.mark_block_needs_update)(self.access.context, pos);
    }

    pub fn add_chest(&mut self, pos: BlockPos) -> Result<&mut Chest> {
        Ok(self.chests.entry(pos).or_default())
    }

    pub fn chest_at(&mut self, pos: BlockPos) -> Option<&mut Chest> {
        self.chests.get_mut(&pos)
    }

    pub fn furnace_at(&mut self, pos: BlockPos) -> Option<&mut Furnace> {
        if self.get_block(pos) != Block::FURNACE {
            return None;
        }
        Some(self.furnaces.entry(pos).or_default())
    }

    pub fn sign_at(&mut self, pos: BlockPos) -> Option<&mut sign::Sign> {
        self.signs.get_mut(&pos)
    }

    pub fn note_at(&self, pos: BlockPos) -> Option<&note::Note> {
        self.notes.get(&pos)
    }

    /// `world.note.instrumentUnder`: the material of the block below picks
    /// the instrument.
    pub fn instrument_under(&self, pos: BlockPos) -> note::Instrument {
        use rosebed_block::block::Material;
        match self.get_block(pos.offset(0, -1, 0)).material() {
            Material::Rock => note::Instrument::BassDrum,
            Material::Sand => note::Instrument::Snare,
            Material::Glass => note::Instrument::Click,
            Material::Wood => note::Instrument::Bass,
            _ => note::Instrument::Harp,
        }
    }

    pub fn play_note(&self, pos: BlockPos, instrument: note::Instrument, pitch: u8) {
        (self.note_sink.play_note)(self.note_sink.context, pos, instrument, pitch);
    }

    pub fn play_sound(&self, sound: Sound, at: Vec3, volume: f32, pitch: f32) {
        (self.sound_sink.play_sound)(self.sound_sink.context, sound, at, volume, pitch);
    }

    pub fn play_aux_sfx(&self, effect: AuxSfx, pos: BlockPos, data: i32) {
        (self.aux_sfx_sink.play)(self.aux_sfx_sink.context, effect, pos, data);
    }
}
