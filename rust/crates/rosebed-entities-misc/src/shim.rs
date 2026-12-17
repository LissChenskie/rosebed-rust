//! PORT-STUB: local stand-in for `src/world/block_update.zig`.
//!
//! `rosebed-block-update` is the real port of `block_update.zig` and shares
//! `rosebed-block`'s `Block`, but it still builds on a local stand-in for
//! `World.zig`, and its `can_place_at` takes that shim `World`, not
//! `rosebed-world`'s `World`.

pub mod block_update {
    //! PORT-STUB: minimal stand-in for `src/world/block_update.zig`.

    use rosebed_block::block::Block;
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_world::world::World;

    /// PORT-STUB: only the `fire` path is needed here. In the original
    /// `canPlaceAt` sends `fire` to `canStayAt`, whose `else` arm is `true`,
    /// so placement is never refused for fire.
    pub fn can_place_at(_world_map: &World, _pos: BlockPos, _id: Block) -> bool {
        true
    }
}
