//! PORT-STUB: minimal stand-in for `src/game/entity/Monster.zig`.
//!
//! `rosebed-monster` is the real port, but its `Monster` methods take
//! `rosebed-animal`'s `Animal` (and its `Players`/`PlayerView`), while the four
//! monster files here are carried over on the local [`crate::shims::animal`]
//! adapter. There is no conversion between the two `Animal` types, so adopting
//! the real `Monster` would mean rewriting every mob onto that stack (and
//! losing the carried-over behavior). Its `Tick` also carries the player roster
//! as `&[*mut Player]` behind unsafe recovery, while this crate's `mob::Tick`
//! hands out `&mut Player` directly.
//!
//! Keeps the monster state (target, attack timers, reach) and the shared AI
//! helpers. Ownership adaptation: Zig's `attack`/`attack_blocked` function
//! pointer slots recover the owning mob with `@fieldParentPtr`; Rust has no
//! field parent pointers, so [`Monster::update_action_state`] takes those two
//! behaviors as closures supplied by the mob.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::animal::{Animal, CHASE_PATH_RANGE, Chase, PlayerView, Players};
use crate::shims::entity;
use crate::shims::light;
use crate::shims::mob;
use crate::shims::raycast;
use crate::shims::world::World;

pub const MAX_HEALTH: i32 = 20;
pub const ATTACK_COOLDOWN: i32 = 20;
pub const ATTACK_REACH: f32 = 2.0;
pub const SIGHT_RANGE: f64 = 16.0;
pub const BRIGHT_LIGHT: f32 = 0.5;
pub const SKY_SPAWN_ROLL: i32 = 32;
pub const BLOCK_SPAWN_ROLL: i32 = 8;

/// The per-mob attack behavior Zig stores in `Monster.attack` /
/// `Monster.attack_blocked` function pointers. The owning mob supplies it as
/// a struct borrowing the fields the callback needs.
pub trait MonsterBehavior {
    fn attack(
        &mut self,
        monster: &mut Monster,
        animal: &mut Animal,
        world_map: &World,
        view: PlayerView,
        distance: f32,
        rand: &mut JavaRandom,
    );

    fn attack_blocked(
        &mut self,
        monster: &mut Monster,
        animal: &mut Animal,
        world_map: &World,
        view: PlayerView,
        distance: f32,
        rand: &mut JavaRandom,
    ) {
        Monster::ignore_blocked(monster, animal, world_map, view, distance, rand);
    }
}

/// The plain melee behavior used by mobs that do not override `attack`.
pub struct StrikeBehavior;

impl MonsterBehavior for StrikeBehavior {
    fn attack(
        &mut self,
        monster: &mut Monster,
        animal: &mut Animal,
        _world_map: &World,
        view: PlayerView,
        distance: f32,
        _rand: &mut JavaRandom,
    ) {
        monster.strike(animal, view, distance);
    }
}

#[derive(Clone, Debug)]
pub struct Monster {
    pub attack_strength: i32,
    pub attack_time: i32,
    pub target: Option<entity::Id>,
    pub pending_attack: bool,
    pub has_attacked: bool,
    pub needs_line_of_sight: bool,
}

impl Default for Monster {
    fn default() -> Monster {
        Monster {
            attack_strength: 2,
            attack_time: 0,
            target: None,
            pending_attack: false,
            has_attacked: false,
            needs_line_of_sight: true,
        }
    }
}

impl Monster {
    pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
        0.5 - light::brightness_at(world_map, pos, 0)
    }

    pub fn brightness_of(world_map: &World, animal: &Animal) -> f32 {
        let sample = animal.base.light_sample_position();
        light::brightness_at(world_map, BlockPos::new(sample[0], sample[1], sample[2]), 0)
    }

    pub fn can_see(animal: &Animal, world_map: &World, view: PlayerView) -> bool {
        let eye = Vec3::new(
            animal.base.position.x,
            animal.base.position.y + animal.eye_height(),
            animal.base.position.z,
        );
        let to_target = Vec3::new(
            view.position.x - eye.x,
            view.position.y + view.eye_height - eye.y,
            view.position.z - eye.z,
        );
        let reach = to_target.length();
        if reach == 0.0 {
            return true;
        }
        let along = Vec3::new(
            to_target.x / reach,
            to_target.y / reach,
            to_target.z / reach,
        );
        raycast::cast_collision(world_map, eye, along, reach).is_none()
    }

    pub fn can_spawn_here(animal: &Animal, world_map: &World, rand: &mut JavaRandom) -> bool {
        let x = util::floor_double(animal.base.position.x);
        let y = util::floor_double(animal.base.bounding_box().min_y);
        let z = util::floor_double(animal.base.position.z);

        if world_map.get_sky_light(BlockPos::new(x, y, z)) as i32
            > rand.next_int_bound(SKY_SPAWN_ROLL)
        {
            return false;
        }
        if light::level_at(world_map, BlockPos::new(x, y, z)) as i32
            > rand.next_int_bound(BLOCK_SPAWN_ROLL)
        {
            return false;
        }
        if (animal.path_weight)(world_map, BlockPos::new(x, y, z)) < 0.0 {
            return false;
        }

        let box_ = animal.base.bounding_box();
        !crate::shims::physics::is_box_obstructed(world_map, box_)
            && !crate::shims::physics::is_any_liquid(world_map, box_)
    }

    fn target_view(&self, players: Players<'_>) -> Option<PlayerView> {
        players.by_id(self.target?)
    }

    pub fn find_player_to_attack(
        &self,
        animal: &Animal,
        world_map: &World,
        players: Players<'_>,
        hostile: bool,
    ) -> Option<entity::Id> {
        if !hostile {
            return None;
        }
        let view = players.closest_to(animal.base.position, SIGHT_RANGE)?;
        if self.needs_line_of_sight && !Self::can_see(animal, world_map, view) {
            return None;
        }
        Some(view.id)
    }

    pub fn strike(&mut self, animal: &mut Animal, view: PlayerView, distance: f32) {
        if self.attack_time > 0 || distance >= ATTACK_REACH {
            return;
        }

        let box_ = animal.base.bounding_box();
        if view.position.y + view.height <= box_.min_y || view.position.y >= box_.max_y {
            return;
        }

        self.attack_time = ATTACK_COOLDOWN;
        self.pending_attack = true;
    }

    pub fn ignore_blocked(
        &mut self,
        _animal: &mut Animal,
        _world_map: &World,
        _view: PlayerView,
        _distance: f32,
        _rand: &mut JavaRandom,
    ) {
    }

    pub fn begin_tick(&mut self) {
        if self.attack_time > 0 {
            self.attack_time -= 1;
        }
    }

    fn path_to_target(&self, animal: &mut Animal, world_map: &World, players: Players<'_>) {
        let Some(view) = self.target_view(players) else {
            return;
        };
        animal.path_towards(world_map, view.position, CHASE_PATH_RANGE);
    }

    pub fn update_action_state(
        &mut self,
        animal: &mut Animal,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
        hostile: bool,
        behavior: &mut dyn MonsterBehavior,
    ) {
        if Self::brightness_of(world_map, animal) > BRIGHT_LIGHT {
            animal.entity_age += 2;
        }

        self.has_attacked = false;

        if self.target.is_none() {
            self.target = self.find_player_to_attack(animal, world_map, players, hostile);
            if self.target.is_some() {
                self.path_to_target(animal, world_map, players);
            }
        } else if let Some(view) = self.target_view(players) {
            if !view.alive {
                self.target = None;
            } else {
                let distance = animal.distance_squared_to(view.position).sqrt() as f32;
                if Self::can_see(animal, world_map, view) {
                    behavior.attack(self, animal, world_map, view, distance, rand);
                } else {
                    behavior.attack_blocked(self, animal, world_map, view, distance, rand);
                }
            }
        }

        if self.has_attacked
            || self.target.is_none()
            || (animal.path.is_some() && rand.next_int_bound(20) != 0)
        {
            if !self.has_attacked
                && ((animal.path.is_none() && rand.next_int_bound(80) == 0)
                    || rand.next_int_bound(80) == 0)
            {
                animal.find_wander_path(world_map, rand);
            }
        } else {
            self.path_to_target(animal, world_map, players);
        }

        animal.pitch = 0.0;

        if animal.path.is_some() && rand.next_int_bound(100) != 0 {
            let chase = self.target_view(players).map(|view| Chase {
                position: view.position,
                eye_height: view.eye_height,
                ceased: self.has_attacked,
            });
            animal.follow_path(rand, chase);
        } else {
            animal.idle_action_state(players, rand);
            animal.clear_path();
        }
    }

    pub fn deliver_attack(&mut self, animal: &mut Animal, context: &mut mob::Tick<'_>) {
        if !self.pending_attack {
            return;
        }
        self.pending_attack = false;

        let Some(target) = self.target else {
            return;
        };
        let world_map: &World = context.world_map;
        let Some(player) = context
            .roster
            .iter_mut()
            .find(|player| player.base.id == target)
        else {
            return;
        };
        if player.health <= 0 {
            return;
        }
        if world_map
            .difficulty
            .scale_hostile_damage(self.attack_strength)
            != 0
        {
            // PORT-STUB: `Entities.quarryOf` and the wolf-defence side effect
            // live on the entity list. Its real port (`rosebed-entities`)
            // depends on this crate, so no entity list is modelled here; the
            // ported wolf AI (`rosebed-monsters-rare::wolf`) is typed over
            // `rosebed-animal`'s `Animal`, not the local adapter's. The player
            // damage below is still applied.
        }
        player.hurt_by_hostile(world_map, self.attack_strength, Some(animal.base.position));
    }
}
