// PORT-STUB: Minimal extraction of `src/world/block.zig` covering exactly the
// block ids, sides, materials, shapes and helpers that `piston.zig` and
// `rail.zig` (plus the local world/redstone shims their tests drive) use. The
// full port lives in its own crate.

use rosebed_core::world::JavaRandom;

/// From `block.piston_facing_mask`.
pub const PISTON_FACING_MASK: u8 = 7;
/// From `block.piston_flag`.
pub const PISTON_FLAG: u8 = 8;
/// From `block.rail_flag_bit`.
pub const RAIL_FLAG_BIT: u8 = 8;
/// From `block.rail_shape_mask`.
pub const RAIL_SHAPE_MASK: u8 = 7;
/// From `block.power_bit`.
pub const POWER_BIT: u8 = 8;
/// From `block.facing_mask`.
pub const FACING_MASK: u8 = 7;

/// From `block.Side` (`enum(u3)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    /// From `Side.step`.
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

    /// Stands in for `@fromBackingInt` on the `enum(u3)`. The original only
    /// ever feeds it values produced by `furnaceFacingFromYaw` (0 through 5).
    pub fn from_backing(value: u8) -> Side {
        match value {
            0 => Side::Down,
            1 => Side::Up,
            2 => Side::North,
            3 => Side::South,
            4 => Side::West,
            5 => Side::East,
            _ => unreachable!("Side backing value out of range"),
        }
    }
}

/// From `block.Material`.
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
    /// From `Material.blocksGrass`.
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

    /// From `Material.isLiquid`.
    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Lava)
    }

    /// From `Material.isSolid`.
    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }

    /// From `Material.buildsNormalCube`.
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

/// From `block.Mobility`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mobility {
    Movable,
    Fragile,
    Immovable,
}

/// From `block.Shape` (only the variants the shim's blocks can take).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Cube,
    Torch,
    Rail,
    Lever,
    Piston,
    PistonHead,
    PistonMoving,
}

/// From `block.Block` (`enum(u8)`, non-exhaustive). Only the ids these two
/// modules and their tests touch are named; `from_backing` reports every other
/// id as absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Block {
    Air = 0,
    Stone = 1,
    Cobblestone = 4,
    Bedrock = 7,
    RailPowered = 27,
    RailDetector = 28,
    PistonSticky = 29,
    Piston = 33,
    PistonHead = 34,
    Wool = 35,
    PistonMoving = 36,
    Obsidian = 49,
    Torch = 50,
    Chest = 54,
    Rail = 66,
    Lever = 69,
    TorchRedstoneOff = 75,
    TorchRedstoneOn = 76,
}

impl Block {
    /// From `@backingInt`.
    pub fn backing_int(self) -> u8 {
        self as u8
    }

    /// Stands in for `@fromBackingInt` followed by `std.enums.tagName`'s null
    /// check: `None` when the id is not one of the named variants.
    pub fn from_backing(value: u8) -> Option<Block> {
        Some(match value {
            0 => Block::Air,
            1 => Block::Stone,
            4 => Block::Cobblestone,
            7 => Block::Bedrock,
            27 => Block::RailPowered,
            28 => Block::RailDetector,
            29 => Block::PistonSticky,
            33 => Block::Piston,
            34 => Block::PistonHead,
            35 => Block::Wool,
            36 => Block::PistonMoving,
            49 => Block::Obsidian,
            50 => Block::Torch,
            54 => Block::Chest,
            66 => Block::Rail,
            69 => Block::Lever,
            75 => Block::TorchRedstoneOff,
            76 => Block::TorchRedstoneOn,
            _ => return None,
        })
    }

    /// From `Block.material` (`def().material`).
    pub fn material(self) -> Material {
        match self {
            Block::Air => Material::Air,
            Block::Stone | Block::Cobblestone | Block::Bedrock | Block::Obsidian => Material::Rock,
            Block::Chest => Material::Wood,
            Block::Wool => Material::Cloth,
            Block::Torch
            | Block::TorchRedstoneOff
            | Block::TorchRedstoneOn
            | Block::Rail
            | Block::RailPowered
            | Block::RailDetector
            | Block::Lever => Material::Circuits,
            Block::Piston | Block::PistonSticky | Block::PistonHead | Block::PistonMoving => {
                Material::Piston
            }
        }
    }

    /// From `Block.shape` (`def().shape`).
    pub fn shape(self) -> Shape {
        match self {
            Block::Torch | Block::TorchRedstoneOff | Block::TorchRedstoneOn => Shape::Torch,
            Block::Rail | Block::RailPowered | Block::RailDetector => Shape::Rail,
            Block::Lever => Shape::Lever,
            Block::Piston | Block::PistonSticky => Shape::Piston,
            Block::PistonHead => Shape::PistonHead,
            Block::PistonMoving => Shape::PistonMoving,
            _ => Shape::Cube,
        }
    }

    /// From `Block.mobility`.
    pub fn mobility(self) -> Mobility {
        match self.material() {
            Material::Water
            | Material::Lava
            | Material::Leaves
            | Material::Plants
            | Material::Circuits => Mobility::Fragile,
            Material::Snow
            | Material::Cactus
            | Material::Pumpkin
            | Material::Cake
            | Material::Fire
            | Material::Web => Mobility::Fragile,
            Material::Piston => Mobility::Immovable,
            _ => Mobility::Movable,
        }
    }

    /// From `Block.isPistonBase` (`def().piston_base`).
    pub fn is_piston_base(self) -> bool {
        matches!(self, Block::Piston | Block::PistonSticky)
    }

    /// From `Block.isNormalCube`.
    pub fn is_normal_cube(self) -> bool {
        if !self.material().builds_normal_cube() {
            return false;
        }
        self.shape() == Shape::Cube
    }

    /// From `Block.isOpaqueCube` (`def().opaque_cube`).
    pub fn is_opaque_cube(self) -> bool {
        match self {
            Block::Air => false,
            Block::Stone | Block::Cobblestone | Block::Bedrock | Block::Obsidian => true,
            Block::Chest | Block::Wool => true,
            Block::Torch
            | Block::TorchRedstoneOff
            | Block::TorchRedstoneOn
            | Block::Rail
            | Block::RailPowered
            | Block::RailDetector
            | Block::Lever => false,
            Block::Piston | Block::PistonSticky | Block::PistonHead | Block::PistonMoving => false,
        }
    }

    /// From `Block.hardness`.
    pub fn hardness(self) -> f32 {
        match self {
            Block::Stone => 1.5,
            Block::Bedrock => -1.0,
            Block::Cobblestone => 2.0,
            Block::Obsidian => 10.0,
            Block::Wool => 0.8,
            Block::Torch | Block::TorchRedstoneOff | Block::TorchRedstoneOn => 0.0,
            Block::Rail | Block::RailPowered | Block::RailDetector => 0.7,
            Block::Chest => 2.5,
            Block::Lever => 0.5,
            Block::Piston | Block::PistonSticky | Block::PistonHead => 0.5,
            Block::PistonMoving => -1.0,
            Block::Air => 0.0,
        }
    }

    /// From `Block.isUnbreakable`.
    pub fn is_unbreakable(self) -> bool {
        self.hardness() < 0.0
    }

    /// From `Block.drop` (`def().drop` else `vanillaDrop`). Only the arms the
    /// shim's ids can reach are modelled.
    pub fn drop(self, meta: u8, rand: &mut JavaRandom) -> Option<Stack> {
        let _ = rand;
        match self {
            Block::PistonHead | Block::PistonMoving => None,
            Block::Wool => Some(Stack {
                id: Id::Block(Block::Wool),
                count: 1,
                meta: u16::from(meta),
            }),
            other => Some(Stack {
                id: Id::Block(other),
                count: 1,
                meta: 0,
            }),
        }
    }
}

/// From `block.Stack`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

/// PORT-STUB: `block.Id` is a union of block and item ids. None of the drops
/// these two modules touch produce an item id, so only the block arm is
/// modelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Block(Block),
}

impl Id {
    /// From `Id.eql`.
    pub fn eql(self, other: Id) -> bool {
        self == other
    }
}

/// From `block.pistonFacing`.
pub fn piston_facing(metadata: u8) -> Side {
    match metadata & PISTON_FACING_MASK {
        0 => Side::Down,
        1 => Side::Up,
        2 => Side::North,
        3 => Side::South,
        4 => Side::West,
        _ => Side::East,
    }
}

/// From `block.pistonFacingValue`.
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

/// From `block.pistonExtended`.
pub fn piston_extended(metadata: u8) -> bool {
    metadata & PISTON_FLAG != 0
}

/// From `block.furnaceFacingFromYaw`.
pub fn furnace_facing_from_yaw(yaw: f32) -> u8 {
    let quarter = (yaw.rem_euclid(360.0) * 4.0 / 360.0 + 0.5).floor();
    match quarter.rem_euclid(4.0) as u8 {
        0 => Side::North as u8,
        1 => Side::East as u8,
        2 => Side::South as u8,
        _ => Side::West as u8,
    }
}

/// From `block.isRail`.
pub fn is_rail(id: Block) -> bool {
    matches!(id, Block::Rail | Block::RailPowered | Block::RailDetector)
}

/// From `block.railIsFlagged`.
pub fn rail_is_flagged(id: Block) -> bool {
    matches!(id, Block::RailPowered | Block::RailDetector)
}

/// From `block.railShape`.
pub fn rail_shape(id: Block, metadata: u8) -> u8 {
    if rail_is_flagged(id) {
        metadata & RAIL_SHAPE_MASK
    } else {
        metadata
    }
}

/// From `block.railIsSloped`.
pub fn rail_is_sloped(shape: u8) -> bool {
    (2..=5).contains(&shape)
}

/// From `block.isPowered`.
pub fn is_powered(metadata: u8) -> bool {
    metadata & POWER_BIT != 0
}
