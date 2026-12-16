//! PORT-STUB: stands in for `src/world/block.zig`.
//!
//! Only the surface `block_update.zig` (and the tests carried over from it)
//! uses is extracted from the real file: the `Block` id space with the named
//! variants it mentions, `Material`, `Side`, `Stack`/`Id`, the mutable `Def`
//! hooks, the door/trapdoor/bed/slab/rail metadata helpers and the drop-table
//! entries the ported tests can reach. Textures, face bounds beyond the door,
//! display names, step sounds and item render boxes are omitted.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::JavaRandom;

use crate::shims::item::Item;
use crate::shims::world::World;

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
// Bounds
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

const full_cube_bounds: Bounds = Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 1.0, 1.0],
};

// ---------------------------------------------------------------------------
// Block
// ---------------------------------------------------------------------------

/// `enum(u8)` with a `_` fallback: every backing id is valid.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
pub struct Block(pub u8);

impl Block {
    // Backing values from the `Block = enum(u8)` in `block.zig`.
    pub const air: Block = Block(0);
    pub const stone: Block = Block(1);
    pub const grass: Block = Block(2);
    pub const dirt: Block = Block(3);
    pub const cobblestone: Block = Block(4);
    pub const sapling: Block = Block(6);
    pub const flowing_water: Block = Block(8);
    pub const stationary_water: Block = Block(9);
    pub const flowing_lava: Block = Block(10);
    pub const stationary_lava: Block = Block(11);
    pub const sand: Block = Block(12);
    pub const gravel: Block = Block(13);
    pub const glass: Block = Block(20);
    pub const bed: Block = Block(26);
    pub const rail_powered: Block = Block(27);
    pub const rail_detector: Block = Block(28);
    pub const tall_grass: Block = Block(31);
    pub const dead_bush: Block = Block(32);
    pub const dandelion: Block = Block(37);
    pub const rose: Block = Block(38);
    pub const mushroom_brown: Block = Block(39);
    pub const mushroom_red: Block = Block(40);
    pub const slab_double: Block = Block(43);
    pub const slab: Block = Block(44);
    pub const obsidian: Block = Block(49);
    pub const torch: Block = Block(50);
    pub const fire: Block = Block(51);
    pub const mob_spawner: Block = Block(52);
    pub const stairs_wood: Block = Block(53);
    pub const redstone_wire: Block = Block(55);
    pub const crops: Block = Block(59);
    pub const farmland: Block = Block(60);
    pub const sign_post: Block = Block(63);
    pub const door_wood: Block = Block(64);
    pub const ladder: Block = Block(65);
    pub const rail: Block = Block(66);
    pub const stairs_cobblestone: Block = Block(67);
    pub const wall_sign: Block = Block(68);
    pub const lever: Block = Block(69);
    pub const pressure_plate_stone: Block = Block(70);
    pub const door_iron: Block = Block(71);
    pub const pressure_plate_planks: Block = Block(72);
    pub const torch_redstone_off: Block = Block(75);
    pub const torch_redstone_on: Block = Block(76);
    pub const button: Block = Block(77);
    pub const snow_layer: Block = Block(78);
    pub const ice: Block = Block(79);
    pub const cactus: Block = Block(81);
    pub const reed: Block = Block(83);
    pub const fence: Block = Block(85);
    pub const portal: Block = Block(90);
    pub const cake: Block = Block(92);
    pub const repeater_off: Block = Block(93);
    pub const repeater_on: Block = Block(94);
    pub const trapdoor: Block = Block(96);

    pub fn from_u8(value: u8) -> Block {
        Block(value)
    }

    pub fn numeric(self) -> u8 {
        self.0
    }

    pub fn def(self) -> Def {
        Def {
            on_neighbor_change: if self == Block::farmland {
                Some(farmland_on_neighbor_change)
            } else {
                None
            },
            ..Def::default()
        }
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

    pub fn is_replaceable(self) -> bool {
        self == Block::air || self.material().is_liquid() || self == Block::snow_layer
    }

    pub fn is_torch(self) -> bool {
        matches!(
            self,
            Block::torch | Block::torch_redstone_off | Block::torch_redstone_on
        )
    }

    pub fn is_sign(self) -> bool {
        matches!(self, Block::sign_post | Block::wall_sign)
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

    pub fn selection_bounds(self, metadata: u8) -> Bounds {
        match self {
            Block::door_wood | Block::door_iron => door_bounds(metadata),
            _ => full_cube_bounds,
        }
    }

    pub fn drop(self, meta: u8, rand: &mut JavaRandom) -> Option<Stack> {
        // PORT-STUB: the entries of `vanillaDrop` the ported tests can reach;
        // the rest of the 256-entry table is not needed here.
        let _ = rand;
        match self {
            Block::stone => Some(Stack::new(Id::Block(Block::cobblestone), 1)),
            Block::grass => Some(Stack::new(Id::Block(Block::dirt), 1)),
            Block::sign_post | Block::wall_sign => Some(Stack::new(Id::Item(Item::sign), 1)),
            Block::slab => Some(Stack {
                id: Id::Block(Block::slab),
                count: 1,
                meta: meta as u16,
            }),
            Block::slab_double => Some(Stack {
                id: Id::Block(Block::slab),
                count: 2,
                meta: meta as u16,
            }),
            Block::torch_redstone_off | Block::torch_redstone_on => {
                Some(Stack::new(Id::Block(Block::torch_redstone_on), 1))
            }
            Block::repeater_off | Block::repeater_on => {
                Some(Stack::new(Id::Item(Item::repeater), 1))
            }
            Block::door_wood => {
                if meta & door_top_bit != 0 {
                    None
                } else {
                    Some(Stack::new(Id::Item(Item::door_wood), 1))
                }
            }
            Block::door_iron => {
                if meta & door_top_bit != 0 {
                    None
                } else {
                    Some(Stack::new(Id::Item(Item::door_iron), 1))
                }
            }
            Block::bed => {
                if bed_is_pillow(meta) {
                    None
                } else {
                    Some(Stack::new(Id::Item(Item::bed), 1))
                }
            }
            Block::glass
            | Block::ice
            | Block::fire
            | Block::portal
            | Block::mob_spawner
            | Block::cake
            | Block::snow_layer
            | Block::flowing_water
            | Block::stationary_water
            | Block::flowing_lava
            | Block::stationary_lava => None,
            _ => Some(Stack::new(Id::Block(self), 1)),
        }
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
        3 | 60 => Material::Ground,
        12 | 13 | 88 => Material::Sand,
        5 | 17 | 25 | 47 | 54 | 58 | 63 | 64 | 68 | 84 | 95 | 72 | 85 | 96 => Material::Wood,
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
        6 | 31 | 32 | 37 | 38 | 39 | 40 | 59 | 83 => Material::Plants,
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

// ---------------------------------------------------------------------------
// Stack / Id
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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

pub type BlockHook = fn(&mut World, BlockPos, Block);

#[derive(Clone, Copy, Default)]
pub struct Def {
    pub on_tick: Option<BlockHook>,
    pub on_random_tick: Option<BlockHook>,
    pub on_neighbor_change: Option<BlockHook>,
}

fn farmland_on_neighbor_change(world: &mut World, pos: BlockPos, _: Block) {
    // `farming.onFarmlandNeighborChange`.
    if !world.get_block(pos.offset(0, 1, 0)).material().is_solid() {
        return;
    }
    world.set_block_with_notify(pos, Block::dirt);
}

// ---------------------------------------------------------------------------
// Door / trapdoor / bed / slab / rail metadata helpers
// ---------------------------------------------------------------------------

pub const door_open_bit: u8 = 4;
pub const door_top_bit: u8 = 8;

pub fn door_state(metadata: u8) -> u8 {
    (if metadata & door_open_bit == 0 {
        metadata.wrapping_sub(1)
    } else {
        metadata
    }) & 3
}

pub fn door_is_top(metadata: u8) -> bool {
    metadata & door_top_bit != 0
}

pub fn door_is_open(metadata: u8) -> bool {
    metadata & door_open_bit != 0
}

pub fn door_bounds(metadata: u8) -> Bounds {
    const thickness: f32 = 3.0 / 16.0;
    match door_state(metadata) {
        0 => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, thickness],
        },
        1 => Bounds {
            min: [1.0 - thickness, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        2 => Bounds {
            min: [0.0, 0.0, 1.0 - thickness],
            max: [1.0, 1.0, 1.0],
        },
        _ => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [thickness, 1.0, 1.0],
        },
    }
}

pub fn door_facing_from_yaw(yaw: f32) -> u8 {
    let quarter = ((yaw.rem_euclid(360.0) + 180.0) * 4.0 / 360.0 - 0.5).floor();
    ((quarter as i32).rem_euclid(4)) as u8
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

pub fn trapdoor_is_open(metadata: u8) -> bool {
    metadata & trapdoor_open_bit != 0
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

pub const facing_mask: u8 = 7;

pub const bed_facing_mask: u8 = 3;
pub const bed_occupied_bit: u8 = 4;
pub const bed_pillow_bit: u8 = 8;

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
    if occupied {
        metadata | bed_occupied_bit
    } else {
        metadata & !bed_occupied_bit
    }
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
    let floored = quarters.floor() as i32;
    ((floored as u32) & 3) as u8
}

pub const slab_stone: u8 = 0;
pub const slab_sandstone: u8 = 1;
pub const slab_wood: u8 = 2;
pub const slab_cobblestone: u8 = 3;

pub const rail_flag_bit: u8 = 8;
pub const rail_shape_mask: u8 = 7;

pub fn is_rail(id: Block) -> bool {
    id == Block::rail || id == Block::rail_powered || id == Block::rail_detector
}

pub fn rail_is_flagged(id: Block) -> bool {
    id == Block::rail_powered || id == Block::rail_detector
}

pub fn rail_shape(id: Block, metadata: u8) -> u8 {
    if rail_is_flagged(id) {
        metadata & rail_shape_mask
    } else {
        metadata
    }
}
