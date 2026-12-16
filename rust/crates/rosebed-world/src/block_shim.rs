//! PORT-STUB: stands in for `src/world/block.zig`.
//!
//! Only the surface `World.zig` (and the tests carried over from it) uses is
//! extracted from the real file: the `Block` id space with its named variants,
//! `Material`, `Side`, `Stack`/`Id`, the mutable `Def` registry with the
//! `on_tick` / `on_random_tick` / `on_neighbor_change` hooks, and the handful of
//! helpers (`isRail`, `dispenserStep`). Texture, bounds, drop and item-render
//! data are not needed by `World.zig` and are omitted.

#![allow(non_upper_case_globals)]

use std::sync::{LazyLock, Mutex};

use rosebed_core::world::block_pos::BlockPos;

use crate::item_shim::Item;
use crate::world::World;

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

    pub fn from_u8(value: u8) -> Side {
        match value {
            0 => Side::Down,
            1 => Side::Up,
            2 => Side::North,
            3 => Side::South,
            4 => Side::West,
            _ => Side::East,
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
            Material::Air
                | Material::Fire
                | Material::Portal
                | Material::Plants
                | Material::Snow
                | Material::Circuits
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
}

// ---------------------------------------------------------------------------
// Block
// ---------------------------------------------------------------------------

/// `enum(u8)` with a `_` fallback: every backing id is valid.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
pub struct Block(pub u8);

impl Block {
    pub const air: Block = Block(0);
    pub const stone: Block = Block(1);
    pub const grass: Block = Block(2);
    pub const dirt: Block = Block(3);
    pub const cobblestone: Block = Block(4);
    pub const planks: Block = Block(5);
    pub const sapling: Block = Block(6);
    pub const bedrock: Block = Block(7);
    pub const flowing_water: Block = Block(8);
    pub const stationary_water: Block = Block(9);
    pub const flowing_lava: Block = Block(10);
    pub const stationary_lava: Block = Block(11);
    pub const sand: Block = Block(12);
    pub const gravel: Block = Block(13);
    pub const log: Block = Block(17);
    pub const leaves: Block = Block(18);
    pub const glass: Block = Block(20);
    pub const dispenser: Block = Block(23);
    pub const note_block: Block = Block(25);
    pub const bed: Block = Block(26);
    pub const rail_powered: Block = Block(27);
    pub const rail_detector: Block = Block(28);
    pub const piston_sticky: Block = Block(29);
    pub const web: Block = Block(30);
    pub const piston: Block = Block(33);
    pub const piston_head: Block = Block(34);
    pub const wool: Block = Block(35);
    pub const piston_moving: Block = Block(36);
    pub const slab: Block = Block(44);
    pub const tnt: Block = Block(46);
    pub const obsidian: Block = Block(49);
    pub const torch: Block = Block(50);
    pub const fire: Block = Block(51);
    pub const mob_spawner: Block = Block(52);
    pub const stairs_wood: Block = Block(53);
    pub const chest: Block = Block(54);
    pub const redstone_wire: Block = Block(55);
    pub const crops: Block = Block(59);
    pub const farmland: Block = Block(60);
    pub const furnace: Block = Block(61);
    pub const burning_furnace: Block = Block(62);
    pub const sign_post: Block = Block(63);
    pub const door_wood: Block = Block(64);
    pub const ladder: Block = Block(65);
    pub const rail: Block = Block(66);
    pub const stairs_cobblestone: Block = Block(67);
    pub const wall_sign: Block = Block(68);
    pub const lever: Block = Block(69);
    pub const pressure_plate_stone: Block = Block(70);
    pub const pressure_plate_planks: Block = Block(72);
    pub const ore_redstone_glowing: Block = Block(74);
    pub const torch_redstone_off: Block = Block(75);
    pub const torch_redstone_on: Block = Block(76);
    pub const button: Block = Block(77);
    pub const snow_layer: Block = Block(78);
    pub const ice: Block = Block(79);
    pub const cactus: Block = Block(81);
    pub const jukebox: Block = Block(84);
    pub const pumpkin: Block = Block(86);
    pub const netherrack: Block = Block(87);
    pub const glowstone: Block = Block(89);
    pub const portal: Block = Block(90);
    pub const cake: Block = Block(92);
    pub const repeater_off: Block = Block(93);
    pub const repeater_on: Block = Block(94);
    pub const locked_chest: Block = Block(95);
    pub const trapdoor: Block = Block(96);

    pub fn from_u8(value: u8) -> Block {
        Block(value)
    }

    pub fn numeric(self) -> u8 {
        self.0
    }

    pub fn def(self) -> Def {
        DEFS.lock().unwrap()[self.0 as usize]
    }

    pub fn register(self, definition: Def) {
        DEFS.lock().unwrap()[self.0 as usize] = definition;
    }

    pub fn reset_registry() {
        *DEFS.lock().unwrap() = std::array::from_fn(vanilla_def);
    }

    pub fn material(self) -> Material {
        vanilla_material(self)
    }

    pub fn is_liquid(self) -> bool {
        self.material().is_liquid()
    }

    pub fn is_solid(self) -> bool {
        self.material().is_solid()
    }

    pub fn is_opaque(self) -> bool {
        self.material().blocks_grass()
    }

    pub fn is_opaque_cube(self) -> bool {
        vanilla_opaque_cube(self)
    }

    pub fn is_normal_cube(self) -> bool {
        self.material().builds_normal_cube() && self.shape_is_cube()
    }

    pub fn tick_rate(self) -> u32 {
        vanilla_tick_rate(self)
    }

    pub fn is_falling(self) -> bool {
        vanilla_falling(self)
    }

    pub fn can_fall_into(self) -> bool {
        self == Block::air || self.is_liquid()
    }

    /// `block.zig`'s `vanillaShape() == .cube`, reduced to a yes/no.
    pub fn shape_is_cube(self) -> bool {
        !matches!(
            self.0,
            // cross / fire / portal / torch / wire / rail / lever / button /
            // plate / ladder / fence / crops / farmland / repeater / door /
            // trapdoor / bed / sign / stairs / cake / snow_layer / slab /
            // piston family
            6 | 30 | 31 | 32 | 37 | 38 | 39 | 40 | 83 | 51 | 90 | 50 | 75 | 76 | 55 | 66
                | 27 | 28 | 69 | 77 | 70 | 72 | 65 | 85 | 59 | 60 | 93 | 94 | 64 | 71 | 96
                | 26 | 63 | 68 | 53 | 67 | 92 | 78 | 44 | 33 | 29 | 34 | 36
        )
    }
}

fn vanilla_material(id: Block) -> Material {
    match id.0 {
        0 => Material::Air,
        51 => Material::Fire,
        90 => Material::Portal,
        8 | 9 => Material::Water,
        10 | 11 => Material::Lava,
        2 => Material::Grass,
        3 => Material::Ground,
        12 | 13 | 88 => Material::Sand,
        5 | 17 | 25 | 47 | 54 | 58 | 63 | 64 | 68 | 84 | 95 | 72 => Material::Wood,
        18 => Material::Leaves,
        19 => Material::Sponge,
        35 | 26 => Material::Cloth,
        20 => Material::Glass,
        46 => Material::Tnt,
        78 => Material::Snow,
        80 => Material::BuiltSnow,
        79 => Material::Ice,
        82 => Material::Clay,
        86 | 91 => Material::Pumpkin,
        81 => Material::Cactus,
        50 | 55 | 69 | 75 | 76 | 77 | 93 | 94 | 27 | 28 | 65 | 66 => Material::Circuits,
        92 => Material::Cake,
        33 | 29 | 34 | 36 => Material::Piston,
        30 => Material::Web,
        _ => Material::Rock,
    }
}

fn vanilla_opaque_cube(id: Block) -> bool {
    if matches!(
        id.0,
        // leaves, glass, ice, cactus, doors, trapdoor, cake, bed, mob_spawner,
        // signs, web, ladder, fence, crops, farmland, stairs, slab, plates,
        // piston family
        18 | 20 | 79 | 81 | 64 | 71 | 96 | 92 | 26 | 52 | 63 | 68 | 30 | 65 | 85 | 59
            | 60 | 53 | 67 | 44 | 70 | 72 | 33 | 29 | 34 | 36
    ) {
        return false;
    }
    let material = vanilla_material(id);
    material.blocks_grass() && !material.is_liquid()
}

fn vanilla_tick_rate(id: Block) -> u32 {
    if vanilla_falling(id) {
        return 3;
    }
    match id.0 {
        75 | 76 => 2,
        23 => 4,
        28 => 20,
        77 | 70 | 72 => 20,
        74 => 30,
        _ => match vanilla_material(id) {
            Material::Water => 5,
            Material::Lava => 30,
            _ => 0,
        },
    }
}

fn vanilla_falling(id: Block) -> bool {
    id == Block::sand || id == Block::gravel
}

pub fn is_rail(id: Block) -> bool {
    id == Block::rail || id == Block::rail_powered || id == Block::rail_detector
}

pub fn dispenser_step(metadata: u8) -> [i32; 2] {
    match metadata {
        3 => [0, 1],  // Side.south
        2 => [0, -1], // Side.north
        5 => [1, 0],  // Side.east
        _ => [-1, 0],
    }
}

// ---------------------------------------------------------------------------
// Stack / Id
// ---------------------------------------------------------------------------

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
            Id::Block(id) => id.0 as i16,
            Id::Item(id) => id.0 as i16,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub fn new(id: Id, count: u8) -> Stack {
        Stack {
            id,
            count,
            meta: 0,
        }
    }

    pub fn block_meta(self) -> u8 {
        (self.meta & 0xF) as u8
    }
}

// ---------------------------------------------------------------------------
// Def registry
// ---------------------------------------------------------------------------

pub type TickHook = fn(&mut World, BlockPos, Block);
pub type ActivatedHook = fn(&mut World, BlockPos, Block) -> bool;

#[derive(Clone, Copy)]
pub struct Def {
    pub key: &'static str,
    pub name: &'static str,
    pub on_tick: Option<TickHook>,
    pub on_random_tick: Option<TickHook>,
    pub on_neighbor_change: Option<TickHook>,
    pub on_activated: Option<ActivatedHook>,
}

impl Default for Def {
    fn default() -> Self {
        Def {
            key: "",
            name: "",
            on_tick: None,
            on_random_tick: None,
            on_neighbor_change: None,
            on_activated: None,
        }
    }
}

static DEFS: LazyLock<Mutex<[Def; 256]>> =
    LazyLock::new(|| Mutex::new(std::array::from_fn(vanilla_def)));

fn vanilla_def(id: usize) -> Def {
    Def {
        on_random_tick: if id == Block::locked_chest.0 as usize {
            Some(rot_away)
        } else {
            None
        },
        ..Def::default()
    }
}

fn rot_away(world: &mut World, pos: BlockPos, _: Block) {
    world.set_block_with_notify(pos, Block::air);
}
