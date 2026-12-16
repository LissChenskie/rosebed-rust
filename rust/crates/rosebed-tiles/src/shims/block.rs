//! PORT-STUB: stands in for `src/world/block.zig`.
//!
//! Only the surface the tile modules use is extracted from the real file: the
//! `Block` id space with the named variants they name, `Material`, and
//! `Stack`/`Id`. `Block` stays a `u8` newtype (the Zig type is an `enum(u8)`
//! with a `_` fallback), `Material` mirrors the full Zig enum, and
//! `Stack`/`Id` keep the Zig field layout.

#![allow(non_upper_case_globals)]

use super::item::Item;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Block(pub u8);

impl Block {
    pub const air: Block = Block(0);
    pub const stone: Block = Block(1);
    pub const dirt: Block = Block(3);
    pub const cobblestone: Block = Block(4);
    pub const planks: Block = Block(5);
    pub const sapling: Block = Block(6);
    pub const sand: Block = Block(12);
    pub const ore_gold: Block = Block(14);
    pub const ore_iron: Block = Block(15);
    pub const log: Block = Block(17);
    pub const glass: Block = Block(20);
    pub const note_block: Block = Block(25);
    pub const wool: Block = Block(35);
    pub const ore_diamond: Block = Block(56);
    pub const cactus: Block = Block(81);
    pub const jukebox: Block = Block(84);

    pub fn from_u8(value: u8) -> Block {
        Block(value)
    }

    pub fn numeric(self) -> u8 {
        self.0
    }

    /// PORT-STUB: `block.zig` reads `Def.material` from the registry; only the
    /// declared ids are classified here, with the same `else => .rock` fallback
    /// `vanillaMaterial` uses.
    pub fn material(self) -> Material {
        match self {
            Block::air => Material::Air,
            Block::stone | Block::cobblestone | Block::ore_gold | Block::ore_iron | Block::ore_diamond => {
                Material::Rock
            }
            Block::dirt => Material::Ground,
            Block::planks | Block::log | Block::note_block | Block::jukebox => Material::Wood,
            Block::sapling => Material::Plants,
            Block::sand => Material::Sand,
            Block::glass => Material::Glass,
            Block::cactus => Material::Cactus,
            Block::wool => Material::Cloth,
            _ => Material::Rock,
        }
    }
}

/// The full `Material` enum from `block.zig`.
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    pub fn eql(self, other: Id) -> bool {
        self == other
    }

    /// The union's `.block` field: panics when the tag is `item`, like Zig's
    /// checked field access.
    pub fn block(self) -> Block {
        match self {
            Id::Block(id) => id,
            Id::Item(_) => panic!("accessing 'block' field of an Id with the 'item' tag"),
        }
    }

    /// The union's `.item` field: panics when the tag is `block`.
    pub fn item(self) -> Item {
        match self {
            Id::Item(id) => id,
            Id::Block(_) => panic!("accessing 'item' field of an Id with the 'block' tag"),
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
}
