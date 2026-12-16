//! Thin adapter over the real `rosebed-world` port.
//!
//! `World` is [`rosebed_world::world::World`]; this module only re-exports it
//! and keeps the two pieces Player.zig needs that the world crate does not
//! provide: the `Dimension` enum and the `flatWorld` test helper.

pub use rosebed_world::world::{Difficulty, World};

/// PORT-STUB: `world.Dimension` (`src/world/gen/generator.zig`), reduced to
/// the variants Player.zig compares against. `rosebed-terrain`'s
/// `generator::Dimension` is the real port but pulls the whole terrain stack in
/// for these two variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Overworld,
    Nether,
}

pub mod testing {
    //! PORT-STUB: `flatWorld` from `src/world/testing.zig`.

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
