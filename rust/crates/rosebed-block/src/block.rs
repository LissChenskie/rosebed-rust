//! Port of `src/world/block.zig`: the block registry.
//!
//! `Block` is a `u8` newtype rather than a Rust `enum` because the Zig type is
//! an `enum(u8)` with a `_` fallback: any of the 256 backing ids is valid,
//! named or not. The named variants are associated constants (`Block::stone`,
//! ...) mirroring the Zig field names exactly, and `vanilla_keys` is derived
//! from them the same way `keysFromEnum` is.

#![allow(non_upper_case_globals)]

use std::sync::{LazyLock, Mutex, MutexGuard};

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::assets;
use crate::farming;
use crate::item::{self, Item};
use crate::random_tick;
use crate::world::WorldAccess;

// ---------------------------------------------------------------------------
// Side
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Side {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl Side {
    /// `std.enums.values(Side)`, in declaration order.
    pub const ALL: [Side; 6] = [Side::Down, Side::Up, Side::North, Side::South, Side::West, Side::East];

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
}

// ---------------------------------------------------------------------------
// Material
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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
    pub fn blocks_grass(self) -> bool {
        !matches!(
            self,
            Material::Air | Material::Fire | Material::Portal | Material::Plants | Material::Snow | Material::Circuits
        )
    }

    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Lava)
    }

    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }

    pub fn builds_normal_cube(self) -> bool {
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

    pub fn is_harvestable(self) -> bool {
        !matches!(self, Material::Rock | Material::Iron | Material::Snow | Material::BuiltSnow | Material::Web)
    }

    pub fn map_color(self) -> MapColor {
        match self {
            Material::Air | Material::Fire | Material::Circuits | Material::Glass | Material::Portal | Material::Cake => {
                MapColor::Air
            }
            Material::Grass => MapColor::Grass,
            Material::Ground => MapColor::Dirt,
            Material::Wood => MapColor::Wood,
            Material::Rock | Material::Piston => MapColor::Stone,
            Material::Iron => MapColor::Iron,
            Material::Water => MapColor::Water,
            Material::Lava | Material::Tnt => MapColor::Tnt,
            Material::Leaves | Material::Plants | Material::Cactus | Material::Pumpkin => MapColor::Foliage,
            Material::Sponge | Material::Cloth | Material::Web => MapColor::Cloth,
            Material::Sand => MapColor::Sand,
            Material::Ice => MapColor::Ice,
            Material::Snow | Material::BuiltSnow => MapColor::Snow,
            Material::Clay => MapColor::Clay,
        }
    }
}

// ---------------------------------------------------------------------------
// MapColor
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum MapColor {
    Air = 0,
    Grass = 1,
    Sand = 2,
    Cloth = 3,
    Tnt = 4,
    Ice = 5,
    Iron = 6,
    Foliage = 7,
    Snow = 8,
    Clay = 9,
    Dirt = 10,
    Stone = 11,
    Water = 12,
    Wood = 13,
}

impl MapColor {
    pub fn rgb(self) -> u32 {
        match self {
            MapColor::Air => 0,
            MapColor::Grass => 8368696,
            MapColor::Sand => 16247203,
            MapColor::Cloth => 10987431,
            MapColor::Tnt => 16711680,
            MapColor::Ice => 10526975,
            MapColor::Iron => 10987431,
            MapColor::Foliage => 31744,
            MapColor::Snow => 16777215,
            MapColor::Clay => 10791096,
            MapColor::Dirt => 12020271,
            MapColor::Stone => 7368816,
            MapColor::Water => 4210943,
            MapColor::Wood => 6837042,
        }
    }
}

// ---------------------------------------------------------------------------
// Shape / Bounds / Mobility
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    Cube,
    Cross,
    Fire,
    Portal,
    Torch,
    Door,
    Trapdoor,
    Stairs,
    Cake,
    Bed,
    Sign,
    Wire,
    Rail,
    Lever,
    Button,
    Ladder,
    Fence,
    Crops,
    Plate,
    Repeater,
    Piston,
    PistonHead,
    PistonMoving,
    Partial(f32),
}

impl Shape {
    pub fn height_scale(self) -> f32 {
        match self {
            Shape::Partial(height) => height,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds {
    pub const fn new(min: [f32; 3], max: [f32; 3]) -> Bounds {
        Bounds { min, max }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mobility {
    Movable,
    Fragile,
    Immovable,
}

// ---------------------------------------------------------------------------
// StepSound
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StepSound {
    Powder,
    Wood,
    Gravel,
    Grass,
    Stone,
    Metal,
    Glass,
    Cloth,
    Sand,
}

impl StepSound {
    pub fn walk(self) -> assets::Sound {
        match self {
            StepSound::Powder | StepSound::Stone | StepSound::Metal | StepSound::Glass => assets::sounds::step::stone,
            StepSound::Wood => assets::sounds::step::wood,
            StepSound::Gravel => assets::sounds::step::gravel,
            StepSound::Grass => assets::sounds::step::grass,
            StepSound::Cloth => assets::sounds::step::cloth,
            StepSound::Sand => assets::sounds::step::sand,
        }
    }

    pub fn destroy(self) -> assets::Sound {
        match self {
            StepSound::Glass => assets::sounds::random::glass,
            StepSound::Sand => assets::sounds::step::gravel,
            _ => self.walk(),
        }
    }

    pub fn volume(self) -> f32 {
        1.0
    }

    pub fn pitch(self) -> f32 {
        match self {
            StepSound::Metal => 1.5,
            _ => 1.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Def
// ---------------------------------------------------------------------------

pub type DropFn = fn(Block, u8, &mut JavaRandom) -> Option<Stack>;
pub type SelectionBoundsFn = fn(Block, u8) -> Bounds;
pub type CrossTileFn = fn(Block, u8) -> u8;
pub type DisplayNameFn = fn(Block, u8) -> &'static str;
pub type BlockTickFn = fn(&mut dyn WorldAccess, BlockPos, Block);
pub type ActivatedFn = fn(&mut dyn WorldAccess, BlockPos, Block) -> bool;

#[derive(Clone)]
pub struct Def {
    pub key: &'static str,
    pub name: &'static str,
    pub material: Material,
    pub step_sound: StepSound,
    pub shape: Shape,
    pub face_textures: FaceTextures,
    pub item_render_boxes: &'static [Bounds],
    pub hardness: f32,
    pub explosion_resistance: f32,
    pub slipperiness: f32,
    pub side_inset: f32,
    pub tick_rate: u32,
    pub opaque_cube: bool,
    pub breakable: bool,
    pub translucent: bool,
    pub falling: bool,
    pub piston_base: bool,
    pub flammable: bool,
    pub replaceable: bool,
    pub drop: Option<DropFn>,
    pub selection_bounds: Option<SelectionBoundsFn>,
    pub cross_tile: Option<CrossTileFn>,
    pub display_name: Option<DisplayNameFn>,
    pub on_tick: Option<BlockTickFn>,
    pub on_random_tick: Option<BlockTickFn>,
    pub on_neighbor_change: Option<BlockTickFn>,
    pub on_activated: Option<ActivatedFn>,
}

impl Default for Def {
    fn default() -> Def {
        Def {
            key: "",
            name: "",
            material: Material::Rock,
            step_sound: StepSound::Powder,
            shape: Shape::Cube,
            face_textures: FaceTextures::init_fill(0),
            item_render_boxes: &full_cube_box,
            hardness: 0.0,
            explosion_resistance: 0.0,
            slipperiness: default_slipperiness,
            side_inset: 0.0,
            tick_rate: 0,
            opaque_cube: true,
            breakable: false,
            translucent: false,
            falling: false,
            piston_base: false,
            flammable: false,
            replaceable: false,
            drop: None,
            selection_bounds: None,
            cross_tile: None,
            display_name: None,
            on_tick: None,
            on_random_tick: None,
            on_neighbor_change: None,
            on_activated: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Block: a u8 newtype mirroring `enum(u8) { ..., _ }`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Block(u8);

impl Block {
    pub const fn from_id(id: u8) -> Block {
        Block(id)
    }

    pub const fn id(self) -> u8 {
        self.0
    }

    const fn index(self) -> usize {
        self.0 as usize
    }
}

macro_rules! block_ids {
    ($($name:ident = $id:expr),* $(,)?) => {
        impl Block {
            $(
                #[allow(non_upper_case_globals)]
                pub const $name: Block = Block($id);
            )*
        }

        const NAMED_BLOCKS: &[(u8, &str)] = &[$(($id, stringify!($name))),*];
    };
}

// Same names and ids as the Zig enum, in the same order, including the
// out-of-order entries the Zig source has (ladder = 65 is listed after web).
block_ids! {
    air = 0,
    stone = 1,
    grass = 2,
    dirt = 3,
    cobblestone = 4,
    planks = 5,
    sapling = 6,
    bedrock = 7,
    flowing_water = 8,
    stationary_water = 9,
    flowing_lava = 10,
    stationary_lava = 11,
    sand = 12,
    gravel = 13,
    ore_gold = 14,
    ore_iron = 15,
    ore_coal = 16,
    log = 17,
    leaves = 18,
    sponge = 19,
    glass = 20,
    ore_lapis = 21,
    block_lapis = 22,
    dispenser = 23,
    sandstone = 24,
    note_block = 25,
    bed = 26,
    rail_powered = 27,
    rail_detector = 28,
    piston_sticky = 29,
    web = 30,
    ladder = 65,
    tall_grass = 31,
    crops = 59,
    farmland = 60,
    fence = 85,
    locked_chest = 95,
    dead_bush = 32,
    piston = 33,
    piston_head = 34,
    wool = 35,
    piston_moving = 36,
    dandelion = 37,
    rose = 38,
    mushroom_brown = 39,
    mushroom_red = 40,
    block_gold = 41,
    block_iron = 42,
    slab_double = 43,
    slab = 44,
    brick = 45,
    tnt = 46,
    bookshelf = 47,
    cobblestone_mossy = 48,
    obsidian = 49,
    torch = 50,
    fire = 51,
    mob_spawner = 52,
    stairs_wood = 53,
    chest = 54,
    redstone_wire = 55,
    ore_diamond = 56,
    block_diamond = 57,
    workbench = 58,
    furnace = 61,
    burning_furnace = 62,
    sign_post = 63,
    door_wood = 64,
    rail = 66,
    stairs_cobblestone = 67,
    wall_sign = 68,
    lever = 69,
    pressure_plate_stone = 70,
    door_iron = 71,
    pressure_plate_planks = 72,
    ore_redstone = 73,
    ore_redstone_glowing = 74,
    torch_redstone_off = 75,
    torch_redstone_on = 76,
    button = 77,
    snow_layer = 78,
    ice = 79,
    snow_block = 80,
    cactus = 81,
    clay = 82,
    reed = 83,
    jukebox = 84,
    pumpkin = 86,
    netherrack = 87,
    soul_sand = 88,
    glowstone = 89,
    portal = 90,
    jack_o_lantern = 91,
    cake = 92,
    repeater_off = 93,
    repeater_on = 94,
    trapdoor = 96,
}

const fn keys_from_enum() -> [&'static str; 256] {
    let mut out = [""; 256];
    let mut i = 0;
    while i < NAMED_BLOCKS.len() {
        let (value, name) = NAMED_BLOCKS[i];
        out[value as usize] = name;
        i += 1;
    }
    out
}

const vanilla_keys: [&'static str; 256] = keys_from_enum();

// PORT-STUB: the global registry is a `LazyLock<Mutex<...>>` instead of Zig's
// `var defs`, because Rust forbids mutable statics without unsafe. Accessors
// clone the entry, so callers cannot hold a `&Def` across a `register` the way
// the Zig pointer lets them; every existing use only reads a snapshot.
static DEFS: LazyLock<Mutex<[Def; 256]>> = LazyLock::new(|| Mutex::new(vanilla_defs()));

fn defs() -> MutexGuard<'static, [Def; 256]> {
    DEFS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn vanilla_defs() -> [Def; 256] {
    std::array::from_fn(|id| {
        let this = Block(id as u8);
        Def {
            key: vanilla_keys[id],
            name: this.vanilla_name(),
            material: this.vanilla_material(),
            step_sound: this.vanilla_step_sound(),
            shape: this.vanilla_shape(),
            face_textures: this.vanilla_face_textures(),
            item_render_boxes: this.vanilla_item_render_boxes(),
            hardness: this.vanilla_hardness(),
            explosion_resistance: this.vanilla_explosion_resistance(),
            slipperiness: this.vanilla_slipperiness(),
            side_inset: this.vanilla_side_inset(),
            tick_rate: this.vanilla_tick_rate(),
            opaque_cube: this.vanilla_opaque_cube(),
            breakable: this.vanilla_breakable(),
            translucent: this.vanilla_translucent(),
            falling: this.vanilla_falling(),
            piston_base: this.vanilla_piston_base(),
            flammable: this.vanilla_flammable(),
            replaceable: this.vanilla_replaceable(),
            on_random_tick: this.vanilla_random_tick(),
            on_neighbor_change: this.vanilla_neighbor_change(),
            ..Def::default()
        }
    })
}

// PORT-MARKER: helpers below.
