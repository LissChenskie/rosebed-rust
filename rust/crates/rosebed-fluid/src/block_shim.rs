// PORT-STUB: Minimal extraction of `src/world/block.zig` covering exactly the
// blocks, materials, items and drops that `fluid.zig` touches. The full port
// lives in the `rosebed-block` crate; this local copy keeps `rosebed-fluid`
// standalone while that crate is being ported in parallel.

use rosebed_core::world::java_random::JavaRandom;

/// PORT-STUB: subset of `block.Material` (`src/world/block.zig`). Only the
/// variants reachable from the blocks below are carried over; their behaviour
/// in `blocks_grass` / `is_liquid` / `is_solid` matches the full enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    Air,
    Plants,
    Rock,
    Water,
    Lava,
    Ice,
}

impl Material {
    /// From `Material.blocksGrass`: air and plants are the only non-blocking
    /// members of this subset.
    pub fn blocks_grass(self) -> bool {
        match self {
            Material::Air | Material::Plants => false,
            Material::Rock | Material::Water | Material::Lava | Material::Ice => true,
        }
    }

    /// From `Material.isLiquid`.
    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Lava)
    }

    /// From `Material.isSolid`.
    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }
}

/// PORT-STUB: subset of `block.Block` (`src/world/block.zig`) with the original
/// numeric ids. Only blocks referenced by `fluid.zig` or its tests are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Block {
    Air = 0,
    Stone = 1,
    Cobblestone = 4,
    FlowingWater = 8,
    StationaryWater = 9,
    FlowingLava = 10,
    StationaryLava = 11,
    Rose = 38,
    Obsidian = 49,
    Ice = 79,
    Reed = 83,
}

impl Block {
    /// From `Block.material` -> `Block.vanillaMaterial`, for this subset.
    pub fn material(self) -> Material {
        match self {
            Block::Air => Material::Air,
            Block::Stone | Block::Cobblestone | Block::Obsidian => Material::Rock,
            Block::FlowingWater | Block::StationaryWater => Material::Water,
            Block::FlowingLava | Block::StationaryLava => Material::Lava,
            Block::Rose | Block::Reed => Material::Plants,
            Block::Ice => Material::Ice,
        }
    }

    /// From `Block.isLiquid`.
    pub fn is_liquid(self) -> bool {
        self.material().is_liquid()
    }

    /// From `Block.isSolid`.
    pub fn is_solid(self) -> bool {
        self.material().is_solid()
    }

    /// From `Block.tickRate` -> `Block.vanillaTickRate`. None of the blocks in
    /// this subset falls, and the per-block cases (torches, dispenser, rails,
    /// plates, glowing redstone ore) are not in the subset, so only the
    /// material-based rates apply.
    pub fn tick_rate(self) -> u32 {
        match self.material() {
            Material::Water => 5,
            Material::Lava => 30,
            _ => 0,
        }
    }

    /// From `Block.drop` -> `Block.vanillaDrop`, for the blocks in this subset.
    pub fn drop(self, _meta: u8, _rand: &mut JavaRandom) -> Option<Stack> {
        match self {
            Block::Stone => Some(Stack {
                id: Id::Block(Block::Cobblestone),
                count: 1,
                meta: 0,
            }),
            Block::FlowingWater | Block::StationaryWater => None,
            Block::FlowingLava | Block::StationaryLava => None,
            Block::Ice => None,
            Block::Reed => Some(Stack {
                id: Id::Item(Item::Reed),
                count: 1,
                meta: 0,
            }),
            Block::Air | Block::Cobblestone | Block::Obsidian | Block::Rose => Some(Stack {
                id: Id::Block(self),
                count: 1,
                meta: 0,
            }),
        }
    }
}

/// PORT-STUB: subset of `item.Item` (`src/world/item.zig`) needed by drops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum Item {
    Reed = 338,
}

/// PORT-STUB: subset of `block.Id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    /// From `Id.eql`.
    pub fn eql(self, other: Id) -> bool {
        self == other
    }
}

/// PORT-STUB: subset of `block.Stack` (only the fields fluid drops use).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}
