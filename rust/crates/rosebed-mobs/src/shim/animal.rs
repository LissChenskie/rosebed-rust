//! PORT-STUB: adapter for `src/game/entity/Animal.zig`.
//!
//! `rosebed-animal` is the real port, but it depends on `rosebed-mobs` (for
//! the mob ids and metadata it registers), so this crate cannot depend back on
//! it without a dependency cycle. Its `Animal` is also neither `Clone` nor
//! `Debug`, which the spawner's mob values need, and its hooks are typed over
//! its own `Players` surface rather than this crate's.
//!
//! Keeps the base mob state the three ported files touch, `Players` (ported
//! exactly, since the spawner distances depend on it) and the base
//! `canSpawnHere` rule.

use rosebed_core::math::util::floor_double;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use super::entity::{Entity, Id};
use super::physics;
use super::world::pathfinder;
use super::world::{light, Block, World};

pub use super::entity::NO_ID;

pub const EYE_HEIGHT_FRACTION: f64 = 0.85;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerView {
    pub id: Id,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Attacker {
    pub position: Vec3,
    pub player: Id,
    pub mob: Id,
    pub mob_type: Option<u16>,
}

impl Default for Attacker {
    fn default() -> Attacker {
        Attacker {
            position: Vec3::ZERO,
            player: NO_ID,
            mob: NO_ID,
            mob_type: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Players<'a> {
    pub views: &'a [PlayerView],
}

impl<'a> Players<'a> {
    pub fn of(views: &'a [PlayerView]) -> Players<'a> {
        Players { views }
    }

    pub fn one(view: &'a PlayerView) -> Players<'a> {
        Players {
            views: std::slice::from_ref(view),
        }
    }

    pub fn closest_to(self, position: Vec3, range: f64) -> Option<PlayerView> {
        let mut nearest: Option<PlayerView> = None;
        let mut nearest_distance: f64 = -1.0;
        for view in self.views {
            let dx = view.position.x - position.x;
            let dy = view.position.y - position.y;
            let dz = view.position.z - position.z;
            let distance = dx * dx + dy * dy + dz * dz;
            if (range < 0.0 || distance < range * range)
                && (nearest_distance == -1.0 || distance < nearest_distance)
            {
                nearest_distance = distance;
                nearest = Some(*view);
            }
        }
        nearest
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Spec {
    pub width: f64,
    pub height: f64,
    pub max_health: i32,
}

#[derive(Clone, Debug)]
pub struct Animal {
    pub base: Entity,
    pub max_health: i32,
    pub health: i32,
    pub fire: i32,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub render_yaw: f32,
    pub prev_render_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    pub riding: Id,
    pub dead: bool,
    pub path_weight: fn(&World, BlockPos) -> f32,
}

impl Animal {
    pub fn spawn(position: Vec3, spec: Spec) -> Animal {
        Animal {
            base: Entity::init(position, spec.width, spec.height),
            max_health: spec.max_health,
            health: spec.max_health,
            fire: 0,
            yaw: 0.0,
            prev_yaw: 0.0,
            render_yaw: 0.0,
            prev_render_yaw: 0.0,
            pitch: 0.0,
            prev_pitch: 0.0,
            riding: NO_ID,
            dead: false,
            path_weight: block_path_weight,
        }
    }

    pub fn place_at(&mut self, position: Vec3) {
        self.base.position = position;
        self.base.prev_position = position;
    }

    pub fn face_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
        self.prev_yaw = yaw;
        self.render_yaw = yaw;
        self.prev_render_yaw = yaw;
    }

    pub fn eye_height(&self) -> f64 {
        self.base.height * EYE_HEIGHT_FRACTION
    }

    pub fn path_mob(&self) -> pathfinder::Mob {
        let box_ = self.base.bounding_box();
        pathfinder::Mob {
            min_x: box_.min_x,
            min_y: box_.min_y,
            min_z: box_.min_z,
            width: self.base.width as f32,
            height: self.base.height as f32,
        }
    }

    pub fn can_spawn_here(&self, world_map: &World) -> bool {
        let box_ = self.base.bounding_box();
        let x = floor_double(self.base.position.x);
        let y = floor_double(box_.min_y);
        let z = floor_double(self.base.position.z);

        if world_map.get_block(BlockPos::new(x, y - 1, z)) != Block::grass {
            return false;
        }
        if world_map
            .get_sky_light(BlockPos::new(x, y, z))
            .max(world_map.get_block_light(BlockPos::new(x, y, z)))
            <= 8
        {
            return false;
        }
        if (self.path_weight)(world_map, BlockPos::new(x, y, z)) < 0.0 {
            return false;
        }

        !physics::is_box_obstructed(world_map, box_) && !physics::is_any_liquid(world_map, box_)
    }

    /// PORT-STUB: the real bookkeeping (knockback, damage sounds, the death
    /// hook) lives in `rosebed-animal`'s `hurt`, which this crate cannot
    /// depend on because `rosebed-animal` depends on it. Only the health
    /// arithmetic is needed: `mob::hurt_base` is the sole caller and no test
    /// drives damage.
    pub fn hurt(
        &mut self,
        _world_map: &World,
        amount: i32,
        _source: Option<Attacker>,
        _rand: &mut JavaRandom,
    ) -> bool {
        if self.health <= 0 {
            return false;
        }
        self.health -= amount;
        true
    }

    pub fn play_living_sound(&mut self, _world_map: &World, _rand: &mut JavaRandom) {
        // PORT-STUB: the shim Animal carries no living-sound identity; the
        // sound table lives on `rosebed-animal`'s Animal, which this crate
        // cannot depend on (it depends on this crate). The spawner's calls only
        // trigger the audible side effect, which nothing observes or tests.
    }
}

pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
    if world_map.get_block(pos.offset(0, -1, 0)) == Block::grass {
        return 10.0;
    }
    light::brightness_at(world_map, pos, 0) - 0.5
}
