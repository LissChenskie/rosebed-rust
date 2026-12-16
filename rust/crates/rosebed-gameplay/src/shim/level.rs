// PORT-STUB: subset of `src/game/Level.zig` and `src/world/gen/generator.zig`,
// covering the level state `interact.zig` reaches and the setup its tests use.

use rosebed_core::world::block_pos::BlockPos;

use crate::shim::entities::Entities;
use crate::shim::inventory::ItemStack;
use crate::shim::mobs::PlayerView;
use crate::shim::player::Player;
use crate::shim::world::{Dimension, World};

/// PORT-STUB: the real generator builds terrain, caves and decorations; the
/// shim only carries the dimension/seed so chunks start empty.
#[derive(Clone, Copy, Debug)]
pub struct Generator {
    pub dimension: Dimension,
    pub seed: i64,
}

impl Generator {
    pub fn init(which: Dimension, seed: i64) -> Generator {
        Generator {
            dimension: which,
            seed,
        }
    }

    pub fn deinit(&mut self) {}
}

#[derive(Clone, Copy, Debug)]
pub struct Occupant {
    pub player: *mut Player,
    pub active: bool,
}

pub struct Level {
    pub world_map: World,
    pub generator: Generator,
    pub entities: Entities,
    pub occupants: Vec<Occupant>,
    pub roster: Vec<*mut Player>,
    pub views: Vec<PlayerView>,
}

impl Level {
    pub fn init(generator: Generator) -> Level {
        Level {
            world_map: World::new(),
            generator,
            entities: Entities::new(),
            occupants: Vec::new(),
            roster: Vec::new(),
            views: Vec::new(),
        }
    }

    pub fn attach(&mut self) {
        // PORT-STUB: wires the entity IO/probe hooks into the world; the shim
        // entities have no such hooks.
    }

    pub fn enter(&mut self, player: &mut Player) {
        player.base.id = self.entities.take_id();
        self.views.push(Entities::view_of(player));
        // The original keeps non-owning player pointers in the roster; the
        // raw pointer mirrors that without holding a Rust borrow.
        let ptr: *mut Player = player;
        self.occupants.push(Occupant {
            player: ptr,
            active: true,
        });
        self.roster.push(ptr);
    }

    pub fn deinit(&mut self) {}

    pub fn drop_stack_at(&mut self, pos: BlockPos, stack: ItemStack) {
        self.entities
            .drop_stack(pos, stack, &mut self.world_map.rand);
    }

    pub fn apply_block_changes(&mut self) {
        // PORT-STUB: the real one drains `world_map.changed` into light and
        // renderer updates; there is no renderer here.
        self.world_map.changed.clear();
    }
}
