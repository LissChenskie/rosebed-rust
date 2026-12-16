//! PORT-STUB: local stand-in for `src/world/` covering exactly what
//! `Session.zig` touches.
//!
//! The real world layer is not ported yet. Everything here is extracted from
//! the Zig sources, but only the API surface the session uses is present and
//! only the behaviour the session's tests exercise is implemented. Simplified
//! internals are called out with `PORT-STUB:` comments.

use std::collections::HashMap;

use rosebed_core::math::Vec3;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_core::world::weather::Weather;

pub fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

pub fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

#[repr(i8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Overworld = 0,
    Nether = -1,
}

impl Dimension {
    pub fn has_sky(self: Dimension) -> bool {
        self == Dimension::Overworld
    }

    pub fn as_i8(self: Dimension) -> i8 {
        self as i8
    }

    pub fn other(self: Dimension) -> Dimension {
        match self {
            Dimension::Overworld => Dimension::Nether,
            Dimension::Nether => Dimension::Overworld,
        }
    }
}

// ---------------------------------------------------------------------------
// Blocks, items and stacks
// ---------------------------------------------------------------------------

pub mod block {
    use super::*;

    /// PORT-STUB: Rust has no payload-carrying enum with explicit backing
    /// values, so the Zig `enum(u8)` becomes a newtype with the same names as
    /// constants.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Block(pub u8);

    impl Block {
        pub const AIR: Block = Block(0);
        pub const STONE: Block = Block(1);
        pub const GRASS: Block = Block(2);
        pub const DIRT: Block = Block(3);
        pub const COBBLESTONE: Block = Block(4);
        pub const PLANKS: Block = Block(5);
        pub const BEDROCK: Block = Block(7);
        pub const SAND: Block = Block(12);
        pub const GRAVEL: Block = Block(13);
        pub const LOG: Block = Block(17);
        pub const GLASS: Block = Block(20);
        pub const DISPENSER: Block = Block(23);
        pub const NOTE_BLOCK: Block = Block(25);
        pub const BED: Block = Block(26);
        pub const WOOL: Block = Block(35);
        pub const TNT: Block = Block(46);
        pub const FIRE: Block = Block(51);
        pub const CHEST: Block = Block(54);
        pub const WORKBENCH: Block = Block(58);
        pub const FURNACE: Block = Block(61);
        pub const BURNING_FURNACE: Block = Block(62);
        pub const SIGN_POST: Block = Block(63);
        pub const DOOR_WOOD: Block = Block(64);
        pub const WALL_SIGN: Block = Block(68);
        pub const LEVER: Block = Block(69);
        pub const DOOR_IRON: Block = Block(71);
        pub const BUTTON: Block = Block(77);
        pub const SNOW_LAYER: Block = Block(78);
        pub const JUKEBOX: Block = Block(84);
        pub const PUMPKIN: Block = Block(86);
        pub const CAKE: Block = Block(92);
        pub const REPEATER_OFF: Block = Block(93);
        pub const REPEATER_ON: Block = Block(94);
        pub const TRAPDOOR: Block = Block(96);
        pub const FLOWING_WATER: Block = Block(8);
        pub const FLOWING_LAVA: Block = Block(10);
        pub const LEAVES: Block = Block(18);
        pub const WEB: Block = Block(30);
        pub const CROPS: Block = Block(59);
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Material {
        Air,
        Fire,
        Portal,
        Rock,
        Iron,
        Grass,
        Ground,
        Sand,
        Wood,
        Leaves,
        Plants,
        Sponge,
        Cloth,
        Glass,
        Tnt,
        Water,
        Lava,
        Snow,
        BuiltSnow,
        Ice,
        Clay,
        Pumpkin,
        Cactus,
        Circuits,
        Cake,
        Piston,
        Web,
    }

    impl Material {
        pub fn blocks_grass(self: Material) -> bool {
            !matches!(
                self,
                Material::Air | Material::Fire | Material::Portal | Material::Plants | Material::Snow | Material::Circuits
            )
        }

        pub fn is_liquid(self: Material) -> bool {
            matches!(self, Material::Water | Material::Lava)
        }

        pub fn is_solid(self: Material) -> bool {
            self.blocks_grass() && !self.is_liquid()
        }

        pub fn builds_normal_cube(self: Material) -> bool {
            !matches!(
                self,
                Material::Air
                    | Material::Fire
                    | Material::Portal
                    | Material::Plants
                    | Material::Circuits
                    | Material::Snow
                    | Material::Water
                    | Material::Lava
                    | Material::Leaves
                    | Material::Glass
                    | Material::Tnt
                    | Material::Ice
                    | Material::Cactus
            )
        }

        pub fn is_harvestable(self: Material) -> bool {
            !matches!(
                self,
                Material::Rock | Material::Iron | Material::Snow | Material::BuiltSnow | Material::Web
            )
        }
    }

    /// Port of `block.Side`; the order is the wire order of the face byte.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Side {
        Down,
        Up,
        North,
        South,
        West,
        East,
    }

    impl Side {
        pub fn step(self) -> [i32; 3] {
            match self {
                Side::Down => [0, -1, 0],
                Side::Up => [0, 1, 0],
                Side::North => [0, 0, -1],
                Side::South => [0, 0, 1],
                Side::West => [-1, 0, 0],
                Side::East => [1, 0, 0],
            }
        }

        pub fn from_face(face: u8) -> Option<Side> {
            Some(match face {
                0 => Side::Down,
                1 => Side::Up,
                2 => Side::North,
                3 => Side::South,
                4 => Side::West,
                5 => Side::East,
                _ => return None,
            })
        }
    }

    pub type Stack = super::Stack;

    /// PORT-STUB: the registered-hook surface of `block.Def` is reduced to the
    /// two hooks `Session.zig` calls through it.
    pub struct Def {
        pub name: &'static str,
        pub on_activated: Option<fn(&mut World, BlockPos, Block) -> bool>,
        pub on_use: Option<fn(&mut World, BlockPos, Side, Item, u16) -> bool>,
    }

    static DEFAULT_DEF: Def = Def {
        name: "",
        on_activated: None,
        on_use: None,
    };

    impl Block {
        pub fn raw(self) -> u8 {
            self.0
        }

        pub fn def(self) -> &'static Def {
            &DEFAULT_DEF
        }

        pub fn material(self) -> Material {
            match self {
                Block::AIR => Material::Air,
                Block::FIRE => Material::Fire,
                Block::CHEST | Block::WORKBENCH | Block::JUKEBOX | Block::NOTE_BLOCK => Material::Wood,
                Block::SAND => Material::Sand,
                Block::GLASS => Material::Glass,
                Block::TNT => Material::Tnt,
                Block::SNOW_LAYER => Material::Snow,
                Block::PLANKS | Block::DOOR_WOOD | Block::DOOR_IRON | Block::TRAPDOOR | Block::SIGN_POST | Block::WALL_SIGN => {
                    Material::Wood
                }
                Block::BED => Material::Cloth,
                Block::WOOL => Material::Cloth,
                Block::FURNACE | Block::BURNING_FURNACE | Block::DISPENSER => Material::Rock,
                Block::LEVER | Block::BUTTON | Block::REPEATER_OFF | Block::REPEATER_ON => Material::Circuits,
                Block::CAKE => Material::Cake,
                _ => Material::Rock,
            }
        }

        pub fn is_replaceable(self) -> bool {
            matches!(
                self,
                Block::AIR | Block::FIRE | Block::SNOW_LAYER
            )
        }

        pub fn is_sign(self) -> bool {
            matches!(self, Block::SIGN_POST | Block::WALL_SIGN)
        }

        pub fn is_normal_cube(self) -> bool {
            self.material().builds_normal_cube()
        }

        pub fn is_rail(self) -> bool {
            matches!(self.0, 27 | 28 | 66)
        }

        pub fn harvestable_with(self, held: Option<Stack>) -> bool {
            if self.material().is_harvestable() {
                return true;
            }
            let Some(stack) = held else { return false };
            match stack.id {
                Id::Block(_) => false,
                Id::Item(id) => id.can_harvest_block(self),
            }
        }

        pub fn str_vs_block(self, held: Option<Stack>) -> f32 {
            let Some(stack) = held else { return 1.0 };
            match stack.id {
                Id::Block(_) => 1.0,
                Id::Item(id) => id.str_vs_block(self),
            }
        }

        pub fn drop(self, meta: u8, rand: &mut JavaRandom) -> Option<Stack> {
            let _ = rand;
            self.vanilla_drop(meta)
        }

        pub fn harvest_drop(self, meta: u8, held: Option<Stack>, rand: &mut JavaRandom) -> Option<Stack> {
            if self == Block::SNOW_LAYER {
                return Some(Stack {
                    id: Id::Item(Item::SNOWBALL),
                    count: 1,
                    meta: 0,
                });
            }
            self.sheared_drop(meta, held).or_else(|| self.drop(meta, rand))
        }

        pub fn sheared_drop(self, meta: u8, held: Option<Stack>) -> Option<Stack> {
            let stack = held?;
            match stack.id {
                Id::Block(_) => return None,
                Id::Item(id) => {
                    if id != Item::SHEARS {
                        return None;
                    }
                }
            }
            match self {
                Block::LEAVES => Some(Stack {
                    id: Id::Block(Block::LEAVES),
                    count: 1,
                    meta: (meta & 3) as u16,
                }),
                _ => None,
            }
        }

        pub fn bonus_drops(self, meta: u8, rand: &mut JavaRandom, out: &mut [Stack; 3]) -> usize {
            if self != Block::CROPS {
                return 0;
            }
            let mut count = 0;
            for _ in 0..3 {
                if rand.next_int_bound(15) <= meta as i32 {
                    out[count] = Stack {
                        id: Id::Item(Item::SEEDS),
                        count: 1,
                        meta: 0,
                    };
                    count += 1;
                }
            }
            count
        }

        fn vanilla_drop(self, meta: u8) -> Option<Stack> {
            let _ = meta;
            let id = match self {
                Block::AIR => return None,
                Block::STONE => Block::COBBLESTONE,
                Block::GRASS => Block::DIRT,
                Block::GRAVEL => return Some(Stack {
                    id: Id::Item(Item::FLINT),
                    count: 1,
                    meta: 0,
                }),
                Block::LEAVES => return None,
                Block::FIRE => return None,
                other => other,
            };
            Some(Stack {
                id: Id::Block(id),
                count: 1,
                meta: 0,
            })
        }
    }

    pub const LEAVES: Block = Block(18);
    pub const CROPS: Block = Block(59);
    pub const WEB: Block = Block(30);

    pub fn is_rail(id: Block) -> bool {
        id == Block(27) || id == Block(28) || id == Block(66)
    }

    pub fn sign_post_facing_from_yaw(yaw: f32) -> u8 {
        let sixteenths: f32 = (yaw + 180.0) * 16.0 / 360.0;
        let stepped = (sixteenths as f64 + 0.5).floor() as i64;
        (stepped & 15) as u8
    }

    pub fn bed_is_occupied(metadata: u8) -> bool {
        metadata & 8 != 0
    }
}

pub use block::{Block, Material, Side};

pub mod item {
    use super::*;

    /// PORT-STUB: the Zig `enum(u16)` becomes a newtype; only the items the
    /// session can touch have constants.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Item(pub u16);

    impl Item {
        pub const FLINT_AND_STEEL: Item = Item(259);
        pub const APPLE: Item = Item(260);
        pub const BOW: Item = Item(261);
        pub const ARROW: Item = Item(262);
        pub const COAL: Item = Item(263);
        pub const STICK: Item = Item(280);
        pub const BOWL: Item = Item(281);
        pub const MUSHROOM_STEW: Item = Item(282);
        pub const SEEDS: Item = Item(295);
        pub const PAINTING: Item = Item(321);
        pub const SIGN: Item = Item(323);
        pub const DOOR_WOOD: Item = Item(324);
        pub const BUCKET: Item = Item(325);
        pub const BUCKET_WATER: Item = Item(326);
        pub const BUCKET_LAVA: Item = Item(327);
        pub const MINECART: Item = Item(328);
        pub const SADDLE: Item = Item(329);
        pub const DOOR_IRON: Item = Item(330);
        pub const SNOWBALL: Item = Item(332);
        pub const BOAT: Item = Item(333);
        pub const BUCKET_MILK: Item = Item(335);
        pub const MINECART_CHEST: Item = Item(342);
        pub const MINECART_FURNACE: Item = Item(343);
        pub const EGG: Item = Item(344);
        pub const FISHING_ROD: Item = Item(346);
        pub const DYE: Item = Item(351);
        pub const BED: Item = Item(355);
        pub const MAP: Item = Item(358);
        pub const SHEARS: Item = Item(359);
        pub const FLINT: Item = Item(318);
        pub const RECORD_13: Item = Item(2256);

        pub const fn raw(self) -> u16 {
            self.0
        }

        pub fn max_stack_size(self) -> u8 {
            match self {
                Item::DOOR_WOOD
                | Item::DOOR_IRON
                | Item::BOW
                | Item::SIGN
                | Item::MAP
                | Item::BOAT
                | Item::SADDLE
                | Item::MINECART
                | Item::MINECART_CHEST
                | Item::MINECART_FURNACE
                | Item::BUCKET
                | Item::BUCKET_WATER
                | Item::BUCKET_LAVA
                | Item::BUCKET_MILK
                | Item::RECORD_13
                | Item::MUSHROOM_STEW
                | Item::FLINT_AND_STEEL
                | Item::SHEARS
                | Item::FISHING_ROD => 1,
                Item::EGG | Item::SNOWBALL => 16,
                _ => 64,
            }
        }

        pub fn damage_vs_entity(self) -> i32 {
            match self {
                Item::SHEARS => 1,
                _ => 1,
            }
        }

        pub fn placed_block(self) -> Option<Block> {
            match self {
                Item::SIGN => Some(Block::SIGN_POST),
                _ => None,
            }
        }

        pub fn bucket_fill(self) -> Option<Fill> {
            match self {
                Item::BUCKET => Some(Fill::Empty),
                Item::BUCKET_WATER => Some(Fill::Water),
                Item::BUCKET_LAVA => Some(Fill::Lava),
                Item::BUCKET_MILK => Some(Fill::Milk),
                _ => None,
            }
        }

        pub fn minecart_kind(self) -> Option<MinecartKind> {
            match self {
                Item::MINECART => Some(MinecartKind::Empty),
                Item::MINECART_CHEST => Some(MinecartKind::Chest),
                Item::MINECART_FURNACE => Some(MinecartKind::Furnace),
                _ => None,
            }
        }

        pub fn record_name(self) -> Option<&'static str> {
            match self {
                Item::RECORD_13 => Some("13"),
                _ => None,
            }
        }

        pub fn heal_amount(self) -> Option<u8> {
            match self {
                Item::APPLE => Some(4),
                Item::MUSHROOM_STEW => Some(10),
                _ => None,
            }
        }

        pub fn can_harvest_block(self, target: Block) -> bool {
            match self {
                Item::SHEARS => target == Block::WEB,
                _ => false,
            }
        }

        pub fn str_vs_block(self, target: Block) -> f32 {
            match self {
                Item::SHEARS => match target {
                    Block::LEAVES | Block::WEB => 15.0,
                    Block::WOOL => 5.0,
                    _ => 1.0,
                },
                _ => 1.0,
            }
        }

        pub fn def(self) -> &'static Def {
            &DEFAULT_DEF
        }
    }

    pub struct Def {
        pub on_use: Option<fn(&mut World, BlockPos, Side, Item, u16) -> bool>,
        pub max_stack_size: u8,
    }

    static DEFAULT_DEF: Def = Def {
        on_use: None,
        max_stack_size: 64,
    };

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Fill {
        Empty,
        Water,
        Lava,
        Milk,
    }

    impl Fill {
        pub fn poured(self) -> Option<Block> {
            match self {
                Fill::Water => Some(Block::FLOWING_WATER),
                Fill::Lava => Some(Block::FLOWING_LAVA),
                _ => None,
            }
        }

        pub fn bucket_item(self) -> Item {
            match self {
                Fill::Empty => Item::BUCKET,
                Fill::Water => Item::BUCKET_WATER,
                Fill::Lava => Item::BUCKET_LAVA,
                Fill::Milk => Item::BUCKET_MILK,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MinecartKind {
        Empty,
        Chest,
        Furnace,
    }

    #[allow(non_upper_case_globals)]
    pub const dye_meta_bone: u16 = 15;
}

pub use item::{Item, MinecartKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    pub fn eql(self, other: Id) -> bool {
        self == other
    }

    pub fn numeric(self) -> i16 {
        match self {
            Id::Block(b) => b.0 as i16,
            Id::Item(i) => i.0 as i16,
        }
    }

    pub fn from_numeric(value: i16) -> Id {
        let raw = value as u16;
        if raw < 256 {
            Id::Block(Block(raw as u8))
        } else {
            Id::Item(Item(raw))
        }
    }

    pub fn max_stack_size(self) -> u8 {
        match self {
            Id::Block(_) => 64,
            Id::Item(id) => id.max_stack_size(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub fn new(id: Id, count: u8, meta: u16) -> Stack {
        Stack { id, count, meta }
    }

    pub fn block_meta(self) -> u8 {
        self.meta as u8 & 15
    }

    pub fn max_damage(self) -> u16 {
        match self.id {
            Id::Block(_) => 0,
            Id::Item(id) => match id {
                Item::SHEARS => 238,
                Item::FLINT_AND_STEEL | Item::FISHING_ROD => 64,
                _ => 0,
            },
        }
    }

    pub fn damage(&mut self, amount: u16) {
        if self.max_damage() == 0 {
            return;
        }
        self.meta = self.meta.wrapping_add(amount);
        if self.meta <= self.max_damage() {
            return;
        }
        self.count = self.count.saturating_sub(1);
        self.meta = 0;
    }
}

impl Default for Stack {
    fn default() -> Stack {
        Stack {
            id: Id::Block(Block::AIR),
            count: 0,
            meta: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Chunks
// ---------------------------------------------------------------------------

/// PORT-STUB: a compact nibble array matching `NibbleArray.zig`.
#[derive(Clone)]
pub struct NibbleArray {
    pub data: Vec<u8>,
}

impl NibbleArray {
    fn index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get(&self, x: u32, y: u32, z: u32) -> u8 {
        let i = Self::index(x, y, z);
        let byte = self.data[i >> 1];
        if i & 1 == 0 { byte & 15 } else { byte >> 4 }
    }

    pub fn set(&mut self, x: u32, y: u32, z: u32, value: u8) {
        let i = Self::index(x, y, z);
        let b = i >> 1;
        let value = value & 15;
        if i & 1 == 0 {
            self.data[b] = (self.data[b] & 0xF0) | value;
        } else {
            self.data[b] = (self.data[b] & 0x0F) | (value << 4);
        }
    }
}

#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Vec<Block>,
    pub metadata: NibbleArray,
    pub sky_light: NibbleArray,
    pub block_light: NibbleArray,
    pub height_map: Vec<u8>,
    pub modified: bool,
}

impl Chunk {
    pub const WIDTH: i32 = 16;
    pub const HEIGHT: i32 = 128;
    pub const VOLUME: usize = (Self::WIDTH as usize) * (Self::HEIGHT as usize) * (Self::WIDTH as usize);

    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![Block::AIR; Self::VOLUME],
            metadata: NibbleArray {
                data: vec![0; Self::VOLUME / 2],
            },
            sky_light: NibbleArray {
                data: vec![0; Self::VOLUME / 2],
            },
            block_light: NibbleArray {
                data: vec![0; Self::VOLUME / 2],
            },
            height_map: vec![0; (Self::WIDTH * Self::WIDTH) as usize],
            modified: false,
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

    pub fn set_height_value(&mut self, x: u32, z: u32, value: u8) {
        self.height_map[((z << 4) | x) as usize] = value;
        self.modified = true;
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

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestPair {
    pub upper: BlockPos,
    pub lower: Option<BlockPos>,
}

#[derive(Clone, Copy, Debug)]
pub struct PrimedTnt {
    pub pos: BlockPos,
    pub fuse: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

#[derive(Clone, Default)]
pub struct Chest {
    pub items: [Option<Stack>; 27],
}

#[derive(Clone, Default)]
pub struct Furnace {
    pub input: Option<Stack>,
    pub fuel: Option<Stack>,
    pub output: Option<Stack>,
    pub cook_time: i16,
    pub burn_time: i16,
    pub item_burn_time: i16,
}

#[derive(Clone, Default)]
pub struct Dispenser {
    pub items: [Option<Stack>; 9],
}

pub struct World {
    pub chunks: HashMap<ChunkCoord, Chunk>,
    pub decorated: HashMap<ChunkCoord, ()>,
    pub rand: JavaRandom,
    pub time: i64,
    pub pvp: bool,
    pub has_sky: bool,
    pub skylight_subtracted: u8,
    pub weather: Weather,
    pub primed: Vec<PrimedTnt>,
    pub signs: HashMap<BlockPos, sign::Sign>,
    pub notes: HashMap<BlockPos, note::Note>,
    pub furnaces: HashMap<BlockPos, Furnace>,
    pub chests: HashMap<BlockPos, Chest>,
    pub dispensers: HashMap<BlockPos, Dispenser>,
    pub maps: HashMap<i16, map::MapData>,
    pub next_map_id: Option<i16>,
    pub dropped: Vec<DroppedBlock>,
    pub changed: Vec<BlockPos>,
}

impl Default for World {
    fn default() -> World {
        World {
            chunks: HashMap::new(),
            decorated: HashMap::new(),
            rand: JavaRandom::new(0),
            time: 0,
            pvp: true,
            has_sky: true,
            skylight_subtracted: 0,
            weather: Weather::default(),
            primed: Vec::new(),
            signs: HashMap::new(),
            notes: HashMap::new(),
            furnaces: HashMap::new(),
            chests: HashMap::new(),
            dispensers: HashMap::new(),
            maps: HashMap::new(),
            next_map_id: None,
            dropped: Vec::new(),
            changed: Vec::new(),
        }
    }
}

impl World {
    pub fn init() -> World {
        World::default()
    }

    pub fn deinit(&mut self) {}

    pub fn is_daytime(&self) -> bool {
        self.skylight_subtracted < 4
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

    /// PORT-STUB: world generation is not ported; decoration is a no-op.
    pub fn ensure_decorated(&mut self, generator: &mut Generator, chunk_x: i32, chunk_z: i32) {
        let _ = generator;
        self.decorated.insert(ChunkCoord { x: chunk_x, z: chunk_z }, ());
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return Block::AIR;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return Block::AIR;
        };
        chunk.get_block(
            floor_mod(pos.x, Chunk::WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, Chunk::WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return 0;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, Chunk::WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, Chunk::WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH) as u32,
            value,
        );
    }

    pub fn on_block_hit(&mut self, pos: BlockPos, side: Side) {
        let step = side.step();
        let at = BlockPos::new(pos.x + step[0], pos.y + step[1], pos.z + step[2]);
        if self.get_block(at) != Block::FIRE {
            return;
        }
        self.set_block_with_notify(at, Block::AIR);
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return;
        };
        let local_x = floor_mod(pos.x, Chunk::WIDTH) as u32;
        let local_z = floor_mod(pos.z, Chunk::WIDTH) as u32;
        let local_y = pos.y as u32;
        let previous = chunk.get_block(local_x, local_y, local_z);
        let previous_meta = chunk.get_block_metadata(local_x, local_y, local_z);
        chunk.set_block(local_x, local_y, local_z, id);
        chunk.set_block_metadata(local_x, local_y, local_z, meta);
        // PORT-STUB: redstone, leaf decay, onBlockAdded and neighbour
        // notification are part of the unported world layer.
        let _ = (previous, previous_meta);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return;
        }
        if self.get_chunk(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)).is_none() {
            return;
        }
        self.set_block_metadata(pos, meta);
    }

    pub fn furnace_at(&mut self, pos: BlockPos) -> Option<&mut Furnace> {
        self.furnaces.get_mut(&pos)
    }

    pub fn add_furnace(&mut self, pos: BlockPos) -> &mut Furnace {
        self.furnaces.entry(pos).or_default()
    }

    pub fn remove_furnace(&mut self, pos: BlockPos) -> Option<Furnace> {
        self.furnaces.remove(&pos)
    }

    pub fn chest_at(&mut self, pos: BlockPos) -> Option<&mut Chest> {
        self.chests.get_mut(&pos)
    }

    pub fn add_chest(&mut self, pos: BlockPos) -> &mut Chest {
        self.chests.entry(pos).or_default()
    }

    pub fn chest_pair_at(&self, pos: BlockPos) -> ChestPair {
        let here = BlockPos::new(pos.x, pos.y, pos.z);
        if self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST {
            return ChestPair {
                upper: BlockPos::new(pos.x - 1, pos.y, pos.z),
                lower: Some(here),
            };
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::CHEST {
            return ChestPair {
                upper: here,
                lower: Some(BlockPos::new(pos.x + 1, pos.y, pos.z)),
            };
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::CHEST {
            return ChestPair {
                upper: BlockPos::new(pos.x, pos.y, pos.z - 1),
                lower: Some(here),
            };
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::CHEST {
            return ChestPair {
                upper: here,
                lower: Some(BlockPos::new(pos.x, pos.y, pos.z + 1)),
            };
        }
        ChestPair { upper: here, lower: None }
    }

    fn has_neighbor_chest(&self, pos: BlockPos) -> bool {
        if self.get_block(pos) != Block::CHEST {
            return false;
        }
        self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST
            || self.get_block(pos.offset(1, 0, 0)) == Block::CHEST
            || self.get_block(pos.offset(0, 0, -1)) == Block::CHEST
            || self.get_block(pos.offset(0, 0, 1)) == Block::CHEST
    }

    pub fn can_place_chest_at(&self, pos: BlockPos) -> bool {
        let mut adjacent: u8 = 0;
        if self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST {
            adjacent += 1;
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::CHEST {
            adjacent += 1;
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::CHEST {
            adjacent += 1;
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::CHEST {
            adjacent += 1;
        }
        if adjacent > 1 {
            return false;
        }
        !self.has_neighbor_chest(pos.offset(-1, 0, 0))
            && !self.has_neighbor_chest(pos.offset(1, 0, 0))
            && !self.has_neighbor_chest(pos.offset(0, 0, -1))
            && !self.has_neighbor_chest(pos.offset(0, 0, 1))
    }

    pub fn chest_is_blocked(&self, pos: BlockPos) -> bool {
        if self.get_block(pos.offset(0, 1, 0)).is_normal_cube() {
            return true;
        }
        if self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST
            && self.get_block(pos.offset(-1, 1, 0)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::CHEST
            && self.get_block(pos.offset(1, 1, 0)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::CHEST
            && self.get_block(pos.offset(0, 1, -1)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::CHEST
            && self.get_block(pos.offset(0, 1, 1)).is_normal_cube()
        {
            return true;
        }
        false
    }

    pub fn sign_at(&mut self, pos: BlockPos) -> Option<&mut sign::Sign> {
        self.signs.get_mut(&pos)
    }

    pub fn add_sign(&mut self, pos: BlockPos) -> &mut sign::Sign {
        self.signs.entry(pos).or_default()
    }

    pub fn remove_sign(&mut self, pos: BlockPos) -> Option<sign::Sign> {
        self.signs.remove(&pos)
    }

    pub fn note_at(&mut self, pos: BlockPos) -> Option<&mut note::Note> {
        self.notes.get_mut(&pos)
    }

    pub fn add_note(&mut self, pos: BlockPos) -> &mut note::Note {
        self.notes.entry(pos).or_default()
    }

    pub fn remove_note(&mut self, pos: BlockPos) -> Option<note::Note> {
        self.notes.remove(&pos)
    }

    pub fn dispenser_at(&mut self, pos: BlockPos) -> Option<&mut Dispenser> {
        self.dispensers.get_mut(&pos)
    }

    pub fn add_dispenser(&mut self, pos: BlockPos) -> &mut Dispenser {
        self.dispensers.entry(pos).or_default()
    }

    pub fn map_data(&mut self, id: i16) -> &mut map::MapData {
        self.maps.entry(id).or_insert_with(|| map::MapData::new(id))
    }

    pub fn next_map_id(&mut self) -> i16 {
        let mut candidate = 0i16;
        while self.maps.contains_key(&candidate) {
            candidate += 1;
        }
        self.next_map_id = Some(candidate);
        candidate
    }

    pub fn play_fizz_at(&mut self, pos: BlockPos) {
        // PORT-STUB: sound sinks are part of the unported runtime.
        let _ = pos;
    }
}

// ---------------------------------------------------------------------------
// Generator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Generator {
    dimension: Dimension,
    seed: i64,
}

impl Generator {
    pub fn init(dimension: Dimension, seed: i64) -> Generator {
        Generator { dimension, seed }
    }

    pub fn deinit(&mut self) {}

    pub fn dimension(&self) -> Dimension {
        self.dimension
    }

    pub fn world_seed(&self) -> i64 {
        self.seed
    }

    /// PORT-STUB: shape generation is not ported.
    pub fn generate_shape(&mut self, chunk: &mut Chunk) {
        let _ = chunk;
    }
}

// ---------------------------------------------------------------------------
// Submodules
// ---------------------------------------------------------------------------

pub mod sign {
    pub const LINE_COUNT: usize = 4;
    pub const MAX_LINE_LENGTH: usize = 15;

    #[derive(Clone)]
    pub struct Sign {
        pub lines: [[u8; MAX_LINE_LENGTH]; LINE_COUNT],
        pub lengths: [u8; LINE_COUNT],
    }

    impl Default for Sign {
        fn default() -> Sign {
            Sign {
                lines: [[0; MAX_LINE_LENGTH]; LINE_COUNT],
                lengths: [0; LINE_COUNT],
            }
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

        pub fn append(&mut self, index: usize, char: u8) {
            if self.lengths[index] as usize >= MAX_LINE_LENGTH {
                return;
            }
            self.lines[index][self.lengths[index] as usize] = char;
            self.lengths[index] += 1;
        }

        pub fn backspace(&mut self, index: usize) {
            if self.lengths[index] == 0 {
                return;
            }
            self.lengths[index] -= 1;
        }
    }
}

pub mod map {
    use super::*;

    pub const WIDTH: i32 = 128;
    pub const HEIGHT: i32 = 128;
    pub const AREA: usize = (WIDTH * HEIGHT) as usize;
    pub const DEFAULT_SCALE: u8 = 3;
    pub const MAX_SCALE: u8 = 4;
    pub const MARKER_REACH: f32 = 64.0;

    #[derive(Clone)]
    pub struct ViewerState {
        pub id: u32,
        pub x: f64,
        pub z: f64,
        pub dimension: Dimension,
        pub alive: bool,
        pub holding: bool,
    }

    pub struct MapData {
        pub id: i16,
        pub center_x: i32,
        pub center_z: i32,
        pub dimension: Dimension,
        pub scale: u8,
        pub colors: Vec<u8>,
        pub stripe: i32,
        pub dirty: bool,
    }

    impl MapData {
        pub fn new(id: i16) -> MapData {
            MapData {
                id,
                center_x: 0,
                center_z: 0,
                dimension: Dimension::Overworld,
                scale: DEFAULT_SCALE,
                colors: vec![0; AREA],
                stripe: 0,
                dirty: false,
            }
        }

        pub fn mark_dirty(&mut self) {
            self.dirty = true;
        }

        /// PORT-STUB: map colour sampling is part of the unported world layer.
        pub fn update_colors(&mut self, world: &mut World, dimension: Dimension, x: f64, z: f64) {
            let _ = (world, dimension, x, z);
        }

        /// PORT-STUB: only the marker bookkeeping the session feeds is kept.
        pub fn update_markers(&mut self, yaw: f32, states: &[ViewerState]) {
            let _ = (yaw, states);
        }

        /// PORT-STUB: payload generation is part of the unported map layer.
        pub fn build_payload(&mut self, id: u32, out: &mut Vec<u8>) -> bool {
            let _ = (id, out);
            false
        }
    }
}

pub mod note {
    use super::*;

    pub const PITCH_COUNT: u8 = 25;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Instrument {
        Harp = 0,
        BassDrum = 1,
        Snare = 2,
        Click = 3,
        Bass = 4,
    }

    #[derive(Clone, Copy, Default)]
    pub struct Note {
        pub note: u8,
        pub powered: bool,
    }

    pub fn instrument_under(world_map: &World, pos: BlockPos) -> Instrument {
        match world_map.get_block(pos.offset(0, -1, 0)).material() {
            Material::Rock => Instrument::BassDrum,
            Material::Sand => Instrument::Snare,
            Material::Glass => Instrument::Click,
            Material::Wood => Instrument::Bass,
            _ => Instrument::Harp,
        }
    }

    pub fn pitch_of(note: u8) -> f32 {
        let step = (note as f64 - 12.0) / 12.0;
        2.0f64.powf(step) as f32
    }

    pub fn change_pitch(world_map: &mut World, pos: BlockPos) {
        let state = world_map.add_note(pos);
        state.note = (state.note + 1) % PITCH_COUNT;
    }

    pub fn trigger(world_map: &mut World, pos: BlockPos) {
        if world_map.get_block(pos.offset(0, 1, 0)).material() != Material::Air {
            return;
        }
        let instrument = instrument_under(world_map, pos);
        let state = world_map.add_note(pos);
        let _ = instrument;
        let _ = state.note;
        // PORT-STUB: note playback goes through the unported sound sinks.
    }

    pub fn on_activated(world_map: &mut World, pos: BlockPos, id: Block) -> bool {
        if id != Block::NOTE_BLOCK {
            return false;
        }
        change_pitch(world_map, pos);
        trigger(world_map, pos);
        true
    }

    pub fn on_punched(world_map: &mut World, pos: BlockPos) {
        if world_map.get_block(pos) != Block::NOTE_BLOCK {
            return;
        }
        trigger(world_map, pos);
    }
}

pub mod tnt {
    use super::*;

    pub const FUSE_TICKS: i32 = 80;
    pub const LIT_BIT: u8 = 1;

    pub fn is_lit(metadata: u8) -> bool {
        metadata & LIT_BIT != 0
    }

    pub fn mark_lit(world_map: &mut World, pos: BlockPos) {
        if world_map.get_block(pos) != Block::TNT {
            return;
        }
        let meta = world_map.get_block_metadata(pos) | LIT_BIT;
        world_map.set_block_metadata(pos, meta);
    }

    pub fn prime(world_map: &mut World, pos: BlockPos, fuse: i32) {
        world_map.primed.push(PrimedTnt { pos, fuse });
    }

    pub fn prime_by_player(world_map: &mut World, pos: BlockPos) {
        prime(world_map, pos, FUSE_TICKS);
        // PORT-STUB: the fuse sound is part of the unported sound sinks.
    }

    pub fn prime_by_explosion(world_map: &mut World, pos: BlockPos, rand: &mut JavaRandom) {
        let shortened = rand.next_int_bound(FUSE_TICKS / 4) + FUSE_TICKS / 8;
        prime(world_map, pos, shortened);
    }
}

pub mod block_update {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Placement {
        pub pos: BlockPos,
        pub face: Side,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Pillow {
        pub at: [i32; 3],
        pub metadata: u8,
    }

    pub fn placement_target(world_map: &World, pos: BlockPos, face: Side) -> Placement {
        if world_map.get_block(pos) == Block::SNOW_LAYER {
            return Placement { pos, face: Side::Down };
        }
        let step = face.step();
        Placement {
            pos: pos.offset(step[0], step[1], step[2]),
            face,
        }
    }

    pub fn can_place_on_side(world_map: &World, _pos: BlockPos, id: Block, face: Side) -> bool {
        let _ = (world_map, face);
        // PORT-STUB: full placement rules live in the unported world layer.
        !id.is_rail() || true
    }

    pub fn placement_metadata(world_map: &World, pos: BlockPos, id: Block, face: Side, metadata: u8) -> u8 {
        let _ = (world_map, pos, id, face);
        metadata
    }

    pub fn bed_pillow_at(world_map: &World, pos: BlockPos) -> Option<Pillow> {
        if world_map.get_block(pos) != Block::BED {
            return None;
        }
        Some(Pillow {
            at: [pos.x, pos.y, pos.z],
            metadata: world_map.get_block_metadata(pos),
        })
    }

    pub fn set_bed_occupied(world_map: &mut World, pos: BlockPos, occupied: bool) {
        let metadata = world_map.get_block_metadata(pos);
        let bit = 8u8;
        let next = if occupied { metadata | bit } else { metadata & !bit };
        world_map.set_block_metadata_with_notify(pos, next);
    }

    pub fn bed_respawn_spot(world_map: &World, pos: BlockPos, skip: i32) -> Option<[i32; 3]> {
        let _ = skip;
        if world_map.get_block(pos) != Block::BED {
            return None;
        }
        Some([pos.x, pos.y, pos.z])
    }

    pub fn toggle_door(world_map: &mut World, pos: BlockPos) {
        let metadata = world_map.get_block_metadata(pos);
        let _ = world_map.set_block_metadata_with_notify(pos, metadata ^ 4);
    }

    pub fn toggle_trapdoor(world_map: &mut World, pos: BlockPos) {
        let metadata = world_map.get_block_metadata(pos);
        let _ = world_map.set_block_metadata_with_notify(pos, metadata ^ 4);
    }

    pub fn place_door(world_map: &mut World, pos: BlockPos, id: Block, yaw: f32) -> bool {
        let _ = (world_map, pos, id, yaw);
        // PORT-STUB: door placement rules live in the unported world layer.
        false
    }

    pub fn place_bed(world_map: &mut World, pos: BlockPos, yaw: f32) -> bool {
        let _ = (world_map, pos, yaw);
        // PORT-STUB: bed placement rules live in the unported world layer.
        false
    }

    pub fn scoop_liquid(world_map: &mut World, pos: BlockPos) -> Option<item::Fill> {
        if world_map.get_block_metadata(pos) != 0 {
            return None;
        }
        let filled = match world_map.get_block(pos).material() {
            Material::Water => item::Fill::Water,
            Material::Lava => item::Fill::Lava,
            _ => return None,
        };
        world_map.set_block_with_notify(pos, Block::AIR);
        Some(filled)
    }

    pub fn pour_liquid(world_map: &mut World, pos: BlockPos, fill: item::Fill) -> bool {
        let Some(poured) = fill.poured() else { return false };
        let target = world_map.get_block(pos);
        if target != Block::AIR && target.material().is_solid() {
            return false;
        }
        world_map.set_block_with_notify(pos, poured);
        true
    }
}

pub mod redstone {
    use super::*;

    pub fn activate(world_map: &mut World, pos: BlockPos) -> bool {
        let _ = (world_map, pos);
        // PORT-STUB: the redstone engine is not ported.
        false
    }
}

pub mod portal {
    use super::*;

    pub fn place_into(world_map: &mut World, rand: &mut JavaRandom, at: Vec3) -> Vec3 {
        let _ = (world_map, rand);
        // PORT-STUB: portal placement is not ported; the target stands in place.
        at
    }
}

pub mod farming {
    use super::*;

    pub fn apply_bone_meal(world_map: &mut World, pos: BlockPos) -> bool {
        let _ = (world_map, pos);
        // PORT-STUB: bone meal growth is not ported.
        false
    }
}

pub mod jukebox {
    use super::*;

    pub fn insert_record(world_map: &mut World, pos: BlockPos, record: Item) {
        let _ = (world_map, pos, record);
        // PORT-STUB: record playback is not ported.
    }
}

pub mod chunk_payload {
    use super::*;

    pub const BLOCKS_LEN: usize = Chunk::VOLUME;
    pub const SIZE_X: u8 = Chunk::WIDTH as u8;
    pub const SIZE_Y: u8 = Chunk::HEIGHT as u8;
    pub const SIZE_Z: u8 = Chunk::WIDTH as u8;
    pub const NIBBLES_LEN: usize = Chunk::VOLUME / 2;
    pub const FULL_LEN: usize = BLOCKS_LEN + NIBBLES_LEN * 3;

    pub fn write_full(chunk: &Chunk, out: &mut [u8; FULL_LEN]) {
        for (block, byte) in chunk.blocks.iter().zip(out[..BLOCKS_LEN].iter_mut()) {
            *byte = block.0;
        }
        out[BLOCKS_LEN..][..NIBBLES_LEN].copy_from_slice(&chunk.metadata.data);
        out[BLOCKS_LEN + NIBBLES_LEN..][..NIBBLES_LEN].copy_from_slice(&chunk.block_light.data);
        out[BLOCKS_LEN + NIBBLES_LEN * 2..][..NIBBLES_LEN].copy_from_slice(&chunk.sky_light.data);
    }

    pub fn compress_full(chunk: &Chunk) -> Vec<u8> {
        let mut raw = [0u8; FULL_LEN];
        write_full(chunk, &mut raw);
        rosebed_core::world::deflate::compress(
            rosebed_core::world::deflate::Container::Zlib,
            &raw,
        )
        .expect("in-memory zlib compression cannot fail")
    }
}
