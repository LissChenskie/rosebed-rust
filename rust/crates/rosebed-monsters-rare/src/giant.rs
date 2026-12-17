//! Port of `src/game/entity/Giant.zig`.

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::animal::{self, Animal, Attacker, Players};
use crate::shim::gpa::Gpa;
use crate::shim::mob::{self, Tick};
use crate::shim::monster::{self, Monster};
use crate::shim::world::{self, JavaRandom, World};
use crate::shim::AnyResult;

/// `@fieldParentPtr("animal", animal)`: `animal` is the first field of a
/// `#[repr(C)]` struct, so the pointer is the same address.
fn parent<'a>(animal: *mut Animal) -> &'a mut Giant {
    unsafe { &mut *animal.cast::<Giant>() }
}

fn parent_const<'a>(animal: *const Animal) -> &'a Giant {
    unsafe { &*animal.cast::<Giant>() }
}

#[repr(C)]
pub struct Giant {
    pub animal: Animal,
    pub monster: Monster,
    pub ticks_existed: i32,
}

pub const scale: f64 = 6.0;
pub const width: f64 = 0.6 * scale;
pub const height: f64 = 1.8 * scale;
pub const max_health: i32 = monster::max_health * 10;
pub const move_speed: f32 = 0.5;
pub const attack_strength: i32 = 50;

pub fn spec() -> animal::Spec {
    animal::Spec {
        width,
        height,
        max_health,
        move_speed,
        ..animal::Spec::default()
    }
}

pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
    world::light::brightness_at(world_map, pos, 0) - 0.5
}

fn init(position: Vec3) -> Giant {
    let mut self_ = Giant {
        animal: animal::spawn(position, spec()),
        monster: monster::with_attack_strength(attack_strength),
        ticks_existed: 0,
    };
    self_.animal.action_state = update_action_state;
    self_.animal.path_weight = block_path_weight;
    self_
}

pub fn spawn(position: Vec3) -> Giant {
    init(position)
}

impl Giant {
    pub fn spawn(position: Vec3) -> Giant {
        init(position)
    }

    pub fn deinit(&mut self, gpa: Gpa) {
        self.animal.deinit();
    }

    pub fn tick(
        &mut self,
        gpa: Gpa,
        world_map: &World,
        players: Players<'_>,
        rand: &mut JavaRandom,
    ) -> AnyResult<()> {
        self.ticks_existed += 1;
        self.monster.begin_tick(&mut self.animal);
        self.animal.tick(world_map, players, rand);
        Ok(())
    }

    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        if !self.animal.hurt(world_map, amount, source, rand) {
            return false;
        }
        if let Some(from) = source {
            if from.player != animal::no_id {
                self.monster.target = Some(from.player);
            }
        }
        true
    }

    pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
        Monster::can_spawn_here(&self.animal, world_map, rand)
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }

    pub fn to_record(&self) -> world::entity_nbt::Giant {
        world::entity_nbt::Giant { living: self.animal.to_record() }
    }

    pub fn from_record(record: world::entity_nbt::Giant) -> Giant {
        let mut self_ = init(record.living.position);
        self_.animal.restore(record.living);
        self_
    }
}

pub const wire_id: u8 = 53;

pub static mob_type: mob::Type = mob::Type {
    name: "Giant",
    wire_id: Some(wire_id),
    monster: true,
    vanishes_on_peaceful: true,
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    can_spawn_here: mob_can_spawn_here,
    hurt: mob_hurt,
    after_tick: mob_after_tick,
    ..mob::DEFAULT_TYPE
};

fn update_action_state(
    animal: &mut Animal,
    world_map: &World,
    players: Players<'_>,
    rand: &mut JavaRandom,
) {
    let self_ = unsafe { &mut *((animal as *mut Animal).cast::<Giant>()) };
    self_.monster.update_action_state(animal, world_map, players, rand, true)
}

fn mob_spawn(gpa: Gpa, position: Vec3, _rand: &mut JavaRandom) -> AnyResult<*mut Animal> {
    let self_ = gpa.create(spawn(position));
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

fn mob_take_drops(_: *mut Animal) -> Option<mob::Drops> {
    None
}

fn mob_hurt(
    animal: *mut Animal,
    world_map: &World,
    amount: i32,
    source: Option<Attacker>,
    rand: &mut JavaRandom,
) -> bool {
    parent(animal).hurt(world_map, amount, source, rand)
}

fn mob_store(animal: *mut Animal, gpa: Gpa) -> AnyResult<world::nbt::Tag> {
    Ok(world::entity_nbt::store_giant(&parent_const(animal).to_record()))
}

fn mob_load(gpa: Gpa, entity: &world::nbt::Compound) -> AnyResult<Option<*mut Animal>> {
    let Some(record) = world::entity_nbt::load_giant(entity) else { return Ok(None) };
    let self_ = gpa.create(Giant::from_record(record));
    Ok(Some(unsafe { &mut (*self_).animal }))
}

fn mob_can_spawn_here(
    animal: *const Animal,
    world_map: &World,
    _world_seed: i64,
    rand: &mut JavaRandom,
) -> bool {
    parent_const(animal).can_spawn_here(world_map, rand)
}

fn mob_destroy(animal: *mut Animal, gpa: Gpa) {
    unsafe {
        let self_ = animal.cast::<Giant>();
        (*self_).deinit(gpa);
        gpa.destroy(self_);
    }
}

fn mob_after_tick(animal: *mut Animal, context: Tick<'_>) -> AnyResult<()> {
    let self_ = parent(animal);
    monster::deliver_attack(&mut self_.monster, &mut self_.animal, context);
    Ok(())
}

impl crate::shim::entities::MobView for Giant {
    const TYPE_ID: mob::Id = mob::giant;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_giant_seeks_the_light_entity_mob_shuns() {
        let mut w = world::testing::flat_world(1);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for z in 0..rosebed_chunk::chunk::WIDTH as u32 {
                chunk.set_block_light(8, 1, z, z as u8);
            }
        }

        let dark = BlockPos::new(8, 1, 0);
        let bright = BlockPos::new(8, 1, 15);

        assert!(block_path_weight(&w, bright) > block_path_weight(&w, dark));
        assert!(Monster::block_path_weight(&w, bright) < Monster::block_path_weight(&w, dark));
    }

    #[test]
    fn a_giant_leaves_no_body_behind() {
        let mut w = World::new();

        for seed in 0..20 {
            let mut rand = JavaRandom::new(seed);
            let mut self_ = Giant::spawn(Vec3::new(8.0, 1.0, 8.0));

            let _ = self_.animal.hurt(&w, max_health, None, &mut rand);
            assert!(!self_.animal.is_alive());
            assert!(mob_take_drops(&mut self_.animal as *mut Animal).is_none());
        }
        w.deinit();
    }

    #[test]
    fn a_giant_keeps_its_wounds_across_a_record_round_trip() {
        let mut self_ = Giant::spawn(Vec3::new(12.5, 64.0, -3.25));
        self_.animal.health = 137;
        self_.animal.yaw = 42.0;
        self_.animal.fire = 40;
        self_.animal.base.on_ground = true;

        let restored = Giant::from_record(self_.to_record());

        assert_eq!(137, restored.animal.health);
        assert!((42.0f32 - restored.animal.yaw).abs() < 1.0e-6);
        assert_eq!(40, restored.animal.fire);
        assert!(restored.animal.base.on_ground);
        assert!((-3.25f64 - restored.animal.base.position.z).abs() < 1.0e-9);
        assert!((3.6f64 - restored.animal.base.width).abs() < 1.0e-9);
    }
}
