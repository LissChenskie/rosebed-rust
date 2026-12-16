// PORT-STUB: subset of `src/world/fluid.zig`.
//!
//! Only `percentAir` and `flowVector` (with the decay helpers it needs) are
//! extracted, because `physics.zig` calls them. Fluid ticking, spreading and
//! settling are not ported.

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

use super::block::{Block, Material, Metadata};
use super::world::World;

const MAX_DECAY: i32 = 8;
const FALLING: Metadata = 8;

struct Direction {
    dx: i32,
    dz: i32,
}

const VECTOR_ORDER: [Direction; 4] = [
    Direction { dx: -1, dz: 0 },
    Direction { dx: 0, dz: -1 },
    Direction { dx: 1, dz: 0 },
    Direction { dx: 0, dz: 1 },
];

pub fn percent_air(meta: Metadata) -> f32 {
    let level: Metadata = if meta >= FALLING { 0 } else { meta };
    (level as u32 + 1) as f32 / 9.0
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fluid {
    Water,
    Lava,
}

impl Fluid {
    fn of(target: Material) -> Option<Fluid> {
        match target {
            Material::Water => Some(Fluid::Water),
            Material::Lava => Some(Fluid::Lava),
            _ => None,
        }
    }

    fn at(world_map: &World, pos: BlockPos) -> Option<Fluid> {
        Fluid::of(world_map.get_block(pos).material())
    }

    fn material(self) -> Material {
        match self {
            Fluid::Water => Material::Water,
            Fluid::Lava => Material::Lava,
        }
    }

    fn holds(self, id: Block) -> bool {
        id.material() == self.material()
    }

    fn flow_decay(self, world_map: &World, pos: BlockPos) -> i32 {
        if !self.holds(world_map.get_block(pos)) {
            return -1;
        }
        world_map.get_block_metadata(pos) as i32
    }

    fn effective_flow_decay(self, world_map: &World, pos: BlockPos) -> i32 {
        let decay = self.flow_decay(world_map, pos);
        if decay >= MAX_DECAY {
            return 0;
        }
        decay
    }

    fn is_block_solid(self, world_map: &World, pos: BlockPos) -> bool {
        let target = world_map.get_block(pos).material();
        if target == self.material() {
            return false;
        }
        if target == Material::Ice {
            return false;
        }
        target.is_solid()
    }
}

pub fn flow_vector(world_map: &World, pos: BlockPos) -> Vec3 {
    let mut vector = Vec3::new(0.0, 0.0, 0.0);
    let fluid = match Fluid::at(world_map, pos) {
        Some(fluid) => fluid,
        None => return vector,
    };
    let decay = fluid.effective_flow_decay(world_map, pos);

    for direction in VECTOR_ORDER {
        let nx = pos.x + direction.dx;
        let nz = pos.z + direction.dz;
        let mut neighbor_decay = fluid.effective_flow_decay(world_map, BlockPos::new(nx, pos.y, nz));

        if neighbor_decay < 0 {
            if world_map
                .get_block(BlockPos::new(nx, pos.y, nz))
                .material()
                .is_solid()
            {
                continue;
            }
            neighbor_decay = fluid.effective_flow_decay(world_map, BlockPos::new(nx, pos.y - 1, nz));
            if neighbor_decay < 0 {
                continue;
            }
            let difference: f64 = (neighbor_decay - (decay - MAX_DECAY)) as f64;
            vector = vector.add(Vec3::new(
                direction.dx as f64 * difference,
                0.0,
                direction.dz as f64 * difference,
            ));
        } else {
            let difference: f64 = (neighbor_decay - decay) as f64;
            vector = vector.add(Vec3::new(
                direction.dx as f64 * difference,
                0.0,
                direction.dz as f64 * difference,
            ));
        }
    }

    if world_map.get_block_metadata(pos) >= FALLING {
        let blocked = fluid.is_block_solid(world_map, pos.offset(0, 0, -1))
            || fluid.is_block_solid(world_map, pos.offset(0, 0, 1))
            || fluid.is_block_solid(world_map, pos.offset(-1, 0, 0))
            || fluid.is_block_solid(world_map, pos.offset(1, 0, 0))
            || fluid.is_block_solid(world_map, pos.offset(0, 1, -1))
            || fluid.is_block_solid(world_map, pos.offset(0, 1, 1))
            || fluid.is_block_solid(world_map, pos.offset(-1, 1, 0))
            || fluid.is_block_solid(world_map, pos.offset(1, 1, 0));
        if blocked {
            vector = vector.normalize().add(Vec3::new(0.0, -6.0, 0.0));
        }
    }

    vector.normalize()
}
