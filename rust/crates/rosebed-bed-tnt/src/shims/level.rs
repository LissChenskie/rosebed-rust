// PORT-STUB: stand-ins for the `Level` fields `bed.zig` touches (`world_map`,
// `entities`, `roster`) plus the empty entity and player types their
// signatures mention. The real `Level`, `Entities` and `Player` are large
// subsystems being ported elsewhere.

use crate::shims::world::World;

/// PORT-STUB: `src/game/Entities.zig` reduced to nothing; `bed.zig` only
/// passes it through to `explosion.detonate`.
#[derive(Default)]
pub struct Entities {}

/// PORT-STUB: `src/game/Player.zig` reduced to nothing; the roster only holds
/// pointers to it.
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
