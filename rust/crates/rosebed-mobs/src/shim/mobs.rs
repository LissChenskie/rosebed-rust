//! PORT-STUB: adapter for the 14 mob types `src/game/mob.zig` registers in
//! `src/game/entity/`.
//!
//! `rosebed-animals` (passive mobs) and `rosebed-monsters-rare` (Ghast, Giant,
//! PigZombie, Slime, Squid, Wolf) are the real ports, but both depend on
//! `rosebed-mobs`, so adopting them here would be a dependency cycle.
//! `rosebed-monsters` (Creeper, Skeleton, Spider, Zombie) is not cyclic, but
//! its mobs are built on its own local `Animal` and a trait-object `mob::Type`
//! table, so its `MOB_TYPE` entries cannot fill this crate's function-pointer
//! registry without forking the entity model. Each module here keeps the
//! surface the three ported files use: the mob's `spawn`/`init` constructor,
//! `canSpawnHere`, the state fields the tests read and a `MOB_TYPE` registry
//! entry. The full AI, drops and NBT round trips are not ported here.

use rosebed_core::math::util::floor_double;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::nbt::{Compound, Tag};

use super::animal::{Animal, Players, Spec};
use super::entities::MobValue;
use super::physics;
use super::world::{light, Difficulty, World, WIDTH};
use crate::mob::{Drops, Type};
use crate::shim::{Gpa, MobResult};

// =====================================================================
// Shared registry plumbing
// =====================================================================

pub fn spawn_boxed<T: MobValue>(value: T) -> MobResult<*mut Animal> {
    let raw = Box::into_raw(Box::new(value));
    Ok(unsafe { (*raw).animal_mut() as *mut Animal })
}

pub fn destroy_boxed<T: MobValue>(animal: *mut Animal) {
    // `MobValue` guarantees `#[repr(C)]` with `animal` as the first field, the
    // same layout guarantee Zig's `@fieldParentPtr` relies on.
    unsafe {
        drop(Box::from_raw(animal as *mut T));
    }
}

pub fn shared_mob_tick(
    _animal: *mut Animal,
    _gpa: Gpa,
    _world_map: &World,
    _players: Players<'_>,
    _rand: &mut JavaRandom,
) -> MobResult<()> {
    Ok(())
}

pub fn shared_take_drops(_animal: *mut Animal) -> Option<Drops> {
    None
}

pub fn shared_mob_store(_animal: *mut Animal, _gpa: Gpa) -> MobResult<Tag> {
    Ok(Tag::Compound(Compound::new()))
}

pub fn shared_mob_load(_gpa: Gpa, _compound: Compound) -> MobResult<Option<*mut Animal>> {
    Ok(None)
}

// =====================================================================
// Shared spawn rules (extracted from Monster.zig / Slime.zig / ...)
// =====================================================================

pub const SKY_SPAWN_ROLL: i32 = 32;
pub const BLOCK_SPAWN_ROLL: i32 = 8;

pub fn monster_block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
    0.5 - light::brightness_at(world_map, pos, 0)
}

pub fn monster_can_spawn_here(animal: &Animal, world_map: &World, rand: &mut JavaRandom) -> bool {
    let box_ = animal.base.bounding_box();
    let x = floor_double(animal.base.position.x);
    let y = floor_double(box_.min_y);
    let z = floor_double(animal.base.position.z);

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
    !physics::is_box_obstructed(world_map, box_) && !physics::is_any_liquid(world_map, box_)
}

pub fn ghast_can_spawn_here(
    animal: &Animal,
    world_map: &World,
    rand: &mut JavaRandom,
) -> bool {
    const SPAWN_ROLL: i32 = 20;
    if rand.next_int_bound(SPAWN_ROLL) != 0 {
        return false;
    }
    let box_ = animal.base.bounding_box();
    !physics::is_box_obstructed(world_map, box_)
        && !physics::is_any_liquid(world_map, box_)
        && world_map.difficulty.at_least(Difficulty::Easy)
}

pub fn pig_zombie_can_spawn_here(animal: &Animal, world_map: &World) -> bool {
    if !world_map.difficulty.at_least(Difficulty::Easy) {
        return false;
    }
    let box_ = animal.base.bounding_box();
    !physics::is_box_obstructed(world_map, box_) && !physics::is_any_liquid(world_map, box_)
}

pub fn squid_can_spawn_here(animal: &Animal, world_map: &World) -> bool {
    !physics::is_box_obstructed(world_map, animal.base.bounding_box())
}

pub const CHUNK_SALT: i64 = 987234911;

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

pub fn slime_can_spawn_here(
    animal: &Animal,
    size: u8,
    world_map: &World,
    world_seed: i64,
    rand: &mut JavaRandom,
) -> bool {
    if size != 1 && !world_map.difficulty.at_least(Difficulty::Easy) {
        return false;
    }
    if rand.next_int_bound(10) != 0 {
        return false;
    }

    let chunk_x = floor_double(animal.base.position.x).div_euclid(WIDTH as i32);
    let chunk_z = floor_double(animal.base.position.z).div_euclid(WIDTH as i32);
    let mut chunk_rand = JavaRandom::new(chunk_seed(chunk_x, chunk_z, world_seed, CHUNK_SALT));
    if chunk_rand.next_int_bound(10) != 0 {
        return false;
    }

    animal.base.position.y < SLIME_SPAWN_CEILING
}

pub const SLIME_SPAWN_CEILING: f64 = 16.0;

// =====================================================================
// The mobs
// =====================================================================

macro_rules! mob {
    (
        $module:ident,
        $name:ident,
        $zig_name:literal,
        $wire_id:expr,
        $monster:expr,
        $vanishes:expr,
        spawn: $spawn:expr,
        can_spawn: $can_spawn:expr,
        fields: { $($fields:tt)* },
        body: { $($body:tt)* }
    ) => {
        pub mod $module {
            use super::*;

            #[repr(C)]
            #[derive(Debug)]
            pub struct $name {
                pub animal: Animal,
                $($fields)*
            }

            impl crate::shim::entities::MobValue for $name {
                fn animal(&self) -> &Animal {
                    &self.animal
                }

                fn animal_mut(&mut self) -> &mut Animal {
                    &mut self.animal
                }
            }

            $($body)*

            fn mob_spawn(
                _gpa: Gpa,
                position: Vec3,
                rand: &mut JavaRandom,
            ) -> MobResult<*mut Animal> {
                let spawn: fn(Vec3, &mut JavaRandom) -> $name = $spawn;
                super::spawn_boxed(spawn(position, rand))
            }

            fn mob_destroy(animal: *mut Animal, _gpa: Gpa) {
                super::destroy_boxed::<$name>(animal);
            }

            fn mob_can_spawn_here(
                animal: *const Animal,
                world_map: &World,
                world_seed: i64,
                rand: &mut JavaRandom,
            ) -> bool {
                let can_spawn: fn(&Animal, &World, i64, &mut JavaRandom) -> bool = $can_spawn;
                unsafe { can_spawn(&*animal, world_map, world_seed, rand) }
            }

            pub const MOB_TYPE: Type = Type {
                name: $zig_name,
                wire_id: $wire_id,
                monster: $monster,
                vanishes_on_peaceful: $vanishes,
                spawn: mob_spawn,
                tick: super::shared_mob_tick,
                take_drops: super::shared_take_drops,
                store: super::shared_mob_store,
                load: super::shared_mob_load,
                destroy: mob_destroy,
                can_spawn_here: mob_can_spawn_here,
                ..crate::mob::DEFAULT_TYPE
            };
        }
    };
}

mob! {
    pig, Pig, "Pig", Some(90), false, false,
    spawn: |position, _rand| Pig::spawn(position),
    can_spawn: |animal, world, _seed, _rand| animal.can_spawn_here(world),
    fields: {},
    body: {
        impl Pig {
            pub const WIDTH: f64 = 0.9;
            pub const HEIGHT: f64 = 0.9;
            pub const MAX_HEALTH: i32 = 10;

            pub fn spawn(position: Vec3) -> Pig {
                Pig {
                    animal: Animal::spawn(position, Spec {
                        width: Self::WIDTH,
                        height: Self::HEIGHT,
                        max_health: Self::MAX_HEALTH,
                    }),
                }
            }

            pub fn can_spawn_here(&self, world_map: &World) -> bool {
                self.animal.can_spawn_here(world_map)
            }
        }
    }
}

mob! {
    sheep, Sheep, "Sheep", Some(91), false, false,
    spawn: |position, rand| Sheep::spawn(position, rand),
    can_spawn: |animal, world, _seed, _rand| animal.can_spawn_here(world),
    fields: { pub fleece_color: u8, pub sheared: bool },
    body: {
        impl Sheep {
            pub const WIDTH: f64 = 0.9;
            pub const HEIGHT: f64 = 1.3;
            pub const MAX_HEALTH: i32 = 10;

            pub fn init(position: Vec3) -> Sheep {
                Sheep {
                    animal: Animal::spawn(position, Spec {
                        width: Self::WIDTH,
                        height: Self::HEIGHT,
                        max_health: Self::MAX_HEALTH,
                    }),
                    fleece_color: 0,
                    sheared: false,
                }
            }

            pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Sheep {
                let mut sheep = Sheep::init(position);
                sheep.fleece_color = Sheep::random_fleece_color(rand);
                sheep
            }

            pub fn random_fleece_color(rand: &mut JavaRandom) -> u8 {
                const WHITE: u8 = 0;
                const PINK: u8 = 6;
                const GRAY: u8 = 7;
                const LIGHT_GRAY: u8 = 8;
                const BROWN: u8 = 12;
                const BLACK: u8 = 15;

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

            pub fn can_spawn_here(&self, world_map: &World) -> bool {
                self.animal.can_spawn_here(world_map)
            }
        }
    }
}

mob! {
    cow, Cow, "Cow", Some(92), false, false,
    spawn: |position, _rand| Cow::spawn(position),
    can_spawn: |animal, world, _seed, _rand| animal.can_spawn_here(world),
    fields: {},
    body: {
        impl Cow {
            pub const WIDTH: f64 = 0.9;
            pub const HEIGHT: f64 = 1.3;
            pub const MAX_HEALTH: i32 = 10;

            pub fn spawn(position: Vec3) -> Cow {
                Cow {
                    animal: Animal::spawn(position, Spec {
                        width: Self::WIDTH,
                        height: Self::HEIGHT,
                        max_health: Self::MAX_HEALTH,
                    }),
                }
            }

            pub fn can_spawn_here(&self, world_map: &World) -> bool {
                self.animal.can_spawn_here(world_map)
            }
        }
    }
}

mob! {
    chicken, Chicken, "Chicken", Some(93), false, false,
    spawn: |position, rand| Chicken::spawn(position, rand),
    can_spawn: |animal, world, _seed, _rand| animal.can_spawn_here(world),
    fields: { pub egg_timer: i32 },
    body: {
        impl Chicken {
            pub const WIDTH: f64 = 0.3;
            pub const HEIGHT: f64 = 0.4;
            pub const MAX_HEALTH: i32 = 4;
            const EGG_INTERVAL: i32 = 6000;

            pub fn init(position: Vec3) -> Chicken {
                Chicken {
                    animal: Animal::spawn(position, Spec {
                        width: Self::WIDTH,
                        height: Self::HEIGHT,
                        max_health: Self::MAX_HEALTH,
                    }),
                    egg_timer: 0,
                }
            }

            pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Chicken {
                let mut chicken = Chicken::init(position);
                chicken.egg_timer =
                    rand.next_int_bound(Self::EGG_INTERVAL) + Self::EGG_INTERVAL;
                chicken
            }

            pub fn can_spawn_here(&self, world_map: &World) -> bool {
                self.animal.can_spawn_here(world_map)
            }
        }
    }
}

mob! {
    slime, Slime, "Slime", Some(55), false, false,
    spawn: |position, rand| Slime::spawn(position, rand),
    can_spawn: |animal, world, seed, rand| unsafe {
        (&*(animal as *const Animal).cast::<Slime>()).can_spawn_here(world, seed, rand)
    },
    fields: { pub size: u8 },
    body: {
        impl Slime {
            pub const SIZE_SCALE: f64 = 0.6;
            pub const SPAWN_CEILING: f64 = SLIME_SPAWN_CEILING;

            pub fn spec_for(size: u8) -> Spec {
                let extent = Self::SIZE_SCALE * size as f64;
                Spec {
                    width: extent,
                    height: extent,
                    max_health: size as i32 * size as i32,
                }
            }

            pub fn init(position: Vec3, size: u8) -> Slime {
                Slime {
                    animal: Animal::spawn(position, Self::spec_for(size)),
                    size,
                }
            }

            pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Slime {
                let rolled = 1u8 << (rand.next_int_bound(3) as u32);
                let _delay = rand.next_int_bound(20) + 10;
                Slime::init(position, rolled)
            }

            pub fn set_size(&mut self, size: u8) {
                let spec = Self::spec_for(size);
                self.size = size;
                self.animal.base.width = spec.width;
                self.animal.base.height = spec.height;
                self.animal.max_health = spec.max_health;
                self.animal.health = spec.max_health;
            }

            pub fn can_spawn_here(
                &self,
                world_map: &World,
                world_seed: i64,
                rand: &mut JavaRandom,
            ) -> bool {
                slime_can_spawn_here(&self.animal, self.size, world_map, world_seed, rand)
            }
        }
    }
}

mob! {
    wolf, Wolf, "Wolf", Some(95), false, false,
    spawn: |position, _rand| Wolf::spawn(position),
    can_spawn: |animal, world, _seed, _rand| animal.can_spawn_here(world),
    fields: {},
    body: {
        impl Wolf {
            pub const MAX_SPAWNED_IN_CHUNK: u32 = 8;
            pub const WIDTH: f64 = 0.8;
            pub const HEIGHT: f64 = 0.8;
            pub const MAX_HEALTH: i32 = 8;

            pub fn spawn(position: Vec3) -> Wolf {
                Wolf {
                    animal: Animal::spawn(position, Spec {
                        width: Self::WIDTH,
                        height: Self::HEIGHT,
                        max_health: Self::MAX_HEALTH,
                    }),
                }
            }

            pub fn can_spawn_here(&self, world_map: &World) -> bool {
                self.animal.can_spawn_here(world_map)
            }
        }
    }
}

mob! {
    ghast, Ghast, "Ghast", Some(56), false, true,
    spawn: |position, _rand| Ghast::spawn(position),
    can_spawn: |animal, world, _seed, rand| ghast_can_spawn_here(animal, world, rand),
    fields: {},
    body: {
        impl Ghast {
            pub const MAX_SPAWNED_IN_CHUNK: u32 = 1;
            pub const WIDTH: f64 = 4.0;
            pub const HEIGHT: f64 = 4.0;
            pub const MAX_HEALTH: i32 = 10;

            pub fn spawn(position: Vec3) -> Ghast {
                Ghast {
                    animal: Animal::spawn(position, Spec {
                        width: Self::WIDTH,
                        height: Self::HEIGHT,
                        max_health: Self::MAX_HEALTH,
                    }),
                }
            }

            pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
                ghast_can_spawn_here(&self.animal, world_map, rand)
            }
        }
    }
}

mob! {
    creeper, Creeper, "Creeper", Some(50), true, true,
    spawn: |position, _rand| Creeper::spawn(position),
    can_spawn: |animal, world, _seed, rand| monster_can_spawn_here(animal, world, rand),
    fields: {},
    body: {
        impl Creeper {
            pub const WIDTH: f64 = 0.6;
            pub const HEIGHT: f64 = 1.8;
            pub const MAX_HEALTH: i32 = 20;

            pub fn spawn(position: Vec3) -> Creeper {
                let mut animal = Animal::spawn(position, Spec {
                    width: Self::WIDTH,
                    height: Self::HEIGHT,
                    max_health: Self::MAX_HEALTH,
                });
                animal.path_weight = monster_block_path_weight;
                Creeper { animal }
            }

            pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
                monster_can_spawn_here(&self.animal, world_map, rand)
            }
        }
    }
}

mob! {
    skeleton, Skeleton, "Skeleton", Some(51), true, true,
    spawn: |position, _rand| Skeleton::spawn(position),
    can_spawn: |animal, world, _seed, rand| monster_can_spawn_here(animal, world, rand),
    fields: {},
    body: {
        impl Skeleton {
            pub const WIDTH: f64 = 0.6;
            pub const HEIGHT: f64 = 1.8;
            pub const MAX_HEALTH: i32 = 20;

            pub fn spawn(position: Vec3) -> Skeleton {
                let mut animal = Animal::spawn(position, Spec {
                    width: Self::WIDTH,
                    height: Self::HEIGHT,
                    max_health: Self::MAX_HEALTH,
                });
                animal.path_weight = monster_block_path_weight;
                Skeleton { animal }
            }

            pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
                monster_can_spawn_here(&self.animal, world_map, rand)
            }
        }
    }
}

mob! {
    spider, Spider, "Spider", Some(52), true, true,
    spawn: |position, _rand| Spider::spawn(position),
    can_spawn: |animal, world, _seed, rand| monster_can_spawn_here(animal, world, rand),
    fields: {},
    body: {
        impl Spider {
            pub const WIDTH: f64 = 1.4;
            pub const HEIGHT: f64 = 0.9;
            pub const MAX_HEALTH: i32 = 20;

            pub fn spawn(position: Vec3) -> Spider {
                let mut animal = Animal::spawn(position, Spec {
                    width: Self::WIDTH,
                    height: Self::HEIGHT,
                    max_health: Self::MAX_HEALTH,
                });
                animal.path_weight = monster_block_path_weight;
                Spider { animal }
            }

            pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
                monster_can_spawn_here(&self.animal, world_map, rand)
            }
        }
    }
}

mob! {
    zombie, Zombie, "Zombie", Some(54), true, true,
    spawn: |position, _rand| Zombie::spawn(position),
    can_spawn: |animal, world, _seed, rand| monster_can_spawn_here(animal, world, rand),
    fields: {},
    body: {
        impl Zombie {
            pub const WIDTH: f64 = 0.6;
            pub const HEIGHT: f64 = 1.8;
            pub const MAX_HEALTH: i32 = 20;

            pub fn spawn(position: Vec3) -> Zombie {
                let mut animal = Animal::spawn(position, Spec {
                    width: Self::WIDTH,
                    height: Self::HEIGHT,
                    max_health: Self::MAX_HEALTH,
                });
                animal.path_weight = monster_block_path_weight;
                Zombie { animal }
            }

            pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
                monster_can_spawn_here(&self.animal, world_map, rand)
            }
        }
    }
}

mob! {
    pig_zombie, PigZombie, "PigZombie", Some(57), true, true,
    spawn: |position, _rand| PigZombie::spawn(position),
    can_spawn: |animal, world, _seed, _rand| pig_zombie_can_spawn_here(animal, world),
    fields: { pub anger_level: i32 },
    body: {
        impl PigZombie {
            pub const WIDTH: f64 = 0.6;
            pub const HEIGHT: f64 = 1.8;
            pub const MAX_HEALTH: i32 = 20;

            pub fn spawn(position: Vec3) -> PigZombie {
                let mut animal = Animal::spawn(position, Spec {
                    width: Self::WIDTH,
                    height: Self::HEIGHT,
                    max_health: Self::MAX_HEALTH,
                });
                animal.path_weight = monster_block_path_weight;
                PigZombie { animal, anger_level: 0 }
            }

            pub fn can_spawn_here(&self, world_map: &World) -> bool {
                pig_zombie_can_spawn_here(&self.animal, world_map)
            }
        }
    }
}

mob! {
    squid, Squid, "Squid", Some(94), false, false,
    spawn: |position, rand| Squid::spawn(position, rand),
    can_spawn: |animal, world, _seed, _rand| squid_can_spawn_here(animal, world),
    fields: { pub wave_speed: f32 },
    body: {
        impl Squid {
            pub const WIDTH: f64 = 0.95;
            pub const HEIGHT: f64 = 0.95;
            pub const MAX_HEALTH: i32 = 10;

            pub fn init(position: Vec3) -> Squid {
                Squid {
                    animal: Animal::spawn(position, Spec {
                        width: Self::WIDTH,
                        height: Self::HEIGHT,
                        max_health: Self::MAX_HEALTH,
                    }),
                    wave_speed: 0.0,
                }
            }

            pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Squid {
                let mut squid = Squid::init(position);
                squid.wave_speed = 1.0 / (rand.next_float() + 1.0) * 0.2;
                squid
            }

            pub fn can_spawn_here(&self, world_map: &World) -> bool {
                squid_can_spawn_here(&self.animal, world_map)
            }
        }
    }
}

mob! {
    giant, Giant, "Giant", Some(53), true, true,
    spawn: |position, _rand| Giant::spawn(position),
    can_spawn: |animal, world, _seed, rand| monster_can_spawn_here(animal, world, rand),
    fields: {},
    body: {
        impl Giant {
            pub const SCALE: f64 = 6.0;
            pub const WIDTH: f64 = 0.6 * Self::SCALE;
            pub const HEIGHT: f64 = 1.8 * Self::SCALE;
            pub const MAX_HEALTH: i32 = 200;

            pub fn spawn(position: Vec3) -> Giant {
                let mut animal = Animal::spawn(position, Spec {
                    width: Self::WIDTH,
                    height: Self::HEIGHT,
                    max_health: Self::MAX_HEALTH,
                });
                animal.path_weight = monster_block_path_weight;
                Giant { animal }
            }

            pub fn can_spawn_here(&self, world_map: &World, rand: &mut JavaRandom) -> bool {
                monster_can_spawn_here(&self.animal, world_map, rand)
            }
        }
    }
}

// The concrete types are re-exported at the module root so the ported files
// can name them the way `src/game/entity/Pig.zig` is named in Zig.
pub use chicken::Chicken;
pub use cow::Cow;
pub use creeper::Creeper;
pub use ghast::Ghast;
pub use giant::Giant;
pub use pig::Pig;
pub use pig_zombie::PigZombie;
pub use sheep::Sheep;
pub use skeleton::Skeleton;
pub use slime::Slime;
pub use spider::Spider;
pub use squid::Squid;
pub use wolf::Wolf;
pub use zombie::Zombie;
