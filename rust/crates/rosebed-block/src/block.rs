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

// PORT-STUB (kept, no behavior missing): the global registry is a
// `LazyLock<Mutex<...>>` instead of Zig's `var defs`, because safe Rust forbids
// mutable statics. The mutex guards the same `[Def; 256]` table and is the
// behavior-preserving equivalent. Accessors clone the entry, so callers cannot
// hold a `&Def` across a `register` the way the Zig pointer lets them; every
// existing use only reads a snapshot.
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

// ---------------------------------------------------------------------------
// Piston helpers
// ---------------------------------------------------------------------------

pub const piston_facing_mask: u8 = 7;
pub const piston_flag: u8 = 8;
pub const piston_head_depth: f32 = 4.0 / 16.0;
pub const piston_shaft_half: f32 = 2.0 / 16.0;

pub fn piston_facing(metadata: u8) -> Side {
    match metadata & piston_facing_mask {
        0 => Side::Down,
        1 => Side::Up,
        2 => Side::North,
        3 => Side::South,
        4 => Side::West,
        _ => Side::East,
    }
}

pub fn piston_facing_value(side: Side) -> u8 {
    match side {
        Side::Down => 0,
        Side::Up => 1,
        Side::North => 2,
        Side::South => 3,
        Side::West => 4,
        Side::East => 5,
    }
}

pub fn piston_extended(metadata: u8) -> bool {
    metadata & piston_flag != 0
}

fn shrunk_towards(side: Side, depth: f32) -> Bounds {
    match side {
        Side::Down => Bounds::new([0.0, depth, 0.0], [1.0, 1.0, 1.0]),
        Side::Up => Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0 - depth, 1.0]),
        Side::North => Bounds::new([0.0, 0.0, depth], [1.0, 1.0, 1.0]),
        Side::South => Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0 - depth]),
        Side::West => Bounds::new([depth, 0.0, 0.0], [1.0, 1.0, 1.0]),
        Side::East => Bounds::new([0.0, 0.0, 0.0], [1.0 - depth, 1.0, 1.0]),
    }
}

pub fn piston_base_bounds(metadata: u8) -> Bounds {
    if !piston_extended(metadata) {
        return Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    }
    shrunk_towards(piston_facing(metadata), piston_head_depth)
}

pub fn piston_head_plate_bounds(metadata: u8) -> Bounds {
    let facing = piston_facing(metadata);
    let opposite = match facing {
        Side::Down => Side::Up,
        Side::Up => Side::Down,
        Side::North => Side::South,
        Side::South => Side::North,
        Side::West => Side::East,
        Side::East => Side::West,
    };
    shrunk_towards(opposite, 1.0 - piston_head_depth)
}

pub fn piston_head_shaft_bounds(metadata: u8) -> Bounds {
    let q: f32 = 4.0 / 16.0;
    let n: f32 = 6.0 / 16.0;
    let w: f32 = 10.0 / 16.0;
    let t: f32 = 12.0 / 16.0;
    match piston_facing(metadata) {
        Side::Down => Bounds::new([n, q, n], [w, 1.0, w]),
        Side::Up => Bounds::new([n, 0.0, n], [w, t, w]),
        Side::North => Bounds::new([q, n, q], [t, w, 1.0]),
        Side::South => Bounds::new([q, n, 0.0], [t, w, t]),
        Side::West => Bounds::new([n, q, q], [w, t, 1.0]),
        Side::East => Bounds::new([0.0, n, q], [t, w, t]),
    }
}

// ---------------------------------------------------------------------------
// Face textures
// ---------------------------------------------------------------------------

static full_cube_box: [Bounds; 1] = [Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])];

/// `std.EnumArray(Side, u8)`: indexed by `Side` in declaration order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FaceTextures([u8; 6]);

impl FaceTextures {
    pub const fn init(values: [u8; 6]) -> FaceTextures {
        FaceTextures(values)
    }

    pub const fn init_fill(tile: u8) -> FaceTextures {
        FaceTextures([tile; 6])
    }

    pub fn get(self, side: Side) -> u8 {
        self.0[side as usize]
    }

    pub fn set(&mut self, side: Side, tile: u8) {
        self.0[side as usize] = tile;
    }
}

/// `FaceTextures.init(.{ .down, .up, .north, .south, .west, .east })`.
fn face_textures(down: u8, up: u8, north: u8, south: u8, west: u8, east: u8) -> FaceTextures {
    FaceTextures::init([down, up, north, south, west, east])
}

fn uniform(tile: u8) -> FaceTextures {
    FaceTextures::init_fill(tile)
}

fn top_and_side(top: u8, bottom: u8, side: u8) -> FaceTextures {
    face_textures(bottom, top, side, side, side, side)
}

fn plant_bounds(half_width: f32, height: f32) -> Bounds {
    Bounds::new(
        [0.5 - half_width, 0.0, 0.5 - half_width],
        [0.5 + half_width, height, 0.5 + half_width],
    )
}

// ---------------------------------------------------------------------------
// Bounds and tile constants
// ---------------------------------------------------------------------------

pub const cactus_inset: f32 = 1.0 / 16.0;

pub const cactus_collision_bounds: Bounds = Bounds::new(
    [cactus_inset, 0.0, cactus_inset],
    [1.0 - cactus_inset, 1.0 - cactus_inset, 1.0 - cactus_inset],
);

pub const soul_sand_sink: f32 = 2.0 / 16.0;

pub const soul_sand_collision_bounds: Bounds =
    Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0 - soul_sand_sink, 1.0]);

pub const dirt_tile: u8 = 2;

pub const crops_base_tile: u8 = 88;
pub const crops_ripe: u8 = 7;

pub fn crops_tile(metadata: u8) -> u8 {
    crops_base_tile + (metadata & 0xF)
}

pub const farmland_dry_tile: u8 = 87;
pub const farmland_wet_tile: u8 = 86;

pub fn farmland_textures(metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(dirt_tile);
    textures.set(Side::Up, if metadata > 0 { farmland_wet_tile } else { farmland_dry_tile });
    textures
}

pub const fence_post_bounds: Bounds = Bounds::new([6.0 / 16.0, 0.0, 6.0 / 16.0], [10.0 / 16.0, 1.0, 10.0 / 16.0]);

pub const fence_collision_bounds: Bounds = Bounds::new([0.0, 0.0, 0.0], [1.0, 1.5, 1.0]);

pub fn fence_rail_bounds(upper: bool, along_x: bool, links_low: bool, links_high: bool) -> Bounds {
    let bottom: f32 = if upper { 12.0 / 16.0 } else { 6.0 / 16.0 };
    let top: f32 = bottom + 3.0 / 16.0;
    let low: f32 = if links_low { 0.0 } else { 7.0 / 16.0 };
    let high: f32 = if links_high { 1.0 } else { 9.0 / 16.0 };
    if along_x {
        Bounds::new([low, bottom, 7.0 / 16.0], [high, top, 9.0 / 16.0])
    } else {
        Bounds::new([7.0 / 16.0, bottom, low], [9.0 / 16.0, top, high])
    }
}

pub const ladder_thickness: f32 = 2.0 / 16.0;

pub fn ladder_bounds(metadata: u8) -> Bounds {
    match metadata {
        2 => Bounds::new([0.0, 0.0, 1.0 - ladder_thickness], [1.0, 1.0, 1.0]),
        3 => Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, ladder_thickness]),
        4 => Bounds::new([1.0 - ladder_thickness, 0.0, 0.0], [1.0, 1.0, 1.0]),
        5 => Bounds::new([0.0, 0.0, 0.0], [ladder_thickness, 1.0, 1.0]),
        _ => Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
    }
}

pub const ladder_climb_cap: f64 = 0.15_f32 as f64;
pub const ladder_climb_lift: f64 = 0.2;

pub const default_slipperiness: f32 = 0.6;
pub const ice_slipperiness: f32 = 0.98;

pub const soul_sand_drag: f64 = 0.4;

pub const web_drag: f64 = 0.25;
pub const web_vertical_drag: f64 = 0.05_f32 as f64;

pub const portal_thickness: f32 = 2.0 / 16.0;

pub fn portal_bounds(spans_x: bool) -> Bounds {
    if spans_x {
        Bounds::new([0.0, 0.0, 0.5 - portal_thickness], [1.0, 1.0, 0.5 + portal_thickness])
    } else {
        Bounds::new([0.5 - portal_thickness, 0.0, 0.0], [0.5 + portal_thickness, 1.0, 1.0])
    }
}

fn torch_bounds(metadata: u8) -> Bounds {
    let wall: f32 = 0.15;
    match metadata & 7 {
        1 => Bounds::new([0.0, 0.2, 0.5 - wall], [wall * 2.0, 0.8, 0.5 + wall]),
        2 => Bounds::new([1.0 - wall * 2.0, 0.2, 0.5 - wall], [1.0, 0.8, 0.5 + wall]),
        3 => Bounds::new([0.5 - wall, 0.2, 0.0], [0.5 + wall, 0.8, wall * 2.0]),
        4 => Bounds::new([0.5 - wall, 0.2, 1.0 - wall * 2.0], [0.5 + wall, 0.8, 1.0]),
        _ => plant_bounds(0.1, 0.6),
    }
}

pub fn leaf_tile(metadata: u8, fancy: bool) -> u8 {
    let base: u8 = if fancy { 52 } else { 53 };
    if metadata & 3 == 1 { base + 80 } else { base }
}

const wool_names: [&str; 16] = [
    "Black Wool",
    "Red Wool",
    "Green Wool",
    "Brown Wool",
    "Blue Wool",
    "Purple Wool",
    "Cyan Wool",
    "Light Gray Wool",
    "Gray Wool",
    "Pink Wool",
    "Lime Wool",
    "Yellow Wool",
    "Light Blue Wool",
    "Magenta Wool",
    "Orange Wool",
    "Wool",
];

fn slab_name(metadata: u8) -> &'static str {
    match metadata {
        slab_sandstone => "Sandstone Slab",
        slab_wood => "Wooden Slab",
        _ => "Stone Slab",
    }
}

pub fn wool_tile(metadata: u8) -> u8 {
    if metadata == 0 {
        return 64;
    }
    let inverted: u8 = (!metadata) & 0xF;
    113 + ((inverted & 8) >> 3) + (inverted & 7) * 16
}

pub const grass_side_tile: u8 = 3;
pub const grass_side_overlay_tile: u8 = 38;
const snow_side_tile: u8 = 68;

pub fn grass_side_tile_for(above: Block) -> u8 {
    match above.material() {
        Material::Snow | Material::BuiltSnow => snow_side_tile,
        _ => grass_side_tile,
    }
}

pub fn log_side_tile(metadata: u8) -> u8 {
    match metadata {
        1 => 116,
        2 => 117,
        _ => 20,
    }
}

const furnace_side_tile: u8 = 45;
const furnace_top_tile: u8 = 62;
const furnace_front_tile: u8 = 44;
const furnace_front_lit_tile: u8 = 61;
pub const furnace_default_facing: u8 = Side::South as u8;

pub fn furnace_facing(metadata: u8) -> Side {
    match metadata {
        x if x == Side::North as u8 || x == Side::West as u8 || x == Side::East as u8 => {
            Side::ALL[metadata as usize]
        }
        _ => Side::South,
    }
}

pub fn furnace_facing_from_yaw(yaw: f32) -> u8 {
    let quarter = (yaw.rem_euclid(360.0) * 4.0 / 360.0 + 0.5).floor();
    match quarter.rem_euclid(4.0) as u8 {
        0 => Side::North as u8,
        1 => Side::East as u8,
        2 => Side::South as u8,
        _ => Side::West as u8,
    }
}

pub fn sign_post_facing_from_yaw(yaw: f32) -> u8 {
    let sixteenths: f32 = (yaw + 180.0) * 16.0 / 360.0;
    let stepped: i64 = (sixteenths as f64 + 0.5).floor() as i64;
    (stepped & 15) as u8
}

pub const door_open_bit: u8 = 4;
pub const door_top_bit: u8 = 8;
pub const door_thickness: f32 = 3.0 / 16.0;
const door_bottom_tile: u8 = 97;
const door_tile_row: u8 = 16;

pub fn door_state(metadata: u8) -> u8 {
    let state = if metadata & door_open_bit == 0 { metadata.wrapping_sub(1) } else { metadata };
    state & 3
}

pub fn door_is_top(metadata: u8) -> bool {
    metadata & door_top_bit != 0
}

pub fn door_is_open(metadata: u8) -> bool {
    metadata & door_open_bit != 0
}

pub fn door_bounds(metadata: u8) -> Bounds {
    match door_state(metadata) {
        0 => Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, door_thickness]),
        1 => Bounds::new([1.0 - door_thickness, 0.0, 0.0], [1.0, 1.0, 1.0]),
        2 => Bounds::new([0.0, 0.0, 1.0 - door_thickness], [1.0, 1.0, 1.0]),
        _ => Bounds::new([0.0, 0.0, 0.0], [door_thickness, 1.0, 1.0]),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DoorFace {
    pub tile: u8,
    pub mirrored: bool,
}

pub fn door_face_tile(id: Block, side: Side, metadata: u8) -> DoorFace {
    let bottom: u8 = if id == Block::door_iron { door_bottom_tile + 1 } else { door_bottom_tile };
    if side == Side::Down || side == Side::Up {
        return DoorFace { tile: bottom, mirrored: false };
    }

    let state: u8 = door_state(metadata);
    let index: u8 = side as u8;
    if (state == 0 || state == 2) != (index <= Side::South as u8) {
        return DoorFace { tile: bottom, mirrored: false };
    }

    let opened: u8 = if door_is_open(metadata) { 1 } else { 0 };
    let turned = state / 2 + ((index & 1) ^ state) + opened;
    DoorFace {
        tile: if door_is_top(metadata) { bottom - door_tile_row } else { bottom },
        mirrored: turned & 1 != 0,
    }
}

pub fn door_facing_from_yaw(yaw: f32) -> u8 {
    let quarter = ((yaw.rem_euclid(360.0) + 180.0) * 4.0 / 360.0 - 0.5).floor();
    (quarter as i32).rem_euclid(4) as u8
}

pub fn door_hinge_step(facing: u8) -> [i32; 2] {
    match facing & 3 {
        0 => [0, 1],
        1 => [-1, 0],
        2 => [0, -1],
        _ => [1, 0],
    }
}

pub const trapdoor_open_bit: u8 = 4;
pub const trapdoor_thickness: f32 = 3.0 / 16.0;
const trapdoor_tile: u8 = 84;

static trapdoor_item_boxes: [Bounds; 1] = [Bounds::new(
    [0.0, 0.5 - trapdoor_thickness / 2.0, 0.0],
    [1.0, 0.5 + trapdoor_thickness / 2.0, 1.0],
)];

pub fn trapdoor_is_open(metadata: u8) -> bool {
    metadata & trapdoor_open_bit != 0
}

pub fn trapdoor_bounds(metadata: u8) -> Bounds {
    if !trapdoor_is_open(metadata) {
        return Bounds::new([0.0, 0.0, 0.0], [1.0, trapdoor_thickness, 1.0]);
    }
    match metadata & 3 {
        0 => Bounds::new([0.0, 0.0, 1.0 - trapdoor_thickness], [1.0, 1.0, 1.0]),
        1 => Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, trapdoor_thickness]),
        2 => Bounds::new([1.0 - trapdoor_thickness, 0.0, 0.0], [1.0, 1.0, 1.0]),
        _ => Bounds::new([0.0, 0.0, 0.0], [trapdoor_thickness, 1.0, 1.0]),
    }
}

pub fn trapdoor_support_step(metadata: u8) -> [i32; 3] {
    match metadata & 3 {
        0 => [0, 0, 1],
        1 => [0, 0, -1],
        2 => [1, 0, 0],
        _ => [-1, 0, 0],
    }
}

pub fn trapdoor_facing_from_face(face: Side) -> Option<u8> {
    match face {
        Side::North => Some(0),
        Side::South => Some(1),
        Side::West => Some(2),
        Side::East => Some(3),
        Side::Up | Side::Down => None,
    }
}

static stairs_item_boxes: [Bounds; 2] = [
    Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 0.5]),
    Bounds::new([0.0, 0.0, 0.5], [1.0, 0.5, 1.0]),
];

pub fn stairs_boxes(metadata: u8) -> [Bounds; 2] {
    match metadata & 3 {
        0 => [
            Bounds::new([0.0, 0.0, 0.0], [0.5, 0.5, 1.0]),
            Bounds::new([0.5, 0.0, 0.0], [1.0, 1.0, 1.0]),
        ],
        1 => [
            Bounds::new([0.0, 0.0, 0.0], [0.5, 1.0, 1.0]),
            Bounds::new([0.5, 0.0, 0.0], [1.0, 0.5, 1.0]),
        ],
        2 => [
            Bounds::new([0.0, 0.0, 0.0], [1.0, 0.5, 0.5]),
            Bounds::new([0.0, 0.0, 0.5], [1.0, 1.0, 1.0]),
        ],
        _ => [
            Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 0.5]),
            Bounds::new([0.0, 0.0, 0.5], [1.0, 0.5, 1.0]),
        ],
    }
}

pub fn stairs_facing_from_yaw(yaw: f32) -> u8 {
    let quarter = (yaw.rem_euclid(360.0) * 4.0 / 360.0 + 0.5).floor();
    match quarter.rem_euclid(4.0) as u8 {
        0 => 2,
        1 => 1,
        2 => 3,
        _ => 0,
    }
}

static fence_item_boxes: [Bounds; 4] = [
    Bounds::new([0.5 - 2.0 / 16.0, 0.0, 0.0], [0.5 + 2.0 / 16.0, 1.0, 4.0 / 16.0]),
    Bounds::new([0.5 - 2.0 / 16.0, 0.0, 1.0 - 4.0 / 16.0], [0.5 + 2.0 / 16.0, 1.0, 1.0]),
    Bounds::new(
        [0.5 - 1.0 / 16.0, 1.0 - 3.0 / 16.0, -2.0 / 16.0],
        [0.5 + 1.0 / 16.0, 1.0 - 1.0 / 16.0, 1.0 + 2.0 / 16.0],
    ),
    Bounds::new(
        [0.5 - 1.0 / 16.0, 0.5 - 3.0 / 16.0, -2.0 / 16.0],
        [0.5 + 1.0 / 16.0, 0.5 - 1.0 / 16.0, 1.0 + 2.0 / 16.0],
    ),
];

static slab_item_boxes: [Bounds; 1] = [Bounds::new([0.0, 0.0, 0.0], [1.0, 0.5, 1.0])];

pub const cake_margin: f32 = 1.0 / 16.0;
pub const cake_height: f32 = 0.5;
pub const cake_slices: usize = 6;

pub fn cake_eaten(metadata: u8) -> f32 {
    (1 + (metadata & 0xF) * 2) as f32 / 16.0
}

pub fn cake_bounds(metadata: u8) -> Bounds {
    Bounds::new(
        [cake_eaten(metadata), 0.0, cake_margin],
        [1.0 - cake_margin, cake_height, 1.0 - cake_margin],
    )
}

pub fn cake_collision_bounds(metadata: u8) -> Bounds {
    let mut bounds = cake_bounds(metadata);
    bounds.max[1] -= cake_margin;
    bounds
}

static cake_item_boxes: [Bounds; 1] = [Bounds::new(
    [cake_margin, 0.0, cake_margin],
    [1.0 - cake_margin, cake_height, 1.0 - cake_margin],
)];

pub const bed_facing_mask: u8 = 3;
pub const bed_occupied_bit: u8 = 4;
pub const bed_pillow_bit: u8 = 8;

pub const bed_height: f32 = 9.0 / 16.0;
pub const bed_leg_height: f32 = 3.0 / 16.0;
const bed_bounds: Bounds = Bounds::new([0.0, 0.0, 0.0], [1.0, bed_height, 1.0]);

pub const sign_particle_tile: u8 = 4;
const sign_post_bounds: Bounds = Bounds::new([0.25, 0.0, 0.25], [0.75, 1.0, 0.75]);
const wall_sign_low: f32 = 9.0 / 32.0;
const wall_sign_high: f32 = 25.0 / 32.0;
const wall_sign_depth: f32 = 2.0 / 16.0;

pub fn wall_sign_bounds(metadata: u8) -> Bounds {
    match metadata {
        2 => Bounds::new([0.0, wall_sign_low, 1.0 - wall_sign_depth], [1.0, wall_sign_high, 1.0]),
        3 => Bounds::new([0.0, wall_sign_low, 0.0], [1.0, wall_sign_high, wall_sign_depth]),
        4 => Bounds::new([1.0 - wall_sign_depth, wall_sign_low, 0.0], [1.0, wall_sign_high, 1.0]),
        5 => Bounds::new([0.0, wall_sign_low, 0.0], [wall_sign_depth, wall_sign_high, 1.0]),
        _ => Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
    }
}
const bed_texture_tile: u8 = 134;

pub fn bed_facing(metadata: u8) -> u8 {
    metadata & bed_facing_mask
}

pub fn bed_is_pillow(metadata: u8) -> bool {
    metadata & bed_pillow_bit != 0
}

pub fn bed_is_occupied(metadata: u8) -> bool {
    metadata & bed_occupied_bit != 0
}

pub fn bed_occupied(metadata: u8, occupied: bool) -> u8 {
    if occupied { metadata | bed_occupied_bit } else { metadata & !bed_occupied_bit }
}

pub fn bed_step(facing: u8) -> [i32; 2] {
    match facing & 3 {
        0 => [0, 1],
        1 => [-1, 0],
        2 => [0, -1],
        _ => [1, 0],
    }
}

pub fn bed_facing_from_yaw(yaw: f32) -> u8 {
    let quarters = yaw * 4.0 / 360.0 + 0.5;
    let floored: i32 = quarters.floor() as i32;
    ((floored as u32) & 3) as u8
}

const bed_side_lookup: [[u8; 6]; 4] = [
    [1, 0, 3, 2, 5, 4],
    [1, 0, 5, 4, 2, 3],
    [1, 0, 2, 3, 4, 5],
    [1, 0, 4, 5, 3, 2],
];

pub fn bed_tile(side: Side, metadata: u8) -> u8 {
    if side == Side::Down {
        return 4;
    }

    let turned = bed_side_lookup[bed_facing(metadata) as usize][side as usize];
    if bed_is_pillow(metadata) {
        if turned == 2 {
            return bed_texture_tile + 2 + 16;
        }
        if turned == 5 || turned == 4 {
            return bed_texture_tile + 1 + 16;
        }
        return bed_texture_tile + 1;
    }
    if turned == 3 {
        return bed_texture_tile - 1 + 16;
    }
    if turned == 5 || turned == 4 {
        return bed_texture_tile + 16;
    }
    bed_texture_tile
}

pub fn bed_textures(metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(0);
    for side in Side::ALL {
        textures.set(side, bed_tile(side, metadata));
    }
    textures
}

const cake_tile: u8 = 121;

pub fn cake_textures(metadata: u8) -> FaceTextures {
    let mut textures = face_textures(cake_tile + 3, cake_tile, cake_tile + 1, cake_tile + 1, cake_tile + 1, cake_tile + 1);
    if metadata > 0 {
        textures.set(Side::West, cake_tile + 2);
    }
    textures
}

pub const slab_stone: u8 = 0;
pub const slab_sandstone: u8 = 1;
pub const slab_wood: u8 = 2;
pub const slab_cobblestone: u8 = 3;

pub fn slab_textures(metadata: u8) -> FaceTextures {
    match metadata {
        slab_sandstone => top_and_side(176, 208, 192),
        slab_wood => uniform(4),
        slab_cobblestone => uniform(16),
        _ => top_and_side(6, 6, 5),
    }
}

pub const piston_item_metadata: u8 = 1;
pub const piston_top_sticky_tile: u8 = 106;
pub const piston_top_tile: u8 = 107;
pub const piston_side_tile: u8 = 108;
pub const piston_back_tile: u8 = 109;
pub const piston_inner_tile: u8 = 110;

fn opposite_side(side: Side) -> Side {
    match side {
        Side::Down => Side::Up,
        Side::Up => Side::Down,
        Side::North => Side::South,
        Side::South => Side::North,
        Side::West => Side::East,
        Side::East => Side::West,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TileTurn {
    pub turns: u8,
    pub mirrored: bool,
}

pub fn piston_side_turn(facing: Side, face: Side) -> TileTurn {
    let no_turn = TileTurn { turns: 0, mirrored: false };
    match facing {
        Side::Up => no_turn,
        Side::Down => match face {
            Side::Down | Side::Up => no_turn,
            _ => TileTurn { turns: 2, mirrored: false },
        },
        Side::North => match face {
            Side::Down | Side::Up | Side::North | Side::South => no_turn,
            Side::West => TileTurn { turns: 3, mirrored: false },
            Side::East => TileTurn { turns: 3, mirrored: true },
        },
        Side::South => match face {
            Side::Down | Side::Up => TileTurn { turns: 2, mirrored: false },
            Side::North | Side::South => no_turn,
            Side::West => TileTurn { turns: 1, mirrored: false },
            Side::East => TileTurn { turns: 1, mirrored: true },
        },
        Side::West => match face {
            Side::Down | Side::Up | Side::South => TileTurn { turns: 3, mirrored: false },
            Side::North => TileTurn { turns: 3, mirrored: true },
            Side::West | Side::East => no_turn,
        },
        Side::East => match face {
            Side::Down | Side::Up | Side::South => TileTurn { turns: 1, mirrored: false },
            Side::North => TileTurn { turns: 1, mirrored: true },
            Side::West | Side::East => no_turn,
        },
    }
}

pub fn piston_base_textures(id: Block, metadata: u8) -> FaceTextures {
    let facing = piston_facing(metadata);
    let mut textures = FaceTextures::init_fill(piston_side_tile);
    textures.set(opposite_side(facing), piston_back_tile);
    textures.set(
        facing,
        if piston_extended(metadata) {
            piston_inner_tile
        } else if id == Block::piston_sticky {
            piston_top_sticky_tile
        } else {
            piston_top_tile
        },
    );
    textures
}

pub fn piston_head_textures(metadata: u8) -> FaceTextures {
    let facing = piston_facing(metadata);
    let mut textures = FaceTextures::init_fill(piston_side_tile);
    textures.set(opposite_side(facing), piston_top_tile);
    textures.set(
        facing,
        if metadata & piston_flag != 0 { piston_top_sticky_tile } else { piston_top_tile },
    );
    textures
}

const dispenser_side_tile: u8 = 45;
const dispenser_top_tile: u8 = 62;
const dispenser_front_tile: u8 = 46;
pub const dispenser_default_facing: u8 = Side::South as u8;

pub const rail_straight_tile: u8 = 128;
pub const rail_curved_tile: u8 = 112;
pub const rail_powered_off_tile: u8 = 163;
pub const rail_powered_on_tile: u8 = 179;
pub const rail_detector_tile: u8 = 195;
pub const rail_flag_bit: u8 = 8;
pub const rail_shape_mask: u8 = 7;

pub fn is_rail(id: Block) -> bool {
    id == Block::rail || id == Block::rail_powered || id == Block::rail_detector
}

pub fn rail_is_flagged(id: Block) -> bool {
    id == Block::rail_powered || id == Block::rail_detector
}

pub fn rail_shape(id: Block, metadata: u8) -> u8 {
    if rail_is_flagged(id) { metadata & rail_shape_mask } else { metadata }
}

pub fn rail_is_sloped(shape: u8) -> bool {
    shape >= 2 && shape <= 5
}

pub fn rail_tile(id: Block, metadata: u8) -> u8 {
    match id {
        Block::rail_powered => {
            if metadata & rail_flag_bit == 0 { rail_powered_off_tile } else { rail_powered_on_tile }
        }
        Block::rail_detector => rail_detector_tile,
        _ => {
            if metadata >= 6 { rail_curved_tile } else { rail_straight_tile }
        }
    }
}

const rail_flat_height: f32 = 2.0 / 16.0;
const rail_slope_height: f32 = 10.0 / 16.0;

fn rail_bounds(metadata: u8) -> Bounds {
    let tall = metadata >= 2 && metadata <= 5;
    Bounds::new([0.0, 0.0, 0.0], [1.0, if tall { rail_slope_height } else { rail_flat_height }, 1.0])
}

pub fn dispenser_step(metadata: u8) -> [i32; 2] {
    match metadata {
        x if x == Side::South as u8 => [0, 1],
        x if x == Side::North as u8 => [0, -1],
        x if x == Side::East as u8 => [1, 0],
        _ => [-1, 0],
    }
}

pub fn dispenser_facing_from_yaw(yaw: f32) -> u8 {
    furnace_facing_from_yaw(yaw)
}

pub fn dispenser_textures(metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(dispenser_side_tile);
    textures.set(Side::Down, dispenser_top_tile);
    textures.set(Side::Up, dispenser_top_tile);
    if metadata >= Side::North as u8 && metadata <= Side::East as u8 {
        textures.set(Side::ALL[metadata as usize], dispenser_front_tile);
    }
    textures
}

pub fn furnace_textures(id: Block, metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(furnace_side_tile);
    textures.set(Side::Down, furnace_top_tile);
    textures.set(Side::Up, furnace_top_tile);
    textures.set(
        furnace_facing(metadata),
        if id == Block::burning_furnace { furnace_front_lit_tile } else { furnace_front_tile },
    );
    textures
}

const pumpkin_top_tile: u8 = 102;
const pumpkin_side_tile: u8 = 118;
const pumpkin_face_tile: u8 = 119;
const pumpkin_face_lit_tile: u8 = 120;
pub const pumpkin_default_facing: u8 = 0;

pub fn pumpkin_facing(metadata: u8) -> Option<Side> {
    match metadata {
        0 => Some(Side::South),
        1 => Some(Side::West),
        2 => Some(Side::North),
        3 => Some(Side::East),
        _ => None,
    }
}

pub fn pumpkin_facing_from_yaw(yaw: f32) -> u8 {
    let quarter = (yaw.rem_euclid(360.0) * 4.0 / 360.0 + 2.5).floor();
    quarter.rem_euclid(4.0) as u8
}

pub fn pumpkin_textures(id: Block, metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(pumpkin_side_tile);
    textures.set(Side::Down, pumpkin_top_tile);
    textures.set(Side::Up, pumpkin_top_tile);
    if let Some(facing) = pumpkin_facing(metadata) {
        textures.set(
            facing,
            if id == Block::jack_o_lantern { pumpkin_face_lit_tile } else { pumpkin_face_tile },
        );
    }
    textures
}

const chest_top_tile: u8 = 25;
const chest_side_tile: u8 = 26;
const chest_front_tile: u8 = 27;
const chest_large_front_tile: u8 = 42;
const chest_large_back_tile: u8 = 58;

fn rot_away(world_map: &mut dyn WorldAccess, pos: BlockPos, _: Block) {
    world_map.set_block_with_notify(pos, Block::air);
}

#[derive(Clone, Copy)]
pub struct ChestRing {
    pub north: Block,
    pub south: Block,
    pub west: Block,
    pub east: Block,
    pub north_west: Block,
    pub north_east: Block,
    pub south_west: Block,
    pub south_east: Block,
}

impl Default for ChestRing {
    fn default() -> ChestRing {
        ChestRing {
            north: Block::air,
            south: Block::air,
            west: Block::air,
            east: Block::air,
            north_west: Block::air,
            north_east: Block::air,
            south_west: Block::air,
            south_east: Block::air,
        }
    }
}

fn chest_item_textures() -> FaceTextures {
    let mut textures = FaceTextures::init_fill(chest_side_tile);
    textures.set(Side::Down, chest_top_tile);
    textures.set(Side::Up, chest_top_tile);
    textures.set(Side::South, chest_front_tile);
    textures
}

fn lone_chest_front(ring: ChestRing) -> Side {
    let mut front: Side = Side::South;
    if ring.north.is_opaque_cube() && !ring.south.is_opaque_cube() {
        front = Side::South;
    }
    if ring.south.is_opaque_cube() && !ring.north.is_opaque_cube() {
        front = Side::North;
    }
    if ring.west.is_opaque_cube() && !ring.east.is_opaque_cube() {
        front = Side::East;
    }
    if ring.east.is_opaque_cube() && !ring.west.is_opaque_cube() {
        front = Side::West;
    }
    front
}

pub fn locked_chest_textures(ring: ChestRing) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(chest_side_tile);
    textures.set(Side::Down, chest_top_tile);
    textures.set(Side::Up, chest_top_tile);
    textures.set(lone_chest_front(ring), chest_front_tile);
    textures
}

fn chest_tile(ring: ChestRing, side: Side) -> u8 {
    if side == Side::Up || side == Side::Down {
        return chest_top_tile;
    }

    let paired_north = ring.north == Block::chest;
    let paired_south = ring.south == Block::chest;
    let paired_west = ring.west == Block::chest;
    let paired_east = ring.east == Block::chest;

    if !paired_north && !paired_south {
        if !paired_west && !paired_east {
            return if side == lone_chest_front(ring) { chest_front_tile } else { chest_side_tile };
        }

        if side != Side::West && side != Side::East {
            let behind_north = if paired_west { ring.north_west } else { ring.north_east };
            let behind_south = if paired_west { ring.south_west } else { ring.south_east };
            let mut half: u8 = if paired_west { 1 } else { 0 };
            if side == Side::South {
                half = 1 - half;
            }

            let mut front: Side = Side::South;
            if (ring.north.is_opaque_cube() || behind_north.is_opaque_cube())
                && !ring.south.is_opaque_cube()
                && !behind_south.is_opaque_cube()
            {
                front = Side::South;
            }
            if (ring.south.is_opaque_cube() || behind_south.is_opaque_cube())
                && !ring.north.is_opaque_cube()
                && !behind_north.is_opaque_cube()
            {
                front = Side::North;
            }

            let base = if side == front { chest_large_front_tile } else { chest_large_back_tile };
            return base - half;
        }

        return chest_side_tile;
    }

    if side != Side::North && side != Side::South {
        let behind_west = if paired_north { ring.north_west } else { ring.south_west };
        let behind_east = if paired_north { ring.north_east } else { ring.south_east };
        let mut half: u8 = if paired_north { 1 } else { 0 };
        if side == Side::West {
            half = 1 - half;
        }

        let mut front: Side = Side::East;
        if (ring.west.is_opaque_cube() || behind_west.is_opaque_cube())
            && !ring.east.is_opaque_cube()
            && !behind_east.is_opaque_cube()
        {
            front = Side::East;
        }
        if (ring.east.is_opaque_cube() || behind_east.is_opaque_cube())
            && !ring.west.is_opaque_cube()
            && !behind_west.is_opaque_cube()
        {
            front = Side::West;
        }

        let base = if side == front { chest_large_front_tile } else { chest_large_back_tile };
        return base - half;
    }

    chest_side_tile
}

pub fn chest_textures(ring: ChestRing) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(chest_side_tile);
    for side in Side::ALL {
        textures.set(side, chest_tile(ring, side));
    }
    textures
}

pub const wire_particle_tint: [u8; 3] = [128, 0, 0];
pub const wire_cross_tile: u8 = 164;
pub const wire_line_tile: u8 = 165;
pub const lever_tile: u8 = 96;
pub const cobblestone_tile: u8 = 16;
pub const torch_redstone_off_tile: u8 = 115;
pub const torch_redstone_on_tile: u8 = 99;
const repeater_top_off_tile: u8 = 131;
const repeater_top_on_tile: u8 = 147;
const repeater_side_tile: u8 = 5;

pub const power_bit: u8 = 8;
pub const facing_mask: u8 = 7;

pub fn is_powered(metadata: u8) -> bool {
    metadata & power_bit != 0
}

const wire_bounds: Bounds = Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0 / 16.0, 1.0]);

pub const repeater_height: f32 = 2.0 / 16.0;
const repeater_bounds: Bounds = Bounds::new([0.0, 0.0, 0.0], [1.0, repeater_height, 1.0]);

pub fn repeater_textures(id: Block) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(repeater_side_tile);
    let on = id == Block::repeater_on;
    textures.set(Side::Down, if on { torch_redstone_on_tile } else { torch_redstone_off_tile });
    textures.set(Side::Up, if on { repeater_top_on_tile } else { repeater_top_off_tile });
    textures
}

pub fn repeater_facing(metadata: u8) -> u8 {
    metadata & 3
}

pub fn repeater_delay(metadata: u8) -> u8 {
    ((metadata & 12) >> 2) & 3
}

pub fn repeater_tick_rate(metadata: u8) -> u32 {
    (repeater_delay(metadata) as u32 + 1) * 2
}

pub fn repeater_facing_from_yaw(yaw: f32) -> u8 {
    let quarter = ((yaw as f64) * 4.0 / 360.0 + 0.5).floor();
    let wrapped = quarter.rem_euclid(4.0) as u8 & 3;
    (wrapped + 2) % 4
}

pub const repeater_torch_offsets: [f32; 4] = [-1.0 / 16.0, 1.0 / 16.0, 3.0 / 16.0, 5.0 / 16.0];

pub fn lever_bounds(metadata: u8) -> Bounds {
    let wall: f32 = 3.0 / 16.0;
    match metadata & facing_mask {
        1 => Bounds::new([0.0, 0.2, 0.5 - wall], [wall * 2.0, 0.8, 0.5 + wall]),
        2 => Bounds::new([1.0 - wall * 2.0, 0.2, 0.5 - wall], [1.0, 0.8, 0.5 + wall]),
        3 => Bounds::new([0.5 - wall, 0.2, 0.0], [0.5 + wall, 0.8, wall * 2.0]),
        4 => Bounds::new([0.5 - wall, 0.2, 1.0 - wall * 2.0], [0.5 + wall, 0.8, 1.0]),
        _ => Bounds::new([0.25, 0.0, 0.25], [0.75, 0.6, 0.75]),
    }
}

pub fn lever_base_bounds(metadata: u8) -> Bounds {
    let half: f32 = 0.25;
    let side: f32 = 3.0 / 16.0;
    let depth: f32 = 3.0 / 16.0;
    match metadata & facing_mask {
        1 => Bounds::new([0.0, 0.5 - half, 0.5 - side], [depth, 0.5 + half, 0.5 + side]),
        2 => Bounds::new([1.0 - depth, 0.5 - half, 0.5 - side], [1.0, 0.5 + half, 0.5 + side]),
        3 => Bounds::new([0.5 - side, 0.5 - half, 0.0], [0.5 + side, 0.5 + half, depth]),
        4 => Bounds::new([0.5 - side, 0.5 - half, 1.0 - depth], [0.5 + side, 0.5 + half, 1.0]),
        6 => Bounds::new([0.5 - half, 0.0, 0.5 - side], [0.5 + half, depth, 0.5 + side]),
        _ => Bounds::new([0.5 - side, 0.0, 0.5 - half], [0.5 + side, depth, 0.5 + half]),
    }
}

pub fn button_bounds(metadata: u8) -> Bounds {
    let low: f32 = 6.0 / 16.0;
    let high: f32 = 10.0 / 16.0;
    let half: f32 = 3.0 / 16.0;
    let depth: f32 = if is_powered(metadata) { 1.0 / 16.0 } else { 2.0 / 16.0 };
    match metadata & facing_mask {
        1 => Bounds::new([0.0, low, 0.5 - half], [depth, high, 0.5 + half]),
        2 => Bounds::new([1.0 - depth, low, 0.5 - half], [1.0, high, 0.5 + half]),
        3 => Bounds::new([0.5 - half, low, 0.0], [0.5 + half, high, depth]),
        _ => Bounds::new([0.5 - half, low, 1.0 - depth], [0.5 + half, high, 1.0]),
    }
}

static button_item_boxes: [Bounds; 1] = [Bounds::new(
    [0.5 - 3.0 / 16.0, 0.5 - 2.0 / 16.0, 0.5 - 2.0 / 16.0],
    [0.5 + 3.0 / 16.0, 0.5 + 2.0 / 16.0, 0.5 + 2.0 / 16.0],
)];

static plate_item_boxes: [Bounds; 1] = [Bounds::new(
    [0.0, 0.5 - 2.0 / 16.0, 0.0],
    [1.0, 0.5 + 2.0 / 16.0, 1.0],
)];

pub fn plate_bounds(metadata: u8) -> Bounds {
    let margin: f32 = 1.0 / 16.0;
    let height: f32 = if metadata == 1 { 1.0 / 32.0 } else { 1.0 / 16.0 };
    Bounds::new([margin, 0.0, margin], [1.0 - margin, height, 1.0 - margin])
}

// ---------------------------------------------------------------------------
// Stack / Id
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub const fn new(id: Id, count: u8) -> Stack {
        Stack { id, count, meta: 0 }
    }

    pub fn display_name(self) -> &'static str {
        match self.id {
            Id::Block(id) => id.display_name(self.block_meta()),
            Id::Item(id) => id.display_name(self.meta),
        }
    }

    pub fn block_meta(self) -> u8 {
        (self.meta & 0xF) as u8
    }

    pub fn max_damage(self) -> u16 {
        match self.id {
            Id::Block(_) => 0,
            Id::Item(id) => id.max_damage(),
        }
    }

    pub fn is_damaged(self) -> bool {
        self.max_damage() > 0 && self.meta > 0
    }

    pub fn damage(&mut self, amount: u16) {
        if self.max_damage() == 0 {
            return;
        }
        self.meta += amount;
        if self.meta <= self.max_damage() {
            return;
        }
        self.count = self.count.saturating_sub(1);
        self.meta = 0;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
            Id::Block(b) => b.id() as i16,
            Id::Item(i) => i.numeric() as i16,
        }
    }

    pub fn from_numeric(value: i16) -> Id {
        let raw: u16 = value as u16;
        if raw < 256 {
            Id::Block(Block::from_id(raw as u8))
        } else {
            Id::Item(Item::from_numeric(raw))
        }
    }

    pub fn max_stack_size(self) -> u8 {
        match self {
            Id::Block(_) => 64,
            Id::Item(id) => id.max_stack_size(),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Id::Block(id) => id.def().key,
            Id::Item(id) => id.def().key,
        }
    }

    pub fn is_vanilla(self) -> bool {
        match self {
            Id::Block(id) => id.is_vanilla(),
            Id::Item(id) => id.is_vanilla(),
        }
    }

    pub fn resolve(stored: i16, name: &str) -> Option<Id> {
        if name.is_empty() {
            return Some(Id::from_numeric(stored));
        }
        let raw: u16 = stored as u16;
        if raw < 256 {
            Block::from_key(name).map(Id::Block)
        } else {
            Item::from_key(name).map(Id::Item)
        }
    }
}

// ---------------------------------------------------------------------------
// Block methods
// ---------------------------------------------------------------------------

impl Block {
    pub fn def(self) -> Def {
        defs()[self.index()].clone()
    }

    pub fn register(self, definition: Def) {
        defs()[self.index()] = definition;
    }

    pub fn reset_registry() {
        *defs() = vanilla_defs();
    }

    pub fn is_vanilla(self) -> bool {
        !vanilla_keys[self.index()].is_empty()
    }

    pub fn from_key(key: &str) -> Option<Block> {
        if key.is_empty() {
            return None;
        }
        let defs = defs();
        for (id, entry) in defs.iter().enumerate() {
            if entry.key == key {
                return Some(Block::from_id(id as u8));
            }
        }
        None
    }

    pub fn material(self) -> Material {
        self.def().material
    }

    pub fn step_sound(self) -> StepSound {
        self.def().step_sound
    }

    fn vanilla_step_sound(self) -> StepSound {
        match self {
            Block::stone | Block::cobblestone | Block::bedrock | Block::ore_gold | Block::ore_iron | Block::ore_coal => {
                StepSound::Stone
            }
            Block::ore_lapis | Block::block_lapis | Block::dispenser | Block::sandstone | Block::slab_double
            | Block::slab => StepSound::Stone,
            Block::brick | Block::cobblestone_mossy | Block::obsidian | Block::ore_diamond | Block::furnace => {
                StepSound::Stone
            }
            Block::burning_furnace | Block::pressure_plate_stone | Block::button | Block::jukebox
            | Block::netherrack => StepSound::Stone,
            Block::ore_redstone | Block::ore_redstone_glowing => StepSound::Stone,
            Block::planks | Block::log | Block::bookshelf | Block::torch | Block::chest | Block::workbench
            | Block::sign_post => StepSound::Wood,
            Block::door_wood | Block::wall_sign | Block::lever | Block::pressure_plate_planks
            | Block::torch_redstone_off => StepSound::Wood,
            Block::torch_redstone_on | Block::fire | Block::pumpkin | Block::jack_o_lantern
            | Block::repeater_off => StepSound::Wood,
            Block::repeater_on | Block::trapdoor | Block::ladder | Block::fence | Block::locked_chest => {
                StepSound::Wood
            }
            Block::dirt | Block::gravel | Block::clay | Block::farmland => StepSound::Gravel,
            Block::grass | Block::sapling | Block::leaves | Block::sponge | Block::tall_grass
            | Block::dead_bush | Block::dandelion => StepSound::Grass,
            Block::rose | Block::mushroom_brown | Block::mushroom_red | Block::tnt | Block::reed
            | Block::crops => StepSound::Grass,
            Block::rail_powered | Block::rail_detector | Block::block_gold | Block::block_iron
            | Block::mob_spawner => StepSound::Metal,
            Block::rail | Block::door_iron | Block::block_diamond => StepSound::Metal,
            Block::glass | Block::ice | Block::glowstone | Block::portal => StepSound::Glass,
            Block::wool | Block::snow_layer | Block::snow_block | Block::cactus | Block::cake => StepSound::Cloth,
            Block::sand | Block::soul_sand => StepSound::Sand,
            _ => StepSound::Powder,
        }
    }

    fn vanilla_material(self) -> Material {
        match self {
            Block::air => Material::Air,
            Block::stone | Block::cobblestone | Block::cobblestone_mossy | Block::bedrock | Block::mob_spawner
            | Block::stairs_cobblestone => Material::Rock,
            Block::ore_gold | Block::ore_iron | Block::ore_coal | Block::ore_lapis | Block::ore_diamond
            | Block::ore_redstone => Material::Rock,
            Block::ore_redstone_glowing | Block::pressure_plate_stone => Material::Rock,
            Block::block_lapis | Block::sandstone | Block::brick | Block::obsidian | Block::netherrack
            | Block::glowstone => Material::Rock,
            Block::slab | Block::slab_double => Material::Rock,
            Block::furnace | Block::burning_furnace | Block::dispenser => Material::Rock,
            Block::block_gold | Block::block_iron | Block::block_diamond | Block::door_iron => Material::Iron,
            Block::grass => Material::Grass,
            Block::dirt => Material::Ground,
            Block::sand | Block::gravel | Block::soul_sand => Material::Sand,
            Block::planks | Block::log | Block::note_block | Block::bookshelf | Block::workbench | Block::jukebox
            | Block::chest | Block::door_wood | Block::trapdoor | Block::stairs_wood | Block::sign_post
            | Block::wall_sign => Material::Wood,
            Block::pressure_plate_planks => Material::Wood,
            Block::leaves => Material::Leaves,
            Block::sponge => Material::Sponge,
            Block::wool => Material::Cloth,
            Block::glass => Material::Glass,
            Block::tnt => Material::Tnt,
            Block::ice => Material::Ice,
            Block::snow_block => Material::BuiltSnow,
            Block::sapling | Block::tall_grass | Block::dead_bush | Block::dandelion | Block::rose
            | Block::mushroom_brown | Block::mushroom_red | Block::reed => Material::Plants,
            Block::flowing_water | Block::stationary_water => Material::Water,
            Block::flowing_lava | Block::stationary_lava => Material::Lava,
            Block::snow_layer => Material::Snow,
            Block::clay => Material::Clay,
            Block::cactus => Material::Cactus,
            Block::pumpkin | Block::jack_o_lantern => Material::Pumpkin,
            Block::bed => Material::Cloth,
            Block::cake => Material::Cake,
            Block::torch | Block::torch_redstone_off | Block::torch_redstone_on => Material::Circuits,
            Block::redstone_wire | Block::lever | Block::button | Block::repeater_off | Block::repeater_on => {
                Material::Circuits
            }
            Block::rail | Block::rail_powered | Block::rail_detector | Block::ladder => Material::Circuits,
            Block::fence | Block::locked_chest => Material::Wood,
            Block::crops => Material::Plants,
            Block::farmland => Material::Ground,
            Block::fire => Material::Fire,
            Block::portal => Material::Portal,
            Block::piston | Block::piston_sticky | Block::piston_head | Block::piston_moving => Material::Piston,
            _ => Material::Rock,
        }
    }

    pub fn shape(self) -> Shape {
        self.def().shape
    }

    fn vanilla_shape(self) -> Shape {
        match self {
            Block::sapling | Block::tall_grass | Block::dead_bush | Block::dandelion | Block::rose
            | Block::mushroom_brown | Block::mushroom_red | Block::reed | Block::web => Shape::Cross,
            Block::fire => Shape::Fire,
            Block::portal => Shape::Portal,
            Block::torch | Block::torch_redstone_off | Block::torch_redstone_on => Shape::Torch,
            Block::redstone_wire => Shape::Wire,
            Block::rail | Block::rail_powered | Block::rail_detector => Shape::Rail,
            Block::lever => Shape::Lever,
            Block::button => Shape::Button,
            Block::pressure_plate_stone | Block::pressure_plate_planks => Shape::Plate,
            Block::ladder => Shape::Ladder,
            Block::fence => Shape::Fence,
            Block::crops => Shape::Crops,
            Block::farmland => Shape::Partial(15.0 / 16.0),
            Block::repeater_off | Block::repeater_on => Shape::Repeater,
            Block::door_wood | Block::door_iron => Shape::Door,
            Block::trapdoor => Shape::Trapdoor,
            Block::bed => Shape::Bed,
            Block::sign_post | Block::wall_sign => Shape::Sign,
            Block::stairs_wood | Block::stairs_cobblestone => Shape::Stairs,
            Block::cake => Shape::Cake,
            Block::snow_layer => Shape::Partial(0.125),
            Block::slab => Shape::Partial(0.5),
            Block::piston | Block::piston_sticky => Shape::Piston,
            Block::piston_head => Shape::PistonHead,
            Block::piston_moving => Shape::PistonMoving,
            _ => Shape::Cube,
        }
    }

    pub fn is_cross(self) -> bool {
        self.shape() == Shape::Cross
    }

    pub fn is_door(self) -> bool {
        self.shape() == Shape::Door
    }

    pub fn is_trapdoor(self) -> bool {
        self.shape() == Shape::Trapdoor
    }

    pub fn is_sign(self) -> bool {
        self.shape() == Shape::Sign
    }

    pub fn has_collision(self) -> bool {
        if self.shape() == Shape::Plate || self == Block::web {
            return false;
        }
        if self == Block::ladder {
            return true;
        }
        self.is_solid() && !self.is_sign()
    }

    pub fn is_torch(self) -> bool {
        self.shape() == Shape::Torch
    }

    pub fn is_repeater(self) -> bool {
        self.shape() == Shape::Repeater
    }

    pub fn is_cake(self) -> bool {
        self.shape() == Shape::Cake
    }

    pub fn is_stairs(self) -> bool {
        self.shape() == Shape::Stairs
    }

    pub fn height_scale(self) -> f32 {
        self.shape().height_scale()
    }

    pub fn side_inset(self) -> f32 {
        self.def().side_inset
    }

    fn vanilla_side_inset(self) -> f32 {
        match self {
            Block::cactus => 1.0 / 16.0,
            _ => 0.0,
        }
    }

    pub fn is_opaque(self) -> bool {
        self.material().blocks_grass()
    }

    pub fn is_liquid(self) -> bool {
        self.material().is_liquid()
    }

    pub fn is_solid(self) -> bool {
        self.material().is_solid()
    }

    pub fn tick_rate(self) -> u32 {
        self.def().tick_rate
    }

    fn vanilla_tick_rate(self) -> u32 {
        if self.vanilla_falling() {
            return 3;
        }
        match self {
            Block::torch_redstone_off | Block::torch_redstone_on => 2,
            Block::dispenser => 4,
            Block::rail_detector => 20,
            Block::button | Block::pressure_plate_stone | Block::pressure_plate_planks => 20,
            Block::ore_redstone_glowing => 30,
            _ => match self.vanilla_material() {
                Material::Water => 5,
                Material::Lava => 30,
                _ => 0,
            },
        }
    }

    pub fn is_opaque_cube(self) -> bool {
        self.def().opaque_cube
    }

    pub fn render_as_normal_block(self) -> bool {
        if self == Block::cactus || self.is_liquid() {
            return false;
        }
        self.shape() == Shape::Cube
    }

    fn vanilla_opaque_cube(self) -> bool {
        match self {
            Block::leaves | Block::glass | Block::ice | Block::cactus | Block::door_wood | Block::door_iron
            | Block::trapdoor | Block::cake | Block::bed => false,
            Block::mob_spawner => false,
            Block::sign_post | Block::wall_sign => false,
            Block::web | Block::ladder | Block::fence | Block::crops | Block::farmland => false,
            Block::stairs_wood | Block::stairs_cobblestone => false,
            Block::slab => false,
            Block::pressure_plate_stone | Block::pressure_plate_planks => false,
            Block::piston | Block::piston_sticky | Block::piston_head | Block::piston_moving => false,
            _ => self.vanilla_material().blocks_grass() && !self.vanilla_material().is_liquid(),
        }
    }

    pub fn mobility(self) -> Mobility {
        match self.material() {
            Material::Water | Material::Lava | Material::Leaves | Material::Plants | Material::Circuits => {
                Mobility::Fragile
            }
            Material::Snow | Material::Cactus | Material::Pumpkin | Material::Cake | Material::Fire
            | Material::Web => Mobility::Fragile,
            Material::Piston => Mobility::Immovable,
            _ => Mobility::Movable,
        }
    }

    pub fn is_piston_base(self) -> bool {
        self.def().piston_base
    }

    fn vanilla_piston_base(self) -> bool {
        self == Block::piston || self == Block::piston_sticky
    }

    pub fn is_normal_cube(self) -> bool {
        if !self.material().builds_normal_cube() {
            return false;
        }
        self.shape() == Shape::Cube
    }

    pub fn is_breakable(self) -> bool {
        self.def().breakable
    }

    fn vanilla_breakable(self) -> bool {
        self == Block::glass || self == Block::ice
    }

    pub fn is_translucent(self) -> bool {
        self.def().translucent
    }

    fn vanilla_translucent(self) -> bool {
        self.vanilla_material() == Material::Water || self == Block::ice || self == Block::portal
    }

    pub fn is_falling(self) -> bool {
        self.def().falling
    }

    fn vanilla_falling(self) -> bool {
        self == Block::sand || self == Block::gravel
    }

    pub fn is_flammable(self) -> bool {
        self.def().flammable
    }

    fn vanilla_flammable(self) -> bool {
        matches!(
            self,
            Block::planks
                | Block::stairs_wood
                | Block::log
                | Block::leaves
                | Block::bookshelf
                | Block::tnt
                | Block::tall_grass
                | Block::wool
                | Block::fence
        )
    }

    pub fn can_fall_into(self) -> bool {
        self == Block::air || self.is_liquid()
    }

    pub fn is_replaceable(self) -> bool {
        self.def().replaceable
    }

    fn vanilla_random_tick(self) -> Option<BlockTickFn> {
        match self {
            Block::locked_chest => Some(rot_away),
            Block::crops => Some(farming::tick_crops),
            Block::farmland => Some(farming::tick_farmland),
            Block::grass => Some(random_tick::tick_grass),
            Block::sapling => Some(random_tick::tick_sapling),
            Block::cactus | Block::reed => Some(random_tick::tick_stalk),
            Block::mushroom_brown | Block::mushroom_red => Some(random_tick::tick_mushroom),
            Block::dandelion | Block::rose | Block::tall_grass | Block::dead_bush => Some(random_tick::tick_plant),
            Block::ice => Some(random_tick::melt_ice),
            Block::snow_layer | Block::snow_block => Some(random_tick::melt_snow),
            _ => None,
        }
    }

    fn vanilla_neighbor_change(self) -> Option<BlockTickFn> {
        match self {
            Block::farmland => Some(farming::on_farmland_neighbor_change),
            _ => None,
        }
    }

    fn vanilla_replaceable(self) -> bool {
        self == Block::air || self.vanilla_material().is_liquid() || self == Block::snow_layer
    }

    pub fn selection_bounds(self, metadata: u8) -> Bounds {
        if let Some(hook) = self.def().selection_bounds {
            return hook(self, metadata);
        }
        self.vanilla_selection_bounds(metadata)
    }

    fn vanilla_selection_bounds(self, metadata: u8) -> Bounds {
        match self {
            Block::tall_grass | Block::dead_bush => plant_bounds(0.4, 0.8),
            Block::dandelion | Block::rose => plant_bounds(0.2, 0.6),
            Block::mushroom_brown | Block::mushroom_red => plant_bounds(0.2, 0.4),
            Block::reed => plant_bounds(6.0 / 16.0, 1.0),
            Block::cactus => plant_bounds(7.0 / 16.0, 1.0),
            Block::torch | Block::torch_redstone_off | Block::torch_redstone_on => torch_bounds(metadata),
            Block::portal => portal_bounds(false),
            Block::redstone_wire => wire_bounds,
            Block::rail | Block::rail_powered | Block::rail_detector => rail_bounds(metadata),
            Block::lever => lever_bounds(metadata),
            Block::button => button_bounds(metadata),
            Block::pressure_plate_stone | Block::pressure_plate_planks => plate_bounds(metadata),
            Block::repeater_off | Block::repeater_on => repeater_bounds,
            Block::door_wood | Block::door_iron => door_bounds(metadata),
            Block::trapdoor => trapdoor_bounds(metadata),
            Block::ladder => ladder_bounds(metadata),
            Block::cake => cake_bounds(metadata),
            Block::bed => bed_bounds,
            Block::sign_post => sign_post_bounds,
            Block::wall_sign => wall_sign_bounds(metadata),
            Block::piston | Block::piston_sticky => piston_base_bounds(metadata),
            Block::piston_head => piston_head_plate_bounds(metadata),
            _ => Bounds::new([0.0, 0.0, 0.0], [1.0, self.height_scale(), 1.0]),
        }
    }

    pub fn item_render_boxes(self) -> &'static [Bounds] {
        self.def().item_render_boxes
    }

    fn vanilla_item_render_boxes(self) -> &'static [Bounds] {
        match self {
            Block::cake => &cake_item_boxes,
            Block::trapdoor => &trapdoor_item_boxes,
            Block::slab => &slab_item_boxes,
            Block::button => &button_item_boxes,
            Block::pressure_plate_stone | Block::pressure_plate_planks => &plate_item_boxes,
            Block::stairs_wood | Block::stairs_cobblestone => &stairs_item_boxes,
            Block::fence => &fence_item_boxes,
            _ => &full_cube_box,
        }
    }

    pub fn should_render_face(self, neighbor: Block, side: Side, fancy: bool) -> bool {
        if self.is_liquid() {
            if neighbor.material() == self.material() {
                return false;
            }
            if neighbor.material() == Material::Ice {
                return false;
            }
            if side == Side::Up {
                return true;
            }
        }
        if self == Block::leaves && !fancy && neighbor == Block::leaves {
            return false;
        }
        if self.is_breakable() && neighbor == self {
            return false;
        }
        if self == Block::slab || self == Block::slab_double {
            if side == Side::Up {
                return true;
            }
            if !neighbor.is_opaque_cube() {
                return side == Side::Down || neighbor != self;
            }
            return false;
        }
        !neighbor.is_opaque_cube()
    }
}

impl Block {
    pub fn face_textures(self) -> FaceTextures {
        self.def().face_textures
    }

    fn vanilla_face_textures(self) -> FaceTextures {
        match self {
            Block::stone => uniform(1),
            Block::grass => top_and_side(0, 2, 3),
            Block::dirt => uniform(dirt_tile),
            Block::planks => uniform(4),
            Block::bedrock => uniform(17),
            Block::flowing_water | Block::stationary_water => top_and_side(205, 205, 206),
            Block::flowing_lava | Block::stationary_lava => top_and_side(237, 237, 238),
            Block::sand => uniform(18),
            Block::gravel => uniform(19),
            Block::ore_gold => uniform(32),
            Block::ore_iron => uniform(33),
            Block::ore_coal => uniform(34),
            Block::log => top_and_side(21, 21, 20),
            Block::leaves => uniform(52),
            Block::ore_lapis => uniform(160),
            Block::ore_diamond => uniform(50),
            Block::ore_redstone => uniform(51),
            Block::clay => uniform(72),
            Block::cactus => top_and_side(69, 71, 70),
            Block::pumpkin => pumpkin_textures(self, pumpkin_default_facing),
            Block::snow_layer => uniform(66),
            Block::cobblestone => uniform(16),
            Block::cobblestone_mossy => uniform(36),
            Block::mob_spawner => uniform(65),
            Block::sponge => uniform(48),
            Block::glass => uniform(49),
            Block::block_lapis => uniform(144),
            Block::sandstone => top_and_side(176, 208, 192),
            Block::note_block => uniform(74),
            Block::wool => uniform(wool_tile(0)),
            Block::block_gold => uniform(23),
            Block::block_iron => uniform(22),
            Block::brick => uniform(7),
            Block::tnt => top_and_side(9, 10, 8),
            Block::bookshelf => top_and_side(4, 4, 35),
            Block::obsidian => uniform(37),
            Block::torch => uniform(80),
            Block::fire => uniform(31),
            Block::ore_redstone_glowing => uniform(51),
            Block::redstone_wire => uniform(wire_cross_tile),
            Block::rail => uniform(rail_straight_tile),
            Block::rail_powered => uniform(rail_powered_off_tile),
            Block::rail_detector => uniform(rail_detector_tile),
            Block::lever => uniform(lever_tile),
            Block::button | Block::pressure_plate_stone => uniform(1),
            Block::pressure_plate_planks => uniform(4),
            Block::torch_redstone_off => uniform(torch_redstone_off_tile),
            Block::torch_redstone_on => uniform(torch_redstone_on_tile),
            Block::repeater_off | Block::repeater_on => repeater_textures(self),
            Block::block_diamond => uniform(24),
            Block::workbench => face_textures(4, 43, 60, 59, 60, 59),
            Block::furnace | Block::burning_furnace => furnace_textures(self, furnace_default_facing),
            Block::dispenser => dispenser_textures(dispenser_default_facing),
            Block::chest | Block::locked_chest => chest_item_textures(),
            Block::door_wood => uniform(door_bottom_tile),
            Block::door_iron => uniform(door_bottom_tile + 1),
            Block::trapdoor => uniform(trapdoor_tile),
            Block::slab | Block::slab_double => slab_textures(0),
            Block::stairs_wood => uniform(4),
            Block::stairs_cobblestone => uniform(16),
            Block::ice => uniform(67),
            Block::snow_block => uniform(66),
            Block::jukebox => top_and_side(75, 74, 74),
            Block::netherrack => uniform(103),
            Block::ladder => uniform(83),
            Block::fence => uniform(4),
            Block::crops => uniform(crops_base_tile),
            Block::farmland => farmland_textures(0),
            Block::soul_sand => uniform(104),
            Block::glowstone => uniform(105),
            Block::portal => uniform(14),
            Block::cake => cake_textures(0),
            Block::bed => bed_textures(0),
            Block::sign_post | Block::wall_sign => uniform(sign_particle_tile),
            Block::jack_o_lantern => pumpkin_textures(self, pumpkin_default_facing),
            Block::piston | Block::piston_sticky => piston_base_textures(self, piston_item_metadata),
            Block::piston_head => piston_head_textures(piston_item_metadata),
            Block::piston_moving => uniform(piston_side_tile),
            _ => uniform(0),
        }
    }

    pub fn cross_tile(self, metadata: u8) -> u8 {
        if let Some(hook) = self.def().cross_tile {
            return hook(self, metadata);
        }
        if !self.is_vanilla() {
            return self.def().face_textures.get(Side::Down);
        }
        self.vanilla_cross_tile(metadata)
    }

    fn vanilla_cross_tile(self, metadata: u8) -> u8 {
        match self {
            Block::sapling => match metadata & 3 {
                1 => 63,
                2 => 79,
                _ => 15,
            },
            Block::tall_grass => {
                if metadata == 2 {
                    56
                } else {
                    39
                }
            }
            Block::web => 11,
            Block::dead_bush => 55,
            Block::dandelion => 13,
            Block::rose => 12,
            Block::mushroom_brown => 29,
            Block::mushroom_red => 28,
            Block::reed => 73,
            _ => 0,
        }
    }

    pub fn flat_item_tile(self, metadata: u8) -> Option<u8> {
        match self.shape() {
            Shape::Cross => Some(self.cross_tile(metadata)),
            Shape::Torch | Shape::Fire | Shape::Wire | Shape::Lever | Shape::Repeater | Shape::Rail
            | Shape::Ladder | Shape::Crops => Some(self.face_textures().get(Side::Down)),
            _ => None,
        }
    }

    pub fn particle_tile(self, metadata: u8) -> u8 {
        match self.shape() {
            Shape::Cross => self.cross_tile(metadata),
            Shape::Crops => crops_tile(metadata),
            _ => self.face_textures().get(Side::Down),
        }
    }

    fn hardness(self) -> f32 {
        self.def().hardness
    }

    pub fn slipperiness(self) -> f32 {
        self.def().slipperiness
    }

    fn vanilla_slipperiness(self) -> f32 {
        match self {
            Block::ice => ice_slipperiness,
            _ => default_slipperiness,
        }
    }

    fn vanilla_hardness(self) -> f32 {
        match self {
            Block::stone => 1.5,
            Block::grass => 0.6,
            Block::dirt => 0.5,
            Block::planks => 2.0,
            Block::bedrock => -1.0,
            Block::flowing_water | Block::stationary_water => 100.0,
            Block::flowing_lava => 0.0,
            Block::stationary_lava => 100.0,
            Block::sand => 0.5,
            Block::gravel => 0.6,
            Block::ore_gold | Block::ore_iron | Block::ore_coal | Block::ore_lapis | Block::ore_diamond
            | Block::ore_redstone => 3.0,
            Block::ore_redstone_glowing => 3.0,
            Block::redstone_wire | Block::torch_redstone_off | Block::torch_redstone_on | Block::repeater_off
            | Block::repeater_on => 0.0,
            Block::lever | Block::button | Block::pressure_plate_stone | Block::pressure_plate_planks => 0.5,
            Block::log => 2.0,
            Block::leaves => 0.2,
            Block::clay => 0.6,
            Block::cactus => 0.4,
            Block::pumpkin => 1.0,
            Block::snow_layer => 0.1,
            Block::cobblestone | Block::cobblestone_mossy => 2.0,
            Block::stairs_wood | Block::stairs_cobblestone => 2.0,
            Block::slab | Block::slab_double => 2.0,
            Block::mob_spawner => 5.0,
            Block::sponge => 0.6,
            Block::glass => 0.3,
            Block::block_lapis => 3.0,
            Block::sandstone => 0.8,
            Block::note_block => 0.8,
            Block::wool => 0.8,
            Block::block_gold => 3.0,
            Block::block_iron => 5.0,
            Block::brick => 2.0,
            Block::tnt => 0.0,
            Block::bookshelf => 1.5,
            Block::obsidian => 10.0,
            Block::torch => 0.0,
            Block::rail | Block::rail_powered | Block::rail_detector => 0.7,
            Block::block_diamond => 5.0,
            Block::workbench => 2.5,
            Block::chest => 2.5,
            Block::furnace | Block::burning_furnace | Block::dispenser => 3.5,
            Block::door_wood | Block::trapdoor => 3.0,
            Block::door_iron => 5.0,
            Block::ice => 0.5,
            Block::snow_block => 0.2,
            Block::jukebox => 2.0,
            Block::netherrack => 0.4,
            Block::soul_sand => 0.5,
            Block::web => 4.0,
            Block::ladder => 0.4,
            Block::fence => 2.0,
            Block::farmland => 0.6,
            Block::glowstone => 0.3,
            Block::jack_o_lantern => 1.0,
            Block::cake => 0.5,
            Block::bed => 0.2,
            Block::sign_post | Block::wall_sign => 1.0,
            Block::piston | Block::piston_sticky | Block::piston_head => 0.5,
            Block::piston_moving | Block::portal => -1.0,
            _ => 0.0,
        }
    }

    pub fn explosion_resistance(self) -> f32 {
        self.def().explosion_resistance
    }

    fn vanilla_explosion_resistance(self) -> f32 {
        match self {
            Block::bedrock => 3600000.0,
            Block::obsidian => 1200.0,
            Block::stone | Block::cobblestone | Block::cobblestone_mossy | Block::brick | Block::slab
            | Block::slab_double | Block::stairs_cobblestone | Block::block_gold | Block::block_iron
            | Block::block_diamond | Block::jukebox => 6.0,
            Block::planks | Block::stairs_wood | Block::fence | Block::block_lapis | Block::ore_gold
            | Block::ore_iron | Block::ore_coal | Block::ore_lapis | Block::ore_diamond | Block::ore_redstone
            | Block::ore_redstone_glowing => 3.0,
            _ => self.vanilla_hardness().max(0.0),
        }
    }

    pub fn is_unbreakable(self) -> bool {
        self.hardness() < 0.0
    }

    pub fn harvestable_with(self, held: Option<Stack>) -> bool {
        if self.material().is_harvestable() {
            return true;
        }
        let Some(stack) = held else {
            return false;
        };
        match stack.id {
            Id::Block(_) => false,
            Id::Item(id) => id.can_harvest_block(self),
        }
    }

    pub fn str_vs_block(self, held: Option<Stack>) -> f32 {
        let Some(stack) = held else {
            return 1.0;
        };
        match stack.id {
            Id::Block(_) => 1.0,
            Id::Item(id) => id.str_vs_block(self),
        }
    }

    pub fn strength(self, held: Option<Stack>, speed_factor: f32) -> f32 {
        let h = self.hardness();
        if h < 0.0 {
            return 0.0;
        }
        if !self.harvestable_with(held) {
            return 1.0 / h / 100.0;
        }
        self.str_vs_block(held) * speed_factor / h / 30.0
    }

    pub fn display_name(self, metadata: u8) -> &'static str {
        if let Some(hook) = self.def().display_name {
            return hook(self, metadata);
        }
        match self {
            Block::wool => wool_names[((!metadata) & 0xF) as usize],
            Block::slab | Block::slab_double => slab_name(metadata),
            _ => self.def().name,
        }
    }

    fn vanilla_name(self) -> &'static str {
        match self {
            Block::stone => "Stone",
            Block::grass => "Grass",
            Block::dirt => "Dirt",
            Block::cobblestone => "Cobblestone",
            Block::planks => "Wooden Planks",
            Block::sapling => "Sapling",
            Block::bedrock => "Bedrock",
            Block::flowing_water | Block::stationary_water => "Water",
            Block::flowing_lava | Block::stationary_lava => "Lava",
            Block::sand => "Sand",
            Block::gravel => "Gravel",
            Block::ore_gold => "Gold Ore",
            Block::ore_iron => "Iron Ore",
            Block::ore_coal => "Coal Ore",
            Block::log => "Wood",
            Block::leaves => "Leaves",
            Block::ore_lapis => "Lapis Lazuli Ore",
            Block::dandelion => "Flower",
            Block::rose => "Rose",
            Block::mushroom_brown | Block::mushroom_red => "Mushroom",
            Block::cobblestone_mossy => "Moss Stone",
            Block::mob_spawner => "Monster Spawner",
            Block::ore_diamond => "Diamond Ore",
            Block::ore_redstone | Block::ore_redstone_glowing => "Redstone Ore",
            Block::redstone_wire => "Redstone Dust",
            Block::rail => "Rail",
            Block::rail_powered => "Powered Rail",
            Block::rail_detector => "Detector Rail",
            Block::lever => "Lever",
            Block::button => "Button",
            Block::pressure_plate_stone | Block::pressure_plate_planks => "Pressure Plate",
            Block::torch_redstone_off | Block::torch_redstone_on => "Redstone Torch",
            Block::repeater_off | Block::repeater_on => "Redstone Repeater",
            Block::snow_layer => "Snow",
            Block::clay => "Clay",
            Block::cactus => "Cactus",
            Block::reed => "Sugar cane",
            Block::pumpkin => "Pumpkin",
            Block::sponge => "Sponge",
            Block::glass => "Glass",
            Block::block_lapis => "Lapis Lazuli Block",
            Block::sandstone => "Sandstone",
            Block::note_block => "Note Block",
            Block::block_gold => "Block of Gold",
            Block::block_iron => "Block of Iron",
            Block::brick => "Bricks",
            Block::tnt => "TNT",
            Block::bookshelf => "Bookshelf",
            Block::obsidian => "Obsidian",
            Block::torch => "Torch",
            Block::block_diamond => "Block of Diamond",
            Block::workbench => "Crafting Table",
            Block::furnace | Block::burning_furnace => "Furnace",
            Block::dispenser => "Dispenser",
            Block::door_wood => "Wooden Door",
            Block::trapdoor => "Trapdoor",
            Block::stairs_wood => "Wooden Stairs",
            Block::stairs_cobblestone => "Stone Stairs",
            Block::door_iron => "Iron Door",
            Block::ice => "Ice",
            Block::snow_block => "Snow",
            Block::jukebox => "Jukebox",
            Block::chest => "Chest",
            Block::fire => "Fire",
            Block::portal => "Portal",
            Block::netherrack => "Netherrack",
            Block::soul_sand => "Soul Sand",
            Block::web => "Cobweb",
            Block::ladder => "Ladder",
            Block::fence => "Fence",
            Block::crops => "Crops",
            Block::farmland => "Farmland",
            Block::locked_chest => "Locked chest",
            Block::glowstone => "Glowstone",
            Block::jack_o_lantern => "Jack 'o' Lantern",
            Block::cake => "Cake",
            Block::bed => "Bed",
            Block::sign_post | Block::wall_sign => "Sign",
            _ => "",
        }
    }

    pub fn drop(self, meta: u8, rand: &mut JavaRandom) -> Option<Stack> {
        if let Some(hook) = self.def().drop {
            return hook(self, meta, rand);
        }
        self.vanilla_drop(meta, rand)
    }

    pub fn bonus_drops<'a>(self, meta: u8, rand: &mut JavaRandom, out: &'a mut [Stack; 3]) -> &'a [Stack] {
        if self != Block::crops {
            return &out[0..0];
        }

        let mut count: usize = 0;
        for _ in 0..3 {
            if rand.next_int_bound(15) <= meta as i32 {
                out[count] = Stack { id: Id::Item(Item::seeds), count: 1, meta: 0 };
                count += 1;
            }
        }
        &out[0..count]
    }

    pub fn harvest_drop(self, meta: u8, held: Option<Stack>, rand: &mut JavaRandom) -> Option<Stack> {
        if self == Block::snow_layer {
            return Some(Stack { id: Id::Item(Item::snowball), count: 1, meta: 0 });
        }
        self.sheared_drop(meta, held).or_else(|| self.drop(meta, rand))
    }

    pub fn sheared_drop(self, meta: u8, held: Option<Stack>) -> Option<Stack> {
        let stack = held?;
        match stack.id {
            Id::Block(_) => return None,
            Id::Item(id) => {
                if id != Item::shears {
                    return None;
                }
            }
        }
        match self {
            Block::leaves => Some(Stack { id: Id::Block(Block::leaves), count: 1, meta: (meta & 3) as u16 }),
            _ => None,
        }
    }

    fn vanilla_drop(self, meta: u8, rand: &mut JavaRandom) -> Option<Stack> {
        match self {
            Block::stone => Some(Stack { id: Id::Block(Block::cobblestone), count: 1, meta: 0 }),
            Block::grass => Some(Stack { id: Id::Block(Block::dirt), count: 1, meta: 0 }),
            Block::sign_post | Block::wall_sign => Some(Stack { id: Id::Item(Item::sign), count: 1, meta: 0 }),
            Block::slab => Some(Stack { id: Id::Block(Block::slab), count: 1, meta: meta as u16 }),
            Block::slab_double => Some(Stack { id: Id::Block(Block::slab), count: 2, meta: meta as u16 }),
            Block::stairs_wood => Some(Stack { id: Id::Block(Block::planks), count: 1, meta: 0 }),
            Block::stairs_cobblestone => Some(Stack { id: Id::Block(Block::cobblestone), count: 1, meta: 0 }),
            Block::gravel => {
                if rand.next_int_bound(10) == 0 {
                    Some(Stack { id: Id::Item(Item::flint), count: 1, meta: 0 })
                } else {
                    Some(Stack { id: Id::Block(Block::gravel), count: 1, meta: 0 })
                }
            }
            Block::ore_coal => Some(Stack { id: Id::Item(Item::coal), count: 1, meta: 0 }),
            Block::ore_diamond => Some(Stack { id: Id::Item(Item::diamond), count: 1, meta: 0 }),
            Block::ore_redstone | Block::ore_redstone_glowing => Some(Stack {
                id: Id::Item(Item::redstone),
                count: (4 + rand.next_int_bound(2)) as u8,
                meta: 0,
            }),
            Block::redstone_wire => Some(Stack { id: Id::Item(Item::redstone), count: 1, meta: 0 }),
            Block::rail_powered => Some(Stack { id: Id::Block(Block::rail_powered), count: 1, meta: 0 }),
            Block::rail_detector => Some(Stack { id: Id::Block(Block::rail_detector), count: 1, meta: 0 }),
            Block::torch_redstone_off | Block::torch_redstone_on => {
                Some(Stack { id: Id::Block(Block::torch_redstone_on), count: 1, meta: 0 })
            }
            Block::repeater_off | Block::repeater_on => Some(Stack { id: Id::Item(Item::repeater), count: 1, meta: 0 }),
            Block::ore_lapis => Some(Stack {
                id: Id::Item(Item::dye),
                count: (4 + rand.next_int_bound(5)) as u8,
                meta: item::dye_meta_lapis,
            }),
            Block::log => Some(Stack { id: Id::Block(Block::log), count: 1, meta: meta as u16 }),
            Block::leaves => {
                if rand.next_int_bound(20) == 0 {
                    Some(Stack {
                        id: Id::Block(Block::sapling),
                        count: 1,
                        meta: (meta & 3) as u16,
                    })
                } else {
                    None
                }
            }
            Block::clay => Some(Stack { id: Id::Item(Item::clay_ball), count: 4, meta: 0 }),
            Block::tall_grass => {
                if rand.next_int_bound(8) == 0 {
                    Some(Stack { id: Id::Item(Item::seeds), count: 1, meta: 0 })
                } else {
                    None
                }
            }
            Block::dead_bush => None,
            Block::crops => {
                if meta == crops_ripe {
                    Some(Stack { id: Id::Item(Item::wheat), count: 1, meta: 0 })
                } else {
                    None
                }
            }
            Block::farmland => Some(Stack { id: Id::Block(Block::dirt), count: 1, meta: 0 }),
            Block::web => Some(Stack { id: Id::Item(Item::string), count: 1, meta: 0 }),
            Block::reed => Some(Stack { id: Id::Item(Item::reed), count: 1, meta: 0 }),
            Block::snow_layer => None,
            Block::snow_block => Some(Stack { id: Id::Item(Item::snowball), count: 4, meta: 0 }),
            Block::glowstone => Some(Stack {
                id: Id::Item(Item::glowstone_dust),
                count: (2 + rand.next_int_bound(3)) as u8,
                meta: 0,
            }),
            Block::wool => Some(Stack { id: Id::Block(Block::wool), count: 1, meta: meta as u16 }),
            Block::furnace | Block::burning_furnace => Some(Stack { id: Id::Block(Block::furnace), count: 1, meta: 0 }),
            Block::door_wood => {
                if meta & door_top_bit != 0 {
                    None
                } else {
                    Some(Stack { id: Id::Item(Item::door_wood), count: 1, meta: 0 })
                }
            }
            Block::door_iron => {
                if meta & door_top_bit != 0 {
                    None
                } else {
                    Some(Stack { id: Id::Item(Item::door_iron), count: 1, meta: 0 })
                }
            }
            Block::glass | Block::bookshelf | Block::ice => None,
            Block::fire | Block::portal => None,
            Block::mob_spawner => None,
            Block::cake => None,
            Block::bed => {
                if bed_is_pillow(meta) {
                    None
                } else {
                    Some(Stack { id: Id::Item(Item::bed), count: 1, meta: 0 })
                }
            }
            Block::flowing_water | Block::stationary_water | Block::flowing_lava | Block::stationary_lava => None,
            Block::piston_head | Block::piston_moving => None,
            _ => Some(Stack { id: Id::Block(self), count: 1, meta: 0 }),
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f32, actual: f32) {
        assert!(
            (expected - actual).abs() < 1.0e-6,
            "expected {expected}, got {actual}"
        );
    }

    fn stack(id: Id, count: u8) -> Stack {
        Stack { id, count, meta: 0 }
    }

    fn turn(turns: u8, mirrored: bool) -> TileTurn {
        TileTurn { turns, mirrored }
    }

    // The three tests that mutate the global registry are serialized: Rust
    // runs tests on parallel threads, while the Zig test runner runs them one
    // at a time.
    static REGISTRY_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn registry_guard() -> MutexGuard<'static, ()> {
        REGISTRY_TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    struct RegistryReset;

    impl Drop for RegistryReset {
        fn drop(&mut self) {
            Block::reset_registry();
        }
    }

    #[test]
    fn the_furnace_turns_its_face_towards_the_side_its_metadata_names() {
        let idle = furnace_textures(Block::furnace, Side::West as u8);
        assert_eq!(44, idle.get(Side::West));
        assert_eq!(45, idle.get(Side::South));
        assert_eq!(62, idle.get(Side::Up));
        assert_eq!(62, idle.get(Side::Down));

        let lit = furnace_textures(Block::burning_furnace, Side::North as u8);
        assert_eq!(61, lit.get(Side::North));
        assert_eq!(45, lit.get(Side::East));
    }

    #[test]
    fn a_lone_chest_keeps_its_latch_on_the_south_face_until_a_wall_turns_it() {
        let open = chest_textures(ChestRing::default());
        assert_eq!(25, open.get(Side::Up));
        assert_eq!(25, open.get(Side::Down));
        assert_eq!(27, open.get(Side::South));
        assert_eq!(26, open.get(Side::North));
        assert_eq!(26, open.get(Side::West));
        assert_eq!(26, open.get(Side::East));

        let walled_north = chest_textures(ChestRing { north: Block::stone, ..Default::default() });
        assert_eq!(27, walled_north.get(Side::South));

        let walled_south = chest_textures(ChestRing { south: Block::stone, ..Default::default() });
        assert_eq!(27, walled_south.get(Side::North));
        assert_eq!(26, walled_south.get(Side::South));

        let walled_east = chest_textures(ChestRing { east: Block::stone, ..Default::default() });
        assert_eq!(27, walled_east.get(Side::West));

        let boxed_in = chest_textures(ChestRing { north: Block::stone, south: Block::stone, ..Default::default() });
        assert_eq!(27, boxed_in.get(Side::South));
    }

    #[test]
    fn a_double_chest_splits_its_latch_across_the_pair() {
        let west_half = chest_textures(ChestRing { east: Block::chest, ..Default::default() });
        let east_half = chest_textures(ChestRing { west: Block::chest, ..Default::default() });

        assert_eq!(41, west_half.get(Side::South));
        assert_eq!(42, east_half.get(Side::South));
        assert_eq!(58, west_half.get(Side::North));
        assert_eq!(57, east_half.get(Side::North));
        assert_eq!(26, west_half.get(Side::West));
        assert_eq!(26, east_half.get(Side::East));
        assert_eq!(25, west_half.get(Side::Up));

        let north_half = chest_textures(ChestRing { south: Block::chest, ..Default::default() });
        let south_half = chest_textures(ChestRing { north: Block::chest, ..Default::default() });
        assert_eq!(42, north_half.get(Side::East));
        assert_eq!(41, south_half.get(Side::East));
        assert_eq!(57, north_half.get(Side::West));
        assert_eq!(58, south_half.get(Side::West));
        assert_eq!(26, north_half.get(Side::North));
    }

    #[test]
    fn a_wall_behind_a_double_chest_turns_the_pair_around_together() {
        let west_half = chest_textures(ChestRing {
            east: Block::chest,
            north: Block::stone,
            north_east: Block::stone,
            ..Default::default()
        });
        let east_half = chest_textures(ChestRing {
            west: Block::chest,
            north: Block::stone,
            north_west: Block::stone,
            ..Default::default()
        });
        assert_eq!(41, west_half.get(Side::South));
        assert_eq!(42, east_half.get(Side::South));

        let flipped_west = chest_textures(ChestRing {
            east: Block::chest,
            south: Block::stone,
            south_east: Block::stone,
            ..Default::default()
        });
        let flipped_east = chest_textures(ChestRing {
            west: Block::chest,
            south: Block::stone,
            south_west: Block::stone,
            ..Default::default()
        });
        assert_eq!(42, flipped_west.get(Side::North));
        assert_eq!(41, flipped_east.get(Side::North));
        assert_eq!(57, flipped_west.get(Side::South));
    }

    #[test]
    fn every_pumpkin_wears_a_carved_face_on_the_side_its_metadata_names() {
        let carved = pumpkin_textures(Block::pumpkin, 2);
        assert_eq!(119, carved.get(Side::North));
        assert_eq!(118, carved.get(Side::South));
        assert_eq!(102, carved.get(Side::Up));
        assert_eq!(102, carved.get(Side::Down));

        let lit = pumpkin_textures(Block::jack_o_lantern, 3);
        assert_eq!(120, lit.get(Side::East));
        assert_eq!(118, lit.get(Side::West));

        let texs = Block::pumpkin.face_textures();
        assert_eq!(119, texs.get(Side::South));
        assert_eq!(118, texs.get(Side::North));
        assert_eq!(120, Block::jack_o_lantern.face_textures().get(Side::South));

        let uncarved = pumpkin_textures(Block::pumpkin, 7);
        assert_eq!(118, uncarved.get(Side::North));
        assert_eq!(118, uncarved.get(Side::South));
        assert_eq!(118, uncarved.get(Side::West));
        assert_eq!(118, uncarved.get(Side::East));
    }

    #[test]
    fn an_ore_only_drops_for_a_pickaxe_at_or_above_its_harvest_level() {
        let wood = stack(Id::Item(Item::pickaxe_wood), 1);
        let stone = stack(Id::Item(Item::pickaxe_stone), 1);
        let iron = stack(Id::Item(Item::pickaxe_iron), 1);
        let diamond = stack(Id::Item(Item::pickaxe_diamond), 1);

        assert!(Block::stone.harvestable_with(Some(wood)));
        assert!(Block::ore_coal.harvestable_with(Some(wood)));
        assert!(!Block::ore_iron.harvestable_with(Some(wood)));
        assert!(Block::ore_iron.harvestable_with(Some(stone)));
        assert!(!Block::ore_diamond.harvestable_with(Some(stone)));
        assert!(Block::ore_diamond.harvestable_with(Some(iron)));
        assert!(!Block::obsidian.harvestable_with(Some(iron)));
        assert!(Block::obsidian.harvestable_with(Some(diamond)));
    }

    #[test]
    fn gravel_occasionally_drops_flint_instead_of_itself() {
        let mut rand = JavaRandom::new(0);
        let mut saw_flint = false;
        let mut saw_gravel = false;
        for _ in 0..200 {
            let dropped = Block::gravel.drop(0, &mut rand).unwrap();
            assert_eq!(1, dropped.count);
            if dropped.id.eql(Id::Item(Item::flint)) {
                saw_flint = true;
            }
            if dropped.id.eql(Id::Block(Block::gravel)) {
                saw_gravel = true;
            }
        }
        assert!(saw_flint);
        assert!(saw_gravel);
    }

    #[test]
    fn leaves_rarely_drop_a_sapling_preserving_wood_type_in_its_metadata() {
        let mut rand = JavaRandom::new(0);
        let mut saw_sapling = false;
        let mut saw_nothing = false;
        for _ in 0..200 {
            if let Some(dropped) = Block::leaves.drop(1, &mut rand) {
                assert_eq!(Id::Block(Block::sapling), dropped.id);
                assert_eq!(1, dropped.meta);
                saw_sapling = true;
            } else {
                saw_nothing = true;
            }
        }
        assert!(saw_sapling);
        assert!(saw_nothing);
    }

    #[test]
    fn leaves_cut_with_shears_come_back_whole_keeping_their_wood_type() {
        let shears = stack(Id::Item(Item::shears), 1);

        let cut = Block::leaves.sheared_drop(0b1101, Some(shears)).unwrap();
        assert_eq!(Id::Block(Block::leaves), cut.id);
        assert_eq!(1, cut.meta);
        assert_eq!(1, cut.count);
        assert_eq!(2, Block::leaves.sheared_drop(2, Some(shears)).unwrap().meta);

        assert!(Block::leaves.sheared_drop(0, None).is_none());
        assert!(Block::leaves.sheared_drop(0, Some(stack(Id::Item(Item::axe_iron), 1))).is_none());
        assert!(Block::leaves.sheared_drop(0, Some(stack(Id::Block(Block::wool), 1))).is_none());
        assert!(Block::tall_grass.sheared_drop(0, Some(shears)).is_none());
        assert!(Block::stone.sheared_drop(0, Some(shears)).is_none());
    }

    #[test]
    fn tall_grass_rarely_drops_seeds_otherwise_nothing() {
        let mut rand = JavaRandom::new(0);
        let mut saw_seeds = false;
        let mut saw_nothing = false;
        for _ in 0..200 {
            if let Some(dropped) = Block::tall_grass.drop(0, &mut rand) {
                assert_eq!(Id::Item(Item::seeds), dropped.id);
                saw_seeds = true;
            } else {
                saw_nothing = true;
            }
        }
        assert!(saw_seeds);
        assert!(saw_nothing);
    }

    #[test]
    fn a_mob_spawner_is_a_cage_you_can_see_through_not_a_solid_cube() {
        assert!(!Block::mob_spawner.is_opaque_cube());
        assert!(Block::mob_spawner.is_normal_cube());
        assert!(Block::mob_spawner.is_opaque());
        assert_eq!(Shape::Cube, Block::mob_spawner.shape());
        assert!(!Block::mob_spawner.is_translucent());

        assert!(Block::stone.should_render_face(Block::mob_spawner, Side::Up, true));
        assert!(Block::mob_spawner.should_render_face(Block::air, Side::Down, true));
        assert!(!Block::stone.should_render_face(Block::stone, Side::Up, true));
    }

    #[test]
    fn snow_blocks_and_glowstone_drop_their_item_form_wool_keeps_its_colour() {
        let mut rand = JavaRandom::new(0);
        let snow = Block::snow_block.drop(0, &mut rand).unwrap();
        assert_eq!(Id::Item(Item::snowball), snow.id);
        assert_eq!(4, snow.count);

        let dust = Block::glowstone.drop(0, &mut rand).unwrap();
        assert_eq!(Id::Item(Item::glowstone_dust), dust.id);
        assert!(dust.count >= 2 && dust.count <= 4);

        let wool = Block::wool.drop(9, &mut rand).unwrap();
        assert_eq!(Id::Block(Block::wool), wool.id);
        assert_eq!(9, wool.meta);
    }

    #[test]
    fn a_piston_reads_its_facing_and_extension_out_of_the_low_nibble() {
        assert_eq!(Side::Down, piston_facing(0));
        assert_eq!(Side::Up, piston_facing(1));
        assert_eq!(Side::North, piston_facing(2));
        assert_eq!(Side::South, piston_facing(3));
        assert_eq!(Side::West, piston_facing(4));
        assert_eq!(Side::East, piston_facing(5));

        assert!(!piston_extended(5));
        assert!(piston_extended(5 | piston_flag));
        assert_eq!(Side::East, piston_facing(5 | piston_flag));

        for side in Side::ALL {
            assert_eq!(side, piston_facing(piston_facing_value(side)));
        }
    }

    #[test]
    fn an_extended_piston_pulls_its_face_back_by_four_pixels() {
        let retracted = piston_base_bounds(piston_facing_value(Side::Up));
        assert_eq!(Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), retracted);

        let up = piston_base_bounds(piston_facing_value(Side::Up) | piston_flag);
        approx(12.0 / 16.0, up.max[1]);

        let down = piston_base_bounds(piston_facing_value(Side::Down) | piston_flag);
        approx(4.0 / 16.0, down.min[1]);

        let east = piston_base_bounds(piston_facing_value(Side::East) | piston_flag);
        approx(12.0 / 16.0, east.max[0]);
    }

    #[test]
    fn the_piston_head_plate_sits_at_the_end_it_faces() {
        let up = piston_head_plate_bounds(piston_facing_value(Side::Up));
        approx(12.0 / 16.0, up.min[1]);
        approx(1.0, up.max[1]);

        let down = piston_head_plate_bounds(piston_facing_value(Side::Down));
        approx(0.0, down.min[1]);
        approx(4.0 / 16.0, down.max[1]);

        let north = piston_head_plate_bounds(piston_facing_value(Side::North));
        approx(4.0 / 16.0, north.max[2]);
    }

    #[test]
    fn a_locked_chest_is_a_lit_chest_lookalike_that_never_opens() {
        assert_eq!(Material::Wood, Block::locked_chest.material());
        assert_eq!(0.0, Block::locked_chest.hardness());
        assert_eq!(StepSound::Wood, Block::locked_chest.step_sound());
        assert!(Block::locked_chest.is_opaque_cube());
        assert_eq!("Locked chest", Block::locked_chest.display_name(0));

        let open = locked_chest_textures(ChestRing::default());
        assert_eq!(chest_top_tile, open.get(Side::Up));
        assert_eq!(chest_top_tile, open.get(Side::Down));
        assert_eq!(chest_front_tile, open.get(Side::South));
        assert_eq!(chest_side_tile, open.get(Side::North));

        let walled_south = locked_chest_textures(ChestRing { south: Block::stone, ..Default::default() });
        assert_eq!(chest_front_tile, walled_south.get(Side::North));
        assert_eq!(chest_side_tile, walled_south.get(Side::South));

        let beside_a_chest = locked_chest_textures(ChestRing { west: Block::chest, ..Default::default() });
        assert_eq!(chest_front_tile, beside_a_chest.get(Side::East));
        assert_eq!(chest_side_tile, beside_a_chest.get(Side::South));
        assert_eq!(chest_side_tile, beside_a_chest.get(Side::West));
    }

    #[test]
    fn crops_step_through_eight_sprites_and_only_yield_wheat_when_ripe() {
        assert_eq!(Shape::Crops, Block::crops.shape());
        assert_eq!(88, crops_tile(0));
        assert_eq!(95, crops_tile(crops_ripe));
        assert_eq!(0.0, Block::crops.hardness());
        assert!(!Block::crops.is_opaque_cube());
        assert!(!Block::crops.has_collision());

        let mut rand = JavaRandom::new(1);
        assert!(Block::crops.drop(0, &mut rand).is_none());
        assert!(Block::crops.drop(6, &mut rand).is_none());
        assert_eq!(Id::Item(Item::wheat), Block::crops.drop(crops_ripe, &mut rand).unwrap().id);
    }

    #[test]
    fn a_crop_scatters_more_seeds_the_riper_it_is() {
        let mut out: [Stack; 3] = [stack(Id::Block(Block::air), 0); 3];
        let mut rand = JavaRandom::new(7);

        let mut unripe: usize = 0;
        let mut ripe: usize = 0;
        for _ in 0..400 {
            unripe += Block::crops.bonus_drops(0, &mut rand, &mut out).len();
        }
        for _ in 0..400 {
            ripe += Block::crops.bonus_drops(crops_ripe, &mut rand, &mut out).len();
        }

        assert!(ripe > unripe);
        assert_eq!(0, Block::stone.bonus_drops(crops_ripe, &mut rand, &mut out).len());

        for seed in Block::crops.bonus_drops(crops_ripe, &mut rand, &mut out) {
            assert_eq!(Id::Item(Item::seeds), seed.id);
            assert_eq!(1, seed.count);
        }
    }

    #[test]
    fn farmland_is_a_shaved_cube_that_darkens_when_watered_and_drops_plain_dirt() {
        assert_eq!(Material::Ground, Block::farmland.material());
        approx(15.0 / 16.0, Block::farmland.shape().height_scale());
        assert_eq!(0.6, Block::farmland.hardness());
        assert_eq!(StepSound::Gravel, Block::farmland.step_sound());
        assert!(!Block::farmland.is_opaque_cube());

        let dry = farmland_textures(0);
        assert_eq!(farmland_dry_tile, dry.get(Side::Up));
        assert_eq!(dirt_tile, dry.get(Side::North));
        assert_eq!(dirt_tile, dry.get(Side::Down));

        let wet = farmland_textures(7);
        assert_eq!(farmland_wet_tile, wet.get(Side::Up));
        assert_eq!(dirt_tile, wet.get(Side::North));

        let mut rand = JavaRandom::new(1);
        assert_eq!(Id::Block(Block::dirt), Block::farmland.drop(3, &mut rand).unwrap().id);
    }

    #[test]
    fn a_fence_is_a_wooden_post_whose_rails_reach_out_only_to_other_fences() {
        assert_eq!(Shape::Fence, Block::fence.shape());
        assert_eq!(4, Block::fence.face_textures().get(Side::Down));
        assert_eq!(2.0, Block::fence.hardness());
        assert_eq!(3.0, Block::fence.explosion_resistance());
        assert_eq!(StepSound::Wood, Block::fence.step_sound());
        assert!(Block::fence.is_flammable());
        assert!(!Block::fence.is_opaque_cube());
        assert!(!Block::fence.is_normal_cube());
        assert_eq!("Fence", Block::fence.display_name(0));

        let lone = fence_rail_bounds(true, true, false, false);
        approx(7.0 / 16.0, lone.min[0]);
        approx(9.0 / 16.0, lone.max[0]);
        approx(12.0 / 16.0, lone.min[1]);
        approx(15.0 / 16.0, lone.max[1]);

        let reaching = fence_rail_bounds(false, true, true, true);
        approx(0.0, reaching.min[0]);
        approx(1.0, reaching.max[0]);
        approx(6.0 / 16.0, reaching.min[1]);
        approx(9.0 / 16.0, reaching.max[1]);

        let across_z = fence_rail_bounds(true, false, true, false);
        approx(7.0 / 16.0, across_z.min[0]);
        approx(0.0, across_z.min[2]);
        approx(9.0 / 16.0, across_z.max[2]);

        assert_eq!(4, Block::fence.item_render_boxes().len());
    }

    #[test]
    fn a_ladder_is_a_thin_wooden_panel_pinned_to_the_wall_its_metadata_names() {
        assert_eq!(Shape::Ladder, Block::ladder.shape());
        assert_eq!(83, Block::ladder.face_textures().get(Side::Down));
        assert_eq!(0.4, Block::ladder.hardness());
        assert_eq!(StepSound::Wood, Block::ladder.step_sound());
        assert!(!Block::ladder.is_opaque_cube());
        assert!(!Block::ladder.is_normal_cube());
        assert_eq!("Ladder", Block::ladder.display_name(0));

        let against_south = ladder_bounds(2);
        approx(1.0 - 2.0 / 16.0, against_south.min[2]);
        approx(1.0, against_south.max[2]);

        let against_west = ladder_bounds(5);
        approx(0.0, against_west.min[0]);
        approx(2.0 / 16.0, against_west.max[0]);

        let mut rand = JavaRandom::new(1);
        assert_eq!(Id::Block(Block::ladder), Block::ladder.drop(2, &mut rand).unwrap().id);
    }

    #[test]
    fn a_cobweb_is_a_cross_rendered_hand_breakable_snag_that_drops_string() {
        assert_eq!(Shape::Cross, Block::web.shape());
        assert_eq!(11, Block::web.cross_tile(0));
        assert_eq!(4.0, Block::web.hardness());
        assert!(!Block::web.is_opaque_cube());
        assert!(!Block::web.has_collision());
        assert_eq!("Cobweb", Block::web.display_name(0));
        assert!(!Block::web.harvestable_with(None));
        assert!(Block::web.harvestable_with(Some(stack(Id::Item(Item::shears), 1))));

        let mut rand = JavaRandom::new(1);
        let dropped = Block::web.drop(0, &mut rand).unwrap();
        assert_eq!(Id::Item(Item::string), dropped.id);
        assert_eq!(1, dropped.count);
    }

    #[test]
    fn what_a_piston_can_shove_follows_the_material_mobility_the_original_gives_it() {
        assert_eq!(Mobility::Movable, Block::stone.mobility());
        assert_eq!(Mobility::Movable, Block::wool.mobility());
        assert_eq!(Mobility::Movable, Block::ice.mobility());
        assert_eq!(Mobility::Movable, Block::snow_block.mobility());

        assert_eq!(Mobility::Fragile, Block::torch.mobility());
        assert_eq!(Mobility::Fragile, Block::redstone_wire.mobility());
        assert_eq!(Mobility::Fragile, Block::rose.mobility());
        assert_eq!(Mobility::Fragile, Block::snow_layer.mobility());
        assert_eq!(Mobility::Fragile, Block::cactus.mobility());
        assert_eq!(Mobility::Fragile, Block::pumpkin.mobility());
        assert_eq!(Mobility::Fragile, Block::cake.mobility());
        assert_eq!(Mobility::Movable, Block::bed.mobility());
        assert_eq!(Mobility::Movable, Block::door_wood.mobility());
        assert_eq!(Mobility::Movable, Block::door_iron.mobility());
        assert_eq!(Mobility::Movable, Block::pressure_plate_stone.mobility());
        assert_eq!(Mobility::Movable, Block::pressure_plate_planks.mobility());
        assert_eq!(Mobility::Movable, Block::workbench.mobility());

        assert_eq!(Mobility::Immovable, Block::piston.mobility());
        assert_eq!(Mobility::Immovable, Block::piston_head.mobility());
        assert_eq!(Mobility::Immovable, Block::piston_moving.mobility());
    }

    #[test]
    fn a_piston_in_the_hand_shows_its_face_not_the_grass_tile_at_index_zero() {
        let plain = Block::piston.face_textures();
        assert_eq!(piston_top_tile, plain.get(Side::Up));
        assert_eq!(piston_back_tile, plain.get(Side::Down));
        assert_eq!(piston_side_tile, plain.get(Side::North));
        assert_eq!(piston_side_tile, plain.get(Side::East));

        let sticky = Block::piston_sticky.face_textures();
        assert_eq!(piston_top_sticky_tile, sticky.get(Side::Up));
        assert_eq!(piston_back_tile, sticky.get(Side::Down));
    }

    #[test]
    fn a_pistons_faces_take_the_turns_render_blocks_gives_them_mirrors_and_all() {
        let sides = [Side::Down, Side::Up, Side::North, Side::South, Side::West, Side::East];

        let expected = [
            [turn(0, false), turn(0, false), turn(2, false), turn(2, false), turn(2, false), turn(2, false)],
            [turn(0, false), turn(0, false), turn(0, false), turn(0, false), turn(0, false), turn(0, false)],
            [turn(0, false), turn(0, false), turn(0, false), turn(0, false), turn(3, false), turn(3, true)],
            [turn(2, false), turn(2, false), turn(0, false), turn(0, false), turn(1, false), turn(1, true)],
            [turn(3, false), turn(3, false), turn(3, true), turn(3, false), turn(0, false), turn(0, false)],
            [turn(1, false), turn(1, false), turn(1, true), turn(1, false), turn(0, false), turn(0, false)],
        ];

        for (f, facing) in sides.iter().enumerate() {
            for (n, face) in sides.iter().enumerate() {
                assert_eq!(expected[f][n], piston_side_turn(*facing, *face));
            }
        }
    }

    #[test]
    fn the_piston_face_shows_sticky_plain_or_the_drawn_back_inner_ring() {
        let plain = piston_base_textures(Block::piston, piston_facing_value(Side::Up));
        assert_eq!(piston_top_tile, plain.get(Side::Up));
        assert_eq!(piston_back_tile, plain.get(Side::Down));
        assert_eq!(piston_side_tile, plain.get(Side::North));

        let sticky = piston_base_textures(Block::piston_sticky, piston_facing_value(Side::Up));
        assert_eq!(piston_top_sticky_tile, sticky.get(Side::Up));

        let extended = piston_base_textures(Block::piston_sticky, piston_facing_value(Side::Up) | piston_flag);
        assert_eq!(piston_inner_tile, extended.get(Side::Up));

        let head = piston_head_textures(piston_facing_value(Side::Up));
        assert_eq!(piston_top_tile, head.get(Side::Up));
        assert_eq!(piston_top_tile, head.get(Side::Down));

        let sticky_head = piston_head_textures(piston_facing_value(Side::Up) | piston_flag);
        assert_eq!(piston_top_sticky_tile, sticky_head.get(Side::Up));
    }

    #[test]
    fn a_wall_torch_stands_in_the_quarter_of_the_block_its_wall_is_on() {
        let west = Block::torch.selection_bounds(1);
        assert_eq!(0.0, west.min[0]);
        approx(0.3, west.max[0]);
        approx(0.2, west.min[1]);
        approx(0.8, west.max[1]);

        let east = Block::torch.selection_bounds(2);
        approx(0.7, east.min[0]);
        assert_eq!(1.0, east.max[0]);

        let north = Block::torch.selection_bounds(3);
        assert_eq!(0.0, north.min[2]);
        approx(0.3, north.max[2]);

        let south = Block::torch.selection_bounds(4);
        approx(0.7, south.min[2]);
        assert_eq!(1.0, south.max[2]);
    }

    #[test]
    fn fire_stands_in_the_world_without_filling_it_and_leaves_nothing_behind() {
        let mut rand = JavaRandom::new(0);

        assert_eq!(Material::Fire, Block::fire.material());
        assert!(!Block::fire.is_opaque());
        assert!(!Block::fire.is_opaque_cube());
        assert!(!Block::fire.is_normal_cube());
        assert!(!Block::fire.material().is_solid());
        assert_eq!(0.0, Block::fire.hardness());
        assert_eq!(Mobility::Fragile, Block::fire.mobility());
        assert!(Block::fire.drop(0, &mut rand).is_none());
        assert_eq!(Shape::Fire, Block::fire.shape());
        assert_eq!(31, Block::fire.face_textures().get(Side::Down));
        assert_eq!("Fire", Block::fire.display_name(0));
    }

    #[test]
    fn only_air_liquids_and_snow_give_way_to_a_block_placed_on_top_of_them() {
        assert!(Block::air.is_replaceable());
        assert!(Block::stationary_water.is_replaceable());
        assert!(Block::flowing_water.is_replaceable());
        assert!(Block::flowing_lava.is_replaceable());
        assert!(Block::snow_layer.is_replaceable());

        assert!(!Block::torch.is_replaceable());
        assert!(!Block::stone.is_replaceable());
        assert!(!Block::tall_grass.is_replaceable());
        assert!(!Block::rose.is_replaceable());
    }

    #[test]
    fn a_closed_door_fills_the_three_sixteenths_strip_on_the_side_it_was_hung() {
        let north = Block::door_wood.selection_bounds(1);
        assert_eq!(0.0, north.min[2]);
        approx(door_thickness, north.max[2]);
        assert_eq!(1.0, north.max[0]);
        assert_eq!(1.0, north.max[1]);

        let east = Block::door_wood.selection_bounds(2);
        approx(1.0 - door_thickness, east.min[0]);
        assert_eq!(1.0, east.max[0]);

        let south = Block::door_wood.selection_bounds(3);
        approx(1.0 - door_thickness, south.min[2]);

        let west = Block::door_wood.selection_bounds(0);
        approx(door_thickness, west.max[0]);
    }

    #[test]
    fn the_two_faces_of_a_door_mirror_each_other() {
        let north = door_face_tile(Block::door_wood, Side::North, 1);
        let south = door_face_tile(Block::door_wood, Side::South, 1);
        assert_eq!(north.tile, south.tile);
        assert!(north.mirrored != south.mirrored);

        let west = door_face_tile(Block::door_wood, Side::West, 2);
        let east = door_face_tile(Block::door_wood, Side::East, 2);
        assert_eq!(west.tile, east.tile);
        assert!(west.mirrored != east.mirrored);
    }

    #[test]
    fn only_the_lower_half_of_a_door_drops_the_item_and_iron_needs_a_pickaxe() {
        let mut rand = JavaRandom::new(0);
        let dropped = Block::door_wood.drop(1, &mut rand).unwrap();
        assert_eq!(Id::Item(Item::door_wood), dropped.id);
        assert_eq!(1, dropped.count);
        assert_eq!(None, Block::door_wood.drop(1 | door_top_bit, &mut rand));

        assert_eq!(Id::Item(Item::door_iron), Block::door_iron.drop(1, &mut rand).unwrap().id);
        assert_eq!(None, Block::door_iron.drop(1 | door_top_bit, &mut rand));

        let pickaxe = stack(Id::Item(Item::pickaxe_wood), 1);
        assert!(Block::door_wood.harvestable_with(None));
        assert!(!Block::door_iron.harvestable_with(None));
        assert!(Block::door_iron.harvestable_with(Some(pickaxe)));
    }

    #[test]
    fn a_slabs_metadata_picks_which_block_it_was_cut_from() {
        let stone = slab_textures(slab_stone);
        assert_eq!(6, stone.get(Side::Up));
        assert_eq!(6, stone.get(Side::Down));
        assert_eq!(5, stone.get(Side::North));

        let sand = slab_textures(slab_sandstone);
        assert_eq!(176, sand.get(Side::Up));
        assert_eq!(208, sand.get(Side::Down));
        assert_eq!(192, sand.get(Side::East));

        assert_eq!(uniform(4), slab_textures(slab_wood));
        assert_eq!(uniform(16), slab_textures(slab_cobblestone));

        for meta in 4..16u8 {
            assert_eq!(stone, slab_textures(meta));
        }
    }

    #[test]
    fn a_single_slab_is_the_bottom_half_of_its_block_a_double_slab_the_whole_of_it() {
        let half = Block::slab.selection_bounds(0);
        assert_eq!([0.0f32, 0.0, 0.0], half.min);
        assert_eq!([1.0f32, 0.5, 1.0], half.max);

        let whole = Block::slab_double.selection_bounds(0);
        assert_eq!([1.0f32, 1.0, 1.0], whole.max);

        assert!(!Block::slab.is_opaque_cube());
        assert!(Block::slab_double.is_opaque_cube());
        assert!(Block::slab.is_solid() && Block::slab_double.is_solid());
    }

    #[test]
    fn a_slab_always_draws_its_top_face_even_buried() {
        for id in [Block::slab, Block::slab_double] {
            assert!(id.should_render_face(Block::stone, Side::Up, true));
            assert!(id.should_render_face(id, Side::Up, true));

            assert!(!id.should_render_face(Block::stone, Side::Down, true));
            assert!(id.should_render_face(Block::air, Side::Down, true));
        }

        assert!(Block::slab.should_render_face(Block::slab, Side::Down, true));
        assert!(!Block::slab_double.should_render_face(Block::slab_double, Side::Down, true));
    }

    #[test]
    fn a_double_slab_drops_two_single_slabs_both_keeping_the_metadata() {
        let mut rand = JavaRandom::new(0);
        for meta in [slab_stone, slab_sandstone, slab_wood, slab_cobblestone] {
            let single = Block::slab.drop(meta, &mut rand).unwrap();
            assert_eq!(Id::Block(Block::slab), single.id);
            assert_eq!(1, single.count);
            assert_eq!(meta as u16, single.meta);

            let double = Block::slab_double.drop(meta, &mut rand).unwrap();
            assert_eq!(Id::Block(Block::slab), double.id);
            assert_eq!(2, double.count);
            assert_eq!(meta as u16, double.meta);
        }
    }

    #[test]
    fn a_stair_splits_into_a_half_height_tread_and_a_full_height_back() {
        for facing in 0..4u8 {
            let boxes = stairs_boxes(facing);
            let mut half_count: usize = 0;
            for b in boxes {
                assert_eq!(0.0, b.min[1]);
                if b.max[1] == 0.5 {
                    half_count += 1;
                } else {
                    assert_eq!(1.0, b.max[1]);
                }

                let width = (b.max[0] - b.min[0]) * (b.max[2] - b.min[2]);
                approx(0.5, width);
            }
            assert_eq!(1, half_count);
        }
    }

    #[test]
    fn the_two_halves_of_a_stair_meet_without_a_gap_or_an_overlap() {
        for facing in 0..4u8 {
            let boxes = stairs_boxes(facing);
            let split_axis: usize = if facing < 2 { 0 } else { 2 };
            let low = if boxes[0].min[split_axis] == 0.0 { boxes[0] } else { boxes[1] };
            let high = if boxes[0].min[split_axis] == 0.0 { boxes[1] } else { boxes[0] };
            assert_eq!(0.5, low.max[split_axis]);
            assert_eq!(0.5, high.min[split_axis]);
            assert_eq!(1.0, high.max[split_axis]);
        }
    }

    #[test]
    fn a_stairs_tall_half_turns_away_from_the_player_who_placed_it() {
        assert_eq!(2, stairs_facing_from_yaw(0.0));
        assert_eq!(1, stairs_facing_from_yaw(90.0));
        assert_eq!(3, stairs_facing_from_yaw(180.0));
        assert_eq!(0, stairs_facing_from_yaw(270.0));
        assert_eq!(0, stairs_facing_from_yaw(-90.0));
        assert_eq!(2, stairs_facing_from_yaw(-720.0));

        let facing_north = stairs_boxes(stairs_facing_from_yaw(0.0));
        assert_eq!(1.0, facing_north[1].max[1]);
        assert_eq!(0.5, facing_north[1].min[2]);
    }

    #[test]
    fn a_stair_keeps_its_neighbours_faces_and_is_selected_as_a_whole_block() {
        for id in [Block::stairs_wood, Block::stairs_cobblestone] {
            assert!(id.is_stairs());
            assert!(id.is_solid());
            assert!(!id.is_opaque_cube());
            assert!(Block::stone.should_render_face(id, Side::North, true));

            let cube = Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
            assert_eq!(cube, id.selection_bounds(0));
            assert_eq!(cube, id.selection_bounds(3));
        }
        assert!(!Block::planks.is_stairs());
    }

    #[test]
    fn a_shut_trapdoor_is_the_bottom_three_sixteenths_of_its_block() {
        let shut = Block::trapdoor.selection_bounds(0);
        assert_eq!([0.0f32, 0.0, 0.0], shut.min);
        assert_eq!(1.0, shut.max[0]);
        approx(trapdoor_thickness, shut.max[1]);
        assert_eq!(1.0, shut.max[2]);

        for facing in 0..4u8 {
            assert_eq!(shut, Block::trapdoor.selection_bounds(facing));
        }
    }

    #[test]
    fn an_open_trapdoor_stands_up_against_the_wall_that_holds_it() {
        let open = trapdoor_open_bit;

        let south = Block::trapdoor.selection_bounds(open);
        approx(1.0 - trapdoor_thickness, south.min[2]);
        assert_eq!(1.0, south.max[1]);

        let north = Block::trapdoor.selection_bounds(open + 1);
        approx(trapdoor_thickness, north.max[2]);

        let east = Block::trapdoor.selection_bounds(open + 2);
        approx(1.0 - trapdoor_thickness, east.min[0]);

        let west = Block::trapdoor.selection_bounds(open + 3);
        approx(trapdoor_thickness, west.max[0]);
    }

    #[test]
    fn a_trapdoor_is_wood_that_drops_itself_with_its_swing_forgotten() {
        let mut rand = JavaRandom::new(0);
        let dropped = Block::trapdoor.drop(2 | trapdoor_open_bit, &mut rand).unwrap();
        assert_eq!(Id::Block(Block::trapdoor), dropped.id);
        assert_eq!(0, dropped.meta);

        assert_eq!(Material::Wood, Block::trapdoor.material());
        assert!(Block::trapdoor.harvestable_with(None));
        assert!(Block::trapdoor.is_trapdoor());
        assert!(!Block::trapdoor.is_opaque_cube());
        assert_eq!(84, Block::trapdoor.face_textures().get(Side::Down));
        assert_eq!("Trapdoor", Block::trapdoor.display_name(0));
    }

    #[test]
    fn a_full_cube_is_the_default_model_when_held_dropped_or_drawn_in_a_slot() {
        let cube = Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        for id in [Block::stone, Block::snow_layer, Block::door_wood, Block::cactus, Block::torch] {
            assert_eq!(&[cube][..], id.item_render_boxes());
        }

        let plate = Block::trapdoor.item_render_boxes()[0];
        assert_eq!([0.0f32, 0.0], [plate.min[0], plate.min[2]]);
        assert_eq!([1.0f32, 1.0], [plate.max[0], plate.max[2]]);
        approx(trapdoor_thickness, plate.max[1] - plate.min[1]);
        approx(0.5, (plate.max[1] + plate.min[1]) / 2.0);
    }

    #[test]
    fn each_wool_colour_is_named_by_its_inverted_metadata_as_item_cloth_does() {
        let expected = [
            "Wool",
            "Orange Wool",
            "Magenta Wool",
            "Light Blue Wool",
            "Yellow Wool",
            "Lime Wool",
            "Pink Wool",
            "Gray Wool",
            "Light Gray Wool",
            "Cyan Wool",
            "Purple Wool",
            "Blue Wool",
            "Brown Wool",
            "Green Wool",
            "Red Wool",
            "Black Wool",
        ];
        for (meta, name) in expected.iter().enumerate() {
            assert_eq!(*name, Block::wool.display_name(meta as u8));
        }
    }

    #[test]
    fn a_cake_is_eaten_away_from_its_west_face_a_slice_at_a_time() {
        let whole = Block::cake.selection_bounds(0);
        assert_eq!(1.0 / 16.0, whole.min[0]);
        assert_eq!(3.0 / 16.0, Block::cake.selection_bounds(1).min[0]);
        assert_eq!(11.0 / 16.0, Block::cake.selection_bounds(5).min[0]);

        for meta in 0..cake_slices {
            let bounds = Block::cake.selection_bounds(meta as u8);
            assert_eq!(whole.min[1], bounds.min[1]);
            assert_eq!(whole.max, bounds.max);
            assert_eq!(1.0 / 16.0, bounds.min[2]);
        }
    }

    #[test]
    fn an_uncut_cake_shows_its_whole_side_a_cut_one_its_filling_to_the_west() {
        let whole = cake_textures(0);
        assert_eq!(121, whole.get(Side::Up));
        assert_eq!(124, whole.get(Side::Down));
        for side in [Side::North, Side::South, Side::West, Side::East] {
            assert_eq!(122, whole.get(side));
        }

        let cut = cake_textures(1);
        assert_eq!(123, cut.get(Side::West));
        for side in [Side::North, Side::South, Side::East] {
            assert_eq!(122, cut.get(side));
        }
        assert_eq!(whole.get(Side::Up), cut.get(Side::Up));
        assert_eq!(whole.get(Side::Down), cut.get(Side::Down));
    }

    #[test]
    fn the_beds_metadata_carries_a_facing_an_occupied_flag_and_which_end_it_is() {
        assert_eq!(0, bed_facing(0));
        assert_eq!(3, bed_facing(3));
        assert_eq!(1, bed_facing(1 + bed_pillow_bit));

        assert!(!bed_is_pillow(2));
        assert!(bed_is_pillow(2 + bed_pillow_bit));

        assert!(!bed_is_occupied(2));
        assert!(bed_is_occupied(bed_occupied(2, true)));
        assert!(!bed_is_occupied(bed_occupied(2 + bed_occupied_bit, false)));
        assert_eq!(2, bed_facing(bed_occupied(2, true)));
    }

    #[test]
    fn a_sign_is_climbed_through_not_walked_into_and_drops_itself_when_broken() {
        let mut rand = JavaRandom::new(1);
        assert!(!Block::sign_post.has_collision());
        assert!(!Block::wall_sign.has_collision());
        assert!(Block::planks.has_collision());
        assert!(Block::sign_post.material().is_solid());

        assert_eq!(Id::Item(Item::sign), Block::sign_post.drop(0, &mut rand).unwrap().id);
        assert_eq!(Id::Item(Item::sign), Block::wall_sign.drop(3, &mut rand).unwrap().id);
        assert!(!Block::sign_post.is_opaque_cube());
    }

    #[test]
    fn a_wall_sign_is_a_thin_plate_on_the_face_it_hangs_from() {
        let north = Block::wall_sign.selection_bounds(2);
        assert_eq!(1.0 - 2.0 / 16.0, north.min[2]);
        assert_eq!(9.0 / 32.0, north.min[1]);
        assert_eq!(25.0 / 32.0, north.max[1]);

        let west = Block::wall_sign.selection_bounds(5);
        assert_eq!(2.0 / 16.0, west.max[0]);

        let post = Block::sign_post.selection_bounds(0);
        assert_eq!(0.25, post.min[0]);
        assert_eq!(0.75, post.max[2]);
        assert_eq!(1.0, post.max[1]);
    }

    #[test]
    fn every_constant_block_fact_reaches_its_caller_through_the_registry_table() {
        assert_eq!(Material::Rock, Block::stone.material());
        assert_eq!(1.5, Block::stone.hardness());
        assert_eq!(1, Block::stone.face_textures().get(Side::Up));
        assert_eq!(Shape::Cross, Block::rose.shape());
        assert_eq!(0.5, Block::slab.shape().height_scale());
        assert_eq!(5, Block::stationary_water.tick_rate());
        assert_eq!(3, Block::sand.tick_rate());
        assert_eq!(1.0 / 16.0, Block::cactus.side_inset());
        assert!(!Block::glass.is_opaque_cube());
        assert!(Block::glass.is_breakable());
        assert!(Block::stationary_water.is_translucent());
        assert!(Block::gravel.is_falling());
        assert!(Block::piston_sticky.is_piston_base());
        assert!(Block::snow_layer.is_replaceable());
        assert_eq!("Obsidian", Block::obsidian.display_name(0));
        assert_eq!(2, Block::stairs_wood.item_render_boxes().len());
    }

    #[test]
    fn explosion_resistance_follows_the_hardness_unless_the_block_set_one_of_its_own() {
        assert_eq!(0.5, Block::dirt.explosion_resistance());
        assert_eq!(2.0, Block::log.explosion_resistance());
        assert_eq!(6.0, Block::stone.explosion_resistance());
        assert_eq!(6.0, Block::cobblestone.explosion_resistance());
        assert_eq!(3.0, Block::planks.explosion_resistance());
        assert_eq!(1200.0, Block::obsidian.explosion_resistance());
        assert_eq!(3600000.0, Block::bedrock.explosion_resistance());

        assert_eq!(0.0, Block::portal.explosion_resistance());
        assert_eq!(0.0, Block::piston_moving.explosion_resistance());
    }

    #[test]
    fn registering_over_an_unclaimed_id_changes_what_every_caller_sees() {
        let _guard = registry_guard();
        let custom = Block::from_id(101);
        let restore = custom.def();

        custom.register(Def {
            name: "Rose Quartz",
            material: Material::Glass,
            shape: Shape::Partial(0.25),
            face_textures: uniform(9),
            hardness: 2.5,
            opaque_cube: false,
            translucent: true,
            ..Def::default()
        });

        assert_eq!("Rose Quartz", custom.display_name(0));
        assert_eq!(0.25, custom.height_scale());
        assert_eq!(9, custom.face_textures().get(Side::North));
        assert!(custom.is_translucent());
        assert!(!custom.is_opaque_cube());
        assert!(!custom.is_normal_cube());
        assert!(custom.is_solid());
        assert_eq!(1.0 / 2.5 / 30.0, custom.strength(None, 1.0));

        custom.register(restore);
    }

    #[test]
    fn registry_keys_come_straight_off_the_enum_tags_so_they_cannot_drift() {
        assert_eq!("stone", Block::stone.def().key);
        assert_eq!("torch_redstone_on", Block::torch_redstone_on.def().key);
        assert_eq!(Block::obsidian, Block::from_key("obsidian").unwrap());
        assert!(Block::from_key("nothing_of_the_sort").is_none());
        assert!(Block::from_key("").is_none());

        assert!(Block::stone.is_vanilla());
        assert!(!Block::from_id(200).is_vanilla());
        assert!(!Block::from_id(97).is_vanilla());
    }

    fn quartz_drop(_: Block, meta: u8, _: &mut JavaRandom) -> Option<Stack> {
        Some(Stack { id: Id::Item(Item::diamond), count: 1, meta: meta as u16 })
    }

    fn quartz_bounds(_: Block, meta: u8) -> Bounds {
        let height: f32 = meta as f32 / 16.0;
        Bounds::new([0.0, 0.0, 0.0], [1.0, height, 1.0])
    }

    fn quartz_sprite(_: Block, meta: u8) -> u8 {
        40 + meta
    }

    fn quartz_name(_: Block, meta: u8) -> &'static str {
        if meta == 0 { "Rose Quartz" } else { "Cracked Rose Quartz" }
    }

    #[test]
    fn a_registered_blocks_metadata_hooks_answer_in_place_of_the_vanilla_switch() {
        let _guard = registry_guard();
        let _reset = RegistryReset;
        let mut rand = JavaRandom::new(0);

        let custom = Block::from_id(200);
        custom.register(Def {
            key: "rosebed:quartz",
            name: "Rose Quartz",
            drop: Some(quartz_drop),
            selection_bounds: Some(quartz_bounds),
            cross_tile: Some(quartz_sprite),
            display_name: Some(quartz_name),
            ..Def::default()
        });

        assert_eq!(Id::Item(Item::diamond), custom.drop(3, &mut rand).unwrap().id);
        assert_eq!(3, custom.drop(3, &mut rand).unwrap().meta);
        approx(0.5, custom.selection_bounds(8).max[1]);
        assert_eq!(42, custom.cross_tile(2));
        assert_eq!("Cracked Rose Quartz", custom.display_name(1));
        assert_eq!("Rose Quartz", custom.display_name(0));
    }

    #[test]
    fn a_registered_sprite_with_no_tile_hook_draws_its_own_texture_not_tile_zero() {
        let _guard = registry_guard();
        let _reset = RegistryReset;

        let custom = Block::from_id(201);
        custom.register(Def {
            key: "rosebed:fern",
            shape: Shape::Cross,
            face_textures: uniform(77),
            ..Def::default()
        });

        assert_eq!(77, custom.cross_tile(0));
        assert_eq!(77, custom.particle_tile(0));
        assert_eq!(Some(77), custom.flat_item_tile(0));
    }

    #[test]
    fn a_portal_cannot_be_broken_dropped_walked_into_or_seen_through_as_a_solid() {
        let mut rand = JavaRandom::new(0);

        assert_eq!(Material::Portal, Block::portal.material());
        assert!(Block::portal.is_unbreakable());
        assert!(!Block::portal.has_collision());
        assert!(!Block::portal.is_opaque());
        assert!(!Block::portal.is_opaque_cube());
        assert!(Block::portal.is_translucent());
        assert!(Block::portal.drop(0, &mut rand).is_none());
        assert_eq!("Portal", Block::portal.display_name(0));
    }

    #[test]
    fn a_portal_is_a_thin_sheet_across_whichever_axis_its_neighbours_run_along() {
        let across_z = portal_bounds(false);
        assert_eq!(0.5 - portal_thickness, across_z.min[0]);
        assert_eq!(0.5 + portal_thickness, across_z.max[0]);
        assert_eq!(0.0, across_z.min[2]);
        assert_eq!(1.0, across_z.max[2]);

        let across_x = portal_bounds(true);
        assert_eq!(0.0, across_x.min[0]);
        assert_eq!(1.0, across_x.max[0]);
        assert_eq!(0.5 - portal_thickness, across_x.min[2]);
        assert_eq!(0.5 + portal_thickness, across_x.max[2]);

        for shape in [across_x, across_z] {
            assert_eq!(0.0, shape.min[1]);
            assert_eq!(1.0, shape.max[1]);
        }
    }
}

