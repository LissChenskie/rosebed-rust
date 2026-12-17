//! Game-side adapters for `Connection.zig`.
//!
//! Types that the real workspace crates provide are re-exported from those
//! crates; the rest is kept locally with a `// PORT-STUB:` reason.

use rosebed_core::math::Vec3;
use rosebed_core::world::java_random::JavaRandom;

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
/// `rosebed-vehicles` and `rosebed-entity-fx` only implement their own crate's
/// body trait, and implementing the `rosebed-entity` traits for them here is
/// impossible (orphan rule: both the trait and the types are foreign). This
/// local bridge carries them instead; the fields and methods it exposes are
/// exactly the ones `Connection.zig` reaches.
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
// `World`. It therefore cannot carry the remote easing state the connection
// stores on every wire body. The shared constants/helpers are reused from it;
// only the body stays local, over the real `rosebed-entity` base.
#[derive(Clone, Debug)]
pub struct ItemEntity {
    pub base: Entity,
    pub stack: world::Stack,
}

impl ItemEntity {
    pub const WIDTH: f64 = rosebed_entities_misc::item_entity::WIDTH;
    pub const HEIGHT: f64 = rosebed_entities_misc::item_entity::HEIGHT;
    pub const PICKUP_VOLUME: f32 = rosebed_entities_misc::item_entity::PICKUP_VOLUME;

    pub fn pickup_pitch(rand: &mut JavaRandom) -> f32 {
        rosebed_entities_misc::item_entity::ItemEntity::pickup_pitch(rand)
    }

    /// PORT-STUB: only the gravity/drag part of the item tick is kept; the
    /// real tick is bound to the shim world above.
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

// PORT-STUB: as FallingBlock above; the real `PrimedTnt` ticks against the
// shim world, so only its size constant is reused.
#[derive(Clone, Debug)]
pub struct PrimedTnt {
    pub base: Entity,
    pub fuse: i32,
}

impl PrimedTnt {
    pub const SIZE: f64 = rosebed_entities_misc::primed_tnt::SIZE;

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

    fn tick_default(_animal: &mut Animal, _world_map: &mut world::World) {}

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

// PORT-STUB: `rosebed-entities` ports the whole entity manager, but over a
// local Copy `shim::entity::Entity` (the real `Entity` is not Copy), shim item
// stacks and a shim world, and it stores mobs as heap-pinned `*mut Animal`.
// The connection drives the real `rosebed-entity` bodies and a value
// `rosebed-animal::Animal`, so adopting it would fork the entity model. This
// adapter keeps exactly the lists and methods `Connection.zig` reaches, with
// every entity kind that has a real `rosebed-entity`-based port now using it.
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
        // PORT-STUB: `rosebed-entities-misc` ports Lightning, but its scorch is
        // bound to that crate's shim world and this adapter keeps no bolt list
        // (the connection only ever renders them through the world).
    }

    pub fn tick_lightning(&mut self, _world_map: &mut world::World, _roster: &mut [EntityId]) {
        // PORT-STUB: as show_lightning above; the bolt tick has nothing to
        // iterate without the real entity list.
    }

    pub fn tick_items(&mut self, world_map: &mut world::World, _roster: &[EntityId]) {
        for item in &mut self.items {
            item.tick(world_map);
        }
    }

    pub fn tick_primed(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: the TNT tick (explosion, entity hit) lives in
        // `rosebed-entities-misc` over its shim world; only the body is here.
    }

    pub fn tick_arrows(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: the per-tick orchestration (collision, sticking, pickup,
        // damage) lives in `rosebed-entities` over its shim entity types.
    }

    pub fn tick_fireballs(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: the per-tick orchestration lives in `rosebed-entities`.
    }

    pub fn tick_thrown(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: the per-tick orchestration lives in `rosebed-entities`.
    }

    pub fn tick_hooks(&mut self, _world_map: &mut world::World, _roster: &[EntityId]) {
        // PORT-STUB: the per-tick orchestration lives in `rosebed-entities`.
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
/// PORT-STUB: `rosebed-level` ports `Level.zig`, but its `Level` is itself a hub
/// over a local `Entities` adapter that has only items/falling blocks/primed
/// tnt/mobs/boats/minecarts/hooks (no arrows, fireballs, thrown, paintings,
/// pickups or particles), keeps occupants as `Rc<RefCell<Player>>` and the
/// roster as `PlayerRef`s with `PlayerView`s. Adopting it would lose the wire
/// entities the connection owns and fork its value `Player`, so this adapter
/// keeps exactly the Level surface `Connection.zig` uses over the real `World`,
/// `Generator` and `Entities`.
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

    /// Register the world hooks.
    ///
    /// PORT-STUB: the world hooks (`entity_io`, `entity_probe`) belong to
    /// unported subsystems.
    pub fn attach(&mut self) {}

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
