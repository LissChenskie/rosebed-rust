//! Game-side adapters for `Connection.zig`.
//!
//! Types that the real workspace crates provide are re-exported from those
//! crates; the rest is kept locally with a `// PORT-STUB:` reason.

use rosebed_block::block::Material;
use rosebed_core::math::util::floor_double;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::nbt::{Compound, Tag};

use crate::shims::world;

// --- src/game/Entity.zig -----------------------------------------------

pub use rosebed_entity::entity::{
    Entity, HasBase, Id as EntityId, Remote, RemoteBody, RenderYawBody, NO_ID,
};

// --- src/game/Player.zig -----------------------------------------------

pub use rosebed_player::player::Player;

// --- src/game/entity/Animal.zig ----------------------------------------

pub use rosebed_animal::animal::Animal;

// --- src/game/Inventory.zig --------------------------------------------

pub use rosebed_inventory::inventory::{
    Id as InventoryId, Stack as InventoryStack,
};

// --- src/game/stats.zig ------------------------------------------------

pub use rosebed_stats::stats;

// --- src/game/explosion.zig --------------------------------------------

pub use rosebed_gameplay::explosion;

pub use rosebed_entities_misc::painting;

pub use rosebed_entity_fx::particle;

pub const PLAYER_EYE_HEIGHT: f64 = rosebed_player::player::EYE_HEIGHT;

pub const HOTBAR_SIZE: usize = rosebed_inventory::inventory::hotbar_size as usize;
pub const INVENTORY_SIZE: usize = rosebed_inventory::inventory::size;
pub const ARMOR_SIZE: usize = rosebed_inventory::inventory::armor_size;

/// Rust stand-in for the `anytype` body helpers of `Entity.zig`: the shared
/// `base` accessors and the optional view angles, under the same names the
/// Zig `@hasField` checks used.
///
/// PORT-STUB: `rosebed-entity` already carries `HasBase`/`RemoteBody` for
/// `Player` and `Animal`, but the entity kinds in `rosebed-projectiles`,
/// `rosebed-vehicles` and `rosebed-entity-fx` do not implement the
/// `rosebed-entity` traits (the projectiles have their own `ProjectileBody`;
/// the vehicles and effects expose `base`/yaw/pitch as plain fields), and
/// implementing the `rosebed-entity` traits for them here is impossible
/// (orphan rule: both the trait and the types are foreign). This local bridge
/// carries them instead; the fields and methods it exposes are exactly the
/// ones `Connection.zig` reaches.
pub trait WireBody {
    fn base(&self) -> &Entity;
    fn base_mut(&mut self) -> &mut Entity;
    fn yaw(&self) -> Option<f32> {
        None
    }
    fn set_yaw(&mut self, _value: f32) {}
    fn pitch(&self) -> Option<f32> {
        None
    }
    fn set_pitch(&mut self, _value: f32) {}
    fn set_prev_yaw_pitch(&mut self, _yaw: f32, _pitch: f32) {}
    fn set_render_yaw_pair(&mut self, _yaw: f32) {}
}

/// `Entity.stepRemote`, reused through a local bridge: the real generic
/// requires `RemoteBody`, which only `Bridge` (local) implements here.
pub fn step_remote<B: WireBody>(body: &mut B) {
    struct Bridge<'a, B>(&'a mut B);

    impl<B: WireBody> HasBase for Bridge<'_, B> {
        fn base(&self) -> &Entity {
            self.0.base()
        }

        fn base_mut(&mut self) -> &mut Entity {
            self.0.base_mut()
        }
    }

    impl<B: WireBody> RemoteBody for Bridge<'_, B> {
        fn yaw(&self) -> Option<f32> {
            self.0.yaw()
        }

        fn set_yaw(&mut self, value: f32) {
            self.0.set_yaw(value);
        }

        fn pitch(&self) -> Option<f32> {
            self.0.pitch()
        }

        fn set_pitch(&mut self, value: f32) {
            self.0.set_pitch(value);
        }
    }

    rosebed_entity::entity::step_remote(&mut Bridge(body));
}

// --- src/game/entity/ItemEntity.zig ------------------------------------

// PORT-STUB: `rosebed-entities-misc` ports the full item entity, but over its
// own `shim::entity::Entity` (which has no `remote` field) and
// `shim::world::World`, not `rosebed-entity`'s `Entity` and `rosebed-world`'s
// `World`. The body therefore stays local, over the real base; its tick is the
// original one, driven by the real `rosebed-game-physics` and `World`.
#[derive(Clone, Debug)]
pub struct ItemEntity {
    pub base: Entity,
    pub stack: world::Stack,
    pub age: u32,
    pub health: i32,
    pub fire: i32,
    pub pickup_delay: u16,
    pub hover: f32,
}

impl ItemEntity {
    pub const WIDTH: f64 = rosebed_entities_misc::item_entity::WIDTH;
    pub const HEIGHT: f64 = rosebed_entities_misc::item_entity::HEIGHT;
    pub const PICKUP_VOLUME: f32 = rosebed_entities_misc::item_entity::PICKUP_VOLUME;
    pub const MAX_HEALTH: i32 = rosebed_entities_misc::item_entity::MAX_HEALTH;

    const GRAVITY: f64 = 0.04;
    const VERTICAL_DRAG: f64 = 0.98;
    const AIR_FRICTION: f32 = 0.98;
    const DESPAWN_AGE: u32 = 6000;
    const CACTUS_DAMAGE: i32 = 1;
    const BURN_DAMAGE: i32 = 1;
    const LAVA_DAMAGE: i32 = 4;
    const LAVA_FIRE_TICKS: i32 = 600;
    const FIRE_RESISTANCE: i32 = 1;
    const EXTINGUISH_VOLUME: f32 = 0.7;
    const EXTINGUISH_PITCH_BASE: f32 = 1.6;
    const LAVA_LIFT: f64 = 0.2;
    const LAVA_SCATTER: f64 = 0.2;
    const LAVA_FIZZ_VOLUME: f32 = 0.4;
    const LAVA_FIZZ_PITCH_BASE: f32 = 2.0;

    pub fn spawn(position: Vec3, stack: world::Stack, rand: &mut JavaRandom) -> ItemEntity {
        let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
        base.triggers_walking = false;
        base.motion = Vec3::new(
            rand.next_float() as f64 * 0.2 - 0.1,
            0.2,
            rand.next_float() as f64 * 0.2 - 0.1,
        );
        ItemEntity {
            base,
            stack,
            age: 0,
            health: Self::MAX_HEALTH,
            fire: 0,
            pickup_delay: 10,
            hover: (rand.next_double() * std::f64::consts::PI * 2.0) as f32,
        }
    }

    pub fn tick(&mut self, world_map: &world::World, rand: &mut JavaRandom) {
        self.base.begin_tick();
        self.update_fire(world_map);
        if self.pickup_delay > 0 {
            self.pickup_delay -= 1;
        }

        self.base.motion.y -= Self::GRAVITY;
        let under = world_map.get_block(BlockPos::new(
            floor_double(self.base.position.x),
            floor_double(self.base.position.y + Self::HEIGHT / 2.0),
            floor_double(self.base.position.z),
        ));
        if under.material() == Material::Lava {
            self.base.motion.y = Self::LAVA_LIFT;
            self.base.motion.x =
                (rand.next_float() as f64 - rand.next_float() as f64) * Self::LAVA_SCATTER;
            self.base.motion.z =
                (rand.next_float() as f64 - rand.next_float() as f64) * Self::LAVA_SCATTER;
            world_map.play_sound_effect(
                self.base.position,
                crate::shims::assets::sounds::random::FIZZ,
                Self::LAVA_FIZZ_VOLUME,
                Self::LAVA_FIZZ_PITCH_BASE + rand.next_float() * 0.4,
            );
        }
        self.base.r#move(world_map);
        if rosebed_game_physics::physics::touches_block(
            world_map,
            self.base.bounding_box(),
            world::Block::cactus,
        ) {
            self.health -= Self::CACTUS_DAMAGE;
        }
        self.hurt_in_fire(world_map, rand);

        let friction: f32 = if self.base.on_ground {
            rosebed_game_physics::physics::ground_friction(
                world_map,
                self.base.bounding_box(),
                self.base.position.x,
                self.base.position.z,
                Self::AIR_FRICTION,
            )
        } else {
            Self::AIR_FRICTION
        };
        self.base.motion.x *= friction as f64;
        self.base.motion.z *= friction as f64;
        self.base.motion.y *= Self::VERTICAL_DRAG;
        if self.base.on_ground {
            self.base.motion.y *= -0.5;
        }

        self.age += 1;
    }

    fn update_fire(&mut self, world_map: &world::World) {
        if self.fire > 0 {
            if self.fire % 20 == 0 {
                self.health -= Self::BURN_DAMAGE;
            }
            self.fire -= 1;
        }

        if rosebed_game_physics::physics::is_in_lava(world_map, self.base.bounding_box()) {
            self.health -= Self::LAVA_DAMAGE;
            self.fire = Self::LAVA_FIRE_TICKS;
        }
    }

    fn is_wet(&self, world_map: &world::World) -> bool {
        if self.base.in_water {
            return true;
        }
        world_map.can_block_be_rained_on(BlockPos::new(
            floor_double(self.base.position.x),
            floor_double(self.base.position.y),
            floor_double(self.base.position.z),
        ))
    }

    fn hurt_in_fire(&mut self, world_map: &world::World, rand: &mut JavaRandom) {
        let burning =
            rosebed_game_physics::physics::is_bounding_box_burning(world_map, self.base.bounding_box());
        if burning {
            self.health -= Self::BURN_DAMAGE;
        }

        // The wet check is pulled out of the argument list because Rust cannot
        // borrow `self.fire` mutably and `self` immutably at once.
        let wet = self.is_wet(world_map);
        if rosebed_entity::entity::step_fire_contact(
            &mut self.fire,
            Self::FIRE_RESISTANCE,
            burning,
            wet,
        ) == rosebed_entity::entity::FireContact::Sizzled
        {
            world_map.play_sound_effect(
                self.base.position,
                crate::shims::assets::sounds::random::FIZZ,
                Self::EXTINGUISH_VOLUME,
                Self::EXTINGUISH_PITCH_BASE + (rand.next_float() - rand.next_float()) * 0.4,
            );
        }
    }

    pub fn is_expired(&self) -> bool {
        self.age >= Self::DESPAWN_AGE
    }

    pub fn is_destroyed(&self) -> bool {
        self.health <= 0
    }

    pub fn can_pick_up(&self) -> bool {
        self.pickup_delay == 0
    }

    pub fn pickup_pitch(rand: &mut JavaRandom) -> f32 {
        rosebed_entities_misc::item_entity::ItemEntity::pickup_pitch(rand)
    }
}

// --- src/game/entity/Arrow.zig -----------------------------------------
// --- src/game/entity/Fireball.zig --------------------------------------
// --- src/game/entity/Thrown.zig ----------------------------------------

pub use rosebed_projectiles::arrow;
pub use rosebed_projectiles::arrow::Arrow;
pub use rosebed_projectiles::fireball;
pub use rosebed_projectiles::fireball::Fireball;
pub use rosebed_projectiles::thrown;
pub use rosebed_projectiles::thrown::{Kind as ThrownKind, Thrown};

// --- src/game/entity/FallingBlock.zig ----------------------------------

// PORT-STUB: `rosebed-entities-misc`'s falling block is built on its shim
// entity/world (see ItemEntity above), so it cannot hold the connection's
// `rosebed-entity` base with remote easing. The outcome enum and size are
// reused from the real crate.
pub use rosebed_entities_misc::falling_block::Outcome as FallingOutcome;

#[derive(Clone, Debug)]
pub struct FallingBlock {
    pub base: Entity,
    pub block_id: world::Block,
    pub fall_time: u32,
}

impl FallingBlock {
    pub const SIZE: f64 = rosebed_entities_misc::falling_block::SIZE;
    const GRAVITY: f64 = 0.04;
    const DRAG: f64 = 0.98;
    const GIVE_UP_AFTER_TICKS: u32 = 100;

    pub fn spawn(position: Vec3, block_id: world::Block) -> FallingBlock {
        let mut base = Entity::init(position, Self::SIZE, Self::SIZE);
        base.triggers_walking = false;
        FallingBlock { base, block_id, fall_time: 0 }
    }

    pub fn tick(&mut self, world_map: &world::World) -> FallingOutcome {
        self.base.begin_tick();
        self.fall_time += 1;
        self.base.motion.y -= Self::GRAVITY;

        self.base.r#move(world_map);

        self.base.motion.x *= Self::DRAG;
        self.base.motion.y *= Self::DRAG;
        self.base.motion.z *= Self::DRAG;

        if self.base.on_ground {
            self.base.motion.x *= 0.7;
            self.base.motion.z *= 0.7;
            self.base.motion.y *= -0.5;
            return FallingOutcome::Landed;
        }
        if self.fall_time > Self::GIVE_UP_AFTER_TICKS {
            return FallingOutcome::GaveUp;
        }
        FallingOutcome::Falling
    }
}

// --- src/game/entity/PrimedTnt.zig -------------------------------------

pub use rosebed_entities_misc::primed_tnt::Outcome as PrimedOutcome;

// PORT-STUB: `rosebed-entities-misc`'s `PrimedTnt` is built on its shim
// entity/world (see ItemEntity above), so it cannot hold the connection's
// `rosebed-entity` base with remote easing. The body stays local over the real
// base and its tick is the original one, driven by the real `World`.
#[derive(Clone, Debug)]
pub struct PrimedTnt {
    pub base: Entity,
    pub fuse: i32,
}

impl PrimedTnt {
    pub const SIZE: f64 = rosebed_entities_misc::primed_tnt::SIZE;
    pub const EXPLOSION_SIZE: f32 = rosebed_entities_misc::primed_tnt::EXPLOSION_SIZE;
    pub const EXPLOSION_IS_FLAMING: bool =
        rosebed_entities_misc::primed_tnt::EXPLOSION_IS_FLAMING;

    const GRAVITY: f64 = 0.04;
    const DRAG: f64 = 0.98;
    const GROUND_FRICTION: f64 = 0.7;
    const GROUND_BOUNCE: f64 = -0.5;
    const SPAWN_LIFT: f64 = 0.2;
    const SPAWN_DRIFT: f64 = 0.02;

    pub fn spawn(position: Vec3, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
        let mut base = Entity::init(position, Self::SIZE, Self::SIZE);
        base.triggers_walking = false;
        let angle = rand.next_float() as f64 * std::f64::consts::PI * 2.0;
        base.motion = Vec3::new(
            -(angle * std::f64::consts::PI / 180.0).sin() * Self::SPAWN_DRIFT,
            Self::SPAWN_LIFT,
            -(angle * std::f64::consts::PI / 180.0).cos() * Self::SPAWN_DRIFT,
        );
        PrimedTnt { base, fuse }
    }

    pub fn tick(&mut self, world_map: &world::World) -> PrimedOutcome {
        self.base.begin_tick();
        self.base.motion.y -= Self::GRAVITY;
        self.base.r#move(world_map);
        self.base.motion.x *= Self::DRAG;
        self.base.motion.y *= Self::DRAG;
        self.base.motion.z *= Self::DRAG;

        if self.base.on_ground {
            self.base.motion.x *= Self::GROUND_FRICTION;
            self.base.motion.z *= Self::GROUND_FRICTION;
            self.base.motion.y *= Self::GROUND_BOUNCE;
        }

        let spent = self.fuse <= 0;
        self.fuse -= 1;
        if spent {
            PrimedOutcome::Exploded
        } else {
            PrimedOutcome::Burning
        }
    }

    pub fn blast_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + Self::SIZE / 2.0,
            self.base.position.z,
        )
    }

    pub fn smoke_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + Self::SIZE / 2.0 + rosebed_entities_misc::primed_tnt::SMOKE_LIFT,
            self.base.position.z,
        )
    }

    pub fn flashing(&self) -> bool {
        (self.fuse / rosebed_entities_misc::primed_tnt::FLASH_PERIOD) & 1 == 0
    }
}

// --- src/game/entity/Boat.zig ------------------------------------------
// --- src/game/entity/Minecart.zig --------------------------------------

pub use rosebed_vehicles::boat;
pub use rosebed_vehicles::boat::Boat;
pub use rosebed_vehicles::minecart;
pub use rosebed_vehicles::minecart::Minecart;

pub use rosebed_item::item::MinecartKind;

pub const CHEST_SLOTS: usize = rosebed_vehicles::minecart::CHEST_SLOTS;

// --- src/game/entity/FishHook.zig --------------------------------------

pub use rosebed_entity_fx::fish_hook;
pub use rosebed_entity_fx::fish_hook::FishHook;



// --- src/game/mob.zig --------------------------------------------------

pub mod mob {
    use rosebed_core::math::Vec3;
    use rosebed_core::world::java_random::JavaRandom;
    use rosebed_net::packet;

    use crate::shims::world;

    use super::Animal;

    // The id space, the vanilla type ids and the metadata flags come straight
    // from the real registry.
    #[allow(unused_imports)]
    pub use rosebed_mobs::mob::{
        BURNING_FLAG, CHICKEN, COW, CREEPER, FLAGS_KEY, GHAST, GIANT, Id, PIG, PIG_ZOMBIE, SHEEP,
        SKELETON, SLIME, SPIDER, SQUID, WOLF, ZOMBIE,
    };

    // PORT-STUB: `rosebed-mobs`' registry is built around raw-pointer
    // ownership (`Type.spawn` returns `*mut Animal`, `destroy` frees it) and
    // its own shim `Animal`, `Metadata` and `World`, none of which are the
    // types this connection drives. Only the hooks `Connection.zig` calls are
    // kept locally over `rosebed-animal::Animal`; the ids, names and wire ids
    // are read from the real registry.
    pub struct Type {
        pub name: &'static str,
        pub wire_id: Option<u8>,
        pub spawn: fn(Vec3, &mut JavaRandom) -> Animal,
        pub tick: fn(&mut Animal, &mut world::World),
        pub destroy: fn(Animal),
        pub adopt: fn(&mut Animal, &packet::Metadata),
    }

    fn spawn_default(_position: Vec3, _rand: &mut JavaRandom) -> Animal {
        rosebed_animal::animal::spawn(
            _position,
            rosebed_animal::animal::Spec {
                width: 0.6,
                height: 1.8,
                max_health: rosebed_animal::animal::DEFAULT_MAX_HEALTH,
                ..rosebed_animal::animal::Spec::default()
            },
        )
    }

    fn tick_default(animal: &mut Animal, world_map: &mut world::World) {
        // The per-type registry tick (wolf AI, creeper swell, ...) lives in
        // `rosebed-mobs` over its shim body and cannot be called here, but the
        // shared `rosebed-animal` body tick is the real one. Lend the world's
        // RNG to it and keep the stream state; the roster's player views are
        // not available in this hook, so player-aware AI is skipped.
        let mut rand = world_map.rand.clone();
        animal.tick(
            world_map,
            rosebed_animal::animal::Players::default(),
            &mut rand,
        );
        world_map.rand = rand;
    }

    fn destroy_default(_animal: Animal) {}

    fn adopt_default(_animal: &mut Animal, _metadata: &packet::Metadata) {}

    pub fn get(id: Id) -> Type {
        let real = rosebed_mobs::mob::get(id);
        Type {
            name: real.name,
            wire_id: real.wire_id,
            spawn: spawn_default,
            tick: tick_default,
            destroy: destroy_default,
            adopt: adopt_default,
        }
    }

    pub fn by_wire_id(id: u8) -> Option<Id> {
        rosebed_mobs::mob::by_wire_id(id)
    }

    pub fn adopt(type_id: Id, animal: &mut Animal, metadata: &packet::Metadata) {
        if let Some(flags) = metadata.byte_at(FLAGS_KEY) {
            animal.fire = if flags & (1 << BURNING_FLAG) != 0 { 1 } else { 0 };
        }
        (get(type_id).adopt)(animal, metadata);
    }
}

// --- src/game/wire.zig -------------------------------------------------

pub mod wire {
    use rosebed_net::packet;

    use crate::shims::world;

    pub fn to_stack(stack: Option<world::Stack>) -> Option<packet::Stack> {
        let held = stack?;
        Some(packet::Stack {
            id: held.id.numeric(),
            count: held.count as i8,
            damage: held.meta as i16,
        })
    }

    pub fn from_stack(stack: Option<packet::Stack>) -> Option<world::Stack> {
        let held = stack?;
        if held.count <= 0 {
            return None;
        }
        Some(world::Stack {
            id: world::Id::from_numeric(held.id),
            count: held.count as u8,
            meta: held.damage as u16,
        })
    }

    pub fn sign_packet(pos: world::BlockPos, post: &world::sign::Sign) -> packet::Packet {
        let line = |index: usize| String::from_utf8_lossy(post.line(index)).into_owned();
        packet::Packet::UpdateSign {
            x: pos.x,
            y: pos.y as i16,
            z: pos.z,
            lines: [line(0), line(1), line(2), line(3)],
        }
    }
}

// --- src/game/entity/PickupFx.zig --------------------------------------

pub use rosebed_entity_fx::pickup_fx::PickupFx;

/// Build the real pickup effect from a wire item entity.
///
/// `rosebed-entity-fx`'s `PickupFx` is built on the real `rosebed-entity`
/// base (the same type the wire item carries) plus a `rosebed-inventory`
/// stack, so the wire stack is converted by numeric id instead of keeping a
/// reduced copy of the fields.
pub fn spawn_pickup(dropped: &ItemEntity) -> PickupFx {
    let stack = InventoryStack {
        id: InventoryId::from_numeric(dropped.stack.id.numeric()),
        count: dropped.stack.count,
        meta: dropped.stack.meta,
    };
    rosebed_entity_fx::pickup_fx::spawn(rosebed_entity_fx::shims::item_entity::ItemEntity {
        base: dropped.base.clone(),
        stack,
    })
}

// --- src/game/entity/Lightning.zig -------------------------------------

pub use rosebed_entities_misc::lightning::{Lightning, Step as LightningStep};

/// The bolt list `Entities.showLightning` keeps, ported from the real
/// `rosebed-entities-misc` `Lightning` body.
impl Entities {
    /// `Entities.showLightning`: a server-owned bolt enters the list with the
    /// wire entity id.
    pub fn show_lightning(&mut self, id: EntityId, at: Vec3, rand: &mut JavaRandom) {
        let mut bolt = Lightning::strike(at, rand);
        bolt.base.id = id;
        self.bolts.push(bolt);
    }

    /// `Entities.tickLightning` for the parts this adapter owns: the bolt
    /// flashes, lights the sky and is dropped when it dies.
    ///
    /// Every bolt here comes from `show_lightning`, i.e. is server-owned, so
    /// the original skips the scorch and entity-shock steps (the server sends
    /// the block changes). `shockEntities` would additionally need the roster's
    /// player bodies and the per-mob hurt hooks, which this adapter only holds
    /// as ids and value `Animal`s.
    pub fn tick_lightning(&mut self, world_map: &mut world::World, _roster: &mut [EntityId]) {
        // Lend the world's RNG to the bolt ticks and keep the stream state.
        let mut rand = world_map.rand.clone();
        let mut index = 0;
        while index < self.bolts.len() {
            let step = self.bolts[index].tick(&mut rand);

            if step.struck {
                let at = self.bolts[index].base.position;
                world_map.play_sound_effect(
                    at,
                    crate::shims::assets::sounds::ambient::weather::THUNDER,
                    rosebed_entities_misc::lightning::THUNDER_VOLUME,
                    0.8 + rand.next_float() * 0.2,
                );
                world_map.play_sound_effect(
                    at,
                    crate::shims::assets::sounds::random::EXPLODE,
                    rosebed_entities_misc::lightning::CRACK_VOLUME,
                    0.5 + rand.next_float() * 0.2,
                );
            }

            if self.bolts[index].is_visible() {
                world_map.weather.flash = rosebed_core::world::weather::FLASH_TICKS;
            }

            if self.bolts[index].dead {
                self.bolts.swap_remove(index);
                continue;
            }
            index += 1;
        }
        world_map.rand = rand;
    }
}

// --- src/game/Entities.zig ---------------------------------------------

// PORT-STUB: `rosebed-entities` ports the whole entity manager over the real
// `rosebed-entity`, `rosebed-world` and `rosebed-game-physics` ports, but it
// stores mobs as heap-pinned `*mut Animal` (its own wrapper over the shared
// body) and drives a reduced shim `Player`, while the connection drives value
// `rosebed-animal::Animal` bodies and `rosebed_player::Player`. Adopting it
// would fork the entity model. This adapter keeps exactly the lists and
// methods `Connection.zig` reaches, with every entity kind that has a real
// `rosebed-entity`-based port now using it.
pub struct Mob {
    pub type_id: u16,
    pub animal: Animal,
}

pub struct Entities {
    pub items: Vec<ItemEntity>,
    pub arrows: Vec<Arrow>,
    pub fireballs: Vec<Fireball>,
    pub thrown: Vec<Thrown>,
    pub falling_blocks: Vec<FallingBlock>,
    pub primed: Vec<PrimedTnt>,
    pub mobs: Vec<Mob>,
    pub particles: Vec<particle::Particle>,
    pub pickups: Vec<PickupFx>,
    pub paintings: Vec<painting::Painting>,
    pub boats: Vec<Boat>,
    pub minecarts: Vec<Minecart>,
    pub hooks: Vec<FishHook>,
    /// The lightning bolts the weather packet spawns (misc `Lightning`).
    pub bolts: Vec<Lightning>,
    /// PORT-STUB: the real `Wolf` (`rosebed-monsters-rare::wolf`) is a
    /// `#[repr(C)]` body over that crate's shim animal and raw-pointer mob
    /// registry, so its shake animation state cannot live on this connection's
    /// value `rosebed-animal::Animal`; the status packet's fields are kept
    /// here for the renderer.
    pub wolf_shake: std::collections::HashMap<EntityId, WolfShake>,
    pub next_entity_id: EntityId,
}

/// The `Wolf` fields the `WOLF_SHAKE` status packet resets.
#[derive(Clone, Copy, Debug, Default)]
pub struct WolfShake {
    pub shaking: bool,
    pub running: bool,
    pub time: f32,
    pub prev_time: f32,
}

/// The wire-spawnable entity kinds, in the order `Entities.zig` lists them.
pub const WIRE_KINDS: [(&str, &str); 9] = [
    ("items", "item"),
    ("arrows", "arrow"),
    ("fireballs", "fireball"),
    ("thrown", "thrown"),
    ("falling_blocks", "falling_block"),
    ("primed", "primed_tnt"),
    ("boats", "boat"),
    ("minecarts", "minecart"),
    ("hooks", "hook"),
];

impl Default for Entities {
    fn default() -> Entities {
        Entities {
            items: Vec::new(),
            arrows: Vec::new(),
            fireballs: Vec::new(),
            thrown: Vec::new(),
            falling_blocks: Vec::new(),
            primed: Vec::new(),
            mobs: Vec::new(),
            particles: Vec::new(),
            pickups: Vec::new(),
            paintings: Vec::new(),
            boats: Vec::new(),
            minecarts: Vec::new(),
            hooks: Vec::new(),
            bolts: Vec::new(),
            wolf_shake: std::collections::HashMap::new(),
            next_entity_id: 1,
        }
    }
}

impl Entities {
    pub fn deinit(&mut self) {
        *self = Entities::default();
    }

    pub fn take_id(&mut self) -> EntityId {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    pub fn mob_by_id(&mut self, id: EntityId) -> Option<&mut Mob> {
        self.mobs.iter_mut().find(|entry| entry.animal.base.id == id)
    }

    pub fn mob_by_id_ref(&self, id: EntityId) -> Option<&Mob> {
        self.mobs.iter().find(|entry| entry.animal.base.id == id)
    }

    pub fn minecart_by_id(&mut self, id: EntityId) -> Option<&mut Minecart> {
        self.minecarts.iter_mut().find(|cart| cart.base.id == id)
    }

    pub fn adopt_mob_as(&mut self, type_id: u16, mut animal: Animal, id: EntityId) {
        animal.base.id = id;
        self.mobs.push(Mob { type_id, animal });
    }

    pub fn remove_mob(&mut self, id: EntityId) -> bool {
        if let Some(index) = self.mobs.iter().position(|entry| entry.animal.base.id == id) {
            self.mobs.remove(index);
            return true;
        }
        false
    }

    /// `Entities.anyInBox`: living bodies first, then the non-living wire
    /// entities when `living_only` is false.
    pub fn any_in_box(&mut self, box_: Aabb, living_only: bool) -> bool {
        if self
            .mobs
            .iter()
            .any(|entry| entry.animal.base.bounding_box().intersects(box_))
        {
            return true;
        }
        if living_only {
            return false;
        }
        let hit = |base: &Entity| base.bounding_box().intersects(box_);
        self.items.iter().any(|entry| hit(&entry.base))
            || self.arrows.iter().any(|entry| hit(&entry.base))
            || self.fireballs.iter().any(|entry| hit(&entry.base))
            || self.thrown.iter().any(|entry| hit(&entry.base))
            || self.falling_blocks.iter().any(|entry| hit(&entry.base))
            || self.primed.iter().any(|entry| hit(&entry.base))
            || self.boats.iter().any(|entry| hit(&entry.base))
            || self.minecarts.iter().any(|entry| hit(&entry.base))
            || self.hooks.iter().any(|entry| hit(&entry.base))
            || self.paintings.iter().any(|entry| entry.box_.intersects(box_))
    }

    /// `Entities.removeById`: the same sweep as the original, over the mobs
    /// and then every wire entity list (items, arrows, fireballs, thrown,
    /// falling blocks, primed tnt, boats, minecarts, hooks) and paintings.
    pub fn remove_by_id(&mut self, id: EntityId) -> bool {
        fn remove_matching<T>(list: &mut Vec<T>, mut matches: impl FnMut(&T) -> bool) -> bool {
            if let Some(index) = list.iter().position(|entry| matches(entry)) {
                list.remove(index);
                return true;
            }
            false
        }

        if self.remove_mob(id) {
            return true;
        }
        remove_matching(&mut self.items, |e| e.base.id == id)
            || remove_matching(&mut self.arrows, |e| e.base.id == id)
            || remove_matching(&mut self.fireballs, |e| e.base.id == id)
            || remove_matching(&mut self.thrown, |e| e.base.id == id)
            || remove_matching(&mut self.falling_blocks, |e| e.base.id == id)
            || remove_matching(&mut self.primed, |e| e.base.id == id)
            || remove_matching(&mut self.boats, |e| e.base.id == id)
            || remove_matching(&mut self.minecarts, |e| e.base.id == id)
            || remove_matching(&mut self.hooks, |e| e.base.id == id)
            || remove_matching(&mut self.paintings, |e| e.id == id)
    }

    pub fn tick_items(&mut self, world_map: &mut world::World, _roster: &[EntityId]) {
        // Lend the world's RNG to each tick and keep the stream state, since
        // `tick` needs the world immutably and the RNG mutably at once.
        let mut rand = world_map.rand.clone();
        for item in &mut self.items {
            item.tick(world_map, &mut rand);
        }
        world_map.rand = rand;

        // `tickItemsFor` only removes server-owned items once they expire or
        // are destroyed; wire items keep a `remote` and are left to the server.
        self.items
            .retain(|item| !(item.base.remote.is_none() && (item.is_expired() || item.is_destroyed())));
    }

    pub fn tick_primed(&mut self, world_map: &mut world::World, _roster: &[EntityId]) {
        // Lend the world's RNG to the smoke particles and keep the stream.
        let mut rand = world_map.rand.clone();
        let mut index = 0;
        while index < self.primed.len() {
            let outcome = self.primed[index].tick(world_map);
            if outcome == PrimedOutcome::Burning {
                let at = self.primed[index].smoke_position();
                self.particles.push(particle::spawn_smoke(at, Vec3::ZERO, &mut rand));
                index += 1;
                continue;
            }
            // The blast of a server-owned body arrives as an Explosion packet,
            // which `Connection::show_blast` already applies; only the body is
            // dropped here, exactly as the original does for a remote lit TNT.
            self.primed.swap_remove(index);
        }
        world_map.rand = rand;
    }

    pub fn tick_arrows(&mut self, world_map: &mut world::World, _roster: &[EntityId]) {
        // Lend the world's RNG to the projectile ticks and keep the stream.
        let mut rand = world_map.rand.clone();
        let mut index = 0;
        while index < self.arrows.len() {
            let arrow = &mut self.arrows[index];

            if !arrow.settle(world_map, &mut rand) {
                let block_hit = arrow.block_impact(world_map);

                // PORT-STUB: `arrowStrike` (mob/player damage) and the player
                // pickup need the roster's player bodies and the per-mob hurt
                // hooks; the roster here is a list of ids.

                if let Some(hit) = block_hit {
                    arrow.stick_into(world_map, hit);
                    world_map.play_sound_effect(
                        arrow.base.position,
                        crate::shims::assets::sounds::random::DRR,
                        rosebed_projectiles::arrow::IMPACT_VOLUME,
                        rosebed_projectiles::arrow::impact_pitch(&mut rand),
                    );
                }

                if let Some(trail) = arrow.fly() {
                    for _ in 0..rosebed_projectiles::arrow::BUBBLES_PER_TRAIL {
                        self.particles.push(particle::spawn_bubble(
                            trail.position,
                            trail.drift,
                            &mut rand,
                        ));
                    }
                }
            }

            if arrow.dead {
                self.arrows.swap_remove(index);
            } else {
                index += 1;
            }
        }
        world_map.rand = rand;
    }

    pub fn tick_fireballs(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: `Fireball`'s physics is the real `rosebed-projectiles`
        // port, but an impact detonates through `explosion.detonate`, whose
        // port in `rosebed-gameplay` is bound to its shim entities and level,
        // and the strike step needs the roster's player bodies.
    }

    pub fn tick_thrown(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: `Thrown`'s physics is the real `rosebed-projectiles`
        // port, but its impact effects (dropping the item, hatching an egg,
        // snowball particles) are orchestrated by `rosebed-entities` over its
        // shim entity manager and player roster.
    }

    pub fn tick_hooks(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: the fishing state machine lives in `rosebed-entities`
        // and needs the roster's player bodies (rod, inventory, position),
        // which this adapter only holds as ids.
    }
}

// --- src/game/Level.zig ------------------------------------------------

/// The reduced level hub the connection drives.
///
/// It keeps exactly the `Level` surface `Connection.zig` reaches: a real
/// `rosebed-world` [`world::World`], the generator identity, the wire entity
/// lists and the occupants/roster. It is public because
/// [`crate::connection::Connection::handle`] takes it; dependents that hold
/// the workspace `rosebed_level::level::Level` can use
/// [`crate::connection::Connection::handle_with_level`] instead.
///
/// PORT-STUB: `rosebed-level` ports `Level.zig`, but its `Level` is a hub over
/// the `rosebed-entities` manager with heap-pinned shim animals and
/// `Rc<RefCell<Player>>` occupants, while the connection drives value
/// `rosebed-animal::Animal` bodies and value `rosebed_player::Player`
/// occupants. Adopting it would fork the wire entities the connection owns and
/// lose the bodies its packets address, so this adapter keeps exactly the
/// Level surface `Connection.zig` uses over the real `World`, `Generator` and
/// `Entities`.
pub struct Occupant {
    pub player: Player,
    pub active: bool,
}

pub struct Level {
    pub world_map: world::World,
    pub generator: world::Generator,
    pub entities: Entities,
    pub spawn: [i32; 3],
    pub tick_count: u64,
    pub occupants: Vec<Occupant>,
    pub roster: Vec<EntityId>,
}

impl Level {
    /// Build an empty level; `attach` and `enter` follow, as in `Level.init`
    /// call sites in the original.
    pub fn init(generator: world::Generator) -> Level {
        let mut world_map = world::World::init();
        world_map.has_sky = generator.dimension().has_sky();
        Level {
            world_map,
            generator,
            entities: Entities::default(),
            spawn: [0, 64, 0],
            tick_count: 0,
            occupants: Vec::new(),
            roster: Vec::new(),
        }
    }

    /// Register the world hooks, as `Level.attach` does: the entity probe
    /// answers cave-sound listeners and in-box queries from this level, and
    /// the entity io round-trips chunk entities through the entities adapter.
    ///
    /// The hooks hold a pointer to this level, so a level that has been
    /// attached must not be moved.
    pub fn attach(&mut self) {
        self.world_map.entity_io = Some(world::EntityIo {
            context: self as *mut Level as *mut (),
            collect: collect_chunk_entities,
            restore: restore_entity,
        });
        self.world_map.entity_probe = Some(world::EntityProbe {
            context: self as *mut Level as *mut (),
            any_in_box: probe_any_in_box,
            closest_player: Some(probe_closest_player),
        });
    }

    /// Add a player as an occupant, assigning it the next entity id.
    pub fn enter(&mut self, mut player: Player) {
        player.base.id = self.entities.take_id();
        self.roster.push(player.base.id);
        self.occupants.push(Occupant { player, active: true });
    }

    /// The players currently in the level, in entry order.
    pub fn players(&self) -> &[Occupant] {
        &self.occupants
    }

    /// The first occupant's player, if one has entered.
    pub fn player(&self) -> Option<&Player> {
        self.occupants.first().map(|occupant| &occupant.player)
    }

    /// The first occupant's player, mutably.
    pub fn player_mut(&mut self) -> Option<&mut Player> {
        self.occupants.first_mut().map(|occupant| &mut occupant.player)
    }

    /// The wire entities spawned by the connection.
    pub fn entities(&self) -> &Entities {
        &self.entities
    }

    /// The wire entities spawned by the connection, mutably.
    pub fn entities_mut(&mut self) -> &mut Entities {
        &mut self.entities
    }

    pub fn deinit(&mut self) {
        self.entities.deinit();
        self.world_map.deinit();
        self.occupants.clear();
        self.roster.clear();
    }
}

/// The chunk-entity hooks of `Level.attach`.
///
/// PORT-STUB: per-kind entity NBT is not ported into this adapter (each wire
/// body keeps its own Rust record type, if any), so collection and restore are
/// the same no-ops `rosebed-level` installs.
fn collect_chunk_entities(_: *mut (), _: i32, _: i32, _: &mut Vec<Tag>) {}

fn restore_entity(_: *mut (), _: Compound) {}

fn probe_closest_player(context: *mut (), at: Vec3, range: f64) -> Option<Vec3> {
    let level = unsafe { &mut *(context as *mut Level) };
    let mut nearest: Option<Vec3> = None;
    let mut nearest_distance: f64 = range * range;
    for occupant in &level.occupants {
        if !occupant.active {
            continue;
        }
        let eye = occupant.player.eye_position();
        let distance = eye.distance_squared_to(at);
        if distance >= nearest_distance {
            continue;
        }
        nearest_distance = distance;
        nearest = Some(eye);
    }
    nearest
}

fn probe_any_in_box(context: *mut (), box_: Aabb, living_only: bool) -> bool {
    let level = unsafe { &mut *(context as *mut Level) };
    for occupant in &level.occupants {
        if occupant.active && occupant.player.base.bounding_box().intersects(box_) {
            return true;
        }
    }
    level.entities.any_in_box(box_, living_only)
}

// The wire bodies below expose their base entity and, where they have one, a
// yaw/pitch pair. Every kind bridges to the local `WireBody`; `Player` and
// `Animal` also bring their own `rosebed-entity` trait impls.

macro_rules! base_body {
    ($type:ty) => {
        impl WireBody for $type {
            fn base(&self) -> &Entity {
                &self.base
            }

            fn base_mut(&mut self) -> &mut Entity {
                &mut self.base
            }
        }
    };
}

macro_rules! angled_body {
    ($type:ty) => {
        impl WireBody for $type {
            fn base(&self) -> &Entity {
                &self.base
            }

            fn base_mut(&mut self) -> &mut Entity {
                &mut self.base
            }

            fn yaw(&self) -> Option<f32> {
                Some(self.yaw)
            }

            fn set_yaw(&mut self, value: f32) {
                self.yaw = value;
            }

            fn pitch(&self) -> Option<f32> {
                Some(self.pitch)
            }

            fn set_pitch(&mut self, value: f32) {
                self.pitch = value;
            }

            fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
                self.prev_yaw = yaw;
                self.prev_pitch = pitch;
            }
        }
    };
}

base_body!(ItemEntity);
base_body!(FallingBlock);
base_body!(PrimedTnt);
angled_body!(Arrow);
angled_body!(Fireball);
angled_body!(Thrown);
angled_body!(Boat);
angled_body!(Minecart);
angled_body!(FishHook);

impl WireBody for Player {
    fn base(&self) -> &Entity {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Entity {
        &mut self.base
    }

    fn yaw(&self) -> Option<f32> {
        Some(self.yaw)
    }

    fn set_yaw(&mut self, value: f32) {
        self.yaw = value;
    }

    fn pitch(&self) -> Option<f32> {
        Some(self.pitch)
    }

    fn set_pitch(&mut self, value: f32) {
        self.pitch = value;
    }

    fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
        self.prev_yaw = yaw;
        self.prev_pitch = pitch;
    }

    fn set_render_yaw_pair(&mut self, yaw: f32) {
        self.render_yaw = yaw;
        self.prev_render_yaw = yaw;
    }
}

impl WireBody for Animal {
    fn base(&self) -> &Entity {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Entity {
        &mut self.base
    }

    fn yaw(&self) -> Option<f32> {
        Some(self.yaw)
    }

    fn set_yaw(&mut self, value: f32) {
        self.yaw = value;
    }

    fn pitch(&self) -> Option<f32> {
        Some(self.pitch)
    }

    fn set_pitch(&mut self, value: f32) {
        self.pitch = value;
    }

    fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
        self.prev_yaw = yaw;
        self.prev_pitch = pitch;
    }

    fn set_render_yaw_pair(&mut self, yaw: f32) {
        self.render_yaw = yaw;
        self.prev_render_yaw = yaw;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_world(floor_height: u32) -> world::World {
        let mut world_map = world::World::init();
        let chunk = world_map.create_chunk(0, 0);
        for x in 0..world::CHUNK_WIDTH as u32 {
            for z in 0..world::CHUNK_WIDTH as u32 {
                for y in 0..floor_height {
                    chunk.set_block(x, y, z, world::Block::stone);
                }
            }
        }
        world_map
    }

    fn stone_stack() -> world::Stack {
        world::Stack::new(world::Id::Block(world::Block::stone), 1)
    }

    #[test]
    fn an_item_lying_on_a_cactus_is_whittled_away_and_destroyed() {
        let mut world_map = flat_world(1);
        world_map.set_block(BlockPos::new(8, 1, 8), world::Block::cactus);

        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(
            Vec3::new(8.5, 2.0 - 1.0 / 16.0, 8.5),
            stone_stack(),
            &mut rand,
        );
        item.base.motion = Vec3::ZERO;

        for _ in 0..ItemEntity::MAX_HEALTH {
            assert!(!item.is_destroyed());
            item.tick(&world_map, &mut rand);
        }
        assert!(item.is_destroyed());
    }

    #[test]
    fn an_item_dropped_in_lava_is_scalded_and_burns_up_on_the_spot() {
        let mut world_map = flat_world(1);
        world_map.set_block(BlockPos::new(8, 1, 8), world::Block::stationary_lava);

        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(Vec3::new(8.5, 1.5, 8.5), stone_stack(), &mut rand);
        item.base.motion = Vec3::ZERO;

        item.tick(&world_map, &mut rand);
        assert_eq!(ItemEntity::LAVA_FIRE_TICKS + 1, item.fire);
        assert!(item.is_destroyed());
    }

    #[test]
    fn an_item_lying_in_a_fire_block_is_whittled_away_a_point_a_tick() {
        let mut world_map = flat_world(1);
        world_map.set_block(BlockPos::new(8, 1, 8), world::Block::fire);

        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(Vec3::new(8.5, 1.0, 8.5), stone_stack(), &mut rand);
        item.base.motion = Vec3::ZERO;

        for _ in 0..ItemEntity::MAX_HEALTH {
            assert!(!item.is_destroyed());
            item.tick(&world_map, &mut rand);
        }
        assert!(item.is_destroyed());
    }

    #[test]
    fn an_item_well_clear_of_any_flame_takes_no_damage_and_settles_below_zero_fire() {
        let world_map = flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(Vec3::new(8.5, 1.0, 8.5), stone_stack(), &mut rand);
        item.base.motion = Vec3::ZERO;

        item.tick(&world_map, &mut rand);
        assert_eq!(ItemEntity::MAX_HEALTH, item.health);
        assert_eq!(-ItemEntity::FIRE_RESISTANCE, item.fire);
    }

    #[test]
    fn an_item_that_has_burned_out_is_swept_from_the_wire_list() {
        let mut entities = Entities::default();
        let mut world_map = flat_world(1);
        world_map.set_block(BlockPos::new(8, 1, 8), world::Block::stationary_lava);

        let mut rand = JavaRandom::new(0);
        let item = ItemEntity::spawn(Vec3::new(8.5, 1.5, 8.5), stone_stack(), &mut rand);
        entities.items.push(item);

        entities.tick_items(&mut world_map, &[]);
        assert!(entities.items.is_empty());
    }

    #[test]
    fn a_lit_stick_of_tnt_burns_its_fuse_down_and_then_explodes() {
        let world_map = world::World::init();
        let mut rand = JavaRandom::new(0);
        let mut lit = PrimedTnt::spawn(Vec3::new(8.0, 50.0, 8.0), 80, &mut rand);

        for _ in 0..80 {
            assert_eq!(PrimedOutcome::Burning, lit.tick(&world_map));
        }
        assert_eq!(PrimedOutcome::Exploded, lit.tick(&world_map));
    }

    #[test]
    fn an_exploded_tnt_body_leaves_the_wire_list() {
        let mut entities = Entities::default();
        let mut world_map = world::World::init();
        let mut rand = JavaRandom::new(0);
        let mut lit = PrimedTnt::spawn(Vec3::new(8.0, 50.0, 8.0), 1, &mut rand);
        lit.base.id = 3;
        entities.primed.push(lit);

        entities.tick_primed(&mut world_map, &[]);
        assert_eq!(1, entities.primed.len());
        entities.tick_primed(&mut world_map, &[]);
        assert!(entities.primed.is_empty());
    }

    #[test]
    fn a_bolt_flashes_then_ages_out_of_the_list() {
        let mut entities = Entities::default();
        let mut world_map = world::World::init();
        let mut rand = JavaRandom::new(4);

        entities.show_lightning(1, Vec3::new(8.0, 70.0, 8.0), &mut rand);
        assert_eq!(1, entities.bolts.len());

        let mut flashed = false;
        let mut roster: [EntityId; 0] = [];
        for _ in 0..200 {
            entities.tick_lightning(&mut world_map, &mut roster);
            flashed |= world_map.weather.flash > 0;
            if entities.bolts.is_empty() {
                break;
            }
        }
        assert!(flashed);
        assert!(entities.bolts.is_empty());
    }

    #[test]
    fn a_wire_entity_is_swept_out_of_its_list_by_id() {
        let mut entities = Entities::default();
        let mut rand = JavaRandom::new(0);
        let mut item = ItemEntity::spawn(Vec3::ZERO, stone_stack(), &mut rand);
        item.base.id = 7;
        entities.items.push(item);

        assert!(entities.remove_by_id(7));
        assert!(entities.items.is_empty());
        assert!(!entities.remove_by_id(7));
    }

    #[test]
    fn an_arrow_in_flight_is_moved_by_the_real_projectile_tick() {
        let mut entities = Entities::default();
        let mut world_map = world::World::init();

        let base = Entity::init(
            Vec3::new(8.0, 10.0, 8.0),
            rosebed_projectiles::arrow::SIZE,
            rosebed_projectiles::arrow::SIZE,
        );
        let mut arrow = Arrow::new(base);
        arrow.base.motion = Vec3::new(0.5, 0.0, 0.0);
        entities.arrows.push(arrow);

        entities.tick_arrows(&mut world_map, &[]);

        assert_eq!(1, entities.arrows.len());
        assert!(entities.arrows[0].base.position.x > 8.0);
    }

    #[test]
    fn an_attached_level_answers_the_world_probes_from_its_occupants() {
        let mut level = Level::init(world::Generator::new(world::Dimension::Overworld, 1));
        level.attach();
        level.enter(Player::spawn(Vec3::new(5.0, 10.0, 5.0)));

        let probe = level.world_map.entity_probe.expect("attach installs the probe");
        let at = Vec3::new(5.0, 10.0, 5.0);
        assert!(
            (probe.closest_player.expect("the level has a player list"))(probe.context, at, 16.0)
                .is_some()
        );

        let around = Aabb::new(4.0, 9.0, 4.0, 6.0, 12.0, 6.0);
        assert!((probe.any_in_box)(probe.context, around, false));
        let far = Aabb::new(100.0, 100.0, 100.0, 101.0, 101.0, 101.0);
        assert!(!(probe.any_in_box)(probe.context, far, false));
    }
}

