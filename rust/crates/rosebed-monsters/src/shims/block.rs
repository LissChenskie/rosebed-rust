//! PORT-STUB: minimal stand-in for `src/world/block.zig`.
//!
//! Only the block ids, stack shape and collision predicates the monster files
//! and their tests touch.

use rosebed_core::math::Aabb;

use crate::shims::item::Item;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Block {
    #[default]
    Air,
    Stone,
    Grass,
    Dirt,
    Farmland,
    Ladder,
    Web,
    Fire,
    StationaryWater,
    StationaryLava,
    SnowLayer,
    Fence,
    SoulSand,
}

impl Block {
    /// `Block.isOpaqueCube` for the ids shimmed here.
    pub fn is_opaque_cube(self) -> bool {
        matches!(
            self,
            Block::Stone | Block::Grass | Block::Dirt | Block::Farmland | Block::SoulSand
        )
    }

    /// Whether the block has a full collision box for entity movement.
    pub fn is_solid(self) -> bool {
        !matches!(
            self,
            Block::Air
                | Block::Ladder
                | Block::Web
                | Block::Fire
                | Block::StationaryWater
                | Block::StationaryLava
        )
    }

    pub fn is_liquid(self) -> bool {
        matches!(self, Block::StationaryWater | Block::StationaryLava)
    }

    pub fn slipperiness(self) -> f32 {
        // PORT-STUB: the default slipperiness; ice is not shimmed.
        0.6
    }

    pub fn collision_box(self, x: i32, y: i32, z: i32) -> Option<Aabb> {
        if !self.is_solid() {
            return None;
        }
        Some(Aabb::new(
            x as f64,
            y as f64,
            z as f64,
            x as f64 + 1.0,
            y as f64 + 1.0,
            z as f64 + 1.0,
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    /// The Zig tests read `stack.id.item`; this keeps that field-access
    /// behavior, trapping on a block id exactly like the untagged union.
    pub fn item(self) -> Item {
        match self {
            Id::Item(item) => item,
            Id::Block(block) => panic!("expected an item id, found block {block:?}"),
        }
    }
}
