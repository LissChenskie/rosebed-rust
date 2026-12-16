//! Rust port of rosebed's projectile entities: `src/game/entity/Arrow.zig`,
//! `Fireball.zig`, `Thrown.zig` and `projectile.zig`.
//!
//! Port adaptations, following the conventions of the other Rust crates:
//! - Zig's `anytype` receivers in `projectile.zig` become the
//!   [`projectile::ProjectileBody`] trait, which exposes exactly the fields
//!   those helpers touch (`base`, `yaw`, `pitch`, `prev_yaw`, `prev_pitch`).
//! - Read-only by-value parameters (`player: Player`, `arrow: Arrow`) become
//!   references; `*T` receivers become `&mut T`.
//! - Zig's `u4` block metadata is carried in a `u8` masked to four bits.
//!
//! Every dependency of these modules comes from its real port now:
//! `rosebed-block`, `rosebed-entity`, `rosebed-player`, `rosebed-item`,
//! `rosebed-entity-nbt`, `rosebed-world`/`rosebed-chunk` and
//! `rosebed-game-physics` (raycast).

pub mod arrow;
pub mod fireball;
pub mod projectile;
pub mod thrown;

#[cfg(test)]
pub mod testing {
    //! PORT-STUB: `flatWorld` from `src/world/testing.zig`. `rosebed-world`
    //! does not export a testing helper, so the test setup builds the flat
    //! world directly on its public `World`/`Chunk` API.

    use rosebed_block::block::Block;
    use rosebed_chunk::chunk::WIDTH;
    use rosebed_world::world::World;

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                let mut y = 0u32;
                while y < floor_height {
                    chunk.set_block(x, y, z, Block::stone);
                    y += 1;
                }
            }
        }
        w
    }
}
