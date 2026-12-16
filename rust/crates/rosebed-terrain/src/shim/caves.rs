//! PORT-STUB: `caves`, extracted from `src/world/gen/caves.zig`.
//!
//! The carvers are being ported in parallel, so only the entry point the
//! generators call is included. Carving is skipped: generated chunks keep the
//! shape pass's blocks, so caves, lava pockets and the grass restored around
//! carved tunnels are missing until the real port lands here.

use super::chunk::Chunk;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Overworld,
    Nether,
}

pub fn carve(
    variant: Variant,
    chunk: &mut Chunk,
    chunk_x: i32,
    chunk_z: i32,
    world_seed: i64,
) {
    let _ = (variant, chunk, chunk_x, chunk_z, world_seed);
}
