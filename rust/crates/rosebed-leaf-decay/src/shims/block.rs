//! PORT-STUB: minimal local stand-in for `src/world/block.zig`.
//!
//! Only the block ids, the drop stack and the `leaves` drop that
//! `leaf_decay.zig` (and its tests) reach are extracted here. The block ids
//! keep their numeric values from the real enum. The full registry (materials,
//! shapes, textures, every other drop table) is not shimmed.

use rosebed_core::world::java_random::JavaRandom;

/// PORT-STUB: the subset of `block.Block` this file touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    Air = 0,
    Sapling = 6,
    Log = 17,
    Leaves = 18,
}

/// PORT-STUB: `block.Id`, reduced to the block side the ported code builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Block(Block),
}

/// PORT-STUB: `block.Stack`, keeping the fields the ported tests read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Block {
    /// PORT-STUB: only the `leaves` branch of `vanillaDrop` is extracted
    /// (leaves have no custom drop hook in `block.zig`).
    ///
    /// `Block.leaves.drop(meta, rand)`: one in twenty leaves drops a sapling
    /// of the same wood type, encoded in the low two metadata bits.
    pub fn drop(self, meta: u8, rand: &mut JavaRandom) -> Option<Stack> {
        match self {
            Block::Leaves => {
                if rand.next_int_bound(20) == 0 {
                    Some(Stack {
                        id: Id::Block(Block::Sapling),
                        count: 1,
                        meta: u16::from(meta & 3),
                    })
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
