// PORT-STUB: the `flatWorld` helper from `src/world/testing.zig` (the rest of
// that file - `stoneFloor`, `HeardSound` - is not used by the ported files).
// It stays local because it must build this crate's `World` (the one wired to
// the TNT hooks). Equivalent helpers over `rosebed-world::World` are public in
// `rosebed-chunk-view::testing` (and inside `rosebed-entities`), but they build
// `rosebed-world`'s World, not this TNT-wired shim - and `rosebed-entities` is
// downstream of this crate.

use crate::shims::block::Block;
use crate::shims::world::{WIDTH, World};

/// A world holding one chunk at (0, 0) with a `floor_height`-deep stone floor.
/// Zig returns `!World`; nothing here can fail, so the Rust version is
/// infallible.
pub fn flat_world(floor_height: u32) -> World {
    let mut w = World::init();
    let chunk = w.create_chunk(0, 0);
    for x in 0..(WIDTH as u32) {
        for z in 0..(WIDTH as u32) {
            let mut y: u32 = 0;
            while y < floor_height {
                chunk.set_block(x, y, z, Block::stone);
                y += 1;
            }
        }
    }
    w
}
