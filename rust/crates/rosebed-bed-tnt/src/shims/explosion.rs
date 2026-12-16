// PORT-STUB: stand-in for `src/game/explosion.zig`. `bed.zig` only calls
// `detonate`; a real blast needs the entity, particle and block-interaction
// systems that are being ported elsewhere, so this shim accepts the call and
// does nothing. The Zig signature is adapted in two ways: the allocator is
// gone, and `rand` is not a separate parameter because Rust cannot borrow
// `level.world_map` and `level.world_map.rand` mutably at the same time - the
// real implementation would draw from `world_map.rand`.

use rosebed_core::math::Vec3;

use crate::shims::level::{Entities, Player};
use crate::shims::world::World;

pub fn detonate(
    _entities: &mut Entities,
    _world_map: &mut World,
    _roster: &[*mut Player],
    _at: Vec3,
    _size: f32,
    _flaming: bool,
) {
}
