//! PORT-STUB: the Monster AI the six rarer monsters drive.
//!
//! `rosebed-monster` is the real `Monster.zig` port, but it is self-contained:
//! it depends only on `rosebed-core` and types its `Monster`, `Animal`,
//! `World`, `Entity`, `Player` and `Tick` against its own bundled shims. It
//! cannot operate on the real `rosebed-animal::animal::Animal` /
//! `rosebed-world::World` without forking the entity model, so the attack and
//! targeting state machine is kept here, ported from the same Zig source, over
//! the real entity and world types.

use rosebed_core::math::util;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::animal::{Animal, EntityId, PlayerView, Players};
use crate::shim::mob;
use crate::shim::physics;
use crate::shim::raycast;
use crate::shim::world::{self, JavaRandom, World};

pub type AttackFn =
    fn(&mut Monster, &mut Animal, &World, PlayerView, f32, &mut JavaRandom);

pub struct Monster {
    pub attack_strength: i32,
    pub attack_time: i32,
    pub target: Option<EntityId>,
    pub pending_attack: bool,
    pub has_attacked: bool,
    pub needs_line_of_sight: bool,
    pub attack: AttackFn,
    pub attack_blocked: AttackFn,
}

pub use rosebed_monster::monster::{
    ATTACK_COOLDOWN as attack_cooldown, ATTACK_REACH as attack_reach,
    BLOCK_SPAWN_ROLL as block_spawn_roll, BRIGHT_LIGHT as bright_light, MAX_HEALTH as max_health,
    SIGHT_RANGE as sight_range, SKY_SPAWN_ROLL as sky_spawn_roll,
};

impl Default for Monster {
    fn default() -> Monster {
        Monster {
            attack_strength: 2,
            attack_time: 0,
            target: None,
            pending_attack: false,
            has_attacked: false,
            needs_line_of_sight: true,
            attack: Monster::strike,
            attack_blocked: Monster::ignore_blocked,
        }
    }
}

impl Monster {
    pub fn with_attack_strength(attack_strength: i32) -> Monster {
        Monster { attack_strength, ..Monster::default() }
    }

    pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
        0.5 - world::light::brightness_at(world_map, pos, 0)
    }

    pub fn brightness_of(world_map: &World, animal: &Animal) -> f32 {
        let sample = animal.base.light_sample_position();
        world::light::brightness_at(world_map, BlockPos::new(sample[0], sample[1], sample[2]), 0)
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
        let reach = to_target.length_squared().sqrt();
        if reach == 0.0 {
            return true;
        }

        let along = Vec3::new(to_target.x / reach, to_target.y / reach, to_target.z / reach);
        raycast::cast_collision(world_map, eye, along, reach).is_none()
    }

    pub fn can_spawn_here(animal: &Animal, world_map: &World, rand: &mut JavaRandom) -> bool {
        let x = util::floor_double(animal.base.position.x);
        let y = util::floor_double(animal.base.bounding_box().min_y);
        let z = util::floor_double(animal.base.position.z);

        if world_map.get_sky_light(BlockPos::new(x, y, z)) as i32
            > rand.next_int_bound(sky_spawn_roll)
        {
            return false;
        }
        if world::light::level_at(world_map, BlockPos::new(x, y, z)) as i32
            > rand.next_int_bound(block_spawn_roll)
        {
            return false;
        }
        if (animal.path_weight)(world_map, BlockPos::new(x, y, z)) < 0.0 {
            return false;
        }

        let bbox = animal.base.bounding_box();
        !physics::is_box_obstructed(world_map, bbox) && !physics::is_any_liquid(world_map, bbox)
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
    ) -> Option<EntityId> {
        if !hostile {
            return None;
        }
        let view = players.closest_to(animal.base.position, sight_range)?;
        if self.needs_line_of_sight && !Monster::can_see(animal, world_map, view) {
            return None;
        }
        Some(view.id)
    }

    pub fn strike(
        &mut self,
        animal: &mut Animal,
        _world_map: &World,
        view: PlayerView,
        distance: f32,
        _rand: &mut JavaRandom,
    ) {
        if self.attack_time > 0 || distance >= attack_reach {
            return;
        }

        let bbox = animal.base.bounding_box();
        if view.position.y + view.height <= bbox.min_y || view.position.y >= bbox.max_y {
            return;
        }

        self.attack_time = attack_cooldown;
        self.pending_attack = true;
    }

    fn ignore_blocked(
        &mut self,
        _animal: &mut Animal,
        _world_map: &World,
        _view: PlayerView,
        _distance: f32,
        _rand: &mut JavaRandom,
    ) {
    }

    pub fn begin_tick(&mut self, _animal: &mut Animal) {
        if self.attack_time > 0 {
            self.attack_time -= 1;
        }
    }

    fn path_to_target(
        &mut self,
        animal: &mut Animal,
        world_map: &World,
        players: Players<'_>,
    ) {
        let Some(view) = self.target_view(players) else { return };
        animal.path_towards(world_map, view.position, crate::shim::animal::chase_path_range);
    }

    pub fn update_action_state(
        &mut self,
        animal: &mut Animal,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
        hostile: bool,
    ) {
        if Monster::brightness_of(world_map, animal) > bright_light {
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
                let distance: f32 = animal.distance_squared_to(view.position).sqrt() as f32;
                if Monster::can_see(animal, world_map, view) {
                    let attack = self.attack;
                    attack(self, animal, world_map, view, distance, rand);
                } else {
                    let attack_blocked = self.attack_blocked;
                    attack_blocked(self, animal, world_map, view, distance, rand);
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
            let chase = match self.target_view(players) {
                Some(view) => Some(crate::shim::animal::Chase {
                    position: view.position,
                    eye_height: view.eye_height,
                    ceased: self.has_attacked,
                }),
                None => None,
            };
            animal.follow_path(rand, chase);
        } else {
            animal.idle_action_state(players, rand);
            animal.clear_path();
        }
    }

    pub fn deliver_attack(&mut self, animal: &mut Animal, context: mob::Tick<'_>) {
        if !self.pending_attack {
            return;
        }
        self.pending_attack = false;

        let Some(target) = self.target else { return };
        let Some(player) = context.player_by_id(target) else { return };
        let player = unsafe { &mut *player };
        if player.health <= 0 {
            return;
        }
        if context.world_map.difficulty.scale_hostile_damage(self.attack_strength) != 0 {
            let entities = unsafe { &mut *context.entities };
            if let Some(from) =
                entities.quarry_of(crate::shim::entities::QuarrySource {
                    position: animal.base.position,
                    mob: animal.base.id,
                })
            {
                crate::wolf::defend_owner(entities, player, from, context.world_map.pvp);
            }
        }
        player.hurt_by_hostile(
            context.world_map,
            self.attack_strength,
            Some(animal.base.position),
        );
    }
}
