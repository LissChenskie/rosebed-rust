//! Game-side adapters for `Connection.zig`.
//!
//! Types that the real workspace crates provide are re-exported from those
//! crates; the rest is kept locally with a `// PORT-STUB:` reason.

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::world;

// --- src/game/Entity.zig -----------------------------------------------

pub use rosebed_entity::entity::{
    step_remote, Entity, HasBase, Id as EntityId, Remote, RemoteBody, RenderYawBody, NO_ID,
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

/// The remote-easing fields `stepRemote`/`updateRenderYaw` do not touch but
/// `Body.place` does (Zig's `@hasField` checks).
pub trait PlaceBody: HasBase {
    fn set_prev_yaw_pitch(&mut self, _yaw: f32, _pitch: f32) {}
    fn set_render_yaw_pair(&mut self, _yaw: f32) {}
}

// PORT-STUB: the entity kinds below are the minimal slices of the real ports
// in `rosebed-projectiles`, `rosebed-vehicles`, `rosebed-entities-misc` and
// `rosebed-entity-fx`. Those crates do not implement `rosebed-entity`'s
// `HasBase`/`RemoteBody` for their types, and this crate cannot implement them
// either (orphan rule: both the trait and the types are foreign). Each struct
// here keeps exactly the fields and methods `Connection.zig` reaches, over the
// real `rosebed-entity` base.

// --- src/game/entity/ItemEntity.zig ------------------------------------

#[derive(Clone, Debug)]
pub struct ItemEntity {
    pub base: Entity,
    pub stack: world::Stack,
}

impl ItemEntity {
    pub const WIDTH: f64 = 0.25;
    pub const HEIGHT: f64 = 0.25;
    pub const PICKUP_VOLUME: f32 = 0.2;

    pub fn pickup_pitch(rand: &mut JavaRandom) -> f32 {
        ((rand.next_float() - rand.next_float()) * 0.7 + 1.0) * 2.0
    }

    /// PORT-STUB: only the gravity/drag part of the item tick is kept.
    pub fn tick(&mut self, _world_map: &world::World) {
        self.base.motion.y -= 0.04;
        self.base.position = self.base.position.add(self.base.motion);
        self.base.motion = Vec3::new(
            self.base.motion.x * 0.98,
            self.base.motion.y * 0.98,
            self.base.motion.z * 0.98,
        );
    }
}


// --- src/game/entity/Arrow.zig -----------------------------------------

#[derive(Clone, Debug)]
pub struct Arrow {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub owner: EntityId,
}

impl Default for Arrow {
    fn default() -> Arrow {
        Arrow {
            base: Entity::init(Vec3::ZERO, Self::SIZE, Self::SIZE),
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            owner: NO_ID,
        }
    }
}

impl Arrow {
    pub const SIZE: f64 = 0.5;
}


// --- src/game/entity/Fireball.zig --------------------------------------

#[derive(Clone, Debug)]
pub struct Fireball {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub acceleration: Vec3,
    pub shooter: EntityId,
}

impl Default for Fireball {
    fn default() -> Fireball {
        Fireball {
            base: Entity::init(Vec3::ZERO, Self::SIZE, Self::SIZE),
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            acceleration: Vec3::ZERO,
            shooter: NO_ID,
        }
    }
}

impl Fireball {
    pub const SIZE: f64 = 1.0;
}


// --- src/game/entity/Thrown.zig ----------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThrownKind {
    #[default]
    Egg,
    Snowball,
}

#[derive(Clone, Debug)]
pub struct Thrown {
    pub kind: ThrownKind,
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub owner: EntityId,
}

impl Default for Thrown {
    fn default() -> Thrown {
        Thrown {
            kind: ThrownKind::Egg,
            base: Entity::init(Vec3::ZERO, Self::SIZE, Self::SIZE),
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            owner: NO_ID,
        }
    }
}

impl Thrown {
    pub const SIZE: f64 = 0.25;
}


// --- src/game/entity/FallingBlock.zig ----------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FallingOutcome {
    Falling,
    Landed,
    GaveUp,
}

#[derive(Clone, Debug)]
pub struct FallingBlock {
    pub base: Entity,
    pub block_id: world::Block,
    pub fall_time: u32,
}

impl FallingBlock {
    pub const SIZE: f64 = 0.98;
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

#[derive(Clone, Debug)]
pub struct PrimedTnt {
    pub base: Entity,
    pub fuse: i32,
}

impl PrimedTnt {
    pub const SIZE: f64 = 0.98;

    pub fn spawn(position: Vec3, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
        let mut base = Entity::init(position, Self::SIZE, Self::SIZE);
        base.triggers_walking = false;
        let angle = rand.next_float() as f64 * std::f64::consts::PI * 2.0;
        base.motion = Vec3::new(
            -(angle * std::f64::consts::PI / 180.0).sin() * 0.02,
            0.2,
            -(angle * std::f64::consts::PI / 180.0).cos() * 0.02,
        );
        PrimedTnt { base, fuse }
    }
}


// --- src/game/entity/Boat.zig ------------------------------------------

#[derive(Clone, Debug)]
pub struct Boat {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
}

impl Boat {
    pub const WIDTH: f64 = 1.5;
    pub const HEIGHT: f64 = 0.6;

    pub fn spawn(position: Vec3) -> Boat {
        let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
        base.triggers_walking = false;
        Boat { base, yaw: 0.0, pitch: 0.0, prev_yaw: 0.0, prev_pitch: 0.0 }
    }
}


// --- src/game/entity/Minecart.zig --------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MinecartKind {
    #[default]
    Empty,
    Chest,
    Furnace,
}

#[derive(Clone, Debug)]
pub struct Minecart {
    pub base: Entity,
    pub kind: MinecartKind,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub items: [Option<world::Stack>; CHEST_SLOTS],
}

pub const CHEST_SLOTS: usize = 27;

impl Minecart {
    pub const WIDTH: f64 = 0.98;
    pub const HEIGHT: f64 = 0.7;

    pub fn spawn(position: Vec3, kind: MinecartKind) -> Minecart {
        let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
        base.triggers_walking = false;
        Minecart {
            base,
            kind,
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            items: [None; CHEST_SLOTS],
        }
    }

    pub fn slot(&mut self, index: usize) -> &mut Option<world::Stack> {
        &mut self.items[index]
    }
}


// --- src/game/entity/FishHook.zig --------------------------------------

#[derive(Clone, Debug)]
pub struct FishHook {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub angler: EntityId,
}

impl FishHook {
    pub const SIZE: f64 = 0.25;
}


// --- src/game/mob.zig --------------------------------------------------

// PORT-STUB: `rosebed-mobs`' registry is built around raw-pointer ownership
// (`Type.spawn` returns `*mut Animal`, `destroy` frees it) and its own shim
// `Animal`, which is not `rosebed-animal`'s type. Adopting it would fork the
// entity model, so only the hooks `Connection.zig` calls are kept here over
// `rosebed-animal::Animal`.
pub mod mob {
    use rosebed_core::math::Vec3;
    use rosebed_core::world::java_random::JavaRandom;
    use rosebed_net::packet;

    use crate::shims::world;

    use super::Animal;

    pub type Id = u16;

    pub const PIG: Id = 0;
    pub const SHEEP: Id = 1;
    pub const COW: Id = 2;
    pub const CHICKEN: Id = 3;
    pub const SLIME: Id = 4;
    pub const WOLF: Id = 5;
    pub const GHAST: Id = 6;
    pub const CREEPER: Id = 7;
    pub const SKELETON: Id = 8;
    pub const SPIDER: Id = 9;
    pub const ZOMBIE: Id = 10;
    pub const PIG_ZOMBIE: Id = 11;
    pub const SQUID: Id = 12;
    pub const GIANT: Id = 13;

    pub const FLAGS_KEY: u8 = 0;
    pub const BURNING_FLAG: u8 = 0;

    /// PORT-STUB: only the hooks `Connection.zig` calls are kept; the real
    /// per-mob AI lives in each entity module.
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

    fn tick_default(_animal: &mut Animal, _world_map: &mut world::World) {}

    fn destroy_default(_animal: Animal) {}

    fn adopt_default(_animal: &mut Animal, _metadata: &packet::Metadata) {}

    const fn type_of(name: &'static str, wire_id: Option<u8>) -> Type {
        Type {
            name,
            wire_id,
            spawn: spawn_default,
            tick: tick_default,
            destroy: destroy_default,
            adopt: adopt_default,
        }
    }

    pub const TYPES: [Type; 14] = [
        type_of("Pig", Some(90)),
        type_of("Sheep", Some(91)),
        type_of("Cow", Some(92)),
        type_of("Chicken", Some(93)),
        type_of("Slime", Some(55)),
        type_of("Wolf", Some(95)),
        type_of("Ghast", Some(56)),
        type_of("Creeper", Some(50)),
        type_of("Skeleton", Some(51)),
        type_of("Spider", Some(52)),
        type_of("Zombie", Some(54)),
        type_of("PigZombie", Some(57)),
        type_of("Squid", Some(94)),
        type_of("Giant", Some(53)),
    ];

    pub fn get(id: Id) -> &'static Type {
        &TYPES[id as usize]
    }

    pub fn by_wire_id(id: u8) -> Option<Id> {
        TYPES
            .iter()
            .position(|entry| entry.wire_id == Some(id))
            .map(|index| index as Id)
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

// PORT-STUB: `rosebed-entity-fx`'s `PickupFx::spawn` takes that crate's shim
// `ItemEntity`, not the local wire item entity, so this keeps only the fields
// the connection collects.
#[derive(Clone, Debug)]
pub struct PickupFx {
    pub stack: Option<world::Stack>,
    pub position: Vec3,
}

impl Default for PickupFx {
    fn default() -> PickupFx {
        PickupFx { stack: None, position: Vec3::ZERO }
    }
}

impl PickupFx {
    pub fn spawn(dropped: &ItemEntity) -> PickupFx {
        PickupFx { stack: Some(dropped.stack), position: dropped.base.position }
    }
}

// --- src/game/Entities.zig ---------------------------------------------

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
    /// PORT-STUB: the wolf shake animation state lives on `Wolf`, which is not
    /// ported as its own type (`rosebed-animal` is the base `Animal`), so the
    /// status packet's fields are kept here for the renderer.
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

    /// PORT-STUB: the real sweep covers every entity list.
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

    pub fn show_lightning(&mut self, _id: EntityId, _at: Vec3, _rand: &mut JavaRandom) {
        // PORT-STUB: `src/game/entity/Lightning.zig` is not ported.
    }

    pub fn tick_lightning(&mut self, _world_map: &mut world::World, _roster: &mut [EntityId]) {
        // PORT-STUB: `src/game/entity/Lightning.zig` is not ported.
    }

    pub fn tick_items(&mut self, world_map: &mut world::World, _roster: &[EntityId]) {
        for item in &mut self.items {
            item.tick(world_map);
        }
    }

    pub fn tick_primed(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: TNT explosion is part of the unported world simulation.
    }

    pub fn tick_arrows(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: arrow physics is not ported.
    }

    pub fn tick_fireballs(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: fireball physics is not ported.
    }

    pub fn tick_thrown(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: thrown projectile physics is not ported.
    }

    pub fn tick_hooks(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: fishing hook physics is not ported.
    }
}

// --- src/game/Level.zig ------------------------------------------------

// PORT-STUB: `rosebed-level`'s `Level` is shaped around `Rc<RefCell<Player>>`
// and its own entity/inventory shims, so it would fork the real `World`,
// `Player` and `Entities` used here. This adapter keeps exactly the Level
// surface `Connection.zig` uses.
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

    /// PORT-STUB: the world hooks (`entity_io`, `entity_probe`) belong to
    /// unported subsystems.
    pub fn attach(&mut self) {}

    pub fn enter(&mut self, mut player: Player) {
        player.base.id = self.entities.take_id();
        self.roster.push(player.base.id);
        self.occupants.push(Occupant { player, active: true });
    }

    pub fn players(&self) -> &[Occupant] {
        &self.occupants
    }

    pub fn deinit(&mut self) {
        self.entities.deinit();
        self.world_map.deinit();
        self.occupants.clear();
        self.roster.clear();
    }
}

// The wire bodies below expose their base entity and, where they have one, a
// yaw/pitch pair. `Player` and `Animal` already implement the rosebed-entity
// traits in their own crates; the local entity kinds implement them here.

macro_rules! base_body {
    ($type:ty) => {
        impl HasBase for $type {
            fn base(&self) -> &Entity {
                &self.base
            }

            fn base_mut(&mut self) -> &mut Entity {
                &mut self.base
            }
        }
    };
}

macro_rules! plain_body {
    ($type:ty) => {
        base_body!($type);

        impl RemoteBody for $type {}

        impl PlaceBody for $type {}
    };
}

macro_rules! angled_body {
    ($type:ty) => {
        base_body!($type);

        impl RemoteBody for $type {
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
        }

        impl PlaceBody for $type {
            fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
                self.prev_yaw = yaw;
                self.prev_pitch = pitch;
            }
        }
    };
}

plain_body!(ItemEntity);
plain_body!(FallingBlock);
plain_body!(PrimedTnt);
angled_body!(Arrow);
angled_body!(Fireball);
angled_body!(Thrown);
angled_body!(Boat);
angled_body!(Minecart);
angled_body!(FishHook);

impl PlaceBody for Player {
    fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
        self.prev_yaw = yaw;
        self.prev_pitch = pitch;
    }

    fn set_render_yaw_pair(&mut self, yaw: f32) {
        self.render_yaw = yaw;
        self.prev_render_yaw = yaw;
    }
}

impl PlaceBody for Animal {
    fn set_prev_yaw_pitch(&mut self, yaw: f32, pitch: f32) {
        self.prev_yaw = yaw;
        self.prev_pitch = pitch;
    }

    fn set_render_yaw_pair(&mut self, yaw: f32) {
        self.render_yaw = yaw;
        self.prev_render_yaw = yaw;
    }
}
