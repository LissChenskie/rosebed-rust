//! Adapter over the real `rosebed_worldgen_features::caves` carver.
//!
//! The real carver is written against `rosebed_worldgen_features::shim::Chunk`
//! (a plain block array), not against our `rosebed-chunk` column. Both use the
//! same `rosebed_block::Block` type and the same `(x << 11) | (z << 7) | y`
//! layout, so the adapter copies the column in, runs the real carver and
//! copies it back. No carving logic is duplicated here.
//!
//! The ported carver recurses once per tunnel branch; in a debug build that
//! recursion needs more than the 2 MiB default test-thread stack once a
//! caller (such as `rosebed-light`'s generator test) also holds a chunk on the
//! stack. The carve therefore runs on a scoped thread with a dedicated stack
//! instead of risking an overflow in whichever crate calls us.

use crate::shim::chunk::Chunk;

pub use rosebed_worldgen_features::caves::Variant;

const CARVE_STACK_SIZE: usize = 16 * 1024 * 1024;

pub fn carve(
    variant: Variant,
    chunk: &mut Chunk,
    chunk_x: i32,
    chunk_z: i32,
    world_seed: i64,
) {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("rosebed-carve".into())
            .stack_size(CARVE_STACK_SIZE)
            .spawn_scoped(scope, || {
                let mut target = rosebed_worldgen_features::shim::Chunk {
                    x: chunk.x,
                    z: chunk.z,
                    blocks: chunk.blocks,
                    modified: chunk.modified,
                };
                rosebed_worldgen_features::caves::carve(
                    variant,
                    &mut target,
                    chunk_x,
                    chunk_z,
                    world_seed,
                );
                chunk.blocks = target.blocks;
                chunk.modified = target.modified;
            })
            .expect("spawn the carve thread")
            .join()
            .expect("the carve thread panicked");
    });
}
