//! PORT-STUB: local stand-in for `src/world/` covering exactly what
//! `handshake_test.zig` uses.
//!
//! `BlockPos`, `JavaRandom` and `Weather` are already ported in
//! `rosebed-core` and are re-exported. The rest (block/chunk storage, the
//! world map, the generator, chests, furnaces, signs, notes and the callback
//! sinks) is a reduced but working stand-in: the storage and lookups behave
//! like the real thing, world generation is a flat test world, and anything
//! that in the original lives inside a large unported subsystem is marked
//! `PORT-STUB:`.

use std::collections::HashMap;

pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_core::world::weather::Weather;

use crate::shims::Result;

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 128;

pub fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

pub fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

// ---------------------------------------------------------------------------
// Dimensions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dimension {
    Overworld,
    Nether,
}

impl Dimension {
    pub fn has_sky(self) -> bool {
        matches!(self, Dimension::Overworld)
    }
}

// ---------------------------------------------------------------------------
// Blocks, items and stacks
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Block(pub u8);

macro_rules! block_consts {
    ($($name:ident = $value:expr),* $(,)?) => {
        impl Block {
            $(pub const $name: Block = Block($value);)*
        }
    };
}

block_consts! {
    AIR = 0,
    STONE = 1,
    GRASS = 2,
    DIRT = 3,
    BEDROCK = 7,
    PLANKS = 5,
    GLASS = 20,
    WOOL = 35,
    NOTE_BLOCK = 25,
    SIGN_POST = 63,
    CHEST = 54,
    FURNACE = 61,
    WORKBENCH = 58,
    LEVER = 69,
    BLOCK_DIAMOND = 57,
    FIRE = 51,
    ORE_IRON = 15,
    NETHERRACK = 87,
}

impl Block {
    pub fn raw(self) -> u8 {
        self.0
    }

    /// `world.Block.isSolid`.
    pub fn is_solid(self) -> bool {
        !matches!(self, Block::AIR | Block::FIRE)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Item(pub u16);

macro_rules! item_consts {
    ($($name:ident = $value:expr),* $(,)?) => {
        impl Item {
            $(pub const $name: Item = Item($value);)*
        }
    };
}

item_consts! {
    DIAMOND = 264,
    STICK = 280,
    SHEARS = 359,
    SWORD_DIAMOND = 276,
    HELMET_IRON = 306,
    LEGGINGS_GOLD = 316,
    PICKAXE_WOOD = 270,
    RECORD_CAT = 2256,
}

impl Item {
    pub fn raw(self) -> u16 {
        self.0
    }
}

/// `world.Item.Id`: either a block or an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Default for Id {
    fn default() -> Id {
        Id::Block(Block::AIR)
    }
}

impl Id {
    pub fn eql(self, other: Id) -> bool {
        self == other
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub damage: u16,
}

// ---------------------------------------------------------------------------
// Chunks and nibble arrays
// ---------------------------------------------------------------------------

pub fn chunk_index(x: usize, y: usize, z: usize) -> usize {
    (y * CHUNK_WIDTH + z) * CHUNK_WIDTH + x
}

#[derive(Clone, Debug)]
pub struct NibbleArray {
    pub data: Vec<u8>,
}

impl NibbleArray {
    pub fn new(size: usize) -> NibbleArray {
        NibbleArray {
            data: vec![0; size.div_ceil(2)],
        }
    }

    pub fn get(&self, index: usize) -> u8 {
        let byte = self.data[index / 2];
        if index % 2 == 0 {
            byte & 0x0f
        } else {
            byte >> 4
        }
    }

    pub fn set(&mut self, index: usize, value: u8) {
        let slot = &mut self.data[index / 2];
        if index % 2 == 0 {
            *slot = (*slot & 0xf0) | (value & 0x0f);
        } else {
            *slot = (*slot & 0x0f) | (value << 4);
        }
    }
}

impl Default for NibbleArray {
    fn default() -> NibbleArray {
        NibbleArray::new(CHUNK_WIDTH * CHUNK_WIDTH * CHUNK_HEIGHT)
    }
}

#[derive(Clone, Debug)]
pub struct Chunk {
    pub blocks: Vec<Block>,
    pub metadata: NibbleArray,
    pub sky_light: NibbleArray,
    pub block_light: NibbleArray,
}

impl Chunk {
    pub const WIDTH: usize = CHUNK_WIDTH;
    pub const HEIGHT: usize = CHUNK_HEIGHT;

    pub fn init() -> Chunk {
        Chunk {
            blocks: vec![Block::AIR; CHUNK_WIDTH * CHUNK_WIDTH * CHUNK_HEIGHT],
            metadata: NibbleArray::default(),
            sky_light: NibbleArray::default(),
            block_light: NibbleArray::default(),
        }
    }

    pub fn get_block(&self, x: usize, y: usize, z: usize) -> Block {
        self.blocks[chunk_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: usize, y: usize, z: usize, block: Block) {
        self.blocks[chunk_index(x, y, z)] = block;
    }

    pub fn get_metadata(&self, x: usize, y: usize, z: usize) -> u8 {
        self.metadata.get(chunk_index(x, y, z))
    }

    pub fn set_metadata(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.metadata.set(chunk_index(x, y, z), value);
    }
}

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
/// The real generator builds terrain from the noise sets in `rosebed-core`.
/// This one makes a flat, deterministic test world so the handshake tests have
/// solid ground under the spawn point; the seed is kept because the join
/// handshake reports it to the client.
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

    pub fn generate_chunk(&self) -> Chunk {
        let mut chunk = Chunk::init();
        for y in 0..CHUNK_HEIGHT {
            let block = self.block_at(y as i32);
            if block == Block::AIR {
                continue;
            }
            for z in 0..CHUNK_WIDTH {
                for x in 0..CHUNK_WIDTH {
                    chunk.set_block(x, y, z, block);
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
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
    pub enum Instrument {
        #[default]
        Harp,
        Bass,
        Snare,
        Click,
    }

    impl Instrument {
        pub fn raw(self) -> u8 {
            match self {
                Instrument::Harp => 0,
                Instrument::Bass => 1,
                Instrument::Snare => 2,
                Instrument::Click => 3,
            }
        }

        pub fn from_raw(raw: u8) -> Instrument {
            match raw & 0x03 {
                0 => Instrument::Harp,
                1 => Instrument::Bass,
                2 => Instrument::Snare,
                _ => Instrument::Click,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
    pub struct Note {
        pub instrument: Instrument,
        pub note: u8,
    }
}

pub mod sign {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Sign {
        pub lines: [String; 4],
    }

    impl Default for Sign {
        fn default() -> Sign {
            Sign {
                lines: std::array::from_fn(|_| String::new()),
            }
        }
    }

    impl Sign {
        pub fn set_line(&mut self, index: usize, text: &str) {
            if let Some(line) = self.lines.get_mut(index) {
                *line = text.to_string();
            }
        }

        pub fn line(&self, index: usize) -> &str {
            self.lines.get(index).map(String::as_str).unwrap_or("")
        }
    }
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

/// PORT-STUB: stand-in for `world.World.AuxSfx`; only the record effect is
/// needed by the test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuxSfx {
    RecordPlay,
}

impl AuxSfx {
    pub fn raw(self) -> i32 {
        match self {
            AuxSfx::RecordPlay => 1005,
        }
    }
}

#[derive(Clone, Copy)]
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(*mut (), Sound, crate::shims::math::Vec3, f32, f32),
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
                Some(generator) => generator.generate_chunk(),
                None => Chunk::init(),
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
                floor_mod(pos.x, CHUNK_WIDTH as i32) as usize,
                pos.y as usize,
                floor_mod(pos.z, CHUNK_WIDTH as i32) as usize,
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
            Some(chunk) => chunk.get_metadata(
                floor_mod(pos.x, CHUNK_WIDTH as i32) as usize,
                pos.y as usize,
                floor_mod(pos.z, CHUNK_WIDTH as i32) as usize,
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
            floor_mod(x, CHUNK_WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(z, CHUNK_WIDTH as i32) as usize,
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
        chunk.set_metadata(
            floor_mod(x, CHUNK_WIDTH as i32) as usize,
            pos.y as usize,
            floor_mod(z, CHUNK_WIDTH as i32) as usize,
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

    pub fn play_note(&self, pos: BlockPos, instrument: note::Instrument, pitch: u8) {
        (self.note_sink.play_note)(self.note_sink.context, pos, instrument, pitch);
    }

    pub fn play_sound(&self, sound: Sound, at: crate::shims::math::Vec3, volume: f32, pitch: f32) {
        (self.sound_sink.play_sound)(self.sound_sink.context, sound, at, volume, pitch);
    }

    pub fn play_aux_sfx(&self, effect: AuxSfx, pos: BlockPos, data: i32) {
        (self.aux_sfx_sink.play)(self.aux_sfx_sink.context, effect, pos, data);
    }
}
