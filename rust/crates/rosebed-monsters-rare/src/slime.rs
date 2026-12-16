//! Port of `src/game/entity/Slime.zig`.

use rosebed_core::math::util;
use rosebed_core::math::Vec3;

use crate::shim::animal::{self, Animal, Players};
use crate::shim::assets;
use crate::shim::gpa::Gpa;
use crate::shim::mob::{self, Tick};
use crate::shim::raycast;
use crate::shim::world::{self, Chunk, JavaRandom, World};
use crate::shim::AnyResult;

/// `@fieldParentPtr("animal", animal)`: `animal` is the first field of a
/// `#[repr(C)]` struct, so the pointer is the same address.
fn parent<'a>(animal: *mut Animal) -> &'a mut Slime {
    unsafe { &mut *animal.cast::<Slime>() }
}

fn parent_const<'a>(animal: *const Animal) -> &'a Slime {
    unsafe { &*animal.cast::<Slime>() }
}

#[repr(C)]
pub struct Slime {
    pub animal: Animal,
    pub size: u8,
    pub squish: f32,
    pub prev_squish: f32,
    pub jump_delay: i32,
    pub pending_drops: u8,
    pub landed: bool,
}

pub const size_scale: f64 = 0.6;
pub const sight_range: f64 = 16.0;
pub const chunk_salt: i64 = 987234911;
pub const spawn_ceiling: f64 = 16.0;
pub const split_count: usize = 4;
pub const landing_squish: f32 = -0.5;
pub const jump_squish: f32 = 1.0;
pub const squish_decay: f32 = 0.6;
pub const particles_per_size: usize = 8;
pub const player_sight_height: f64 = 0.12;
pub const squish_pitch_bend: f32 = 0.8;
pub const squish_land_size: u8 = 2;
pub const squish_jump_size: u8 = 1;
pub const attack_volume: f32 = 1.0;
pub const collide_reach: f64 = 1.0;

pub fn spec_for(size: u8) -> animal::Spec {
    let extent = size_scale * size as f64;
    animal::Spec {
        width: extent,
        height: extent,
        max_health: size as i32 * size as i32,
        hurt_sound: Some(assets::sounds::mob::slime::slime),
        death_sound: Some(assets::sounds::mob::slime::slime),
        sound_volume: 0.6,
        ..animal::Spec::DEFAULT
    }
}

fn init(position: Vec3, size: u8) -> Slime {
    let mut slime = Slime {
        animal: Animal::spawn(position, spec_for(size)),
        size,
        squish: 0.0,
        prev_squish: 0.0,
        jump_delay: 0,
        pending_drops: 0,
        landed: false,
    };
    slime.animal.on_death = drop_few_items;
    slime.animal.action_state = update_action_state;
    slime
}

pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Slime {
    let rolled = 1u8 << rand.next_int_bound(3) as u8;
    let delay = rand.next_int_bound(20) + 10;

    let mut slime = init(position, rolled);
    slime.jump_delay = delay;
    slime
}

impl Slime {
    pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Slime {
        crate::slime::spawn(position, rand)
    }

    pub fn deinit(&mut self, gpa: Gpa) {
        self.animal.deinit(gpa);
    }

    pub fn set_size(&mut self, size: u8) {
        let spec = spec_for(size);
        self.size = size;
        self.animal.base.width = spec.width;
        self.animal.base.height = spec.height;
        self.animal.max_health = spec.max_health;
        self.animal.health = spec.max_health;
    }

    pub fn tick(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.prev_squish = self.squish;
        let was_on_ground = self.animal.base.on_ground;

        self.animal.tick(gpa, world_map, players, rand)?;

        self.landed = self.animal.base.on_ground && !was_on_ground;
        if self.landed {
            self.squish = landing_squish;
        }
        self.squish *= squish_decay;
        Ok(())
    }

    fn play_squish(&self, world_map: &World, pitch: f32) {
        world_map.play_sound_effect(
            self.animal.base.position,
            assets::sounds::mob::slime::slime,
            self.animal.sound_volume,
            pitch,
        );
    }

    fn play_attack(&self, world_map: &World, rand: &mut JavaRandom) {
        world_map.play_sound_effect(
            self.animal.base.position,
            assets::sounds::mob::slime::slimeattack,
            attack_volume,
            (rand.next_float() - rand.next_float()) * 0.2 + 1.0,
        );
    }

    fn closest_player(&self, players: Players<'_>, range: f64) -> Option<animal::PlayerView> {
        let view = players.closest_to(self.animal.base.position, -1.0)?;
        if self.animal.distance_squared_to(player_position(view)) >= range * range {
            return None;
        }
        Some(view)
    }

    fn can_see_player(&self, world_map: &World, view: animal::PlayerView) -> bool {
        let eye = Vec3::new(
            self.animal.base.position.x,
            self.animal.base.position.y + self.animal.eye_height(),
            self.animal.base.position.z,
        );
        let sight = player_position(view);
        let to_player = Vec3::new(
            sight.x - eye.x,
            sight.y + player_sight_height - eye.y,
            sight.z - eye.z,
        );
        let reach = to_player.length_squared().sqrt();
        if reach == 0.0 {
            return true;
        }

        let along = Vec3::new(to_player.x / reach, to_player.y / reach, to_player.z / reach);
        raycast::cast_collision(world_map, eye, along, reach).is_none()
    }

    pub fn attack_damage(&self, world_map: &World, view: animal::PlayerView) -> Option<i32> {
        if self.size <= 1 {
            return None;
        }
        if !self.can_see_player(world_map, view) {
            return None;
        }

        let reach = size_scale * self.size as f64;
        if self.animal.distance_squared_to(player_position(view)) >= reach * reach {
            return None;
        }

        Some(self.size as i32)
    }

    pub fn can_spawn_here(
        &self,
        world_map: &World,
        world_seed: i64,
        rand: &mut JavaRandom,
    ) -> bool {
        if self.size != 1 && !world_map.difficulty.at_least(world::Difficulty::easy) {
            return false;
        }
        if rand.next_int_bound(10) != 0 {
            return false;
        }

        let chunk_x = util::floor_double(self.animal.base.position.x).div_euclid(Chunk::width);
        let chunk_z = util::floor_double(self.animal.base.position.z).div_euclid(Chunk::width);
        let mut chunk_rand = JavaRandom::new(chunk_seed(chunk_x, chunk_z, world_seed, chunk_salt));
        if chunk_rand.next_int_bound(10) != 0 {
            return false;
        }

        self.animal.base.position.y < spawn_ceiling
    }

    pub fn render_squish(&self, partial_ticks: f32) -> f32 {
        self.prev_squish + (self.squish - self.prev_squish) * partial_ticks
    }

    pub fn to_record(&self) -> world::entity_nbt::Slime {
        world::entity_nbt::Slime {
            living: self.animal.to_record(),
            size: self.size as i32 - 1,
        }
    }

    pub fn from_record(record: world::entity_nbt::Slime) -> Slime {
        let size: u8 = (record.size + 1).clamp(1, 255) as u8;
        let mut slime = init(record.living.position, size);
        slime.animal.restore(record.living);
        slime.set_size(size);
        slime
    }

    pub fn splits_apart(&self) -> bool {
        self.size > 1 && self.animal.health == 0
    }

    pub fn split_offset(&self, index: usize) -> Vec3 {
        let spread = self.size as f32 / 4.0;
        let dx = ((index % 2) as f32 - 0.5) * spread;
        let dz = ((index / 2) as f32 - 0.5) * spread;
        Vec3::new(
            self.animal.base.position.x + dx as f64,
            self.animal.base.position.y + 0.5,
            self.animal.base.position.z + dz as f64,
        )
    }

    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_drops == 0 {
            return None;
        }
        let drops = Drops { count: self.pending_drops };
        self.pending_drops = 0;
        Some(drops)
    }
}

fn player_position(view: animal::PlayerView) -> Vec3 {
    Vec3::new(
        view.position.x,
        view.position.y + view.eye_height,
        view.position.z,
    )
}

fn update_action_state(
    animal: &mut Animal,
    _gpa: Gpa,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) -> AnyResult<()> {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Slime>()) };

    animal.despawn_check(players, rand);

    let target = self_.closest_player(players, sight_range);
    if let Some(view) = target {
        animal.face_entity(view.position, view.eye_height, 10.0, 20.0);
    }

    let mut jumps = false;
    if animal.base.on_ground {
        jumps = self_.jump_delay <= 0;
        self_.jump_delay -= 1;
    }

    if jumps {
        self_.jump_delay = rand.next_int_bound(20) + 10;
        if target.is_some() {
            self_.jump_delay /= 3;
        }

        animal.is_jumping = true;
        if self_.size > squish_jump_size {
            self_.play_squish(
                world_map,
                ((rand.next_float() - rand.next_float()) * 0.2 + 1.0) * squish_pitch_bend,
            );
        }
        self_.squish = jump_squish;
        animal.move_strafing = 1.0 - rand.next_float() * 2.0;
        animal.move_forward = self_.size as f32;
    } else {
        animal.is_jumping = false;
        if animal.base.on_ground {
            animal.move_strafing = 0.0;
            animal.move_forward = 0.0;
        }
    }
    Ok(())
}

fn drop_few_items(animal: &mut Animal, rand: &mut JavaRandom) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Slime>()) };
    if self_.size != 1 {
        return;
    }
    self_.pending_drops = rand.next_int_bound(3) as u8;
}

#[derive(Clone, Copy)]
pub struct Drops {
    pub count: u8,
}

impl Drops {
    pub fn stack(self) -> world::Stack {
        world::Stack {
            id: world::Id::item(world::Item::slime_ball),
            count: 1,
            meta: 0,
        }
    }
}

pub fn chunk_seed(chunk_x: i32, chunk_z: i32, world_seed: i64, salt: i64) -> i64 {
    let x_squared: i32 = chunk_x.wrapping_mul(chunk_x).wrapping_mul(4987142);
    let x_linear: i32 = chunk_x.wrapping_mul(5947611);
    let z_squared: i32 = chunk_z.wrapping_mul(chunk_z);
    let z_linear: i32 = chunk_z.wrapping_mul(389711);

    let mixed = world_seed
        .wrapping_add(x_squared as i64)
        .wrapping_add(x_linear as i64)
        .wrapping_add((z_squared as i64).wrapping_mul(4392871))
        .wrapping_add(z_linear as i64);
    mixed ^ salt
}

pub const wire_id: u8 = 55;
pub const watched_size: u8 = 16;

pub static mob_type: mob::Type = mob::Type {
    name: world::entity_nbt::slime_id,
    wire_id: Some(wire_id),
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    can_spawn_here: mob_can_spawn_here,
    after_tick: mob_after_tick,
    on_death: mob_on_death,
    watch: mob_watch,
    adopt: mob_adopt,
    ..mob::DEFAULT_TYPE
};

pub(crate) fn mob_watch(animal: *const Animal, out: &mut mob::Watched) {
    let self_ = parent_const(animal);
    out.add(watched_size, mob::MetadataValue::byte(self_.size as i8));
}

pub(crate) fn mob_adopt(animal: *mut Animal, metadata: &mob::Metadata) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Slime>()) };
    let Some(size) = metadata.byte_at(watched_size) else { return };
    if size <= 0 {
        return;
    }
    self_.set_size(size as u8);
}

fn mob_spawn(gpa: Gpa, position: Vec3, rand: &mut JavaRandom) -> AnyResult<*mut Animal> {
    let self_ = gpa.create(spawn(position, rand));
    Ok(unsafe { &mut (*self_).animal })
}

fn mob_tick(
    animal: *mut Animal,
    gpa: Gpa,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) -> AnyResult<()> {
    parent(animal).tick(gpa, world_map, players, rand)
}

fn mob_take_drops(animal: *mut Animal) -> Option<mob::Drops> {
    let self_ = parent(animal);
    let drops = self_.take_drops()?;
    Some(mob::Drops { count: drops.count, stack: drops.stack() })
}

fn mob_store(animal: *mut Animal, gpa: Gpa) -> AnyResult<world::nbt::Tag> {
    world::entity_nbt::store_slime(gpa, parent_const(animal).to_record())
}

fn mob_load(gpa: Gpa, entity: &world::nbt::Compound) -> AnyResult<Option<*mut Animal>> {
    let Some(record) = world::entity_nbt::load_slime(entity) else { return Ok(None) };
    let self_ = gpa.create(Slime::from_record(record));
    Ok(Some(unsafe { &mut (*self_).animal }))
}

fn mob_can_spawn_here(
    animal: *const Animal,
    world_map: &World,
    world_seed: i64,
    rand: &mut JavaRandom,
) -> bool {
    parent_const(animal).can_spawn_here(world_map, world_seed, rand)
}

fn mob_destroy(animal: *mut Animal, gpa: Gpa) {
    unsafe {
        let self_ = animal.cast::<Slime>();
        (*self_).deinit(gpa);
        gpa.destroy(self_);
    }
}

fn mob_after_tick(animal: *mut Animal, tick_context: Tick<'_>) -> AnyResult<()> {
    let self_ = parent(animal);
    let entities = unsafe { &mut *tick_context.entities };

        if self_.landed {
            entities.spawn_slime_landing_particles(tick_context.gpa, &*self_, tick_context.rand)?;
            if self_.size > squish_land_size {
                let pitch = ((tick_context.rand.next_float() - tick_context.rand.next_float())
                    * 0.2
                    + 1.0)
                    / squish_pitch_bend;
                self_.play_squish(tick_context.world_map, pitch);
            }
        }

    if !self_.animal.is_alive() {
        return Ok(());
    }

    for player in tick_context.roster {
        let player = unsafe { &mut **player };
        if player.health <= 0 {
            continue;
        }

        let reach = player
            .base
            .bounding_box()
            .expand(collide_reach, 0.0, collide_reach);
        if !self_.animal.base.bounding_box().intersects(reach) {
            continue;
        }

        let Some(view) = tick_context.players.by_id(player.base.id) else { continue };
        if let Some(damage) = self_.attack_damage(tick_context.world_map, view) {
            let absorbed = player.absorbs_hit(damage);
            if let Some(from) = entities.quarry_of(crate::shim::entities::QuarrySource {
                position: self_.animal.base.position,
                mob: self_.animal.base.id,
            }) {
                crate::wolf::defend_owner(entities, player, from, tick_context.world_map.pvp);
            }
            player.hurt_from(tick_context.world_map, damage, self_.animal.base.position);
            if !absorbed {
                self_.play_attack(tick_context.world_map, tick_context.rand);
            }
        }
    }
    Ok(())
}

fn mob_on_death(animal: *mut Animal, tick_context: Tick<'_>) -> AnyResult<()> {
    let self_ = parent(animal);
    if !self_.splits_apart() {
        return Ok(());
    }

    let entities = unsafe { &mut *tick_context.entities };
    for index in 0..split_count {
        let child = entities.spawn_mob(
            tick_context.gpa,
            mob::slime,
            self_.split_offset(index),
            tick_context.rand,
        )?;
        let born = unsafe { &mut *child.cast::<Slime>() };
        born.set_size(self_.size / 2);
        born.animal.face_yaw(tick_context.rand.next_float() * 360.0);
    }
    Ok(())
}

impl crate::shim::entities::MobView for Slime {
    const TYPE_ID: mob::Id = mob::slime;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::world::BlockPos;

    #[test]
    fn a_slime_is_one_of_the_three_sizes_entity_slime_rolls_and_is_square() {
        let mut seen = [false, false, false];

        for seed in 0..40 {
            let mut rand = JavaRandom::new(seed);
            let slime = Slime::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);

            let extent = 0.6 * slime.size as f64;
            assert_eq!(extent, slime.animal.base.width);
            assert_eq!(extent, slime.animal.base.height);
            assert_eq!(slime.size as i32 * slime.size as i32, slime.animal.health);

            seen[slime.size.ilog2() as usize] = true;
        }

        for size_seen in seen {
            assert!(size_seen);
        }
    }

    #[test]
    fn resizing_a_slime_resets_its_health_to_the_square_of_its_size() {
        let mut rand = JavaRandom::new(0);
        let mut slime = Slime::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);

        slime.set_size(4);
        assert_eq!(16, slime.animal.health);
        assert!((2.4f64 - slime.animal.base.width).abs() < 1.0e-9);

        slime.set_size(1);
        assert_eq!(1, slime.animal.health);
        assert!((0.6f64 - slime.animal.base.height).abs() < 1.0e-9);
    }

    #[test]
    fn only_the_smallest_slime_leaves_slimeballs_behind() {
        let mut w = World::init(Gpa::global);
        let mut rand = JavaRandom::new(0);

        let mut big = Slime::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);
        big.set_size(4);
        let _ = big.animal.hurt(&w, big.animal.max_health, None, &mut rand);
        assert!(big.take_drops().is_none());

        let mut dropped_nothing = false;
        let mut dropped_something = false;
        for seed in 0..20 {
            let mut seeded = JavaRandom::new(seed);
            let mut small = Slime::spawn(Vec3::new(8.0, 1.0, 8.0), &mut seeded);
            small.set_size(1);

            let _ = small.animal.hurt(&w, small.animal.max_health, None, &mut seeded);
            if let Some(drops) = small.take_drops() {
                assert!(drops.count >= 1 && drops.count <= 2);
                assert_eq!(world::Id::item(world::Item::slime_ball), drops.stack().id);
                dropped_something = true;
            } else {
                dropped_nothing = true;
            }
        }

        assert!(dropped_nothing);
        assert!(dropped_something);
        w.deinit();
    }

    #[test]
    fn a_slime_killed_outright_splits_one_killed_by_overkill_does_not() {
        let mut w = World::init(Gpa::global);
        let mut rand = JavaRandom::new(0);

        let mut halved = Slime::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);
        halved.set_size(2);
        let _ = halved.animal.hurt(&w, 4, None, &mut rand);
        assert_eq!(0, halved.animal.health);
        assert!(halved.splits_apart());

        let mut overkilled = Slime::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);
        overkilled.set_size(2);
        let _ = overkilled.animal.hurt(&w, 9, None, &mut rand);
        assert!(overkilled.animal.health < 0);
        assert!(!overkilled.splits_apart());

        let mut smallest = Slime::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);
        smallest.set_size(1);
        let _ = smallest.animal.hurt(&w, 1, None, &mut rand);
        assert!(!smallest.splits_apart());
        w.deinit();
    }

    #[test]
    fn the_four_children_are_placed_around_their_parent_half_a_block_up() {
        let mut rand = JavaRandom::new(0);
        let mut slime = Slime::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);
        slime.set_size(4);

        let mut seen_x = [false, false];
        let mut seen_z = [false, false];
        for index in 0..split_count {
            let at = slime.split_offset(index);
            assert!((1.5f64 - at.y).abs() < 1.0e-9);
            assert!((0.5f64 - (at.x - 8.0).abs()).abs() < 1.0e-6);
            assert!((0.5f64 - (at.z - 8.0).abs()).abs() < 1.0e-6);
            seen_x[(at.x > 8.0) as usize] = true;
            seen_z[(at.z > 8.0) as usize] = true;
        }

        assert!(seen_x[0] && seen_x[1]);
        assert!(seen_z[0] && seen_z[1]);
    }

    #[test]
    fn a_slime_jumps_on_a_countdown_and_squashes_when_it_lands() {
        let gpa = Gpa::global;
        let mut w = world::testing::stone_floor(gpa, None);

        let mut rand = JavaRandom::new(4);
        let mut slime = Slime::spawn(Vec3::new(8.5, 1.0, 8.5), &mut rand);
        slime.set_size(1);
        slime.animal.base.on_ground = true;

        let mut jumped = false;
        let mut squashed = false;
        for _ in 0..200 {
            slime.tick(gpa, &w, Players::empty(), &mut rand).unwrap();
            if slime.animal.base.motion.y > 0.0 {
                jumped = true;
            }
            if slime.landed {
                squashed = true;
            }
        }

        assert!(jumped);
        assert!(squashed);
        assert!(slime.animal.is_alive());
    }

    #[test]
    fn a_nearby_player_makes_a_slime_jump_sooner() {
        let gpa = Gpa::global;
        let mut w = world::testing::flat_world(gpa, 1);

        let nearby = animal::PlayerView {
            position: Vec3::new(10.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..animal::PlayerView::new(Vec3::ZERO, 0.0)
        };

        let mut alone_rand = JavaRandom::new(11);
        let mut alone = Slime::spawn(Vec3::new(8.5, 1.0, 8.5), &mut alone_rand);
        alone.set_size(1);
        alone.animal.base.on_ground = true;

        let mut watched_rand = JavaRandom::new(11);
        let mut watched = Slime::spawn(Vec3::new(8.5, 1.0, 8.5), &mut watched_rand);
        watched.set_size(1);
        watched.animal.base.on_ground = true;

        for _ in 0..60 {
            alone.tick(gpa, &w, Players::empty(), &mut alone_rand).unwrap();
            watched
                .tick(gpa, &w, Players::one(&nearby), &mut watched_rand)
                .unwrap();
        }

        assert!(watched.jump_delay <= alone.jump_delay);
    }

    #[test]
    fn a_slime_turns_to_face_the_player_it_can_see() {
        let gpa = Gpa::global;
        let mut w = world::testing::flat_world(gpa, 1);

        let mut rand = JavaRandom::new(2);
        let mut slime = Slime::spawn(Vec3::new(8.5, 1.0, 8.5), &mut rand);
        slime.set_size(1);
        slime.animal.face_yaw(0.0);

        let nearby = animal::PlayerView {
            position: Vec3::new(14.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..animal::PlayerView::new(Vec3::ZERO, 0.0)
        };
        for _ in 0..40 {
            slime
                .tick(gpa, &w, Players::one(&nearby), &mut rand)
                .unwrap();
        }

        assert!((slime.animal.yaw + 90.0).abs() < 15.0);
    }

    #[test]
    fn only_a_slime_bigger_than_the_smallest_can_hurt_the_player_and_only_up_close() {
        let gpa = Gpa::global;
        let mut w = world::testing::flat_world(gpa, 1);

        let mut rand = JavaRandom::new(0);
        let touching = animal::PlayerView {
            position: Vec3::new(8.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..animal::PlayerView::new(Vec3::ZERO, 0.0)
        };

        let mut smallest = Slime::spawn(Vec3::new(8.5, 1.0, 8.5), &mut rand);
        smallest.set_size(1);
        assert!(smallest.attack_damage(&w, touching).is_none());

        let mut biggest = Slime::spawn(Vec3::new(8.5, 1.0, 8.5), &mut rand);
        biggest.set_size(4);
        assert_eq!(4, biggest.attack_damage(&w, touching).unwrap());

        let mut far_off = Slime::spawn(Vec3::new(8.5, 1.0, 8.5), &mut rand);
        far_off.set_size(4);
        let distant = animal::PlayerView {
            position: Vec3::new(14.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..animal::PlayerView::new(Vec3::ZERO, 0.0)
        };
        assert!(far_off.attack_damage(&w, distant).is_none());
    }

    #[test]
    fn a_wall_between_the_slime_and_the_player_stops_the_attack() {
        let gpa = Gpa::global;
        let mut w = world::testing::flat_world(gpa, 1);

        let mut rand = JavaRandom::new(0);
        let mut slime = Slime::spawn(Vec3::new(8.5, 1.0, 8.5), &mut rand);
        slime.set_size(4);

        let player = animal::PlayerView {
            position: Vec3::new(9.9, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..animal::PlayerView::new(Vec3::ZERO, 0.0)
        };
        assert!(slime.attack_damage(&w, player).is_some());

        for y in 1..=3 {
            w.set_block(BlockPos::new(9, y, 8), world::Block::stone);
        }
        assert!(slime.attack_damage(&w, player).is_none());
    }

    #[test]
    fn the_slime_chunk_seed_matches_the_vanilla_chunk_mix() {
        assert_eq!(987234911, chunk_seed(0, 0, 0, chunk_salt));

        let seeded = chunk_seed(3, -5, 12345, chunk_salt);
        let expected = (12345i64
            .wrapping_add(3 * 3 * 4987142)
            .wrapping_add(3 * 5947611)
            .wrapping_add(25i64.wrapping_mul(4392871))
            .wrapping_add(-5 * 389711))
            ^ chunk_salt;
        assert_eq!(expected, seeded);
    }

    #[test]
    fn slimes_only_spawn_low_down_and_only_in_one_chunk_in_ten() {
        let mut w = World::init(Gpa::global);
        let mut rand = JavaRandom::new(0);

        let mut high = Slime::spawn(Vec3::new(8.5, 40.0, 8.5), &mut rand);
        high.set_size(1);

        let mut allowed = false;
        for _ in 0..400 {
            if high.can_spawn_here(&w, 1, &mut rand) {
                allowed = true;
            }
        }
        assert!(!allowed);

        let mut chunks_allowing: u32 = 0;
        for chunk in 0..200 {
            let x: f64 = chunk as f64 * 16.0;
            let mut low = Slime::spawn(Vec3::new(x + 8.5, 8.0, 8.5), &mut rand);
            low.set_size(1);

            let mut attempts: u32 = 0;
            while attempts < 200 {
                attempts += 1;
                if low.can_spawn_here(&w, 1, &mut rand) {
                    chunks_allowing += 1;
                    break;
                }
            }
        }

        assert!(chunks_allowing > 5 && chunks_allowing < 45);
        w.deinit();
    }

    #[test]
    fn a_slime_keeps_its_size_across_a_record_round_trip_and_comes_back_healed() {
        let mut rand = JavaRandom::new(0);
        let mut slime = Slime::spawn(Vec3::new(12.5, 64.0, -3.25), &mut rand);
        slime.set_size(4);
        slime.animal.health = 9;
        slime.animal.yaw = 42.0;
        slime.animal.base.on_ground = true;

        let record = slime.to_record();
        assert_eq!(3, record.size);
        assert_eq!(9, record.living.health);

        let restored = Slime::from_record(record);
        assert_eq!(4, restored.size);
        assert_eq!(16, restored.animal.health);
        assert!((42.0f32 - restored.animal.yaw).abs() < 1.0e-6);
        assert!(restored.animal.base.on_ground);
        assert!((12.5f64 - restored.animal.base.position.x).abs() < 1.0e-9);
    }

    #[test]
    fn adopting_a_watched_size_resizes_the_slime_not_just_its_label() {
        let mut rand = JavaRandom::new(5);
        let mut big = spawn(Vec3::new(0.0, 0.0, 0.0), &mut rand);
        big.set_size(4);

        let mut watched = mob::Watched::default();
        mob::watch(mob::slime, &big.animal, &mut watched);

        let mut small = spawn(Vec3::new(0.0, 0.0, 0.0), &mut rand);
        small.set_size(1);
        mob::adopt(mob::slime, &mut small.animal, &watched.view());

        assert_eq!(4, small.size);
        assert_eq!(big.animal.base.width, small.animal.base.width);
    }
}
