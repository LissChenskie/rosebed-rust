//! Adapter for `src/game/` covering exactly what `handshake_test.zig` uses.
//!
//! `Entity` and `Inventory` come from the real `rosebed-entity` and
//! `rosebed-inventory` ports. `Player`, `Animal`, `Entities` and `Level` stay
//! local: the real `rosebed-player`, `rosebed-animal` and `rosebed-level`
//! ports are written against their own `World`/`PlayerRef` types, while this
//! test drives one `World` container for both the server and client halves.
//! Everything kept is marked with a `PORT-STUB:` reason.

use rosebed_core::math::{Aabb, Vec3};

use crate::shims::{
    Ptr, Result,
    world::{self, BlockPos, JavaRandom, Sound, Stack, World},
};

// ---------------------------------------------------------------------------
// Entity base
// ---------------------------------------------------------------------------

pub use rosebed_entity::entity::{Entity, Id as EntityId, NO_ID};

// ---------------------------------------------------------------------------
// Names
// ---------------------------------------------------------------------------

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct NameBuffer {
    text: String,
}

impl NameBuffer {
    pub fn from_str(value: &str) -> NameBuffer {
        NameBuffer {
            text: value.to_string(),
        }
    }

    pub fn set(&mut self, value: &str) {
        self.text.clear();
        self.text.push_str(value);
        self.text.truncate(packet_name_limit());
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

fn packet_name_limit() -> usize {
    16
}

// ---------------------------------------------------------------------------
// Inventory
// ---------------------------------------------------------------------------

pub const HOTBAR_SIZE: usize = rosebed_inventory::inventory::hotbar_size as usize;
pub const INVENTORY_SIZE: usize = rosebed_inventory::inventory::size;
pub const ARMOR_SIZE: usize = rosebed_inventory::inventory::armor_size;

pub use rosebed_inventory::inventory::Inventory;

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Player {
    pub base: Entity,
    pub name: NameBuffer,
    pub yaw: f32,
    pub pitch: f32,
    pub health: i32,
    pub prev_health: i32,
    pub max_health: i32,
    pub hurt_time: i32,
    pub hurt_resistance: i32,
    pub last_damage: i32,
    pub inventory: Inventory,
    pub limb_swing_amount: f32,
    pub limb_swing: f32,
    pub is_swinging: bool,
    pub swing_ticks: i32,
}

impl std::fmt::Debug for Player {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The real `Inventory` is not `Debug`; print the fields that matter.
        f.debug_struct("Player")
            .field("base", &self.base)
            .field("name", &self.name)
            .field("health", &self.health)
            .finish_non_exhaustive()
    }
}

impl Player {
    pub const WIDTH: f64 = 0.6;
    pub const HEIGHT: f64 = 1.8;
    pub const EYE_HEIGHT: f64 = 1.62;

    pub fn spawn(position: Vec3) -> Ptr<Player> {
        Ptr::new(Player {
            base: Entity::init(position, Player::WIDTH, Player::HEIGHT),
            name: NameBuffer::default(),
            yaw: 0.0,
            pitch: 0.0,
            health: 20,
            prev_health: 20,
            max_health: 20,
            hurt_time: 0,
            hurt_resistance: 0,
            last_damage: 0,
            inventory: Inventory::default(),
            limb_swing_amount: 0.0,
            limb_swing: 0.0,
            is_swinging: false,
            swing_ticks: 0,
        })
    }

    /// PORT-STUB: the full damage pipeline (armour, enchantments, knockback,
    /// death drops) is not ported. The parts the handshake test observes are:
    /// damage is never predicted on a remote (client) world, and a real hurt
    /// sets the flash, resistance and last damage.
    pub fn hurt(&mut self, world: &World, amount: i32) {
        if world.remote {
            return;
        }
        self.apply_damage(world, amount);
    }

    pub fn apply_damage(&mut self, world: &World, amount: i32) {
        if self.hurt_resistance > 0 {
            return;
        }
        self.prev_health = self.health;
        self.health -= amount;
        if self.health < 0 {
            self.health = 0;
        }
        self.hurt_time = 10;
        self.hurt_resistance = 10;
        self.last_damage = amount;
        world.play_sound(Sound { key: "hurt" }, self.base.position, 1.0, 1.0);
    }

    /// `Player.setHealth`, as used when the server's health update arrives.
    pub fn set_health(&mut self, health: i32) {
        if health < self.health {
            self.prev_health = self.health;
            self.hurt_time = 10;
            self.hurt_resistance = 10;
            self.last_damage = self.prev_health - health;
        }
        self.health = health;
    }

    pub fn respawn(&mut self, position: Vec3) {
        self.base.position = position;
        self.health = self.max_health;
        self.prev_health = self.max_health;
        self.hurt_time = 0;
        self.hurt_resistance = 0;
    }

    pub fn eye_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + Player::EYE_HEIGHT,
            self.base.position.z,
        )
    }

    pub fn look_vector(&self) -> [f32; 3] {
        let yaw = (self.yaw as f64).to_radians();
        let pitch = (self.pitch as f64).to_radians();
        [
            (-yaw.sin() * pitch.cos()) as f32,
            (-pitch.sin()) as f32,
            (yaw.cos() * pitch.cos()) as f32,
        ]
    }

    pub fn swing_item(&mut self) {
        self.is_swinging = true;
        self.swing_ticks = 0;
    }

    pub fn swing_progress(&self, partial: f32) -> f32 {
        ((self.swing_ticks as f32 + partial) / 6.0).clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// Animals and mobs
// ---------------------------------------------------------------------------

pub mod mob {
    pub type Id = u8;

    pub const PIG: Id = 0;
    pub const SHEEP: Id = 1;
    pub const COW: Id = 2;
    pub const SLIME: Id = 3;
    pub const ZOMBIE: Id = 4;
    pub const WOLF: Id = 5;
    pub const CHICKEN: Id = 6;
    pub const CREEPER: Id = 7;
    pub const SPIDER: Id = 8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Player(EntityId),
    Mob(EntityId),
}

impl Target {
    pub fn player(self) -> EntityId {
        match self {
            Target::Player(id) => id,
            Target::Mob(id) => id,
        }
    }

    pub fn id(self) -> EntityId {
        match self {
            Target::Player(id) | Target::Mob(id) => id,
        }
    }
}

/// PORT-STUB: flattened `Animal` + per-species payload.
///
/// `rosebed-animal` is the real port of `Animal.zig`, but its `Animal` is
/// typed over `rosebed-world`'s `World`, `rosebed-entities`' shim family and
/// pointer-based mobs, while this test drives the reduced `Animal` its
/// handshake flows need (hurt flash, metadata adoption, sounds).
#[derive(Clone, Debug)]
pub struct Animal {
    pub type_id: mob::Id,
    pub base: Entity,
    pub health: i32,
    pub max_health: i32,
    pub hurt_time: i32,
    pub hurt_resistance: i32,
    pub hurt_sound: Option<Sound>,
    pub death_sound: Option<Sound>,
    pub saddled: bool,
    pub fleece_color: u8,
    pub sheared: bool,
    pub size: u8,
    pub tamed: bool,
    pub owner_id: EntityId,
    pub sitting: bool,
    pub target: Option<Target>,
}

impl Animal {
    /// The Zig test reaches the shared animal through `pig.animal`; the
    /// flattened stand-in exposes it as a method.
    pub fn animal(&self) -> &Animal {
        self
    }

    pub fn spawn(type_id: mob::Id, position: Vec3) -> Animal {
        let (width, height, health) = match type_id {
            mob::PIG => (0.9, 0.9, 10),
            mob::SHEEP => (0.9, 1.3, 8),
            mob::COW => (0.9, 1.3, 10),
            mob::SLIME => (0.6, 0.6, 16),
            mob::ZOMBIE => (0.6, 1.8, 20),
            mob::WOLF => (0.6, 0.8, 8),
            _ => (0.6, 1.8, 10),
        };
        Animal {
            type_id,
            base: Entity::init(position, width, height),
            health,
            max_health: health,
            hurt_time: 0,
            hurt_resistance: 0,
            hurt_sound: Some(Sound {
                key: match type_id {
                    mob::PIG => "mob.pig.say",
                    mob::SHEEP => "mob.sheep.say",
                    mob::COW => "mob.cow.hurt",
                    mob::SLIME => "mob.slime.attack",
                    mob::ZOMBIE => "mob.zombie.hurt",
                    mob::WOLF => "mob.wolf.hurt",
                    _ => "random.hurt",
                },
            }),
            death_sound: Some(Sound {
                key: match type_id {
                    mob::PIG => "mob.pig.death",
                    mob::SHEEP => "mob.sheep.death",
                    mob::COW => "mob.cow.death",
                    mob::SLIME => "mob.slime.small",
                    mob::ZOMBIE => "mob.zombie.death",
                    mob::WOLF => "mob.wolf.death",
                    _ => "random.hurt",
                },
            }),
            saddled: false,
            fleece_color: 0,
            sheared: false,
            size: 1,
            tamed: false,
            owner_id: NO_ID,
            sitting: false,
            target: None,
        }
    }

    /// `Slime.setSize`: the hitbox follows the rolled size.
    pub fn set_size(&mut self, size: u8) {
        self.size = size;
        self.base.width = 0.6 * size as f64;
        self.base.height = 0.6 * size as f64;
    }

    /// PORT-STUB: the full hurt pipeline (knockback, drops, AI reactions) is
    /// not ported; `rosebed-animal`'s real `hurt` is typed over its own world
    /// and mob shims. The test observes the health change, the flash and which
    /// sound is played.
    pub fn hurt(
        &mut self,
        world: &mut World,
        damage: i32,
        _source: Option<Vec3>,
    ) -> i32 {
        self.health -= damage;
        self.hurt_time = 10;
        self.hurt_resistance = 10;
        if self.health <= 0 {
            if let Some(sound) = self.death_sound {
                world.play_sound(sound, self.base.position, 1.0, 1.0);
            }
        } else if let Some(sound) = self.hurt_sound {
            world.play_sound(sound, self.base.position, 1.0, 1.0);
        }
        damage
    }
}

// ---------------------------------------------------------------------------
// Vehicles, projectiles, items, paintings, lightning
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Boat {
    pub base: Entity,
}

impl Boat {
    pub fn spawn(position: Vec3) -> Boat {
        Boat {
            base: Entity::init(position, 1.375, 0.6),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinecartKind {
    Rideable,
    Chest,
    Furnace,
}

#[derive(Clone, Debug)]
pub struct Minecart {
    pub base: Entity,
    pub kind: MinecartKind,
}

impl Minecart {
    pub fn spawn(position: Vec3, kind: MinecartKind) -> Minecart {
        Minecart {
            base: Entity::init(position, 0.98, 0.7),
            kind,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Arrow {
    pub base: Entity,
    pub owner: EntityId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintingArt {
    Kebab,
    SkullAndRoses,
    Bomb,
    Plant,
    Wanderer,
}

impl PaintingArt {
    pub fn title(self) -> &'static str {
        match self {
            PaintingArt::Kebab => "Kebab",
            PaintingArt::SkullAndRoses => "SkullAndRoses",
            PaintingArt::Bomb => "Bomb",
            PaintingArt::Plant => "Plant",
            PaintingArt::Wanderer => "Wanderer",
        }
    }

    pub fn by_title(title: &str) -> Option<PaintingArt> {
        Some(match title {
            "Kebab" => PaintingArt::Kebab,
            "SkullAndRoses" => PaintingArt::SkullAndRoses,
            "Bomb" => PaintingArt::Bomb,
            "Plant" => PaintingArt::Plant,
            "Wanderer" => PaintingArt::Wanderer,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Painting {
    pub base: Entity,
    pub art: PaintingArt,
    pub direction: u8,
    pub tile: [i32; 3],
}

impl Painting {
    pub fn place(tile: [i32; 3], direction: u8, art: PaintingArt) -> Painting {
        Painting {
            base: Entity::init(
                Vec3::new(
                    tile[0] as f64 + 0.5,
                    tile[1] as f64 + 0.5,
                    tile[2] as f64 + 0.5,
                ),
                1.0,
                1.0,
            ),
            art,
            direction,
            tile,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ItemEntity {
    pub base: Entity,
    pub stack: Stack,
    pub pickup_delay: u8,
}

impl ItemEntity {
    pub const WIDTH: f64 = 0.25;
    pub const HEIGHT: f64 = 0.25;

    pub fn spawn(
        position: Vec3,
        stack: Stack,
        _rand: &mut JavaRandom,
    ) -> ItemEntity {
        ItemEntity {
            base: Entity::init(position, ItemEntity::WIDTH, ItemEntity::HEIGHT),
            stack,
            pickup_delay: 0,
        }
    }

    /// Freeze this item into the pickup animation the client shows.
    pub fn into_pickup(self) -> Pickup {
        rosebed_entity_fx::pickup_fx::spawn(rosebed_entity_fx::shims::item_entity::ItemEntity {
            base: self.base,
            stack: self.stack,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Lightning {
    pub base: Entity,
    pub age: i32,
}

impl Lightning {
    pub const LIFETIME: i32 = 20;

    pub fn strike(id: EntityId, position: Vec3) -> Lightning {
        let mut base = Entity::init(position, 0.0, 0.0);
        base.id = id;
        Lightning { base, age: 0 }
    }

    pub fn is_visible(&self) -> bool {
        self.age < Lightning::LIFETIME
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Collected {
    pub item: EntityId,
    pub by: EntityId,
}

/// The real pickup animation entity from `PickupFx.zig`, ported in
/// `rosebed-entity-fx`.
pub type Pickup = rosebed_entity_fx::pickup_fx::PickupFx;

// ---------------------------------------------------------------------------
// The entity list
// ---------------------------------------------------------------------------

/// PORT-STUB: `Entities` reduced to the lists and operations the test uses.
///
/// `rosebed-entities` is the real manager, but it is typed over its own shim
/// family (`shim::world::World`, `shim::animal::Animal`, pointer-based player
/// and mob views), while this test drives the reduced `Level` shared by its
/// server and client halves.
#[derive(Default)]
pub struct Entities {
    pub mobs: Vec<Ptr<Animal>>,
    pub items: Vec<ItemEntity>,
    pub boats: Vec<Boat>,
    pub minecarts: Vec<Minecart>,
    pub arrows: Vec<Arrow>,
    pub paintings: Vec<Painting>,
    pub bolts: Vec<Lightning>,
    pub collected: Vec<Collected>,
    pub pickups: Vec<Pickup>,
    next_id: EntityId,
}

pub mod entities {
    /// `game.Entities.entity_reach`.
    pub const ENTITY_REACH: f64 = 3.0;
}

impl Entities {
    pub fn mint_id(&mut self) -> EntityId {
        if self.next_id < NO_ID + 1 {
            self.next_id = NO_ID + 1;
        }
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// `Entities.stampIds`: give every entity that has no id one.
    pub fn stamp_ids(&mut self) {
        let mut next = self.next_id.max(NO_ID + 1);
        for mob in &mut self.mobs {
            if mob.base.id == NO_ID {
                mob.base.id = next;
                next += 1;
            }
        }
        for item in &mut self.items {
            if item.base.id == NO_ID {
                item.base.id = next;
                next += 1;
            }
        }
        for boat in &mut self.boats {
            if boat.base.id == NO_ID {
                boat.base.id = next;
                next += 1;
            }
        }
        for cart in &mut self.minecarts {
            if cart.base.id == NO_ID {
                cart.base.id = next;
                next += 1;
            }
        }
        for arrow in &mut self.arrows {
            if arrow.base.id == NO_ID {
                arrow.base.id = next;
                next += 1;
            }
        }
        for painting in &mut self.paintings {
            if painting.base.id == NO_ID {
                painting.base.id = next;
                next += 1;
            }
        }
        for bolt in &mut self.bolts {
            if bolt.base.id == NO_ID {
                bolt.base.id = next;
                next += 1;
            }
        }
        self.next_id = next;
    }

    /// `Entities.first`: the first mob of a type.
    pub fn first(&self, type_id: mob::Id) -> Option<Ptr<Animal>> {
        self.mobs.iter().find(|mob| mob.type_id == type_id).cloned()
    }

    pub fn mob_by_id(&self, id: EntityId) -> Option<Ptr<Animal>> {
        self.mobs.iter().find(|mob| mob.base.id == id).cloned()
    }

    pub fn spawn_mob(
        &mut self,
        type_id: mob::Id,
        position: Vec3,
        _rand: &mut JavaRandom,
    ) -> Result<Ptr<Animal>> {
        let mut animal = Animal::spawn(type_id, position);
        animal.base.id = self.mint_id();
        let handle = Ptr::new(animal);
        self.mobs.push(handle.clone());
        Ok(handle)
    }

    pub fn spawn_wolf(
        &mut self,
        position: Vec3,
        rand: &mut JavaRandom,
    ) -> Result<()> {
        let _ = self.spawn_mob(mob::WOLF, position, rand)?;
        Ok(())
    }

    pub fn remove_mob(&mut self, id: EntityId) -> bool {
        let before = self.mobs.len();
        self.mobs.retain(|mob| mob.base.id != id);
        self.mobs.len() != before
    }

    pub fn shoot_arrow(&mut self, player: &Ptr<Player>, _rand: &mut JavaRandom) -> Result<()> {
        let mut base = Entity::init(player.base.position, 0.5, 0.5);
        base.id = self.mint_id();
        self.arrows.push(Arrow {
            base,
            owner: player.base.id,
        });
        Ok(())
    }

    pub fn spawn_painting(&mut self, painting: Painting) {
        self.paintings.push(painting);
    }

    /// PORT-STUB: item physics and pickup rules are reduced to "an item with
    /// no pickup delay next to a player is collected". The real
    /// `Entities.tickItems` in `rosebed-entities` is typed over its shim world
    /// and player pointers; this shim keeps only what the handshake observes
    /// (the item leaves the world and a pickup is recorded).
    pub fn tick_items(&mut self, _world: &mut World, roster: &[Ptr<Player>]) {
        let mut index = 0;
        while index < self.items.len() {
            let item = &self.items[index];
            let mut taken_by = None;
            if item.pickup_delay == 0 {
                for player in roster {
                    if player.base.position.distance_to(item.base.position) < 2.0 {
                        taken_by = Some(player.base.id);
                        break;
                    }
                }
            }
            match taken_by {
                Some(by) => {
                    let item = self.items.remove(index);
                    self.collected.push(Collected {
                        item: item.base.id,
                        by,
                    });
                }
                None => {
                    self.items[index].pickup_delay =
                        self.items[index].pickup_delay.saturating_sub(1);
                    index += 1;
                }
            }
        }
    }

    /// `Entities.pick`, ported from `Entities.zig` for the entity kinds this
    /// shim keeps: a ray/box test against roster players and mobs. The real
    /// pick also covers paintings, minecarts and boats, which the reduced
    /// `Entities` here does not model.
    pub fn pick(
        &self,
        origin: Vec3,
        look: [f32; 3],
        reach: f64,
        roster: &[Ptr<Player>],
    ) -> Option<Target> {
        let along = Vec3::new(look[0] as f64, look[1] as f64, look[2] as f64);
        let mut found: Option<Target> = None;
        let mut nearest: f64 = 0.0;

        let mut consider = |box_: Aabb, target: Target| {
            if box_holds(box_, origin) {
                found = Some(target);
                nearest = 0.0;
            } else if let Some(distance) = box_ray_distance(box_, origin, along, reach) {
                if distance < nearest || nearest == 0.0 {
                    found = Some(target);
                    nearest = distance;
                }
            }
        };

        for player in roster {
            let box_ = player
                .base
                .bounding_box()
                .expand(COLLISION_BORDER, COLLISION_BORDER, COLLISION_BORDER);
            consider(box_, Target::Player(player.base.id));
        }
        for animal in &self.mobs {
            let box_ = animal
                .base
                .bounding_box()
                .expand(COLLISION_BORDER, COLLISION_BORDER, COLLISION_BORDER);
            consider(box_, Target::Mob(animal.base.id));
        }
        found
    }
}

const COLLISION_BORDER: f64 = 0.1;

/// `box_ray_distance` from `Entities.zig`: the slab method over the box.
fn box_ray_distance(box_: Aabb, from: Vec3, direction: Vec3, reach: f64) -> Option<f64> {
    let mut entry: f64 = 0.0;
    let mut exit = reach;

    let origin = [from.x, from.y, from.z];
    let along = [direction.x, direction.y, direction.z];

    let low = [box_.min_x, box_.min_y, box_.min_z];
    let high = [box_.max_x, box_.max_y, box_.max_z];

    for axis in 0..3 {
        if along[axis] == 0.0 {
            if origin[axis] < low[axis] || origin[axis] > high[axis] {
                return None;
            }
            continue;
        }
        let to_low = (low[axis] - origin[axis]) / along[axis];
        let to_high = (high[axis] - origin[axis]) / along[axis];
        entry = entry.max(to_low.min(to_high));
        exit = exit.min(to_low.max(to_high));
    }

    if entry > exit {
        return None;
    }
    Some(entry)
}

fn box_holds(box_: Aabb, point: Vec3) -> bool {
    point.x >= box_.min_x
        && point.x <= box_.max_x
        && point.y >= box_.min_y
        && point.y <= box_.max_y
        && point.z >= box_.min_z
        && point.z <= box_.max_z
}

// ---------------------------------------------------------------------------
// Level
// ---------------------------------------------------------------------------

/// PORT-STUB: `game.Level` reduced to the world, entity list, roster and the
/// attach/enter lifecycle the handshake test drives. `rosebed-level` is the
/// real port, but it is typed over `rosebed-world`'s `World`, its generator
/// trait, `rosebed-entities`' manager and `Rc<RefCell<Player>>` views, while
/// this test drives one reduced `Level` shared by its server and client halves.
pub struct Level {
    pub world_map: World,
    pub entities: Entities,
    pub roster: Vec<Ptr<Player>>,
    pub spawn: [i32; 3],
    pub generator: world::Generator,
}

impl Level {
    pub fn init(generator: world::Generator) -> Level {
        let mut world_map = World::default();
        world_map.generator = Some(generator.clone());
        world_map.rand = JavaRandom::new(generator.world_seed());
        Level {
            world_map,
            entities: Entities::default(),
            roster: Vec::new(),
            spawn: [0, 64, 0],
            generator,
        }
    }

    pub fn deinit(&mut self) {
        self.roster.clear();
    }

    /// `Level.attach`: prepare the spawn area.
    pub fn attach(&mut self) {
        let centre_x = world::floor_div(self.spawn[0], world::CHUNK_WIDTH as i32);
        let centre_z = world::floor_div(self.spawn[2], world::CHUNK_WIDTH as i32);
        for x in (centre_x - 2)..=(centre_x + 2) {
            for z in (centre_z - 2)..=(centre_z + 2) {
                let _ = self.world_map.create_chunk(x, z);
            }
        }
    }

    /// `Level.enter`: add a player to the occupants and the roster.
    pub fn enter(&mut self, player: Ptr<Player>) -> Result<()> {
        self.roster.push(player);
        Ok(())
    }

    /// `Level.leave`: drop a player from the roster.
    pub fn leave(&mut self, player: &Ptr<Player>) {
        self.roster
            .retain(|other| other.base.id != player.base.id || std::ptr::eq(&**other, &**player));
        let target = player.base.id;
        self.roster.retain(|other| other.base.id != target);
    }

    pub fn drop_stack_at(&mut self, pos: BlockPos, stack: Stack) -> Result<()> {
        let mut base = Entity::init(
            Vec3::new(
                pos.x as f64 + 0.5,
                pos.y as f64 + 0.5,
                pos.z as f64 + 0.5,
            ),
            ItemEntity::WIDTH,
            ItemEntity::HEIGHT,
        );
        base.id = self.entities.mint_id();
        self.entities.items.push(ItemEntity {
            base,
            stack,
            pickup_delay: 0,
        });
        Ok(())
    }

    /// The spawn point as a world position.
    pub fn spawn_position(&self) -> Vec3 {
        Vec3::new(
            self.spawn[0] as f64 + 0.5,
            self.spawn[1] as f64,
            self.spawn[2] as f64 + 0.5,
        )
    }
}

// ---------------------------------------------------------------------------
// Stats
// ---------------------------------------------------------------------------

pub mod stats {
    use crate::shims::world::Id;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum General {
        DamageDealt,
        DamageTaken,
        PlayerKills,
        Deaths,
        MinutesPlayed,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Key {
        General(General),
        Mined(Id),
        Placed(Id),
        Crafted(Id),
        Killed(crate::shims::game::mob::Id),
    }
}

/// Marker names used by the Zig test as `comptime T` species arguments.
pub type Pig = Animal;
pub type Sheep = Animal;
pub type Slime = Animal;
pub type Cow = Animal;
pub type Zombie = Animal;
pub type Wolf = Animal;
