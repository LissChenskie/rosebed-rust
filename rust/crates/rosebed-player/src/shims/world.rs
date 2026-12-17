//! Thin adapter over the real `rosebed-world` port.
//!
//! `World` is [`rosebed_world::world::World`] and `Dimension` is the canonical
//! [`rosebed_core::world::dimension::Dimension`]; this module only re-exports
//! them and keeps the `flatWorld` test helper the world crate does not provide.

pub use rosebed_core::world::dimension::Dimension;
pub use rosebed_world::world::{Difficulty, World};

pub mod testing {
    //! `flatWorld` from `src/world/testing.zig`.
    //!
    //! PORT-STUB: `rosebed-world` has no testing module yet. The only ported
    //! copy in the workspace lives in `rosebed-mobs`, which depends on this
    //! crate, so it cannot be reused here. This keeps the fixture local until
    //! `rosebed-world` grows one.

    use rosebed_block::block::Block;
    use rosebed_chunk::chunk::{HEIGHT, WIDTH};

    use super::World;

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                let mut y: u32 = 0;
                while y < floor_height.min(HEIGHT as u32) {
                    chunk.set_block(x as u32, y, z as u32, Block::stone);
                    y += 1;
                }
            }
        }
        w
    }
}
