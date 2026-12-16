//! PORT-STUB: local stand-ins for the rosebed modules `src/remote/Connection.zig`
//! imports that are not ported yet (`assets`, `game`, `world`).
//!
//! Each item mirrors only what `Connection.zig` uses, with the real Zig module
//! named above it. Self-contained pieces (chunk payloads, map payloads, the
//! entity remote easing, block storage) are ported faithfully; pieces that
//! live inside large unported subsystems (physics, mob AI, sounds, particles)
//! are simplified and marked as such. Swap a module for the real port once it
//! lands.

pub mod assets {
    //! PORT-STUB: stand-in for `src/assets/`.

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Sound(pub u32);

    pub mod sounds {
        pub mod random {
            use super::super::Sound;

            pub const POP: Sound = Sound(0);
            pub const EXPLODE: Sound = Sound(1);
            pub const HURT: Sound = Sound(2);
        }
    }
}

pub mod world {
    //! PORT-STUB: stand-in for `src/world/`.
    use std::collections::{HashMap, HashSet};

    use rosebed_core::world::weather::Weather;

    pub use rosebed_core::world::block_pos::BlockPos;
    pub use rosebed_core::world::java_random::JavaRandom;

    use super::assets;

    // --- src/world/block.zig -------------------------------------------------

    /// The non-exhaustive `enum(u8)` of block ids, as a newtype so every byte
    /// is a valid id.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
    pub struct Block(pub u8);

    impl Block {
        pub const AIR: Block = Block(0);
        pub const STONE: Block = Block(1);
        pub const DIRT: Block = Block(3);
        pub const PLANKS: Block = Block(5);
        pub const BEDROCK: Block = Block(7);
        pub const SAND: Block = Block(12);
        pub const GRAVEL: Block = Block(13);
        pub const GLASS: Block = Block(20);
        pub const BED: Block = Block(26);
        pub const CHEST: Block = Block(54);

        /// Zig `@fromBackingInt`.
        pub fn from_backing_int(raw: u8) -> Block {
            Block(raw)
        }

        /// Zig `@backingInt`.
        pub fn backing_int(self) -> u8 {
            self.0
        }

        /// `block.bedFacing`: the direction a bed's pillow points, from its
        /// metadata's low two bits.
        pub fn bed_facing(metadata: u8) -> u8 {
            metadata & 0x3
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
    pub struct Id(pub i16);

    impl Id {
        /// `block.Id.numeric`.
        pub fn numeric(self) -> i16 {
            self.0
        }

        /// `block.Id.fromNumeric`.
        pub fn from_numeric(value: i16) -> Id {
            Id(value)
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }

    // --- src/world/item.zig -------------------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct Item;

    impl Item {
        /// `world.Item.map`.
        pub const MAP: i16 = 358;
    }

    // --- src/world/chest.zig ------------------------------------------------

    pub mod chest {
        use super::Stack;

        pub const SLOT_COUNT: usize = 27;
        pub const ROWS: usize = 3;

        #[derive(Clone, Debug)]
        pub struct Chest {
            pub items: [Option<Stack>; SLOT_COUNT],
        }

        impl Default for Chest {
            fn default() -> Chest {
                Chest { items: [None; SLOT_COUNT] }
            }
        }

        impl Chest {
            pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
                &mut self.items[index]
            }
        }
    }

    // --- src/world/dispenser.zig --------------------------------------------

    pub mod dispenser {
        use super::Stack;

        pub const SLOT_COUNT: usize = 9;

        #[derive(Clone, Debug)]
        pub struct Dispenser {
            pub items: [Option<Stack>; SLOT_COUNT],
        }

        impl Default for Dispenser {
            fn default() -> Dispenser {
                Dispenser { items: [None; SLOT_COUNT] }
            }
        }

        impl Dispenser {
            pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
                &mut self.items[index]
            }
        }
    }

    // --- src/world/furnace.zig ----------------------------------------------

    pub mod furnace {
        use super::Stack;

        #[derive(Clone, Debug, Default)]
        pub struct Furnace {
            pub input: Option<Stack>,
            pub fuel: Option<Stack>,
            pub output: Option<Stack>,
            pub burn_time: i16,
            pub item_burn_time: i16,
            pub cook_time: i16,
        }
    }

    // --- src/world/tnt.zig -------------------------------------------------

    pub mod tnt {
        pub const FUSE_TICKS: i32 = 80;
    }

    // --- src/world/sign.zig ------------------------------------------------

    pub mod sign {
        pub const LINE_COUNT: usize = 4;
        pub const MAX_LINE_LENGTH: usize = 15;

        #[derive(Clone, Debug)]
        pub struct Sign {
            pub lines: [[u8; MAX_LINE_LENGTH]; LINE_COUNT],
            pub lengths: [u8; LINE_COUNT],
        }

        impl Default for Sign {
            fn default() -> Sign {
                Sign { lines: [[0; MAX_LINE_LENGTH]; LINE_COUNT], lengths: [0; LINE_COUNT] }
            }
        }

        impl Sign {
            pub fn line(&self, index: usize) -> &[u8] {
                &self.lines[index][..self.lengths[index] as usize]
            }

            pub fn set_line(&mut self, index: usize, text: &[u8]) {
                let kept = text.len().min(MAX_LINE_LENGTH);
                self.lines[index][..kept].copy_from_slice(&text[..kept]);
                self.lengths[index] = kept as u8;
            }
        }
    }

    // --- src/world/NibbleArray.zig -----------------------------------------

    pub const CHUNK_WIDTH: usize = 16;
    pub const CHUNK_HEIGHT: usize = 128;
    pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

    fn cell_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    #[derive(Clone, Copy)]
    pub struct NibbleArray {
        pub data: [u8; CHUNK_VOLUME / 2],
    }

    impl Default for NibbleArray {
        fn default() -> NibbleArray {
            NibbleArray { data: [0; CHUNK_VOLUME / 2] }
        }
    }

    impl NibbleArray {
        pub fn get(&self, x: u32, y: u32, z: u32) -> u8 {
            let i = cell_index(x, y, z);
            let byte = self.data[i >> 1];
            if i & 1 == 0 { byte & 0x0f } else { byte >> 4 }
        }

        pub fn set(&mut self, x: u32, y: u32, z: u32, value: u8) {
            let i = cell_index(x, y, z);
            let b = i >> 1;
            if i & 1 == 0 {
                self.data[b] = (self.data[b] & 0xf0) | (value & 0x0f);
            } else {
                self.data[b] = (self.data[b] & 0x0f) | ((value & 0x0f) << 4);
            }
        }
    }

    // --- src/world/Chunk.zig ------------------------------------------------

    #[derive(Clone)]
    pub struct Chunk {
        pub x: i32,
        pub z: i32,
        pub blocks: [Block; CHUNK_VOLUME],
        pub metadata: NibbleArray,
        pub sky_light: NibbleArray,
        pub block_light: NibbleArray,
        pub height_map: [u8; CHUNK_WIDTH * CHUNK_WIDTH],
        pub temperature: [f32; CHUNK_WIDTH * CHUNK_WIDTH],
        pub humidity: [f32; CHUNK_WIDTH * CHUNK_WIDTH],
        pub modified: bool,
        pub stored_entities: bool,
    }

    impl Chunk {
        pub const WIDTH: usize = CHUNK_WIDTH;
        pub const HEIGHT: usize = CHUNK_HEIGHT;
        pub const VOLUME: usize = CHUNK_VOLUME;

        pub fn init(x: i32, z: i32) -> Chunk {
            Chunk {
                x,
                z,
                blocks: [Block::AIR; CHUNK_VOLUME],
                metadata: NibbleArray::default(),
                sky_light: NibbleArray::default(),
                block_light: NibbleArray::default(),
                height_map: [0; CHUNK_WIDTH * CHUNK_WIDTH],
                temperature: [0.5; CHUNK_WIDTH * CHUNK_WIDTH],
                humidity: [0.5; CHUNK_WIDTH * CHUNK_WIDTH],
                modified: false,
                stored_entities: false,
            }
        }

        pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
            self.blocks[cell_index(x, y, z)]
        }

        pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
            self.blocks[cell_index(x, y, z)] = id;
            self.modified = true;
        }

        pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
            self.metadata.get(x, y, z)
        }

        pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
            self.metadata.set(x, y, z, value);
            self.modified = true;
        }

        pub fn get_height_value(&self, x: u32, z: u32) -> u8 {
            self.height_map[((z << 4) | x) as usize]
        }

        pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
            self.sky_light.get(x, y, z)
        }

        pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
            self.sky_light.set(x, y, z, value);
            self.modified = true;
        }

        pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
            self.block_light.get(x, y, z)
        }

        pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
            self.block_light.set(x, y, z, value);
            self.modified = true;
        }
    }

    // --- src/world/chunk_payload.zig ---------------------------------------

    pub mod chunk_payload {
        use rosebed_core::world::deflate;

        use super::{Block, CHUNK_HEIGHT, CHUNK_VOLUME, CHUNK_WIDTH, Chunk};

        pub const BLOCKS_LEN: usize = CHUNK_VOLUME;
        pub const SIZE_X: u8 = CHUNK_WIDTH as u8;
        pub const SIZE_Y: u8 = CHUNK_HEIGHT as u8;
        pub const SIZE_Z: u8 = CHUNK_WIDTH as u8;
        pub const NIBBLES_LEN: usize = CHUNK_VOLUME / 2;
        pub const FULL_LEN: usize = BLOCKS_LEN + NIBBLES_LEN * 3;

        pub fn write_full(chunk: &Chunk, out: &mut [u8; FULL_LEN]) {
            for (block, byte) in chunk.blocks.iter().zip(out[..BLOCKS_LEN].iter_mut()) {
                *byte = block.backing_int();
            }
            out[BLOCKS_LEN..BLOCKS_LEN + NIBBLES_LEN].copy_from_slice(&chunk.metadata.data);
            out[BLOCKS_LEN + NIBBLES_LEN..BLOCKS_LEN + NIBBLES_LEN * 2]
                .copy_from_slice(&chunk.block_light.data);
            out[BLOCKS_LEN + NIBBLES_LEN * 2..BLOCKS_LEN + NIBBLES_LEN * 3]
                .copy_from_slice(&chunk.sky_light.data);
        }

        pub fn compress_full(chunk: &Chunk) -> std::io::Result<Vec<u8>> {
            let mut raw = [0u8; FULL_LEN];
            write_full(chunk, &mut raw);
            deflate::compress(deflate::Container::Zlib, &raw)
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum ReadError {
            WrongSize,
        }

        #[derive(Clone, Copy)]
        pub struct Box {
            pub x: u32,
            pub y: u32,
            pub z: u32,
            pub size_x: u32,
            pub size_y: u32,
            pub size_z: u32,
        }

        impl Box {
            pub fn len(&self) -> usize {
                (self.size_x as usize) * (self.size_y as usize) * (self.size_z as usize) * 5 / 2
            }

            fn fits(&self) -> bool {
                if self.size_y % 2 != 0 || self.y % 2 != 0 {
                    return false;
                }
                if self.x + self.size_x > CHUNK_WIDTH as u32 {
                    return false;
                }
                if self.y + self.size_y > CHUNK_HEIGHT as u32 {
                    return false;
                }
                if self.z + self.size_z > CHUNK_WIDTH as u32 {
                    return false;
                }
                self.size_x > 0 && self.size_y > 0 && self.size_z > 0
            }
        }

        fn run_index(x: u32, y: u32, z: u32) -> usize {
            ((x as usize) << 11) | ((z as usize) << 7) | (y as usize)
        }

        pub fn write_box(chunk: &Chunk, b: Box, out: &mut [u8]) {
            let mut at: usize = 0;

            for x in b.x..b.x + b.size_x {
                for z in b.z..b.z + b.size_z {
                    let start = run_index(x, b.y, z);
                    let run = b.size_y as usize;
                    for (id, byte) in chunk.blocks[start..start + run]
                        .iter()
                        .zip(out[at..at + run].iter_mut())
                    {
                        *byte = id.backing_int();
                    }
                    at += run;
                }
            }

            for nibbles in [&chunk.metadata.data, &chunk.block_light.data, &chunk.sky_light.data] {
                for x in b.x..b.x + b.size_x {
                    for z in b.z..b.z + b.size_z {
                        let start = run_index(x, b.y, z) / 2;
                        let run = b.size_y as usize / 2;
                        out[at..at + run].copy_from_slice(&nibbles[start..start + run]);
                        at += run;
                    }
                }
            }
        }

        pub fn compress_box(chunk: &Chunk, b: Box) -> std::io::Result<Vec<u8>> {
            assert!(b.fits());

            let mut raw = vec![0u8; b.len()];
            write_box(chunk, b, &mut raw);
            deflate::compress(deflate::Container::Zlib, &raw)
        }

        pub fn read_box(chunk: &mut Chunk, b: Box, raw: &[u8]) -> Result<(), ReadError> {
            if !b.fits() || raw.len() != b.len() {
                return Err(ReadError::WrongSize);
            }

            let mut at: usize = 0;

            for x in b.x..b.x + b.size_x {
                for z in b.z..b.z + b.size_z {
                    let start = run_index(x, b.y, z);
                    let run = b.size_y as usize;
                    for (byte, id) in raw[at..at + run]
                        .iter()
                        .zip(chunk.blocks[start..start + run].iter_mut())
                    {
                        *id = Block::from_backing_int(*byte);
                    }
                    at += run;
                }
            }

            for nibbles in [
                &mut chunk.metadata.data,
                &mut chunk.block_light.data,
                &mut chunk.sky_light.data,
            ] {
                for x in b.x..b.x + b.size_x {
                    for z in b.z..b.z + b.size_z {
                        let start = run_index(x, b.y, z) / 2;
                        let run = b.size_y as usize / 2;
                        nibbles[start..start + run].copy_from_slice(&raw[at..at + run]);
                        at += run;
                    }
                }
            }

            Ok(())
        }

        #[derive(Debug)]
        pub enum PayloadError {
            WrongSize,
            Io(std::io::Error),
        }

        impl From<std::io::Error> for PayloadError {
            fn from(err: std::io::Error) -> Self {
                PayloadError::Io(err)
            }
        }

        impl From<ReadError> for PayloadError {
            fn from(_: ReadError) -> Self {
                PayloadError::WrongSize
            }
        }

        pub fn decompress_box(
            chunk: &mut Chunk,
            b: Box,
            compressed: &[u8],
        ) -> Result<(), PayloadError> {
            if !b.fits() {
                return Err(PayloadError::WrongSize);
            }

            let raw = deflate::decompress(deflate::Container::Zlib, compressed, b.len())?;
            read_box(chunk, b, &raw)?;
            Ok(())
        }

        pub fn read_full(chunk: &mut Chunk, raw: &[u8]) -> Result<(), ReadError> {
            if raw.len() != FULL_LEN {
                return Err(ReadError::WrongSize);
            }

            for (byte, block) in raw[..BLOCKS_LEN].iter().zip(chunk.blocks.iter_mut()) {
                *block = Block::from_backing_int(*byte);
            }
            chunk
                .metadata
                .data
                .copy_from_slice(&raw[BLOCKS_LEN..BLOCKS_LEN + NIBBLES_LEN]);
            chunk
                .block_light
                .data
                .copy_from_slice(&raw[BLOCKS_LEN + NIBBLES_LEN..BLOCKS_LEN + NIBBLES_LEN * 2]);
            chunk
                .sky_light
                .data
                .copy_from_slice(&raw[BLOCKS_LEN + NIBBLES_LEN * 2..BLOCKS_LEN + NIBBLES_LEN * 3]);

            Ok(())
        }

        pub fn decompress_full(chunk: &mut Chunk, compressed: &[u8]) -> Result<(), PayloadError> {
            let raw = deflate::decompress(deflate::Container::Zlib, compressed, FULL_LEN)?;
            read_full(chunk, &raw)?;
            Ok(())
        }
    }

    // --- src/world/map.zig --------------------------------------------------

    pub mod map {
        pub const WIDTH: i32 = 128;
        pub const HEIGHT: i32 = 128;
        pub const AREA: usize = (WIDTH * HEIGHT) as usize;
        pub const DEFAULT_SCALE: u8 = 3;

        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Payload {
            Columns,
            Markers,
            Unknown(u8),
        }

        impl Payload {
            /// Zig `@fromBackingInt` on the non-exhaustive `enum(u8)`.
            pub fn from_backing_int(raw: u8) -> Payload {
                match raw {
                    0 => Payload::Columns,
                    1 => Payload::Markers,
                    other => Payload::Unknown(other),
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Marker {
            pub icon: u8,
            pub x: i8,
            pub z: i8,
            pub rotation: u8,
        }

        #[derive(Clone, Debug)]
        pub struct MapData {
            pub id: i16,
            pub colors: [u8; AREA],
            pub markers: Vec<Marker>,
            pub dirty: bool,
        }

        impl MapData {
            pub fn new(id: i16) -> MapData {
                MapData { id, colors: [0; AREA], markers: Vec::new(), dirty: false }
            }

            pub fn mark_dirty(&mut self) {
                self.dirty = true;
            }

            /// `map.MapData.applyPayload`: column or marker updates from the wire.
            pub fn apply_payload(&mut self, bytes: &[u8]) {
                if bytes.is_empty() {
                    return;
                }
                match Payload::from_backing_int(bytes[0]) {
                    Payload::Columns => {
                        if bytes.len() < 3 {
                            return;
                        }
                        let column: usize = bytes[1] as usize;
                        let first: usize = bytes[2] as usize;
                        for (offset, value) in bytes[3..].iter().enumerate() {
                            let row = first + offset;
                            if row >= HEIGHT as usize || column >= WIDTH as usize {
                                continue;
                            }
                            self.colors[row * WIDTH as usize + column] = *value;
                        }
                        self.mark_dirty();
                    }
                    Payload::Markers => {
                        self.markers.clear();
                        let mut index: usize = 0;
                        while index < (bytes.len() - 1) / 3 {
                            let packed_rotation = bytes[index * 3 + 1] as i8;
                            self.markers.push(Marker {
                                icon: (packed_rotation % 16) as u8,
                                x: bytes[index * 3 + 2] as i8,
                                z: bytes[index * 3 + 3] as i8,
                                rotation: (packed_rotation / 16) as u8,
                            });
                            index += 1;
                        }
                    }
                    Payload::Unknown(_) => {}
                }
            }
        }
    }

    // --- src/world/gen/generator.zig ---------------------------------------

    pub mod generator {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        #[repr(i8)]
        pub enum Dimension {
            #[default]
            Overworld = 0,
            Nether = -1,
        }

        impl Dimension {
            /// Zig `@fromBackingInt(@intCast(raw))`; the original traps on a
            /// value outside the enum in safe builds.
            pub fn from_backing_int(value: i32) -> Dimension {
                match value {
                    0 => Dimension::Overworld,
                    -1 => Dimension::Nether,
                    other => panic!("invalid dimension {other}"),
                }
            }

            pub fn backing_int(self) -> i8 {
                self as i8
            }

            pub fn has_sky(self) -> bool {
                self == Dimension::Overworld
            }
        }

        /// PORT-STUB: the world generator is a whole subsystem of its own; the
        /// remote connection only carries one around, so the shim keeps the
        /// dimension and seed.
        #[derive(Clone, Copy, Debug, Default)]
        pub struct Generator {
            pub which: Dimension,
            pub seed: i64,
        }

        impl Generator {
            pub fn init(which: Dimension, seed: i64) -> Generator {
                Generator { which, seed }
            }

            pub fn deinit(self) {}

            pub fn dimension(self) -> Dimension {
                self.which
            }
        }
    }

    pub use generator::Dimension;
    pub use generator::Generator;

    // --- src/world/World.zig ------------------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
    pub struct ChunkCoord {
        pub x: i32,
        pub z: i32,
    }

    impl ChunkCoord {
        pub fn init(x: i32, z: i32) -> ChunkCoord {
            ChunkCoord { x, z }
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    #[repr(i32)]
    pub enum AuxSfx {
        DispenserDispense = 1000,
        DispenserFail = 1001,
        DispenserLaunch = 1002,
        DoorToggle = 1003,
        Fizz = 1004,
        RecordPlay = 1005,
        DispenserSmoke = 2000,
        BlockBreak = 2001,
    }

    impl AuxSfx {
        pub fn from_id(id: i32) -> Option<AuxSfx> {
            Some(match id {
                1000 => AuxSfx::DispenserDispense,
                1001 => AuxSfx::DispenserFail,
                1002 => AuxSfx::DispenserLaunch,
                1003 => AuxSfx::DoorToggle,
                1004 => AuxSfx::Fizz,
                1005 => AuxSfx::RecordPlay,
                2000 => AuxSfx::DispenserSmoke,
                2001 => AuxSfx::BlockBreak,
                _ => return None,
            })
        }
    }

    #[derive(Clone, Copy)]
    pub struct AuxSfxSink {
        pub context: *mut (),
        pub play: fn(*mut (), AuxSfx, BlockPos, i32),
    }

    #[derive(Clone, Copy)]
    pub struct SoundSink {
        pub context: *mut (),
        pub play_sound: fn(*mut (), assets::Sound, rosebed_core::math::Vec3, f32, f32),
    }

    pub struct World {
        pub chunks: HashMap<ChunkCoord, Chunk>,
        pub decorated: HashSet<ChunkCoord>,
        pub changed: Vec<BlockPos>,
        pub rand: JavaRandom,
        pub time: i64,
        pub weather: Weather,
        pub aux_sfx_sink: Option<AuxSfxSink>,
        pub sound_sink: Option<SoundSink>,
        pub furnaces: HashMap<BlockPos, furnace::Furnace>,
        pub chests: HashMap<BlockPos, chest::Chest>,
        pub signs: HashMap<BlockPos, sign::Sign>,
        pub maps: HashMap<i16, map::MapData>,
        pub dispensers: HashMap<BlockPos, dispenser::Dispenser>,
    }

    impl Default for World {
        fn default() -> World {
            World {
                chunks: HashMap::new(),
                decorated: HashSet::new(),
                changed: Vec::new(),
                rand: JavaRandom::new(0),
                time: 0,
                weather: Weather::default(),
                aux_sfx_sink: None,
                sound_sink: None,
                furnaces: HashMap::new(),
                chests: HashMap::new(),
                signs: HashMap::new(),
                maps: HashMap::new(),
                dispensers: HashMap::new(),
            }
        }
    }

    pub struct ChestPair {
        pub upper: BlockPos,
        pub lower: Option<BlockPos>,
    }

    impl World {
        pub fn init() -> World {
            World::default()
        }

        /// Zig `World.deinit`: Rust releases the owned containers on drop, so
        /// this resets the world to its freshly-initialized state.
        pub fn deinit(&mut self) {
            *self = World::default();
        }

        pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
            self.chunks.get(&ChunkCoord { x: chunk_x, z: chunk_z })
        }

        pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
            self.chunks.get_mut(&ChunkCoord { x: chunk_x, z: chunk_z })
        }

        pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
            self.chunks
                .entry(ChunkCoord { x: chunk_x, z: chunk_z })
                .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
        }

        pub fn forget_chunk(&mut self, chunk_x: i32, chunk_z: i32) {
            let coord = ChunkCoord { x: chunk_x, z: chunk_z };
            self.chunks.remove(&coord);
            self.decorated.remove(&coord);
        }

        pub fn mark_decorated(&mut self, chunk_x: i32, chunk_z: i32) {
            self.decorated.insert(ChunkCoord { x: chunk_x, z: chunk_z });
        }

        pub fn is_decorated(&self, chunk_x: i32, chunk_z: i32) -> bool {
            self.decorated.contains(&ChunkCoord { x: chunk_x, z: chunk_z })
        }

        fn chunk_of(pos: BlockPos) -> ChunkCoord {
            ChunkCoord {
                x: pos.x.div_euclid(CHUNK_WIDTH as i32),
                z: pos.z.div_euclid(CHUNK_WIDTH as i32),
            }
        }

        fn local(pos: BlockPos) -> (u32, u32, u32) {
            (
                pos.x.rem_euclid(CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                pos.z.rem_euclid(CHUNK_WIDTH as i32) as u32,
            )
        }

        pub fn get_block(&self, pos: BlockPos) -> Block {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return Block::AIR;
            }
            let coord = Self::chunk_of(pos);
            let Some(chunk) = self.get_chunk(coord.x, coord.z) else {
                return Block::AIR;
            };
            let (x, y, z) = Self::local(pos);
            chunk.get_block(x, y, z)
        }

        pub fn set_block(&mut self, pos: BlockPos, id: Block) {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return;
            }
            let coord = Self::chunk_of(pos);
            let Some(chunk) = self.get_chunk_mut(coord.x, coord.z) else {
                return;
            };
            let (x, y, z) = Self::local(pos);
            chunk.set_block(x, y, z, id);
        }

        pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 {
                return 0;
            }
            if pos.y >= CHUNK_HEIGHT as i32 {
                return 15;
            }
            let coord = Self::chunk_of(pos);
            let Some(chunk) = self.get_chunk(coord.x, coord.z) else {
                return 0;
            };
            let (x, y, z) = Self::local(pos);
            chunk.get_sky_light(x, y, z)
        }

        pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return 0;
            }
            let coord = Self::chunk_of(pos);
            let Some(chunk) = self.get_chunk(coord.x, coord.z) else {
                return 0;
            };
            let (x, y, z) = Self::local(pos);
            chunk.get_block_metadata(x, y, z)
        }

        pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return;
            }
            let coord = Self::chunk_of(pos);
            let Some(chunk) = self.get_chunk_mut(coord.x, coord.z) else {
                return;
            };
            let (x, y, z) = Self::local(pos);
            chunk.set_block_metadata(x, y, z, value);
        }

        /// `World.markChanged`: records the position for the renderer. The
        /// renderer access hook is not part of this shim.
        pub fn mark_changed(&mut self, pos: BlockPos) {
            self.changed.push(pos);
        }

        pub fn play_aux_sfx(&self, effect: AuxSfx, pos: BlockPos, data: i32) {
            let Some(sink) = self.aux_sfx_sink else {
                return;
            };
            (sink.play)(sink.context, effect, pos, data);
        }

        pub fn play_sound_effect(
            &self,
            at: rosebed_core::math::Vec3,
            sound: assets::Sound,
            volume: f32,
            pitch: f32,
        ) {
            let Some(sink) = self.sound_sink else {
                return;
            };
            (sink.play_sound)(sink.context, sound, at, volume, pitch);
        }

        pub fn play_note_at(&mut self, pos: BlockPos, instrument: u8, pitch: u8) {
            // PORT-STUB: `src/world/note.zig`'s instrument table is not ported;
            // nothing is played, like a world with no note sink.
            let _ = (pos, instrument, pitch);
        }

        pub fn furnace_at(&mut self, pos: BlockPos) -> Option<&mut furnace::Furnace> {
            self.furnaces.get_mut(&pos)
        }

        pub fn add_furnace(&mut self, pos: BlockPos) -> &mut furnace::Furnace {
            self.furnaces.entry(pos).or_default()
        }

        pub fn dispenser_at(&mut self, pos: BlockPos) -> Option<&mut dispenser::Dispenser> {
            self.dispensers.get_mut(&pos)
        }

        pub fn add_dispenser(&mut self, pos: BlockPos) -> &mut dispenser::Dispenser {
            self.dispensers.entry(pos).or_default()
        }

        pub fn chest_at(&mut self, pos: BlockPos) -> Option<&mut chest::Chest> {
            self.chests.get_mut(&pos)
        }

        pub fn add_chest(&mut self, pos: BlockPos) -> &mut chest::Chest {
            self.chests.entry(pos).or_default()
        }

        pub fn chest_pair_at(&self, pos: BlockPos) -> ChestPair {
            let here: BlockPos = pos;
            if self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST {
                return ChestPair { upper: BlockPos { x: pos.x - 1, y: pos.y, z: pos.z }, lower: Some(here) };
            }
            if self.get_block(pos.offset(1, 0, 0)) == Block::CHEST {
                return ChestPair { upper: here, lower: Some(BlockPos { x: pos.x + 1, y: pos.y, z: pos.z }) };
            }
            if self.get_block(pos.offset(0, 0, -1)) == Block::CHEST {
                return ChestPair { upper: BlockPos { x: pos.x, y: pos.y, z: pos.z - 1 }, lower: Some(here) };
            }
            if self.get_block(pos.offset(0, 0, 1)) == Block::CHEST {
                return ChestPair { upper: here, lower: Some(BlockPos { x: pos.x, y: pos.y, z: pos.z + 1 }) };
            }
            ChestPair { upper: here, lower: None }
        }

        pub fn add_sign(&mut self, pos: BlockPos) -> &mut sign::Sign {
            self.signs.entry(pos).or_default()
        }

        pub fn map_data(&mut self, id: i16) -> &mut map::MapData {
            self.maps.entry(id).or_insert_with(|| map::MapData::new(id))
        }
    }
}

pub mod game {
    //! PORT-STUB: stand-in for `src/game/`.
    use rosebed_core::math::Vec3;
    use rosebed_core::world::java_random::JavaRandom;

    use crate::shims::assets;
    use crate::shims::world;

    pub type EntityId = u32;
    pub const NO_ID: EntityId = 0;

    // --- src/game/Entity.zig -----------------------------------------------

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Remote {
        pub server_x: i32,
        pub server_y: i32,
        pub server_z: i32,
        pub position: Vec3,
        pub yaw: f64,
        pub pitch: f64,
        pub increments: i32,
    }

    impl Default for Remote {
        fn default() -> Remote {
            Remote {
                server_x: 0,
                server_y: 0,
                server_z: 0,
                position: Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                increments: 0,
            }
        }
    }

    impl Remote {
        pub const SCALE: f64 = 32.0;
        pub const INCREMENTS_PER_UPDATE: i32 = 3;
        pub const BOAT_EXTRA_INCREMENTS: i32 = 4;
        pub const MINECART_EXTRA_INCREMENTS: i32 = 2;
        pub const TELEPORT_LIFT: f64 = 1.0 / 64.0;

        pub fn decode(value: i32) -> f64 {
            value as f64 / Self::SCALE
        }

        pub fn at(x: i32, y: i32, z: i32) -> Remote {
            Remote {
                server_x: x,
                server_y: y,
                server_z: z,
                position: Vec3::new(Self::decode(x), Self::decode(y), Self::decode(z)),
                ..Remote::default()
            }
        }

        pub fn teleport_to(&mut self, x: i32, y: i32, z: i32, yaw: f32, pitch: f32, lift: bool) {
            self.server_x = x;
            self.server_y = y;
            self.server_z = z;
            self.aim_at(
                Self::decode(x),
                Self::decode(y) + if lift { Self::TELEPORT_LIFT } else { 0.0 },
                Self::decode(z),
                yaw,
                pitch,
            );
        }

        pub fn shift_by(&mut self, dx: i8, dy: i8, dz: i8, yaw: f32, pitch: f32) {
            self.server_x += dx as i32;
            self.server_y += dy as i32;
            self.server_z += dz as i32;
            self.aim_at(
                Self::decode(self.server_x),
                Self::decode(self.server_y),
                Self::decode(self.server_z),
                yaw,
                pitch,
            );
        }

        fn aim_at(&mut self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
            self.position = Vec3::new(x, y, z);
            self.yaw = yaw as f64;
            self.pitch = pitch as f64;
            self.increments = Self::INCREMENTS_PER_UPDATE;
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Entity {
        pub id: EntityId,
        pub position: Vec3,
        pub prev_position: Vec3,
        pub motion: Vec3,
        pub on_ground: bool,
        pub triggers_walking: bool,
        pub width: f64,
        pub height: f64,
        pub step_height: f64,
        pub y_size: f64,
        pub remote: Option<Remote>,
    }

    impl Entity {
        pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
            Entity {
                id: NO_ID,
                position,
                prev_position: position,
                motion: Vec3::ZERO,
                on_ground: false,
                triggers_walking: true,
                width,
                height,
                step_height: 0.0,
                y_size: 0.0,
                remote: None,
            }
        }

        pub fn begin_tick(&mut self) {
            self.prev_position = self.position;
        }

        /// PORT-STUB: `src/game/physics.zig` collision and stepping is not
        /// ported; motion is applied without collision so remote entities can
        /// still tick. The returned record keeps the original shape.
        pub fn move_entity(&mut self, _world_map: &world::World) -> Moved {
            self.position = self.position.add(self.motion);
            self.on_ground = false;
            Moved {
                dx: self.motion.x,
                dy: self.motion.y,
                dz: self.motion.z,
                blocked_x: false,
                blocked_y: false,
                blocked_z: false,
            }
        }
    }

    pub struct Moved {
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
        pub blocked_x: bool,
        pub blocked_y: bool,
        pub blocked_z: bool,
    }

    /// The entity fields `stepRemote` reaches through `@hasField` in the
    /// original: every body exposes its base, and some also carry a yaw/pitch
    /// pair.
    pub trait RemoteBody {
        fn base(&self) -> &Entity;
        fn base_mut(&mut self) -> &mut Entity;

        fn body_yaw(&self) -> Option<f32> {
            None
        }

        fn body_pitch(&self) -> Option<f32> {
            None
        }

        fn set_yaw_pitch(&mut self, _yaw: f32, _pitch: f32) {}

        fn set_prev_yaw_pitch(&mut self, _yaw: f32, _pitch: f32) {}

        fn set_render_yaw_pair(&mut self, _yaw: f32) {}
    }

    /// The fields `updateRenderYaw` needs; only bodies with a full yaw/pitch
    /// and render-yaw set (players and animals) implement it.
    pub trait HasRenderYaw: RemoteBody {
        fn yaw(&self) -> f32;
        fn set_yaw(&mut self, value: f32);
        fn prev_yaw(&self) -> f32;
        fn set_prev_yaw(&mut self, value: f32);
        fn pitch(&self) -> f32;
        fn set_pitch(&mut self, value: f32);
        fn prev_pitch(&self) -> f32;
        fn set_prev_pitch(&mut self, value: f32);
        fn render_yaw(&self) -> f32;
        fn set_render_yaw(&mut self, value: f32);
        fn prev_render_yaw(&self) -> f32;
        fn set_prev_render_yaw(&mut self, value: f32);
    }

    /// `Entity.stepRemote`: ease a body toward the server's last known spot.
    pub fn step_remote<T: RemoteBody + ?Sized>(body: &mut T) {
        let (target_position, target_yaw, target_pitch, increments) =
            match body.base().remote.as_ref() {
                Some(target) if target.increments > 0 => {
                    (target.position, target.yaw, target.pitch, target.increments)
                }
                _ => return,
            };

        let steps: f64 = increments as f64;
        let position = body.base().position;
        let x = position.x + (target_position.x - position.x) / steps;
        let y = position.y + (target_position.y - position.y) / steps;
        let z = position.z + (target_position.z - position.z) / steps;

        if let Some(yaw) = body.body_yaw() {
            let mut turn = target_yaw - yaw as f64;
            while turn < -180.0 {
                turn += 360.0;
            }
            while turn >= 180.0 {
                turn -= 360.0;
            }

            let pitch = body.body_pitch().unwrap_or(0.0);
            body.set_yaw_pitch(
                (yaw as f64 + turn / steps) as f32,
                (pitch as f64 + (target_pitch - pitch as f64) / steps) as f32,
            );
        }

        let base = body.base_mut();
        base.remote.as_mut().unwrap().increments -= 1;
        base.position = Vec3::new(x, y, z);
    }

    pub fn wrap_degrees(value: f32) -> f32 {
        let mut wrapped = value;
        while wrapped < -180.0 {
            wrapped += 360.0;
        }
        while wrapped >= 180.0 {
            wrapped -= 360.0;
        }
        wrapped
    }

    /// `Entity.updateRenderYaw`.
    pub fn update_render_yaw<T: HasRenderYaw + ?Sized>(body: &mut T) {
        let prev_position = body.base().prev_position;
        let position = body.base().position;
        let dx = position.x - prev_position.x;
        let dz = position.z - prev_position.z;
        let travelled: f32 = (dx * dx + dz * dz).sqrt() as f32;

        let mut facing = body.render_yaw();
        if travelled > 0.05 {
            facing = ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
        }

        let render = body.render_yaw();
        body.set_render_yaw(render + wrap_degrees(facing - render) * 0.3);

        let mut offset = wrap_degrees(body.yaw() - body.render_yaw());
        offset = offset.clamp(-75.0, 75.0);
        body.set_render_yaw(body.yaw() - offset);
        if offset * offset > 2500.0 {
            body.set_render_yaw(body.render_yaw() + offset * 0.2);
        }

        while body.yaw() - body.prev_yaw() < -180.0 {
            let prev = body.prev_yaw() - 360.0;
            body.set_prev_yaw(prev);
        }
        while body.yaw() - body.prev_yaw() >= 180.0 {
            let prev = body.prev_yaw() + 360.0;
            body.set_prev_yaw(prev);
        }
        while body.render_yaw() - body.prev_render_yaw() < -180.0 {
            let prev = body.prev_render_yaw() - 360.0;
            body.set_prev_render_yaw(prev);
        }
        while body.render_yaw() - body.prev_render_yaw() >= 180.0 {
            let prev = body.prev_render_yaw() + 360.0;
            body.set_prev_render_yaw(prev);
        }
        while body.pitch() - body.prev_pitch() < -180.0 {
            let prev = body.prev_pitch() - 360.0;
            body.set_prev_pitch(prev);
        }
        while body.pitch() - body.prev_pitch() >= 180.0 {
            let prev = body.prev_pitch() + 360.0;
            body.set_prev_pitch(prev);
        }
    }

    // --- src/game/entity/ItemEntity.zig ------------------------------------

    #[derive(Clone, Debug)]
    pub struct ItemEntity {
        pub base: Entity,
        pub stack: world::Stack,
    }

    impl ItemEntity {
        pub const WIDTH: f64 = 0.25;
        pub const HEIGHT: f64 = 0.25;
        pub const PICKUP_VOLUME: f32 = 0.2;

        pub fn pickup_pitch(rand: &mut JavaRandom) -> f32 {
            ((rand.next_float() - rand.next_float()) * 0.7 + 1.0) * 2.0
        }

        /// PORT-STUB: only the gravity/drag part of the item tick is kept.
        pub fn tick(&mut self, _world_map: &world::World) {
            self.base.motion.y -= 0.04;
            self.base.position = self.base.position.add(self.base.motion);
            self.base.motion = Vec3::new(
                self.base.motion.x * 0.98,
                self.base.motion.y * 0.98,
                self.base.motion.z * 0.98,
            );
        }
    }

    impl RemoteBody for ItemEntity {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }
    }

    // --- src/game/entity/Arrow.zig -----------------------------------------

    #[derive(Clone, Debug)]
    pub struct Arrow {
        pub base: Entity,
        pub yaw: f32,
        pub pitch: f32,
        pub prev_yaw: f32,
        pub prev_pitch: f32,
        pub owner: EntityId,
    }

    impl Default for Arrow {
        fn default() -> Arrow {
            Arrow {
                base: Entity::init(Vec3::ZERO, Self::SIZE, Self::SIZE),
                yaw: 0.0,
                pitch: 0.0,
                prev_yaw: 0.0,
                prev_pitch: 0.0,
                owner: NO_ID,
            }
        }
    }

    impl Arrow {
        pub const SIZE: f64 = 0.5;
    }

    impl RemoteBody for Arrow {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }

        fn body_yaw(&self) -> Option<f32> {
            Some(self.yaw)
        }

        fn body_pitch(&self) -> Option<f32> {
            Some(self.pitch)
        }

        fn set_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.yaw = yaw;
            self.pitch = pitch;
        }

        fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
        }
    }

    // --- src/game/entity/Fireball.zig --------------------------------------

    #[derive(Clone, Debug)]
    pub struct Fireball {
        pub base: Entity,
        pub yaw: f32,
        pub pitch: f32,
        pub prev_yaw: f32,
        pub prev_pitch: f32,
        pub acceleration: Vec3,
        pub shooter: EntityId,
    }

    impl Default for Fireball {
        fn default() -> Fireball {
            Fireball {
                base: Entity::init(Vec3::ZERO, Self::SIZE, Self::SIZE),
                yaw: 0.0,
                pitch: 0.0,
                prev_yaw: 0.0,
                prev_pitch: 0.0,
                acceleration: Vec3::ZERO,
                shooter: NO_ID,
            }
        }
    }

    impl Fireball {
        pub const SIZE: f64 = 1.0;
    }

    impl RemoteBody for Fireball {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }

        fn body_yaw(&self) -> Option<f32> {
            Some(self.yaw)
        }

        fn body_pitch(&self) -> Option<f32> {
            Some(self.pitch)
        }

        fn set_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.yaw = yaw;
            self.pitch = pitch;
        }

        fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
        }
    }

    // --- src/game/entity/Thrown.zig ----------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
    pub enum ThrownKind {
        #[default]
        Egg,
        Snowball,
    }

    #[derive(Clone, Debug)]
    pub struct Thrown {
        pub kind: ThrownKind,
        pub base: Entity,
        pub yaw: f32,
        pub pitch: f32,
        pub prev_yaw: f32,
        pub prev_pitch: f32,
        pub owner: EntityId,
    }

    impl Default for Thrown {
        fn default() -> Thrown {
            Thrown {
                kind: ThrownKind::Egg,
                base: Entity::init(Vec3::ZERO, Self::SIZE, Self::SIZE),
                yaw: 0.0,
                pitch: 0.0,
                prev_yaw: 0.0,
                prev_pitch: 0.0,
                owner: NO_ID,
            }
        }
    }

    impl Thrown {
        pub const SIZE: f64 = 0.25;
    }

    impl RemoteBody for Thrown {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }

        fn body_yaw(&self) -> Option<f32> {
            Some(self.yaw)
        }

        fn body_pitch(&self) -> Option<f32> {
            Some(self.pitch)
        }

        fn set_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.yaw = yaw;
            self.pitch = pitch;
        }

        fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
        }
    }

    // --- src/game/entity/FallingBlock.zig ----------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum FallingOutcome {
        Falling,
        Landed,
        GaveUp,
    }

    #[derive(Clone, Debug)]
    pub struct FallingBlock {
        pub base: Entity,
        pub block_id: world::Block,
        pub fall_time: u32,
    }

    impl FallingBlock {
        pub const SIZE: f64 = 0.98;
        const GRAVITY: f64 = 0.04;
        const DRAG: f64 = 0.98;
        const GIVE_UP_AFTER_TICKS: u32 = 100;

        pub fn spawn(position: Vec3, block_id: world::Block) -> FallingBlock {
            let mut base = Entity::init(position, Self::SIZE, Self::SIZE);
            base.triggers_walking = false;
            FallingBlock { base, block_id, fall_time: 0 }
        }

        pub fn tick(&mut self, world_map: &world::World) -> FallingOutcome {
            self.base.begin_tick();
            self.fall_time += 1;
            self.base.motion.y -= Self::GRAVITY;

            self.base.move_entity(world_map);

            self.base.motion.x *= Self::DRAG;
            self.base.motion.y *= Self::DRAG;
            self.base.motion.z *= Self::DRAG;

            if self.base.on_ground {
                self.base.motion.x *= 0.7;
                self.base.motion.z *= 0.7;
                self.base.motion.y *= -0.5;
                return FallingOutcome::Landed;
            }
            if self.fall_time > Self::GIVE_UP_AFTER_TICKS {
                return FallingOutcome::GaveUp;
            }
            FallingOutcome::Falling
        }
    }

    impl RemoteBody for FallingBlock {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }
    }

    // --- src/game/entity/PrimedTnt.zig -------------------------------------

    #[derive(Clone, Debug)]
    pub struct PrimedTnt {
        pub base: Entity,
        pub fuse: i32,
    }

    impl PrimedTnt {
        pub const SIZE: f64 = 0.98;

        pub fn spawn(position: Vec3, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
            let mut base = Entity::init(position, Self::SIZE, Self::SIZE);
            base.triggers_walking = false;
            let angle = rand.next_float() as f64 * std::f64::consts::PI * 2.0;
            base.motion = Vec3::new(
                -(angle * std::f64::consts::PI / 180.0).sin() * 0.02,
                0.2,
                -(angle * std::f64::consts::PI / 180.0).cos() * 0.02,
            );
            PrimedTnt { base, fuse }
        }
    }

    impl RemoteBody for PrimedTnt {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }
    }

    // --- src/game/entity/Boat.zig ------------------------------------------

    #[derive(Clone, Debug)]
    pub struct Boat {
        pub base: Entity,
        pub yaw: f32,
        pub pitch: f32,
        pub prev_yaw: f32,
        pub prev_pitch: f32,
    }

    impl Boat {
        pub const WIDTH: f64 = 1.5;
        pub const HEIGHT: f64 = 0.6;

        pub fn spawn(position: Vec3) -> Boat {
            let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
            base.triggers_walking = false;
            Boat { base, yaw: 0.0, pitch: 0.0, prev_yaw: 0.0, prev_pitch: 0.0 }
        }
    }

    impl RemoteBody for Boat {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }

        fn body_yaw(&self) -> Option<f32> {
            Some(self.yaw)
        }

        fn body_pitch(&self) -> Option<f32> {
            Some(self.pitch)
        }

        fn set_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.yaw = yaw;
            self.pitch = pitch;
        }

        fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
        }
    }

    // --- src/game/entity/Minecart.zig --------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
    pub enum MinecartKind {
        #[default]
        Empty,
        Chest,
        Furnace,
    }

    #[derive(Clone, Debug)]
    pub struct Minecart {
        pub base: Entity,
        pub kind: MinecartKind,
        pub yaw: f32,
        pub pitch: f32,
        pub prev_yaw: f32,
        pub prev_pitch: f32,
        pub items: [Option<world::Stack>; CHEST_SLOTS],
    }

    pub const CHEST_SLOTS: usize = 27;

    impl Minecart {
        pub const WIDTH: f64 = 0.98;
        pub const HEIGHT: f64 = 0.7;

        pub fn spawn(position: Vec3, kind: MinecartKind) -> Minecart {
            let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
            base.triggers_walking = false;
            Minecart {
                base,
                kind,
                yaw: 0.0,
                pitch: 0.0,
                prev_yaw: 0.0,
                prev_pitch: 0.0,
                items: [None; CHEST_SLOTS],
            }
        }

        pub fn slot(&mut self, index: usize) -> &mut Option<world::Stack> {
            &mut self.items[index]
        }
    }

    impl RemoteBody for Minecart {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }

        fn body_yaw(&self) -> Option<f32> {
            Some(self.yaw)
        }

        fn body_pitch(&self) -> Option<f32> {
            Some(self.pitch)
        }

        fn set_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.yaw = yaw;
            self.pitch = pitch;
        }

        fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
        }
    }

    // --- src/game/entity/FishHook.zig --------------------------------------

    #[derive(Clone, Debug)]
    pub struct FishHook {
        pub base: Entity,
        pub yaw: f32,
        pub pitch: f32,
        pub prev_yaw: f32,
        pub prev_pitch: f32,
        pub angler: EntityId,
    }

    impl FishHook {
        pub const SIZE: f64 = 0.25;
    }

    impl RemoteBody for FishHook {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }

        fn body_yaw(&self) -> Option<f32> {
            Some(self.yaw)
        }

        fn body_pitch(&self) -> Option<f32> {
            Some(self.pitch)
        }

        fn set_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.yaw = yaw;
            self.pitch = pitch;
        }

        fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
        }
    }

    // --- src/game/entity/Animal.zig ----------------------------------------

    #[derive(Clone, Debug)]
    pub struct Animal {
        pub base: Entity,
        pub max_health: i32,
        pub yaw: f32,
        pub prev_yaw: f32,
        pub pitch: f32,
        pub prev_pitch: f32,
        pub render_yaw: f32,
        pub prev_render_yaw: f32,
        pub limb_swing_amount: f32,
        pub health: i32,
        pub hurt_time: i32,
        pub death_time: i32,
        pub fire: i32,
        pub hurt_sound: Option<assets::Sound>,
        pub death_sound: Option<assets::Sound>,
        // `Wolf` embeds `Animal` and adds these in the original; kept here so
        // the wolf-shake status packet has somewhere to land.
        pub shaking: bool,
        pub shake_running: bool,
        pub shake_time: f32,
        pub prev_shake_time: f32,
    }

    impl Animal {
        pub const DEFAULT_MAX_HEALTH: i32 = 10;

        pub fn new(max_health: i32) -> Animal {
            Animal {
                base: Entity::init(Vec3::ZERO, 0.6, 1.8),
                max_health,
                yaw: 0.0,
                prev_yaw: 0.0,
                pitch: 0.0,
                prev_pitch: 0.0,
                render_yaw: 0.0,
                prev_render_yaw: 0.0,
                limb_swing_amount: 0.0,
                health: max_health,
                hurt_time: 0,
                death_time: 0,
                fire: 0,
                hurt_sound: Some(assets::sounds::random::HURT),
                death_sound: Some(assets::sounds::random::HURT),
                shaking: false,
                shake_running: false,
                shake_time: 0.0,
                prev_shake_time: 0.0,
            }
        }

        /// PORT-STUB: the full damage model lives in `Animal.zig`; the sound
        /// sink call is kept so remote status packets still route it. The
        /// original takes a separate `*JavaRandom`; the shim borrows the
        /// world's because the caller already holds the world mutably.
        pub fn play_damage_sound(&self, world_map: &mut world::World, sound: Option<assets::Sound>) {
            let Some(sound) = sound else {
                return;
            };
            let pitch = (world_map.rand.next_float() - world_map.rand.next_float()) * 0.2 + 1.0;
            world_map.play_sound_effect(self.base.position, sound, 1.0, pitch);
        }
    }

    impl RemoteBody for Animal {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }

        fn body_yaw(&self) -> Option<f32> {
            Some(self.yaw)
        }

        fn body_pitch(&self) -> Option<f32> {
            Some(self.pitch)
        }

        fn set_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.yaw = yaw;
            self.pitch = pitch;
        }

        fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
        }

        fn set_render_yaw_pair(&mut self, yaw: f32) {
            self.render_yaw = yaw;
            self.prev_render_yaw = yaw;
        }
    }

    impl HasRenderYaw for Animal {
        fn yaw(&self) -> f32 {
            self.yaw
        }

        fn set_yaw(&mut self, value: f32) {
            self.yaw = value;
        }

        fn prev_yaw(&self) -> f32 {
            self.prev_yaw
        }

        fn set_prev_yaw(&mut self, value: f32) {
            self.prev_yaw = value;
        }

        fn pitch(&self) -> f32 {
            self.pitch
        }

        fn set_pitch(&mut self, value: f32) {
            self.pitch = value;
        }

        fn prev_pitch(&self) -> f32 {
            self.prev_pitch
        }

        fn set_prev_pitch(&mut self, value: f32) {
            self.prev_pitch = value;
        }

        fn render_yaw(&self) -> f32 {
            self.render_yaw
        }

        fn set_render_yaw(&mut self, value: f32) {
            self.render_yaw = value;
        }

        fn prev_render_yaw(&self) -> f32 {
            self.prev_render_yaw
        }

        fn set_prev_render_yaw(&mut self, value: f32) {
            self.prev_render_yaw = value;
        }
    }

    // --- src/game/Inventory.zig --------------------------------------------

    pub const HOTBAR_SIZE: usize = 9;
    pub const INVENTORY_SIZE: usize = 36;
    pub const ARMOR_SIZE: usize = 4;

    #[derive(Clone, Debug)]
    pub struct Inventory {
        pub slots: [Option<world::Stack>; INVENTORY_SIZE],
        pub armor: [Option<world::Stack>; ARMOR_SIZE],
        pub selected: u8,
    }

    impl Default for Inventory {
        fn default() -> Inventory {
            Inventory { slots: [None; INVENTORY_SIZE], armor: [None; ARMOR_SIZE], selected: 0 }
        }
    }

    impl Inventory {
        /// PORT-STUB: armour defence values live in `item.zig`.
        pub fn total_armor_value(&self) -> i32 {
            0
        }

        /// PORT-STUB: armour durability lives in `item.zig`.
        pub fn damage_armor(&mut self, _amount: i32) {}
    }

    // --- src/game/Player.zig ----------------------------------------------

    #[derive(Clone, Debug)]
    pub struct Player {
        pub base: Entity,
        pub riding: EntityId,
        pub yaw: f32,
        pub pitch: f32,
        pub prev_yaw: f32,
        pub prev_pitch: f32,
        pub render_yaw: f32,
        pub prev_render_yaw: f32,
        pub limb_swing: f32,
        pub limb_swing_amount: f32,
        pub prev_limb_swing_amount: f32,
        pub health: i32,
        pub prev_health: i32,
        pub hurt_time: i32,
        pub max_hurt_time: i32,
        pub death_time: i32,
        pub hurt_resistance: i32,
        pub last_damage: i32,
        pub damage_remainder: i32,
        pub hurt_rand: JavaRandom,
        pub air: i32,
        pub fire: i32,
        pub fall_distance: f32,
        pub sleeping: bool,
        pub sleep_timer: i32,
        pub bed: Option<[i32; 3]>,
        pub bed_offset: [f32; 2],
        pub wake_pending: bool,
        pub spawn_point: Option<[i32; 3]>,
        pub inventory: Inventory,
        pub swing_progress: f32,
        pub prev_swing_progress: f32,
        pub swing_ticks: i32,
        pub is_swinging: bool,
        pub y_size: f64,
    }

    impl Player {
        pub const WIDTH: f64 = 0.6;
        pub const HEIGHT: f64 = 1.8;
        pub const EYE_HEIGHT: f64 = 1.62;
        pub const MAX_AIR: i32 = 300;
        pub const MAX_HEALTH: i32 = 20;
        pub const STEP_HEIGHT: f64 = 0.5;
        pub const SWING_DURATION: i32 = 8;
        pub const SLEEP_SIZE: f64 = 0.2;
        pub const SLEEP_EYE_HEIGHT: f64 = 0.2;
        pub const BED_PILLOW_HEIGHT: f64 = 15.0 / 16.0;
        pub const SLEEP_FADE_TICKS: i32 = 100;

        const HURT_RESISTANCE_TICKS: i32 = 20;
        const HURT_ANIMATION_TICKS: i32 = 10;
        const BED_BODY_REACH: f32 = 1.8;
        const WAKE_STAND_LIFT: f64 = 0.1;

        pub fn spawn(position: Vec3) -> Player {
            let mut player = Player {
                base: Entity::init(position, Self::WIDTH, Self::HEIGHT),
                riding: NO_ID,
                yaw: 0.0,
                pitch: 0.0,
                prev_yaw: 0.0,
                prev_pitch: 0.0,
                render_yaw: 0.0,
                prev_render_yaw: 0.0,
                limb_swing: 0.0,
                limb_swing_amount: 0.0,
                prev_limb_swing_amount: 0.0,
                health: 20,
                prev_health: 20,
                hurt_time: 0,
                max_hurt_time: 0,
                death_time: 0,
                hurt_resistance: 0,
                last_damage: 0,
                damage_remainder: 0,
                hurt_rand: JavaRandom::new(0),
                air: Self::MAX_AIR,
                fire: 0,
                fall_distance: 0.0,
                sleeping: false,
                sleep_timer: 0,
                bed: None,
                bed_offset: [0.0, 0.0],
                wake_pending: false,
                spawn_point: None,
                inventory: Inventory::default(),
                swing_progress: 0.0,
                prev_swing_progress: 0.0,
                swing_ticks: 0,
                is_swinging: false,
                y_size: 0.0,
            };
            player.base.step_height = Self::STEP_HEIGHT;
            player
        }

        fn apply_damage(&mut self, amount: i32) {
            let scaled =
                amount * (25 - self.inventory.total_armor_value()) + self.damage_remainder;
            self.inventory.damage_armor(amount);
            self.damage_remainder = scaled % 25;
            self.health = 0.max(self.health - scaled / 25);
        }

        pub fn set_health(&mut self, health: i32) {
            let taken = self.health - health;
            if taken <= 0 {
                self.health = health;
                if taken < 0 {
                    self.hurt_resistance = Self::HURT_RESISTANCE_TICKS / 2;
                }
                return;
            }

            self.last_damage = taken;
            self.prev_health = self.health;
            self.hurt_resistance = Self::HURT_RESISTANCE_TICKS;
            self.apply_damage(taken);
            self.hurt_time = Self::HURT_ANIMATION_TICKS;
            self.max_hurt_time = Self::HURT_ANIMATION_TICKS;
        }

        pub fn respawn(&mut self, position: Vec3) {
            let id = self.base.id;
            self.base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
            self.base.id = id;
            self.base.step_height = Self::STEP_HEIGHT;
            self.health = 20;
            self.prev_health = 20;
            self.air = Self::MAX_AIR;
            self.fire = 0;
            self.fall_distance = 0.0;
            self.hurt_resistance = 0;
            self.hurt_time = 0;
            self.max_hurt_time = 0;
            self.death_time = 0;
            self.last_damage = 0;
            self.damage_remainder = 0;
            self.sleeping = false;
            self.sleep_timer = 0;
            self.bed = None;
            self.bed_offset = [0.0, 0.0];
            self.wake_pending = false;
        }

        fn tp(&mut self, position: Vec3) {
            self.base.position = position;
            self.base.prev_position = position;
        }

        pub fn lay_in_bed(&mut self, world_map: &world::World, pos: world::BlockPos) {
            self.base.width = Self::SLEEP_SIZE;
            self.base.height = Self::SLEEP_SIZE;

            let mut toward_x: f64 = 0.5;
            let mut toward_z: f64 = 0.5;
            self.bed_offset = [0.0, 0.0];
            if world_map.get_chunk(pos.x >> 4, pos.z >> 4).is_some() {
                match world::Block::bed_facing(world_map.get_block_metadata(pos)) {
                    0 => {
                        toward_z = 0.9;
                        self.bed_offset[1] = -Self::BED_BODY_REACH;
                    }
                    1 => {
                        toward_x = 0.1;
                        self.bed_offset[0] = Self::BED_BODY_REACH;
                    }
                    2 => {
                        toward_z = 0.1;
                        self.bed_offset[1] = Self::BED_BODY_REACH;
                    }
                    3 => {
                        toward_x = 0.9;
                        self.bed_offset[0] = -Self::BED_BODY_REACH;
                    }
                    _ => {}
                }
            }

            self.tp(Vec3::new(
                pos.x as f64 + toward_x,
                pos.y as f64 + Self::BED_PILLOW_HEIGHT - Self::SLEEP_EYE_HEIGHT,
                pos.z as f64 + toward_z,
            ));

            self.sleeping = true;
            self.sleep_timer = 0;
            self.bed = Some([pos.x, pos.y, pos.z]);
            self.base.motion = Vec3::ZERO;
        }

        pub fn wake_up(
            &mut self,
            world_map: &mut world::World,
            immediately: bool,
            set_spawn: bool,
        ) -> crate::Result<()> {
            self.base.width = Self::WIDTH;
            self.base.height = Self::HEIGHT;
            self.y_size = 0.0;

            if let Some(spot) = self.bed {
                if world_map.get_block(world::BlockPos::new(spot[0], spot[1], spot[2]))
                    == world::Block::BED
                {
                    // PORT-STUB: bed occupancy and the respawn spot search live in
                    // `block_update.zig`; the fallback spot is used.
                    let stand = [spot[0], spot[1] + 1, spot[2]];
                    self.tp(Vec3::new(
                        stand[0] as f64 + 0.5,
                        stand[1] as f64 + Self::WAKE_STAND_LIFT,
                        stand[2] as f64 + 0.5,
                    ));
                }
            }

            self.sleeping = false;
            self.sleep_timer = if immediately { 0 } else { Self::SLEEP_FADE_TICKS };
            if set_spawn {
                self.spawn_point = self.bed;
            }
            Ok(())
        }

        pub fn play_hurt_sound(&mut self, world_map: &world::World) {
            world_map.play_sound_effect(
                self.base.position,
                assets::sounds::random::HURT,
                1.0,
                (self.hurt_rand.next_float() - self.hurt_rand.next_float()) * 0.2 + 1.0,
            );
        }

        pub fn swing_item(&mut self) {
            self.swing_ticks = -1;
            self.is_swinging = true;
        }

        fn tick_swing(&mut self) {
            self.prev_swing_progress = self.swing_progress;
            if self.is_swinging {
                self.swing_ticks += 1;
                if self.swing_ticks >= Self::SWING_DURATION {
                    self.swing_ticks = 0;
                    self.is_swinging = false;
                }
            } else {
                self.swing_ticks = 0;
            }
            self.swing_progress = self.swing_ticks as f32 / Self::SWING_DURATION as f32;
        }

        fn update_limb_swing(&mut self) {
            self.prev_limb_swing_amount = self.limb_swing_amount;
            let dx = self.base.position.x - self.base.prev_position.x;
            let dz = self.base.position.z - self.base.prev_position.z;
            let mut swing: f32 = ((dx * dx + dz * dz).sqrt() * 4.0) as f32;
            if swing > 1.0 {
                swing = 1.0;
            }
            self.limb_swing_amount += (swing - self.limb_swing_amount) * 0.4;
            self.limb_swing += self.limb_swing_amount;
        }

        pub fn tick_remote(&mut self) {
            self.base.begin_tick();
            self.prev_yaw = self.yaw;
            self.prev_pitch = self.pitch;
            self.prev_render_yaw = self.render_yaw;

            step_remote(self);

            update_render_yaw(self);
            self.update_limb_swing();
            self.tick_swing();
        }
    }

    impl RemoteBody for Player {
        fn base(&self) -> &Entity {
            &self.base
        }

        fn base_mut(&mut self) -> &mut Entity {
            &mut self.base
        }

        fn body_yaw(&self) -> Option<f32> {
            Some(self.yaw)
        }

        fn body_pitch(&self) -> Option<f32> {
            Some(self.pitch)
        }

        fn set_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.yaw = yaw;
            self.pitch = pitch;
        }

        fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
        }

        fn set_render_yaw_pair(&mut self, yaw: f32) {
            self.render_yaw = yaw;
            self.prev_render_yaw = yaw;
        }
    }

    impl HasRenderYaw for Player {
        fn yaw(&self) -> f32 {
            self.yaw
        }

        fn set_yaw(&mut self, value: f32) {
            self.yaw = value;
        }

        fn prev_yaw(&self) -> f32 {
            self.prev_yaw
        }

        fn set_prev_yaw(&mut self, value: f32) {
            self.prev_yaw = value;
        }

        fn pitch(&self) -> f32 {
            self.pitch
        }

        fn set_pitch(&mut self, value: f32) {
            self.pitch = value;
        }

        fn prev_pitch(&self) -> f32 {
            self.prev_pitch
        }

        fn set_prev_pitch(&mut self, value: f32) {
            self.prev_pitch = value;
        }

        fn render_yaw(&self) -> f32 {
            self.render_yaw
        }

        fn set_render_yaw(&mut self, value: f32) {
            self.render_yaw = value;
        }

        fn prev_render_yaw(&self) -> f32 {
            self.prev_render_yaw
        }

        fn set_prev_render_yaw(&mut self, value: f32) {
            self.prev_render_yaw = value;
        }
    }

    // --- src/game/mob.zig --------------------------------------------------

    pub mod mob {
        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;
        use rosebed_net::packet;

        use crate::shims::world;

        use super::Animal;

        pub type Id = u16;

        pub const PIG: Id = 0;
        pub const SHEEP: Id = 1;
        pub const COW: Id = 2;
        pub const CHICKEN: Id = 3;
        pub const SLIME: Id = 4;
        pub const WOLF: Id = 5;
        pub const GHAST: Id = 6;
        pub const CREEPER: Id = 7;
        pub const SKELETON: Id = 8;
        pub const SPIDER: Id = 9;
        pub const ZOMBIE: Id = 10;
        pub const PIG_ZOMBIE: Id = 11;
        pub const SQUID: Id = 12;
        pub const GIANT: Id = 13;

        pub const FLAGS_KEY: u8 = 0;
        pub const BURNING_FLAG: u8 = 0;

        /// PORT-STUB: only the hooks `Connection.zig` calls are kept; the real
        /// per-mob AI lives in each entity module.
        pub struct Type {
            pub name: &'static str,
            pub wire_id: Option<u8>,
            pub spawn: fn(Vec3, &mut JavaRandom) -> Animal,
            pub tick: fn(&mut Animal, &mut world::World),
            pub destroy: fn(Animal),
            pub adopt: fn(&mut Animal, &packet::Metadata),
        }

        fn spawn_default(_position: Vec3, _rand: &mut JavaRandom) -> Animal {
            Animal::new(Animal::DEFAULT_MAX_HEALTH)
        }

        fn tick_default(_animal: &mut Animal, _world_map: &mut world::World) {}

        fn destroy_default(_animal: Animal) {}

        fn adopt_default(_animal: &mut Animal, _metadata: &packet::Metadata) {}

        const fn type_of(name: &'static str, wire_id: Option<u8>) -> Type {
            Type {
                name,
                wire_id,
                spawn: spawn_default,
                tick: tick_default,
                destroy: destroy_default,
                adopt: adopt_default,
            }
        }

        pub const TYPES: [Type; 14] = [
            type_of("Pig", Some(90)),
            type_of("Sheep", Some(91)),
            type_of("Cow", Some(92)),
            type_of("Chicken", Some(93)),
            type_of("Slime", Some(55)),
            type_of("Wolf", Some(95)),
            type_of("Ghast", Some(56)),
            type_of("Creeper", Some(50)),
            type_of("Skeleton", Some(51)),
            type_of("Spider", Some(52)),
            type_of("Zombie", Some(54)),
            type_of("PigZombie", Some(57)),
            type_of("Squid", Some(94)),
            type_of("Giant", Some(53)),
        ];

        pub fn get(id: Id) -> &'static Type {
            &TYPES[id as usize]
        }

        pub fn by_wire_id(id: u8) -> Option<Id> {
            TYPES
                .iter()
                .position(|entry| entry.wire_id == Some(id))
                .map(|index| index as Id)
        }

        pub fn adopt(type_id: Id, animal: &mut Animal, metadata: &packet::Metadata) {
            if let Some(flags) = metadata.byte_at(FLAGS_KEY) {
                animal.fire = if flags & (1 << BURNING_FLAG) != 0 { 1 } else { 0 };
            }
            (get(type_id).adopt)(animal, metadata);
        }
    }

    // --- src/game/stats.zig ------------------------------------------------

    pub mod stats {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        pub enum KeyKind {
            #[default]
            General,
            Achievement,
            Mined,
            Crafted,
            Used,
            Depleted,
        }

        /// PORT-STUB: the real `Key` is a union over general counters,
        /// achievements and per-item counters; the connection only stores them.
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        pub struct Key {
            pub kind: KeyKind,
            pub id: u32,
        }

        pub const THING_STAT_BASE: u32 = 16777216;
        pub const THING_STAT_STRIDE: u32 = 65536;

        pub fn key_from_stat_id(id: u32) -> Option<Key> {
            if id < THING_STAT_BASE {
                return Some(Key { kind: KeyKind::General, id });
            }

            let offset = id - THING_STAT_BASE;
            let raw = offset % THING_STAT_STRIDE;
            let kind = match offset / THING_STAT_STRIDE {
                0 => {
                    if raw < 256 {
                        KeyKind::Mined
                    } else {
                        return None;
                    }
                }
                1 => KeyKind::Crafted,
                2 => KeyKind::Used,
                3 => KeyKind::Depleted,
                _ => return None,
            };
            Some(Key { kind, id: raw })
        }
    }

    // --- src/game/wire.zig -------------------------------------------------

    pub mod wire {
        use rosebed_net::packet;

        use crate::shims::world;

        pub fn to_stack(stack: Option<world::Stack>) -> Option<packet::Stack> {
            let held = stack?;
            Some(packet::Stack {
                id: held.id.numeric(),
                count: held.count as i8,
                damage: held.meta as i16,
            })
        }

        pub fn from_stack(stack: Option<packet::Stack>) -> Option<world::Stack> {
            let held = stack?;
            if held.count <= 0 {
                return None;
            }
            Some(world::Stack {
                id: world::Id::from_numeric(held.id),
                count: held.count as u8,
                meta: held.damage as u16,
            })
        }

        pub fn sign_packet(pos: world::BlockPos, post: &world::sign::Sign) -> packet::Packet {
            let line = |index: usize| String::from_utf8_lossy(post.line(index)).into_owned();
            packet::Packet::UpdateSign {
                x: pos.x,
                y: pos.y as i16,
                z: pos.z,
                lines: [line(0), line(1), line(2), line(3)],
            }
        }
    }

    // --- src/game/explosion.zig --------------------------------------------

    pub mod explosion {
        use rosebed_core::world::java_random::JavaRandom;

        pub const BLAST_VOLUME: f32 = 4.0;
        pub const BLAST_PITCH_SPREAD: f32 = 0.2;
        pub const BLAST_PITCH_SCALE: f32 = 0.7;

        pub fn blast_pitch(rand: &mut JavaRandom) -> f32 {
            (1.0 + (rand.next_float() - rand.next_float()) * BLAST_PITCH_SPREAD) * BLAST_PITCH_SCALE
        }
    }

    // --- src/game/entity/Particle.zig --------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
    pub enum ParticleKind {
        #[default]
        Explode,
        Smoke,
    }

    #[derive(Clone, Debug)]
    pub struct Particle {
        pub kind: ParticleKind,
        pub position: Vec3,
        pub motion: Vec3,
    }

    impl Particle {
        /// PORT-STUB: the particle model is a subsystem of its own; the random
        /// draws the real spawn makes are not reproduced.
        pub fn spawn_explode(position: Vec3, drift: Vec3, _rand: &mut JavaRandom) -> Particle {
            Particle { kind: ParticleKind::Explode, position, motion: drift }
        }

        /// PORT-STUB: see `spawn_explode`.
        pub fn spawn_smoke(position: Vec3, drift: Vec3, _rand: &mut JavaRandom) -> Particle {
            Particle { kind: ParticleKind::Smoke, position, motion: drift }
        }
    }

    // --- src/game/entity/PickupFx.zig --------------------------------------

    #[derive(Clone, Debug)]
    pub struct PickupFx {
        pub stack: Option<world::Stack>,
        pub position: Vec3,
    }

    impl Default for PickupFx {
        fn default() -> PickupFx {
            PickupFx { stack: None, position: Vec3::ZERO }
        }
    }

    impl PickupFx {
        pub fn spawn(dropped: &ItemEntity) -> PickupFx {
            PickupFx { stack: Some(dropped.stack), position: dropped.base.position }
        }
    }

    // --- src/game/entity/Painting.zig --------------------------------------

    pub mod Painting {
        use rosebed_core::math::{Aabb, Vec3};

        use super::{EntityId, NO_ID};

        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct ArtInfo {
            pub size_x: u8,
            pub size_y: u8,
            pub offset_x: u16,
            pub offset_y: u16,
            pub title: &'static str,
        }

        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Art {
            Kebab,
            Aztec,
            Alban,
            Aztec2,
            Bomb,
            Plant,
            Wasteland,
            Pool,
            Courbet,
            Sea,
            Sunset,
            Creebet,
            Wanderer,
            Graham,
            Match,
            Bust,
            Stage,
            Void,
            SkullAndRoses,
            Fighters,
            Pointer,
            Pigscene,
            BurningSkull,
            Skeleton,
            DonkeyKong,
        }

        impl Art {
            pub const ALL: [Art; 25] = [
                Art::Kebab, Art::Aztec, Art::Alban, Art::Aztec2, Art::Bomb, Art::Plant,
                Art::Wasteland, Art::Pool, Art::Courbet, Art::Sea, Art::Sunset, Art::Creebet,
                Art::Wanderer, Art::Graham, Art::Match, Art::Bust, Art::Stage, Art::Void,
                Art::SkullAndRoses, Art::Fighters, Art::Pointer, Art::Pigscene,
                Art::BurningSkull, Art::Skeleton, Art::DonkeyKong,
            ];

            pub fn info(self) -> ArtInfo {
                match self {
                    Art::Kebab => ArtInfo { size_x: 16, size_y: 16, offset_x: 0, offset_y: 0, title: "Kebab" },
                    Art::Aztec => ArtInfo { size_x: 16, size_y: 16, offset_x: 16, offset_y: 0, title: "Aztec" },
                    Art::Alban => ArtInfo { size_x: 16, size_y: 16, offset_x: 32, offset_y: 0, title: "Alban" },
                    Art::Aztec2 => ArtInfo { size_x: 16, size_y: 16, offset_x: 48, offset_y: 0, title: "Aztec2" },
                    Art::Bomb => ArtInfo { size_x: 16, size_y: 16, offset_x: 64, offset_y: 0, title: "Bomb" },
                    Art::Plant => ArtInfo { size_x: 16, size_y: 16, offset_x: 80, offset_y: 0, title: "Plant" },
                    Art::Wasteland => ArtInfo { size_x: 16, size_y: 16, offset_x: 96, offset_y: 0, title: "Wasteland" },
                    Art::Pool => ArtInfo { size_x: 32, size_y: 16, offset_x: 0, offset_y: 32, title: "Pool" },
                    Art::Courbet => ArtInfo { size_x: 32, size_y: 16, offset_x: 32, offset_y: 32, title: "Courbet" },
                    Art::Sea => ArtInfo { size_x: 32, size_y: 16, offset_x: 64, offset_y: 32, title: "Sea" },
                    Art::Sunset => ArtInfo { size_x: 32, size_y: 16, offset_x: 96, offset_y: 32, title: "Sunset" },
                    Art::Creebet => ArtInfo { size_x: 32, size_y: 16, offset_x: 128, offset_y: 32, title: "Creebet" },
                    Art::Wanderer => ArtInfo { size_x: 16, size_y: 32, offset_x: 0, offset_y: 64, title: "Wanderer" },
                    Art::Graham => ArtInfo { size_x: 16, size_y: 32, offset_x: 16, offset_y: 64, title: "Graham" },
                    Art::Match => ArtInfo { size_x: 32, size_y: 32, offset_x: 0, offset_y: 128, title: "Match" },
                    Art::Bust => ArtInfo { size_x: 32, size_y: 32, offset_x: 32, offset_y: 128, title: "Bust" },
                    Art::Stage => ArtInfo { size_x: 32, size_y: 32, offset_x: 64, offset_y: 128, title: "Stage" },
                    Art::Void => ArtInfo { size_x: 32, size_y: 32, offset_x: 96, offset_y: 128, title: "Void" },
                    Art::SkullAndRoses => ArtInfo { size_x: 32, size_y: 32, offset_x: 128, offset_y: 128, title: "SkullAndRoses" },
                    Art::Fighters => ArtInfo { size_x: 64, size_y: 32, offset_x: 0, offset_y: 96, title: "Fighters" },
                    Art::Pointer => ArtInfo { size_x: 64, size_y: 64, offset_x: 0, offset_y: 192, title: "Pointer" },
                    Art::Pigscene => ArtInfo { size_x: 64, size_y: 64, offset_x: 64, offset_y: 192, title: "Pigscene" },
                    Art::BurningSkull => ArtInfo { size_x: 64, size_y: 64, offset_x: 128, offset_y: 192, title: "BurningSkull" },
                    Art::Skeleton => ArtInfo { size_x: 64, size_y: 48, offset_x: 192, offset_y: 64, title: "Skeleton" },
                    Art::DonkeyKong => ArtInfo { size_x: 64, size_y: 48, offset_x: 192, offset_y: 112, title: "DonkeyKong" },
                }
            }

            pub fn by_title(title: &str) -> Option<Art> {
                Self::ALL.iter().copied().find(|art| art.info().title == title)
            }
        }

        #[derive(Clone, Debug)]
        pub struct Painting {
            pub id: EntityId,
            pub tile: [i32; 3],
            pub direction: u8,
            pub art: Art,
            pub position: Vec3,
            pub box_: Aabb,
            pub age: u32,
        }

        pub fn place(tile: [i32; 3], direction: u8, art: Art) -> Painting {
            let size = art.info();

            let mut half_x: f32 = size.size_x as f32;
            let half_y: f32 = size.size_y as f32 / 32.0;
            let mut half_z: f32 = size.size_x as f32;
            if direction != 0 && direction != 2 {
                half_x = 0.5;
            } else {
                half_z = 0.5;
            }
            half_x /= 32.0;
            half_z /= 32.0;

            let mut x: f32 = tile[0] as f32 + 0.5;
            let mut y: f32 = tile[1] as f32 + 0.5;
            let mut z: f32 = tile[2] as f32 + 0.5;

            const HANG_DEPTH: f32 = 9.0 / 16.0;
            match direction {
                0 => z -= HANG_DEPTH,
                1 => x -= HANG_DEPTH,
                2 => z += HANG_DEPTH,
                3 => x += HANG_DEPTH,
                _ => {}
            }
            let centre_offset = |size: u8| if size == 32 || size == 64 { 0.5 } else { 0.0 };
            match direction {
                0 => x -= centre_offset(size.size_x),
                1 => z += centre_offset(size.size_x),
                2 => x += centre_offset(size.size_x),
                3 => z -= centre_offset(size.size_x),
                _ => {}
            }
            y += centre_offset(size.size_y);

            const BOX_SHRINK: f64 = 0.1 / 16.0;
            Painting {
                id: NO_ID,
                tile,
                direction,
                art,
                position: Vec3::new(x as f64, y as f64, z as f64),
                box_: Aabb::new(
                    (x as f64 - half_x as f64) + BOX_SHRINK,
                    (y as f64 - half_y as f64) + BOX_SHRINK,
                    (z as f64 - half_z as f64) + BOX_SHRINK,
                    (x as f64 + half_x as f64) - BOX_SHRINK,
                    (y as f64 + half_y as f64) - BOX_SHRINK,
                    (z as f64 + half_z as f64) - BOX_SHRINK,
                ),
                age: 0,
            }
        }
    }

    // --- src/game/Entities.zig ---------------------------------------------

    #[derive(Clone, Debug)]
    pub struct Mob {
        pub type_id: u16,
        pub animal: Animal,
    }

    pub struct Entities {
        pub items: Vec<ItemEntity>,
        pub arrows: Vec<Arrow>,
        pub fireballs: Vec<Fireball>,
        pub thrown: Vec<Thrown>,
        pub falling_blocks: Vec<FallingBlock>,
        pub primed: Vec<PrimedTnt>,
        pub mobs: Vec<Mob>,
        pub particles: Vec<Particle>,
        pub pickups: Vec<PickupFx>,
        pub paintings: Vec<Painting::Painting>,
        pub boats: Vec<Boat>,
        pub minecarts: Vec<Minecart>,
        pub hooks: Vec<FishHook>,
        pub next_entity_id: EntityId,
    }

    /// The wire-spawnable entity kinds, in the order `Entities.zig` lists them.
    pub const WIRE_KINDS: [(&str, &str); 9] = [
        ("items", "item"),
        ("arrows", "arrow"),
        ("fireballs", "fireball"),
        ("thrown", "thrown"),
        ("falling_blocks", "falling_block"),
        ("primed", "primed_tnt"),
        ("boats", "boat"),
        ("minecarts", "minecart"),
        ("hooks", "hook"),
    ];

    impl Default for Entities {
        fn default() -> Entities {
            Entities {
                items: Vec::new(),
                arrows: Vec::new(),
                fireballs: Vec::new(),
                thrown: Vec::new(),
                falling_blocks: Vec::new(),
                primed: Vec::new(),
                mobs: Vec::new(),
                particles: Vec::new(),
                pickups: Vec::new(),
                paintings: Vec::new(),
                boats: Vec::new(),
                minecarts: Vec::new(),
                hooks: Vec::new(),
                next_entity_id: 1,
            }
        }
    }

    impl Entities {
        pub fn deinit(&mut self) {
            *self = Entities::default();
        }

        pub fn take_id(&mut self) -> EntityId {
            let id = self.next_entity_id;
            self.next_entity_id += 1;
            id
        }

        pub fn mob_by_id(&mut self, id: EntityId) -> Option<&mut Mob> {
            self.mobs.iter_mut().find(|entry| entry.animal.base.id == id)
        }

        pub fn mob_by_id_ref(&self, id: EntityId) -> Option<&Mob> {
            self.mobs.iter().find(|entry| entry.animal.base.id == id)
        }

        pub fn minecart_by_id(&mut self, id: EntityId) -> Option<&mut Minecart> {
            self.minecarts.iter_mut().find(|cart| cart.base.id == id)
        }

        pub fn adopt_mob_as(&mut self, type_id: u16, mut animal: Animal, id: EntityId) {
            animal.base.id = id;
            self.mobs.push(Mob { type_id, animal });
        }

        pub fn remove_mob(&mut self, id: EntityId) -> bool {
            if let Some(index) = self.mobs.iter().position(|entry| entry.animal.base.id == id) {
                self.mobs.remove(index);
                return true;
            }
            false
        }

        /// PORT-STUB: the real sweep covers every entity list.
        pub fn remove_by_id(&mut self, id: EntityId) -> bool {
            fn remove_matching<T>(list: &mut Vec<T>, mut matches: impl FnMut(&T) -> bool) -> bool {
                if let Some(index) = list.iter().position(|entry| matches(entry)) {
                    list.remove(index);
                    return true;
                }
                false
            }

            if self.remove_mob(id) {
                return true;
            }
            remove_matching(&mut self.items, |e| e.base.id == id)
                || remove_matching(&mut self.arrows, |e| e.base.id == id)
                || remove_matching(&mut self.fireballs, |e| e.base.id == id)
                || remove_matching(&mut self.thrown, |e| e.base.id == id)
                || remove_matching(&mut self.falling_blocks, |e| e.base.id == id)
                || remove_matching(&mut self.primed, |e| e.base.id == id)
                || remove_matching(&mut self.boats, |e| e.base.id == id)
                || remove_matching(&mut self.minecarts, |e| e.base.id == id)
                || remove_matching(&mut self.hooks, |e| e.base.id == id)
                || remove_matching(&mut self.paintings, |e| e.id == id)
        }

        pub fn show_lightning(&mut self, _id: EntityId, _at: Vec3, _rand: &mut JavaRandom) {
            // PORT-STUB: `src/game/entity/Lightning.zig` is not ported.
        }

        pub fn tick_lightning(&mut self, _world_map: &mut world::World, _roster: &mut [EntityId]) {
            // PORT-STUB: `src/game/entity/Lightning.zig` is not ported.
        }

        pub fn tick_items(&mut self, world_map: &mut world::World, _roster: &[EntityId]) {
            for item in &mut self.items {
                item.tick(world_map);
            }
        }

        pub fn tick_primed(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
            // PORT-STUB: TNT explosion is part of the unported world simulation.
        }

        pub fn tick_arrows(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
            // PORT-STUB: arrow physics is not ported.
        }

        pub fn tick_fireballs(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
            // PORT-STUB: fireball physics is not ported.
        }

        pub fn tick_thrown(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
            // PORT-STUB: thrown projectile physics is not ported.
        }

        pub fn tick_hooks(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
            // PORT-STUB: fishing hook physics is not ported.
        }
    }

    // --- src/game/Level.zig ------------------------------------------------

    pub struct Occupant {
        pub player: Player,
        pub active: bool,
    }

    pub struct Level {
        pub world_map: world::World,
        pub generator: world::Generator,
        pub entities: Entities,
        pub spawn: [i32; 3],
        pub tick_count: u64,
        pub occupants: Vec<Occupant>,
        pub roster: Vec<EntityId>,
    }

    impl Level {
        pub fn init(generator: world::Generator) -> Level {
            Level {
                world_map: world::World::init(),
                generator,
                entities: Entities::default(),
                spawn: [0, 64, 0],
                tick_count: 0,
                occupants: Vec::new(),
                roster: Vec::new(),
            }
        }

        /// PORT-STUB: the world hooks (`entity_io`, `entity_probe`) belong to
        /// unported subsystems.
        pub fn attach(&mut self) {}

        pub fn enter(&mut self, mut player: Player) {
            player.base.id = self.entities.take_id();
            self.roster.push(player.base.id);
            self.occupants.push(Occupant { player, active: true });
        }

        pub fn players(&self) -> &[Occupant] {
            &self.occupants
        }

        pub fn deinit(&mut self) {
            self.entities.deinit();
            self.world_map.deinit();
            self.occupants.clear();
            self.roster.clear();
        }
    }
}
