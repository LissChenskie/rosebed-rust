//! Port of `src/game/entity/Monster.zig`.
//!
//! The shared AI of every hostile mob: picking a player to chase, checking
//! line of sight, the melee strike with its cooldown, and the dark/dry spawn
//! gate.
//!
//! The entity, animal, world, block, physics and raycast modules are the real
//! workspace ports (`rosebed-entity`, `rosebed-animal`, `rosebed-world`,
//! `rosebed-block`, `rosebed-game-physics`). The remaining local adapters are
//! marked `// PORT-STUB:` with the exact reason they are kept.

use rosebed_core::math::util;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::JavaRandom;
use rosebed_game_physics::{physics, raycast};

pub use rosebed_animal::animal::{Animal, Attacker, Chase, PlayerView, Players, Spec};
pub use rosebed_block::block::Block;
pub use rosebed_entity::entity::{Entity, Id as EntityId, NO_ID};
pub use rosebed_player::player::Player;
pub use rosebed_world::world::World;

use rosebed_animal::animal::CHASE_PATH_RANGE;

// ---------------------------------------------------------------------------
// PORT-STUB: `light` queries (`src/world/light.zig`).
//
// `rosebed-light` is the real port, but its `level_at`/`brightness_at` take the
// crate's own `rosebed_light::light::world::World` container: `rosebed-light`
// cannot name `rosebed_world::World` without a dependency cycle. These two
// queries mirror the engine's reads over the real `World`; the brightness ramp
// is the engine's own table (also stored in `World::brightness`).
// ---------------------------------------------------------------------------
pub mod light {
    use rosebed_block::block::Block;
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_world::world::World;

    pub use rosebed_light::light::{BRIGHTNESS_TABLE, MAX_LEVEL, brightness_table};

    fn stored_level_at(world_map: &World, pos: BlockPos) -> u8 {
        let sky = world_map
            .get_sky_light(pos)
            .saturating_sub(world_map.skylight_subtracted);
        sky.max(world_map.get_block_light(pos))
    }

    fn borrows_neighbor_light(id: Block) -> bool {
        matches!(
            id,
            Block::slab | Block::stairs_wood | Block::stairs_cobblestone
        )
    }

    pub fn level_at(world_map: &World, pos: BlockPos) -> u8 {
        if !borrows_neighbor_light(world_map.get_block(pos)) {
            return stored_level_at(world_map, pos);
        }
        let mut level = stored_level_at(world_map, pos.offset(0, 1, 0));
        level = level.max(stored_level_at(world_map, pos.offset(1, 0, 0)));
        level = level.max(stored_level_at(world_map, pos.offset(-1, 0, 0)));
        level = level.max(stored_level_at(world_map, pos.offset(0, 0, 1)));
        level = level.max(stored_level_at(world_map, pos.offset(0, 0, -1)));
        level
    }

    pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
        world_map.brightness[level_at(world_map, pos).max(minimum) as usize]
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `mob.Tick` (`src/game/mob.zig`).
//
// `rosebed-mobs` is the real port, but its `Tick` is typed against that crate's
// own `Animal`/`Players`/`World` shims (`rosebed-animal`'s `Animal` is a
// different type) and its roster is `&[&Player]`, so it can neither carry the
// real `Animal` this port ticks nor hand out the `&mut Player` that
// `Monster.deliverAttack` damages. This adapter keeps only the fields the
// attack path reads.
// ---------------------------------------------------------------------------
pub struct Tick<'a> {
    pub entities: *mut (),
    pub world_map: &'a World,
    pub roster: &'a [*mut Player],
    pub players: Players<'a>,
    pub rand: &'a mut JavaRandom,
}

impl Tick<'_> {
    pub fn player_by_id(&self, id: EntityId) -> Option<&mut Player> {
        for &player in self.roster {
            // SAFETY: mirrors the Zig roster of mutable pointers; the caller
            // owns the players and keeps them alive for the tick.
            let player = unsafe { &mut *player };
            if player.base.id == id {
                return Some(player);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `Entities.quarryOf` (`src/game/Entities.zig`) and
// `Wolf.defendOwner` (`src/game/entity/Wolf.zig`).
//
// `rosebed-entities`' `Entities::quarry_of` is typed against that crate's own
// bundled `animal`/`wolf` shims (it does not depend on `rosebed-animal`), and
// the ported wolf pack AI lives in `rosebed-monsters-rare::wolf`, which this
// Monster.zig port does not depend on. This adapter keeps the lookup shape
// over the real `Attacker`/`Player`/`mob` types; the pack alert stays a no-op.
// ---------------------------------------------------------------------------
pub mod wolf {
    use rosebed_mobs::mob;

    use super::*;

    #[derive(Clone, Copy, Debug)]
    pub enum Quarry {
        Player(EntityId),
        Mob { type_id: mob::Id, animal: *mut Animal },
    }

    pub fn defend_owner(_entities: &Entities, _victim: &Player, _attacker: Quarry, _pvp: bool) {
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Entities;

impl Entities {
    pub fn quarry_of(&self, source: Option<Attacker>) -> Option<wolf::Quarry> {
        let from = source?;
        if from.player != NO_ID {
            return Some(wolf::Quarry::Player(from.player));
        }
        None
    }
}

// PORT-STUB: `src/world/testing.zig` (`flatWorld`); `rosebed-world` ships no
// testing helper, so the ported tests build the flat floor inline.
pub mod testing {
    use rosebed_chunk::chunk::WIDTH;

    use super::*;

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x as u32, y, z as u32, Block::stone);
                    y += 1;
                }
            }
        }
        w
    }
}

// ---------------------------------------------------------------------------
// The port proper: `src/game/entity/Monster.zig`.
// ---------------------------------------------------------------------------

/// The `attack`/`attack_blocked` hook signature from the Zig struct.
pub type AttackFn = fn(&mut Monster, &mut Animal, &World, PlayerView, f32, &mut JavaRandom);

/// A hostile mob's shared AI state.
#[derive(Clone, Copy)]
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

pub const MAX_HEALTH: i32 = 20;
pub const ATTACK_COOLDOWN: i32 = 20;
pub const ATTACK_REACH: f32 = 2.0;
pub const SIGHT_RANGE: f64 = 16.0;
pub const BRIGHT_LIGHT: f32 = 0.5;
pub const SKY_SPAWN_ROLL: i32 = 32;
pub const BLOCK_SPAWN_ROLL: i32 = 8;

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
    pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
        0.5 - light::brightness_at(world_map, pos, 0)
    }

    pub fn brightness_of(world_map: &World, animal: &Animal) -> f32 {
        let sample = animal.base.light_sample_position();
        light::brightness_at(
            world_map,
            BlockPos::new(sample[0], sample[1], sample[2]),
            0,
        )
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

        let bbox = animal.base.bounding_box();
        !physics::is_box_obstructed(world_map, bbox) && !physics::is_any_liquid(world_map, bbox)
    }

    fn target_view(&self, players: Players) -> Option<PlayerView> {
        players.by_id(self.target?)
    }

    pub fn find_player_to_attack(
        &self,
        animal: &Animal,
        world_map: &World,
        players: Players,
        hostile: bool,
    ) -> Option<EntityId> {
        if !hostile {
            return None;
        }
        let view = players.closest_to(animal.base.position, SIGHT_RANGE)?;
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
        if self.attack_time > 0 || distance >= ATTACK_REACH {
            return;
        }

        let bbox = animal.base.bounding_box();
        if view.position.y + view.height <= bbox.min_y || view.position.y >= bbox.max_y {
            return;
        }

        self.attack_time = ATTACK_COOLDOWN;
        self.pending_attack = true;
    }

    fn ignore_blocked(
        _self: &mut Monster,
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

    fn path_to_target(&mut self, animal: &mut Animal, world_map: &World, players: Players) {
        let Some(view) = self.target_view(players) else {
            return;
        };
        animal.path_towards(world_map, view.position, CHASE_PATH_RANGE);
    }

    pub fn update_action_state(
        &mut self,
        animal: &mut Animal,
        world_map: &World,
        players: Players,
        rand: &mut JavaRandom,
        hostile: bool,
    ) {
        if Monster::brightness_of(world_map, animal) > BRIGHT_LIGHT {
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
            let chase: Option<Chase> = self.target_view(players).map(|view| Chase {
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

    pub fn deliver_attack(&mut self, animal: &mut Animal, context: Tick) {
        if !self.pending_attack {
            return;
        }
        self.pending_attack = false;

        let Some(target) = self.target else {
            return;
        };
        let Some(player) = context.player_by_id(target) else {
            return;
        };
        if player.health <= 0 {
            return;
        }
        if context.world_map.difficulty.scale_hostile_damage(self.attack_strength) != 0 {
            // SAFETY: `entities` is the opaque pointer `Mob.Tick` carries in
            // the Zig source; the caller guarantees it points at a live
            // `Entities`.
            let entities: &Entities = unsafe { &*context.entities.cast::<Entities>() };
            if let Some(from) = entities.quarry_of(Some(Attacker {
                position: animal.base.position,
                mob: animal.base.id,
                ..Attacker::default()
            })) {
                wolf::defend_owner(entities, player, from, context.world_map.pvp);
            }
        }
        player.hurt_by_hostile(
            context.world_map,
            self.attack_strength,
            Some(animal.base.position),
        );
    }
}

#[cfg(test)]
mod tests {
    use rosebed_animal::animal::spawn;

    use super::*;

    #[test]
    fn a_monster_reaches_only_a_player_standing_beside_it_and_then_waits_out_its_cooldown() {
        let w = testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
                ..Spec::default()
            },
        );
        let mut monster = Monster {
            attack_strength: 5,
            ..Monster::default()
        };

        let beside = PlayerView {
            position: Vec3::new(9.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        (monster.attack)(&mut monster, &mut animal, &w, beside, 1.0, &mut rand);
        assert!(monster.pending_attack);
        assert_eq!(ATTACK_COOLDOWN, monster.attack_time);

        monster.pending_attack = false;
        (monster.attack)(&mut monster, &mut animal, &w, beside, 1.0, &mut rand);
        assert!(!monster.pending_attack);

        monster.attack_time = 0;
        (monster.attack)(&mut monster, &mut animal, &w, beside, ATTACK_REACH, &mut rand);
        assert!(!monster.pending_attack);

        let overhead = PlayerView {
            position: Vec3::new(8.5, 4.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        (monster.attack)(&mut monster, &mut animal, &w, overhead, 1.0, &mut rand);
        assert!(!monster.pending_attack);

        animal.base.position.y = 1.0;
    }

    #[test]
    fn a_monster_that_is_not_hostile_looks_for_nobody_to_attack() {
        let w = testing::flat_world(1);

        let animal = spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
                ..Spec::default()
            },
        );
        let monster = Monster::default();

        let player = PlayerView {
            id: 3,
            position: Vec3::new(12.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        let players = Players::one(&player);

        assert!(monster.find_player_to_attack(&animal, &w, players, false).is_none());
        assert_eq!(
            3,
            monster.find_player_to_attack(&animal, &w, players, true).unwrap()
        );
    }

    #[test]
    fn a_monster_loses_sight_of_a_player_it_cannot_reach_through_a_wall() {
        let mut w = testing::flat_world(1);

        let animal = spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
                ..Spec::default()
            },
        );
        let monster = Monster::default();

        let player = PlayerView {
            id: 3,
            position: Vec3::new(11.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };

        assert!(Monster::can_see(&animal, &w, player));

        let mut y: i32 = 1;
        while y <= 4 {
            w.set_block(BlockPos::new(10, y, 8), Block::stone);
            y += 1;
        }
        assert!(!Monster::can_see(&animal, &w, player));
        assert!(
            monster
                .find_player_to_attack(&animal, &w, Players::one(&player), true)
                .is_none()
        );

        let blind = Monster {
            needs_line_of_sight: false,
            ..monster
        };
        assert_eq!(
            3,
            blind
                .find_player_to_attack(&animal, &w, Players::one(&player), true)
                .unwrap()
        );
    }

    #[test]
    fn a_monster_only_spawns_in_the_dark_in_a_clear_dry_space() {
        let mut w = testing::flat_world(1);

        let mut rand = JavaRandom::new(4);
        let mut animal = spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.6,
                height: 1.8,
                ..Spec::default()
            },
        );
        animal.path_weight = Monster::block_path_weight;

        let mut dark_spawns: u32 = 0;
        for _ in 0..100 {
            if Monster::can_spawn_here(&animal, &w, &mut rand) {
                dark_spawns += 1;
            }
        }
        assert!(dark_spawns > 0);

        w.get_chunk_mut(0, 0).unwrap().set_sky_light(8, 1, 8, 15);
        for _ in 0..100 {
            assert!(!Monster::can_spawn_here(&animal, &w, &mut rand));
        }

        w.get_chunk_mut(0, 0).unwrap().set_sky_light(8, 1, 8, 0);
        w.set_block(BlockPos::new(8, 2, 8), Block::stone);
        for _ in 0..100 {
            assert!(!Monster::can_spawn_here(&animal, &w, &mut rand));
        }
    }
}
