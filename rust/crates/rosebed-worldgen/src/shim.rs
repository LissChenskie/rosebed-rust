//! Compatibility shims for the `Block` API this crate exposes.
//!
//! The full ports live in the workspace crates: `density` works on
//! `rosebed_chunk::chunk::Chunk` and `rosebed_block::block::Block` directly.
//! Only the reduced `Block` enum is kept, because it is part of this crate's
//! public bridge API.

// PORT-STUB (kept): reduced `Block` enum, extracted from `src/world/block.zig`.
// The full registry is `rosebed_block::block::Block`, but
// `rosebed-terrain::terrain_generator::block_of` matches exhaustively on these
// four variants and `Biome::top_block`/`filler_block` return them, so replacing
// the enum with the registry type would require changing that crate first.
// The ids below are the registry ids, and the conversion keeps them in sync.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Block {
    #[default]
    Air = 0,
    Grass = 2,
    Dirt = 3,
    Sand = 12,
}

impl Block {
    /// The full-registry block this reduced id names.
    pub fn to_block(self) -> rosebed_block::block::Block {
        rosebed_block::block::Block::from_id(self as u8)
    }
}

impl From<Block> for rosebed_block::block::Block {
    fn from(block: Block) -> Self {
        block.to_block()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::Block as RegistryBlock;

    #[test]
    fn reduced_block_enum_supports_an_exhaustive_match_onto_the_registry() {
        // Mirrors `rosebed_terrain::terrain_generator::block_of`, the consumer
        // that keeps this reduced enum.
        fn block_of(id: Block) -> RegistryBlock {
            match id {
                Block::Air => RegistryBlock::air,
                Block::Grass => RegistryBlock::grass,
                Block::Dirt => RegistryBlock::dirt,
                Block::Sand => RegistryBlock::sand,
            }
        }

        assert_eq!(block_of(Block::Air), RegistryBlock::air);
        assert_eq!(block_of(Block::Grass), RegistryBlock::grass);
        assert_eq!(block_of(Block::Dirt), RegistryBlock::dirt);
        assert_eq!(block_of(Block::Sand), RegistryBlock::sand);
    }
}
