//! PORT-STUB: minimal local stand-in for `src/world/block.zig`.
//!
//! Only the block ids, materials, shapes and helpers reached by
//! `random_tick.rs` and `farming.rs` (and their tests) are extracted here.
//! The block ids keep their numeric values from the real enum. The full
//! registry (textures, bounds, item ids, every drop table) is not shimmed.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::world::World;
use crate::{farming, random_tick};

/// PORT-STUB: the subset of `block.Block` these files touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    Air = 0,
    Stone = 1,
    Grass = 2,
    Dirt = 3,
    Cobblestone = 4,
    Sapling = 6,
    StationaryWater = 9,
    Sand = 12,
    Log = 17,
    Leaves = 18,
    TallGrass = 31,
    DeadBush = 32,
    Dandelion = 37,
    Rose = 38,
    MushroomBrown = 39,
    MushroomRed = 40,
    Crops = 59,
    Farmland = 60,
    SnowLayer = 78,
    Ice = 79,
    SnowBlock = 80,
    Cactus = 81,
    Reed = 83,
    LockedChest = 95,
}

/// PORT-STUB: the subset of `block.Material` these files touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Air,
    Rock,
    Grass,
    Ground,
    Sand,
    Wood,
    Leaves,
    Plants,
    Water,
    Ice,
    Snow,
    BuiltSnow,
    Cactus,
}

impl Material {
    pub fn blocks_grass(self) -> bool {
        !matches!(self, Material::Air | Material::Plants | Material::Snow)
    }

    pub fn is_liquid(self) -> bool {
        self == Material::Water
    }

    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }

    pub fn builds_normal_cube(self) -> bool {
        !matches!(
            self,
            Material::Air
                | Material::Plants
                | Material::Snow
                | Material::Water
                | Material::Leaves
                | Material::Cactus
                | Material::Ice
        )
    }
}

/// PORT-STUB: the subset of `block.Shape` these files touch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Cube,
    Cross,
    Partial(f32),
}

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
}

/// PORT-STUB: `assets.Sound`, reduced to the key the tests inspect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub key: &'static str,
}

impl Sound {
    pub const fn new(key: &'static str) -> Sound {
        Sound { key }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub fn walk(self) -> Sound {
        match self {
            StepSound::Powder | StepSound::Stone | StepSound::Metal | StepSound::Glass => {
                Sound::new("step.stone")
            }
            StepSound::Wood => Sound::new("step.wood"),
            StepSound::Gravel => Sound::new("step.gravel"),
            StepSound::Grass => Sound::new("step.grass"),
            StepSound::Cloth => Sound::new("step.cloth"),
            StepSound::Sand => Sound::new("step.sand"),
        }
    }

    pub fn volume(self) -> f32 {
        1.0
    }

    pub fn pitch(self) -> f32 {
        if self == StepSound::Metal { 1.5 } else { 1.0 }
    }
}

/// PORT-STUB: `item.Item`, reduced to the one item the carried-over tests
/// compare against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Snowball,
}

/// PORT-STUB: `block.Id`, reduced to the variants the tests need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Block(Block),
    Item(Item),
}

/// PORT-STUB: `block.Stack`, keeping only the fields the tests read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

pub const CROPS_RIPE: u8 = 7;

pub type BlockHook = fn(&mut World, BlockPos, Block);

/// PORT-STUB: the two hook slots of `block.Def` these files reach.
#[derive(Clone, Copy)]
pub struct Def {
    pub on_random_tick: Option<BlockHook>,
    pub on_neighbor_change: Option<BlockHook>,
}

impl Block {
    pub fn def(self) -> Def {
        Def {
            on_random_tick: self.random_tick_hook(),
            on_neighbor_change: match self {
                Block::Farmland => Some(farming::on_farmland_neighbor_change),
                _ => None,
            },
        }
    }

    /// PORT-STUB: mirrors `vanillaRandomTick` for the local block subset.
    fn random_tick_hook(self) -> Option<BlockHook> {
        Some(match self {
            Block::Grass => random_tick::tick_grass,
            Block::Sapling => random_tick::tick_sapling,
            Block::Cactus | Block::Reed => random_tick::tick_stalk,
            Block::MushroomBrown | Block::MushroomRed => random_tick::tick_mushroom,
            Block::Dandelion | Block::Rose | Block::TallGrass | Block::DeadBush => {
                random_tick::tick_plant
            }
            Block::Ice => random_tick::melt_ice,
            Block::SnowLayer | Block::SnowBlock => random_tick::melt_snow,
            Block::Crops => farming::tick_crops,
            Block::Farmland => farming::tick_farmland,
            Block::LockedChest => rot_away,
            _ => return None,
        })
    }

    /// PORT-STUB: mirrors `vanillaMaterial` for the local block subset.
    pub fn material(self) -> Material {
        match self {
            Block::Air => Material::Air,
            Block::Stone | Block::Cobblestone => Material::Rock,
            Block::Grass => Material::Grass,
            Block::Dirt | Block::Farmland => Material::Ground,
            Block::Sand => Material::Sand,
            Block::Log | Block::LockedChest => Material::Wood,
            Block::Leaves => Material::Leaves,
            Block::Sapling
            | Block::TallGrass
            | Block::DeadBush
            | Block::Dandelion
            | Block::Rose
            | Block::MushroomBrown
            | Block::MushroomRed
            | Block::Reed
            | Block::Crops => Material::Plants,
            Block::StationaryWater => Material::Water,
            Block::Ice => Material::Ice,
            Block::SnowLayer => Material::Snow,
            Block::SnowBlock => Material::BuiltSnow,
            Block::Cactus => Material::Cactus,
        }
    }

    /// PORT-STUB: mirrors `vanillaShape` for the local block subset.
    pub fn shape(self) -> Shape {
        match self {
            Block::Sapling
            | Block::TallGrass
            | Block::DeadBush
            | Block::Dandelion
            | Block::Rose
            | Block::MushroomBrown
            | Block::MushroomRed
            | Block::Reed => Shape::Cross,
            Block::Farmland => Shape::Partial(15.0 / 16.0),
            Block::SnowLayer => Shape::Partial(0.125),
            _ => Shape::Cube,
        }
    }

    /// PORT-STUB: mirrors `vanillaStepSound` for the local block subset.
    pub fn step_sound(self) -> StepSound {
        match self {
            Block::Stone | Block::Cobblestone => StepSound::Stone,
            Block::Log | Block::LockedChest => StepSound::Wood,
            Block::Dirt | Block::Farmland => StepSound::Gravel,
            Block::Grass
            | Block::Sapling
            | Block::Leaves
            | Block::TallGrass
            | Block::DeadBush
            | Block::Dandelion
            | Block::Rose
            | Block::MushroomBrown
            | Block::MushroomRed
            | Block::Reed
            | Block::Crops => StepSound::Grass,
            Block::Sand => StepSound::Sand,
            Block::SnowLayer | Block::SnowBlock | Block::Cactus => StepSound::Cloth,
            Block::Ice => StepSound::Glass,
            _ => StepSound::Powder,
        }
    }

    /// PORT-STUB: mirrors `vanillaOpaqueCube` for the local block subset.
    pub fn is_opaque_cube(self) -> bool {
        match self {
            Block::Leaves
            | Block::Ice
            | Block::Cactus
            | Block::Crops
            | Block::Farmland => false,
            _ => self.material().blocks_grass() && !self.material().is_liquid(),
        }
    }

    pub fn is_solid(self) -> bool {
        self.material().is_solid()
    }

    pub fn is_normal_cube(self) -> bool {
        if !self.material().builds_normal_cube() {
            return false;
        }
        self.shape() == Shape::Cube
    }

    /// PORT-STUB: only the drops the ported tests observe are extracted from
    /// `vanillaDrop`. Everything else yields `None` like the unshimmed cases.
    pub fn drop(self, _meta: u8, _rand: &mut JavaRandom) -> Option<Stack> {
        match self {
            Block::SnowBlock => Some(Stack {
                id: Id::Item(Item::Snowball),
                count: 4,
                meta: 0,
            }),
            Block::Ice | Block::SnowLayer => None,
            _ => None,
        }
    }
}

/// PORT-STUB: `block.zig`'s `rotAway`, the random-tick hook of the locked
/// chest.
fn rot_away(world: &mut World, pos: BlockPos, _id: Block) {
    world.set_block_with_notify(pos, Block::Air);
}
