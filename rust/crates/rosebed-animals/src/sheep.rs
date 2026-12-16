//! Port of `src/game/entity/Sheep.zig`.

use rosebed_animal::animal::{self, Animal, Players, Spec};
use rosebed_core::math::Vec3;

use crate::shims::Error;
use crate::shims::assets;
use crate::shims::mob::{self, Metadata, MetadataValue, Watched};
use crate::shims::world::{self, JavaRandom, World};

pub const WIDTH: f64 = 0.9;
pub const HEIGHT: f64 = 1.3;
pub const MAX_HEALTH: i32 = 10;

pub const SPEC: Spec = Spec {
    width: WIDTH,
    height: HEIGHT,
    max_health: MAX_HEALTH,
    step_height: animal::DEFAULT_STEP_HEIGHT,
    movement: animal::Movement::Walking,
    immune_to_fire: false,
    breathes_underwater: false,
    takes_fall_damage: true,
    move_speed: animal::DEFAULT_MOVE_SPEED,
    eye_fraction: animal::EYE_HEIGHT_FRACTION,
    living_sound: Some(assets::sounds::mob::SHEEP),
    living_sound_of: None,
    hurt_sound: Some(assets::sounds::mob::SHEEP),
    death_sound: Some(assets::sounds::mob::SHEEP),
    sound_volume: animal::DEFAULT_SOUND_VOLUME,
    talk_interval: animal::PASSIVE_TALK_INTERVAL,
};

// The original stores the fleece colour in a `u4`; the shim keeps it in a
// `u8` and only ever writes the low nibble.
pub const WHITE: u8 = 0;
pub const PINK: u8 = 6;
pub const GRAY: u8 = 7;
pub const LIGHT_GRAY: u8 = 8;
pub const BROWN: u8 = 12;
pub const BLACK: u8 = 15;

pub const SHEARED_MIN_WOOL: u8 = 2;
pub const WOOL_SPREAD: i32 = 3;

/// `Sheep` embeds its `Animal` as the first field, like every animal.
#[repr(C)]
pub struct Sheep {
    pub animal: Animal,
    pub fleece_color: u8,
    pub sheared: bool,
    pub pending_wool: u8,
}

impl Sheep {
    pub fn init(position: Vec3) -> Sheep {
        let mut sheep = Sheep {
            animal: animal::spawn(position, SPEC),
            fleece_color: WHITE,
            sheared: false,
            pending_wool: 0,
        };
        sheep.animal.on_death = Self::drop_few_items;
        sheep
    }

    pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Sheep {
        let mut sheep = Self::init(position);
        sheep.fleece_color = Self::random_fleece_color(rand);
        sheep
    }

    pub fn deinit(&mut self) {
        self.animal.deinit();
    }

    pub fn tick(
        &mut self,
        world_map: &World,
        players: Players,
        rand: &mut JavaRandom,
    ) -> Result<(), Error> {
        self.animal.tick(world_map, players, rand);
        Ok(())
    }

    /// The colour distribution of `EntitySheep`: mostly white, a rare pink.
    pub fn random_fleece_color(rand: &mut JavaRandom) -> u8 {
        let roll = rand.next_int_bound(100);
        if roll < 5 {
            return BLACK;
        }
        if roll < 10 {
            return GRAY;
        }
        if roll < 15 {
            return LIGHT_GRAY;
        }
        if roll < 18 {
            return BROWN;
        }
        if rand.next_int_bound(500) == 0 {
            PINK
        } else {
            WHITE
        }
    }

    fn drop_few_items(animal: &mut Animal, _rand: &mut JavaRandom) {
        // Mirrors `@fieldParentPtr("animal", animal)`.
        let self_ptr = animal as *mut Animal as *mut Sheep;
        // SAFETY: `animal` is the first field of a live `Sheep`.
        unsafe {
            if !(*self_ptr).sheared {
                (*self_ptr).pending_wool = 1;
            }
        }
    }

    pub fn shear(&mut self, rand: &mut JavaRandom) -> Option<Drops> {
        if self.sheared {
            return None;
        }
        self.sheared = true;
        Some(Drops {
            count: SHEARED_MIN_WOOL + rand.next_int_bound(WOOL_SPREAD) as u8,
            color: self.fleece_color,
        })
    }

    pub fn take_drops(&mut self) -> Option<Drops> {
        if self.pending_wool == 0 {
            return None;
        }
        let drops = Drops {
            count: self.pending_wool,
            color: self.fleece_color,
        };
        self.pending_wool = 0;
        Some(drops)
    }

    pub fn to_record(&self) -> world::entity_nbt::Sheep {
        world::entity_nbt::Sheep {
            living: self.animal.to_record(),
            sheared: self.sheared,
            color: self.fleece_color,
        }
    }

    pub fn from_record(record: world::entity_nbt::Sheep) -> Sheep {
        let mut sheep = Self::init(record.living.position);
        sheep.animal.restore(record.living);
        sheep.sheared = record.sheared;
        sheep.fleece_color = record.color;
        sheep
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub count: u8,
    pub color: u8,
}

impl Drops {
    pub fn stack(self) -> world::Stack {
        world::Stack {
            id: world::Id::Block(world::Block::wool),
            count: 1,
            meta: self.color as u16,
        }
    }
}

pub const WIRE_ID: u8 = 91;
/// The metadata key of the fleece colour/sheared byte (a `u5` in the original).
pub const WATCHED_FLEECE: u8 = 16;
pub const SHEARED_BIT: i8 = 16;

pub const MOB_TYPE: mob::Type = mob::Type {
    name: "Sheep",
    wire_id: Some(WIRE_ID),
    spawn: mob_spawn,
    tick: mob_tick,
    take_drops: mob_take_drops,
    store: mob_store,
    load: mob_load,
    destroy: mob_destroy,
    watch: mob_watch,
    adopt: mob_adopt,
};

fn mob_watch(animal: &Animal, out: &mut Watched) {
    // Mirrors `@fieldParentPtr("animal", animal)`.
    let self_ptr = animal as *const Animal as *const Sheep;
    // SAFETY: `animal` is the first field of a live `Sheep`.
    let sheep = unsafe { &*self_ptr };
    let fleece = sheep.fleece_color as i8;
    out.add(
        WATCHED_FLEECE,
        MetadataValue::Byte(if sheep.sheared {
            fleece | SHEARED_BIT
        } else {
            fleece
        }),
    );
}

fn mob_adopt(animal: &mut Animal, metadata: Metadata) {
    // Mirrors `@fieldParentPtr("animal", animal)`.
    let self_ptr = animal as *mut Animal as *mut Sheep;
    // SAFETY: `animal` is the first field of a live `Sheep`.
    let sheep = unsafe { &mut *self_ptr };
    let Some(fleece) = metadata.byte_at(WATCHED_FLEECE) else {
        return;
    };
    sheep.fleece_color = (fleece & 15) as u8;
    sheep.sheared = fleece & SHEARED_BIT != 0;
}

fn mob_spawn(position: Vec3, rand: &mut JavaRandom) -> Result<*mut Animal, Error> {
    let mut sheep = Box::new(Sheep::spawn(position, rand));
    let animal: *mut Animal = &mut sheep.animal;
    std::mem::forget(sheep);
    Ok(animal)
}

fn mob_tick(
    animal: &mut Animal,
    world_map: &World,
    players: Players,
    rand: &mut JavaRandom,
) -> Result<(), Error> {
    let self_ptr = animal as *mut Animal as *mut Sheep;
    // SAFETY: `animal` is the first field of a live `Sheep`.
    unsafe { (*self_ptr).tick(world_map, players, rand) }
}

fn mob_take_drops(animal: &mut Animal) -> Option<mob::Drops> {
    let self_ptr = animal as *mut Animal as *mut Sheep;
    // SAFETY: `animal` is the first field of a live `Sheep`.
    let drops = unsafe { (*self_ptr).take_drops() }?;
    Some(mob::Drops {
        count: drops.count,
        stack: drops.stack(),
    })
}

fn mob_store(animal: &mut Animal) -> Result<world::nbt::Tag, Error> {
    let self_ptr = animal as *mut Animal as *mut Sheep;
    // SAFETY: `animal` is the first field of a live `Sheep`.
    let record = unsafe { (*self_ptr).to_record() };
    Ok(world::entity_nbt::store_sheep(&record))
}

fn mob_load(entity: world::nbt::Compound) -> Result<Option<*mut Animal>, Error> {
    let Some(record) = world::entity_nbt::load_sheep(&entity) else {
        return Ok(None);
    };
    let mut sheep = Box::new(Sheep::from_record(record));
    let animal: *mut Animal = &mut sheep.animal;
    std::mem::forget(sheep);
    Ok(Some(animal))
}

fn mob_destroy(animal: *mut Animal) {
    // SAFETY: `animal` came from `mob_spawn`/`mob_load`, which leaked a
    // `Box<Sheep>` whose first field is the animal.
    unsafe {
        drop(Box::from_raw(animal as *mut Sheep));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_animal::animal::Attacker;

    #[test]
    fn hitting_a_sheep_neither_shears_it_nor_knocks_any_wool_loose() {
        let w = World::init();
        let mut rand = JavaRandom::new(3);
        let mut sheep = Sheep::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);

        assert!(sheep.animal.hurt(
            &w,
            2,
            Some(Attacker {
                position: Vec3::new(6.0, 1.0, 8.0),
                ..Attacker::default()
            }),
            &mut rand
        ));

        assert!(!sheep.sheared);
        assert!(sheep.take_drops().is_none());
    }

    #[test]
    fn shearing_a_sheep_yields_two_to_four_wool_of_its_colour_and_only_once() {
        let mut rand = JavaRandom::new(7);
        let mut sheep = Sheep::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);
        sheep.fleece_color = PINK;

        let drops = sheep.shear(&mut rand).unwrap();
        assert!(drops.count >= 2 && drops.count <= 4);
        assert_eq!(PINK, drops.color);
        assert_eq!(world::Id::Block(world::Block::wool), drops.stack().id);
        assert_eq!(PINK as u16, drops.stack().meta);
        assert!(sheep.sheared);

        assert!(sheep.shear(&mut rand).is_none());
    }

    #[test]
    fn a_sheep_shorn_before_it_died_leaves_nothing_behind() {
        let w = World::init();
        let mut rand = JavaRandom::new(7);
        let mut sheep = Sheep::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);

        sheep.shear(&mut rand).unwrap();
        assert!(sheep.take_drops().is_none());

        sheep.animal.hurt(&w, MAX_HEALTH, None, &mut rand);
        assert!(!sheep.animal.is_alive());
        assert!(sheep.take_drops().is_none());
    }

    #[test]
    fn a_sheep_takes_the_damage_and_the_knockback_of_a_hit() {
        let w = World::init();
        let mut rand = JavaRandom::new(3);
        let mut sheep = Sheep::spawn(Vec3::new(8.0, 1.0, 8.0), &mut rand);

        sheep.animal.hurt(
            &w,
            3,
            Some(Attacker {
                position: Vec3::new(6.0, 1.0, 8.0),
                ..Attacker::default()
            }),
            &mut rand,
        );

        assert_eq!(MAX_HEALTH - 3, sheep.animal.health);
        assert!(sheep.animal.base.motion.x > 0.0);
    }

    #[test]
    #[ignore = "needs Animal movement/fall physics and World collision, which are not ported yet"]
    fn a_sheep_that_dies_with_its_fleece_on_drops_a_single_wool_of_its_colour() {
        let w = crate::shims::world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut sheep = Sheep::spawn(Vec3::new(8.5, 90.0, 8.5), &mut rand);
        sheep.fleece_color = BLACK;

        for _ in 0..200 {
            sheep
                .animal
                .tick(&w, Players::default(), &mut rand);
            if !sheep.animal.is_alive() {
                break;
            }
        }

        assert!(!sheep.animal.is_alive());
        let drops = sheep.take_drops().unwrap();
        assert_eq!(1u8, drops.count);
        assert_eq!(BLACK, drops.color);
        assert!(sheep.take_drops().is_none());
    }

    #[test]
    fn fleece_colours_come_out_at_the_rates_entity_sheep_rolls_them() {
        let mut rand = JavaRandom::new(11);
        let mut counts = [0u32; 16];
        let rolls: u32 = 20000;
        for _ in 0..rolls {
            counts[Sheep::random_fleece_color(&mut rand) as usize] += 1;
        }

        assert!(counts[WHITE as usize] > rolls * 80 / 100);
        for color in [BLACK, GRAY, LIGHT_GRAY] {
            assert!(
                counts[color as usize] > rolls * 3 / 100
                    && counts[color as usize] < rolls * 7 / 100
            );
        }
        assert!(
            counts[BROWN as usize] > rolls * 1 / 100 && counts[BROWN as usize] < rolls * 5 / 100
        );
        assert!(counts[PINK as usize] > 0 && counts[PINK as usize] < rolls / 100);

        let mut total: u32 = 0;
        for count in counts {
            total += count;
        }
        assert_eq!(rolls, total);
        assert_eq!(0, counts[1] + counts[2] + counts[3] + counts[4] + counts[5]);
    }

    #[test]
    fn a_sheep_keeps_its_colour_and_its_shearing_across_a_record_round_trip() {
        let mut rand = JavaRandom::new(0);
        let mut sheep = Sheep::spawn(Vec3::new(12.5, 64.0, -3.25), &mut rand);
        sheep.fleece_color = BLACK;
        sheep.sheared = true;
        sheep.animal.health = 4;
        sheep.animal.yaw = 42.0;

        let restored = Sheep::from_record(sheep.to_record());

        assert_eq!(BLACK, restored.fleece_color);
        assert!(restored.sheared);
        assert_eq!(4, restored.animal.health);
        assert!((restored.animal.yaw - 42.0).abs() < 1.0e-6);
        assert!((restored.animal.base.position.z - (-3.25)).abs() < 1.0e-9);
    }

    #[test]
    fn a_sheeps_fleece_colour_and_shearing_share_one_watched_byte() {
        let mut rand = JavaRandom::new(3);
        let mut shorn = Sheep::spawn(Vec3::new(0.0, 0.0, 0.0), &mut rand);
        shorn.fleece_color = BROWN;
        shorn.sheared = true;

        let mut watched = Watched::default();
        mob::watch(mob::SHEEP, &shorn.animal, &mut watched);
        assert_eq!(
            BROWN as i8 | SHEARED_BIT,
            watched.view().byte_at(WATCHED_FLEECE).unwrap()
        );

        let mut woolly = Sheep::spawn(Vec3::new(0.0, 0.0, 0.0), &mut rand);
        mob::adopt(mob::SHEEP, &mut woolly.animal, watched.view());

        assert_eq!(BROWN, woolly.fleece_color);
        assert!(woolly.sheared);
    }
}
