// PORT-STUB: stand-ins for the `Level` fields `bed.zig` touches (`world_map`,
// `entities`, `roster`) plus the empty entity and player types their
// signatures mention. `rosebed-level` is the real port of `Level.zig` (built
// on the real `World`, `Entities` and `Player` ports), but it depends on this
// crate - `rosebed_level::level::world::tnt` uses `FUSE_TICKS` - so depending
// on it here would create a workspace cycle. These minimal types keep the
// ported signature shape instead.

use crate::shims::world::World;

/// PORT-STUB: `src/game/Entities.zig` reduced to nothing; `bed.zig` only
/// passes it through to `explosion.detonate`, whose entity half is not ported.
/// The real `rosebed-entities` hub is typed over its own `shim::*` family, and
/// it depends on `rosebed-entities-misc`, which depends on this crate, so it
/// cannot be a dependency here anyway.
#[derive(Default)]
pub struct Entities {}

/// PORT-STUB: `src/game/Player.zig` reduced to nothing; the roster only holds
/// pointers to it. `rosebed-player` is the real port, but the roster that owns
/// players is `rosebed-level`'s `PlayerRef` (`Rc<RefCell<Player>>`), and
/// `rosebed-level` depends on this crate (cycle). The pointer list is unused by
/// the ported explosion half.
pub struct Player {}

/// PORT-STUB: the subset of `src/game/Level.zig` that `bed.zig` reads.
pub struct Level {
    pub world_map: World,
    pub entities: Entities,
    pub roster: Vec<*mut Player>,
}

impl Level {
    pub fn init() -> Level {
        Level {
            world_map: World::init(),
            entities: Entities::default(),
            roster: Vec::new(),
        }
    }
}
