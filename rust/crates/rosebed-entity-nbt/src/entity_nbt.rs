//! Port of `src/world/entity_nbt.zig`: the NBT representation of every entity
//! kind (mobs, dropped items, arrows, paintings, boats and minecarts).
//!
//! The Zig original threads a `std.mem.Allocator` through every store/load
//! function and frees partially built tags with `errdefer`; in Rust the tags
//! own their data, so the allocator plumbing disappears and the store
//! functions are infallible. Everything else - keys, tag types, coercions,
//! defaults and rejection rules - mirrors the original.

#![allow(non_upper_case_globals)]

use std::sync::{LazyLock, Mutex, MutexGuard};

use rosebed_core::math::Vec3;
use rosebed_core::world::nbt::{self, put_duped as put};

// ---------------------------------------------------------------------------
// PORT-STUB: block/item registry stand-ins
// ---------------------------------------------------------------------------
//
// `entity_nbt.zig` imports `block.zig` and `item.zig`. Real ports of those are
// being written in parallel in other crates, so this crate defines the
// smallest local subset it needs: `Stack`/`Id` and the numeric id split at
// 256, plus the registry lookups (`resolve`, `key`, `isVanilla`, `register`,
// `resetRegistry`) used while storing and loading stacks. The item registry
// keeps the 2048-entry table from `item.zig` because two tests register
// modded items and then re-resolve them by key.

/// PORT-STUB: `block.zig`'s `Block` (a `u8` enum with a catch-all `_`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Block(u8);

impl Block {
    pub const air: Block = Block(0);
    pub const stone: Block = Block(1);
    pub const log: Block = Block(17);

    pub const fn from_backing_int(value: u8) -> Block {
        Block(value)
    }

    pub const fn backing_int(self) -> u8 {
        self.0
    }

    pub fn is_vanilla(self) -> bool {
        !VANILLA_BLOCK_KEYS[self.0 as usize].is_empty()
    }

    pub fn key(self) -> &'static [u8] {
        VANILLA_BLOCK_KEYS[self.0 as usize]
    }

    pub fn from_key(key: &[u8]) -> Option<Block> {
        if key.is_empty() {
            return None;
        }
        VANILLA_BLOCK_KEYS
            .iter()
            .position(|entry| *entry == key)
            .map(|id| Block(id as u8))
    }
}

/// PORT-STUB: only the block keys `entity_nbt.zig` can reach.
static VANILLA_BLOCK_KEYS: [&[u8]; 256] = {
    let mut keys: [&[u8]; 256] = [b""; 256];
    keys[Block::stone.0 as usize] = b"stone";
    keys[Block::log.0 as usize] = b"log";
    keys
};

/// PORT-STUB: `item.zig`'s `Item` (aliased `ItemId` in `entity_nbt.zig`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemId(u16);

impl ItemId {
    pub const diamond: ItemId = ItemId(264);

    pub const fn from_backing_int(value: u16) -> ItemId {
        ItemId(value)
    }

    pub const fn backing_int(self) -> u16 {
        self.0
    }

    /// `block.Id.numeric` bit-casts the backing id to `i16`.
    pub fn numeric(self) -> i16 {
        self.0 as i16
    }

    pub fn register(self, definition: Def) {
        let raw = self.0;
        assert!(raw >= first_item_id && raw - first_item_id < def_capacity);
        item_defs()[usize::from(raw - first_item_id)] = definition;
    }

    pub fn reset_registry() {
        *item_defs() = vanilla_item_defs();
    }

    pub fn is_vanilla(self) -> bool {
        let raw = self.0;
        if raw < first_item_id || raw - first_item_id >= def_capacity {
            return false;
        }
        !VANILLA_ITEM_KEYS[usize::from(raw - first_item_id)].is_empty()
    }

    pub fn key(self) -> &'static [u8] {
        let raw = self.0;
        if raw < first_item_id || raw - first_item_id >= def_capacity {
            return b"";
        }
        item_defs()[usize::from(raw - first_item_id)].key
    }

    pub fn from_key(key: &[u8]) -> Option<ItemId> {
        if key.is_empty() {
            return None;
        }
        let defs = item_defs();
        for (offset, entry) in defs.iter().enumerate() {
            if entry.key == key {
                return Some(ItemId(first_item_id + offset as u16));
            }
        }
        None
    }
}

pub const first_item_id: u16 = 256;
pub const def_capacity: u16 = 2048;
const def_count: usize = def_capacity as usize;

/// PORT-STUB: the `key`/`name` subset of `item.zig`'s `Def` that
/// `entity_nbt.zig` reads and that the modded-item tests register.
#[derive(Clone, Copy, Debug, Default)]
pub struct Def {
    pub key: &'static [u8],
    pub name: &'static [u8],
}

/// PORT-STUB: keys come straight off the enum tags in `item.zig`; only the
/// vanilla item `entity_nbt.zig` names (`diamond`) is modelled.
static VANILLA_ITEM_KEYS: [&[u8]; def_count] = {
    let mut keys: [&[u8]; def_count] = [b""; def_count];
    keys[ItemId::diamond.0 as usize - first_item_id as usize] = b"diamond";
    keys
};

/// PORT-STUB: mirrors `var defs` from `item.zig`. The real registry is plain
/// global state; a `Mutex` guards it because Rust tests run in parallel.
static ITEM_DEFS: LazyLock<Mutex<[Def; def_count]>> = LazyLock::new(|| Mutex::new(vanilla_item_defs()));

fn item_defs() -> MutexGuard<'static, [Def; def_count]> {
    ITEM_DEFS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn vanilla_item_defs() -> [Def; def_count] {
    std::array::from_fn(|offset| Def {
        key: VANILLA_ITEM_KEYS[offset],
        name: b"",
    })
}

/// PORT-STUB: `block.zig`'s `Stack`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

/// PORT-STUB: `block.zig`'s `Id` union of a block or an item id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Block(Block),
    Item(ItemId),
}

impl Id {
    pub fn numeric(self) -> i16 {
        match self {
            Id::Block(id) => id.backing_int() as i16,
            Id::Item(id) => id.backing_int() as i16,
        }
    }

    pub fn from_numeric(value: i16) -> Id {
        let raw = value as u16;
        if raw < 256 {
            Id::Block(Block::from_backing_int(raw as u8))
        } else {
            Id::Item(ItemId::from_backing_int(raw))
        }
    }

    pub fn key(self) -> &'static [u8] {
        match self {
            Id::Block(id) => id.key(),
            Id::Item(id) => id.key(),
        }
    }

    pub fn is_vanilla(self) -> bool {
        match self {
            Id::Block(id) => id.is_vanilla(),
            Id::Item(id) => id.is_vanilla(),
        }
    }

    pub fn resolve(stored: i16, name: &[u8]) -> Option<Id> {
        if name.is_empty() {
            return Some(Id::from_numeric(stored));
        }
        let raw = stored as u16;
        if raw < 256 {
            Block::from_key(name).map(Id::Block)
        } else {
            ItemId::from_key(name).map(Id::Item)
        }
    }
}

/// PORT-STUB: `item.zig`'s `MinecartKind` (`enum(u2)`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MinecartKind {
    #[default]
    Empty = 0,
    Chest = 1,
    Furnace = 2,
}

impl MinecartKind {
    /// `std.enums.fromInt(MinecartKind, value)`.
    pub fn from_int(value: i32) -> Option<MinecartKind> {
        match value {
            0 => Some(MinecartKind::Empty),
            1 => Some(MinecartKind::Chest),
            2 => Some(MinecartKind::Furnace),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Entity ids
// ---------------------------------------------------------------------------

pub const pig_id: &[u8] = b"Pig";
pub const sheep_id: &[u8] = b"Sheep";
pub const cow_id: &[u8] = b"Cow";
pub const chicken_id: &[u8] = b"Chicken";
pub const slime_id: &[u8] = b"Slime";
pub const squid_id: &[u8] = b"Squid";
pub const ghast_id: &[u8] = b"Ghast";
pub const creeper_id: &[u8] = b"Creeper";
pub const skeleton_id: &[u8] = b"Skeleton";
pub const spider_id: &[u8] = b"Spider";
pub const giant_id: &[u8] = b"Giant";
pub const zombie_id: &[u8] = b"Zombie";
pub const pig_zombie_id: &[u8] = b"PigZombie";
pub const wolf_id: &[u8] = b"Wolf";
pub const item_id: &[u8] = b"Item";
pub const arrow_id: &[u8] = b"Arrow";
pub const painting_id: &[u8] = b"Painting";
pub const boat_id: &[u8] = b"Boat";
pub const minecart_id: &[u8] = b"Minecart";

pub const max_stored_motion: f64 = 10.0;

// ---------------------------------------------------------------------------
// Entity payloads
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Living {
    pub position: Vec3,
    pub motion: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fall_distance: f32,
    pub fire: i16,
    pub air: i16,
    pub on_ground: bool,
    pub health: i16,
    pub hurt_time: i16,
    pub death_time: i16,
}

impl Default for Living {
    fn default() -> Self {
        Living {
            position: Vec3::ZERO,
            motion: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            fall_distance: 0.0,
            fire: 0,
            air: 300,
            on_ground: false,
            health: 10,
            hurt_time: 0,
            death_time: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pig {
    pub living: Living,
    pub saddled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Sheep {
    pub living: Living,
    pub sheared: bool,
    /// `u4` in the Zig source; masked to a nibble when loaded.
    pub color: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Cow {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Chicken {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Slime {
    pub living: Living,
    pub size: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Squid {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Ghast {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Creeper {
    pub living: Living,
    pub powered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Skeleton {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Spider {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Giant {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Zombie {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PigZombie {
    pub living: Living,
    pub anger: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Wolf {
    pub living: Living,
    pub angry: bool,
    pub sitting: bool,
    pub owner: Owner,
}

pub const max_owner: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Owner {
    pub bytes: [u8; max_owner],
    pub len: u8,
}

impl Owner {
    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    pub fn from(name: &[u8]) -> Owner {
        let mut owner = Owner::default();
        owner.len = name.len().min(max_owner) as u8;
        let len = owner.len as usize;
        owner.bytes[..len].copy_from_slice(&name[..len]);
        owner
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Base {
    pub position: Vec3,
    pub motion: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fall_distance: f32,
    pub fire: i16,
    pub air: i16,
    pub on_ground: bool,
}

impl Default for Base {
    fn default() -> Self {
        Base {
            position: Vec3::ZERO,
            motion: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            fall_distance: 0.0,
            fire: 0,
            air: 300,
            on_ground: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub base: Base,
    pub stack: Stack,
    pub health: i16,
    pub age: i16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrow {
    pub base: Base,
    pub tile: [i16; 3],
    pub in_tile: u8,
    pub in_data: u8,
    pub shake: u8,
    pub in_ground: bool,
    pub from_player: bool,
}

impl Default for Arrow {
    fn default() -> Self {
        Arrow {
            base: Base::default(),
            tile: [-1, -1, -1],
            in_tile: 0,
            in_data: 0,
            shake: 0,
            in_ground: false,
            from_player: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Painting<'a> {
    pub tile: [i32; 3],
    /// `u2` in the Zig source; masked to two bits when loaded.
    pub direction: u8,
    pub motive: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Boat {
    pub base: Base,
}

pub const minecart_slots: usize = 27;

#[derive(Clone, Debug, PartialEq)]
pub struct Minecart {
    pub base: Base,
    pub kind: MinecartKind,
    pub fuel: i32,
    pub push: [f64; 2],
    pub items: [Option<Stack>; minecart_slots],
}

impl Default for Minecart {
    fn default() -> Self {
        Minecart {
            base: Base::default(),
            kind: MinecartKind::Empty,
            fuel: 0,
            push: [0.0, 0.0],
            items: [None; minecart_slots],
        }
    }
}

// ---------------------------------------------------------------------------
// Storing
// ---------------------------------------------------------------------------

fn double_list(vector: Vec3) -> nbt::Tag {
    let values = [vector.x, vector.y, vector.z];
    nbt::Tag::List(nbt::List {
        element_type: nbt::TagId::Double,
        items: values.iter().map(|&value| nbt::Tag::Double(value)).collect(),
    })
}

fn float_list(values: [f32; 2]) -> nbt::Tag {
    nbt::Tag::List(nbt::List {
        element_type: nbt::TagId::Float,
        items: values.iter().map(|&value| nbt::Tag::Float(value)).collect(),
    })
}

fn store_base(compound: &mut nbt::Compound, id: &[u8], base: Base) {
    put(compound, b"id", nbt::Tag::String(id.to_vec()));
    put(compound, b"Pos", double_list(base.position));
    put(compound, b"Motion", double_list(base.motion));
    put(compound, b"Rotation", float_list([base.yaw, base.pitch]));
    put(compound, b"FallDistance", nbt::Tag::Float(base.fall_distance));
    put(compound, b"Fire", nbt::Tag::Short(base.fire));
    put(compound, b"Air", nbt::Tag::Short(base.air));
    put(compound, b"OnGround", nbt::Tag::Byte(base.on_ground as i8));
}

fn store_living(compound: &mut nbt::Compound, id: &[u8], living: Living) {
    put(compound, b"id", nbt::Tag::String(id.to_vec()));
    put(compound, b"Pos", double_list(living.position));
    put(compound, b"Motion", double_list(living.motion));
    put(compound, b"Rotation", float_list([living.yaw, living.pitch]));
    put(
        compound,
        b"FallDistance",
        nbt::Tag::Float(living.fall_distance),
    );
    put(compound, b"Fire", nbt::Tag::Short(living.fire));
    put(compound, b"Air", nbt::Tag::Short(living.air));
    put(compound, b"OnGround", nbt::Tag::Byte(living.on_ground as i8));
    put(compound, b"Health", nbt::Tag::Short(living.health));
    put(compound, b"HurtTime", nbt::Tag::Short(living.hurt_time));
    put(compound, b"DeathTime", nbt::Tag::Short(living.death_time));
    put(compound, b"AttackTime", nbt::Tag::Short(0));
}

pub fn store_pig(pig: &Pig) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, pig_id, pig.living);
    put(&mut compound, b"Saddle", nbt::Tag::Byte(pig.saddled as i8));
    nbt::Tag::Compound(compound)
}

pub fn store_sheep(sheep: &Sheep) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, sheep_id, sheep.living);
    put(&mut compound, b"Sheared", nbt::Tag::Byte(sheep.sheared as i8));
    put(&mut compound, b"Color", nbt::Tag::Byte(sheep.color as i8));
    nbt::Tag::Compound(compound)
}

pub fn store_cow(cow: &Cow) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, cow_id, cow.living);
    nbt::Tag::Compound(compound)
}

pub fn store_chicken(chicken: &Chicken) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, chicken_id, chicken.living);
    nbt::Tag::Compound(compound)
}

pub fn store_slime(slime: &Slime) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, slime_id, slime.living);
    put(&mut compound, b"Size", nbt::Tag::Int(slime.size));
    nbt::Tag::Compound(compound)
}

pub fn store_squid(squid: &Squid) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, squid_id, squid.living);
    nbt::Tag::Compound(compound)
}

pub fn store_ghast(ghast: &Ghast) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, ghast_id, ghast.living);
    nbt::Tag::Compound(compound)
}

pub fn store_creeper(creeper: &Creeper) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, creeper_id, creeper.living);
    if creeper.powered {
        put(&mut compound, b"powered", nbt::Tag::Byte(1));
    }
    nbt::Tag::Compound(compound)
}

pub fn store_skeleton(skeleton: &Skeleton) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, skeleton_id, skeleton.living);
    nbt::Tag::Compound(compound)
}

pub fn store_spider(spider: &Spider) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, spider_id, spider.living);
    nbt::Tag::Compound(compound)
}

pub fn store_giant(giant: &Giant) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, giant_id, giant.living);
    nbt::Tag::Compound(compound)
}

pub fn store_zombie(zombie: &Zombie) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, zombie_id, zombie.living);
    nbt::Tag::Compound(compound)
}

pub fn store_pig_zombie(pig_zombie: &PigZombie) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, pig_zombie_id, pig_zombie.living);
    put(&mut compound, b"Anger", nbt::Tag::Short(pig_zombie.anger));
    nbt::Tag::Compound(compound)
}

pub fn store_wolf(wolf: &Wolf) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_living(&mut compound, wolf_id, wolf.living);
    put(&mut compound, b"Angry", nbt::Tag::Byte(wolf.angry as i8));
    put(&mut compound, b"Sitting", nbt::Tag::Byte(wolf.sitting as i8));
    put(
        &mut compound,
        b"Owner",
        nbt::Tag::String(wolf.owner.text().to_vec()),
    );
    nbt::Tag::Compound(compound)
}

pub fn store_item(item: &Item) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_base(&mut compound, item_id, item.base);
    put(&mut compound, b"Health", nbt::Tag::Short(item.health));
    put(&mut compound, b"Age", nbt::Tag::Short(item.age));

    let mut stack = nbt::Compound::new();
    put(&mut stack, b"id", nbt::Tag::Short(item.stack.id.numeric()));
    put(&mut stack, b"Count", nbt::Tag::Byte(item.stack.count as i8));
    put(&mut stack, b"Damage", nbt::Tag::Short(item.stack.meta as i16));
    if !item.stack.id.is_vanilla() && !item.stack.id.key().is_empty() {
        put(
            &mut stack,
            b"Key",
            nbt::Tag::String(item.stack.id.key().to_vec()),
        );
    }
    put(&mut compound, b"Item", nbt::Tag::Compound(stack));

    nbt::Tag::Compound(compound)
}

pub fn store_arrow(arrow: &Arrow) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_base(&mut compound, arrow_id, arrow.base);
    put(&mut compound, b"xTile", nbt::Tag::Short(arrow.tile[0]));
    put(&mut compound, b"yTile", nbt::Tag::Short(arrow.tile[1]));
    put(&mut compound, b"zTile", nbt::Tag::Short(arrow.tile[2]));
    put(&mut compound, b"inTile", nbt::Tag::Byte(arrow.in_tile as i8));
    put(&mut compound, b"inData", nbt::Tag::Byte(arrow.in_data as i8));
    put(&mut compound, b"shake", nbt::Tag::Byte(arrow.shake as i8));
    put(
        &mut compound,
        b"inGround",
        nbt::Tag::Byte(arrow.in_ground as i8),
    );
    put(
        &mut compound,
        b"player",
        nbt::Tag::Byte(arrow.from_player as i8),
    );
    nbt::Tag::Compound(compound)
}

pub fn store_boat(boat: &Boat) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_base(&mut compound, boat_id, boat.base);
    nbt::Tag::Compound(compound)
}

fn stored_stack_id(stack: Stack) -> i16 {
    match stack.id {
        Id::Block(id) => id.backing_int() as i16,
        Id::Item(id) => id.backing_int() as i16,
    }
}

fn store_cart_stack(index: u8, stack: Stack) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    put(&mut compound, b"Slot", nbt::Tag::Byte(index as i8));
    put(&mut compound, b"id", nbt::Tag::Short(stored_stack_id(stack)));
    put(&mut compound, b"Count", nbt::Tag::Byte(stack.count as i8));
    put(&mut compound, b"Damage", nbt::Tag::Short(stack.meta as i16));
    nbt::Tag::Compound(compound)
}

pub fn store_minecart(cart: &Minecart) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    store_base(&mut compound, minecart_id, cart.base);
    put(&mut compound, b"Type", nbt::Tag::Int(cart.kind as i32));
    if cart.kind == MinecartKind::Furnace {
        put(&mut compound, b"Fuel", nbt::Tag::Int(cart.fuel));
        put(&mut compound, b"PushX", nbt::Tag::Double(cart.push[0]));
        put(&mut compound, b"PushZ", nbt::Tag::Double(cart.push[1]));
    }

    if cart.kind == MinecartKind::Chest {
        let items: Vec<nbt::Tag> = cart
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, maybe)| {
                let stack = (*maybe)?;
                Some(store_cart_stack(index as u8, stack))
            })
            .collect();
        put(
            &mut compound,
            b"Items",
            nbt::Tag::List(nbt::List {
                element_type: nbt::TagId::Compound,
                items,
            }),
        );
    }

    nbt::Tag::Compound(compound)
}

pub fn store_painting(painting: &Painting<'_>) -> nbt::Tag {
    let mut compound = nbt::Compound::new();
    put(&mut compound, b"id", nbt::Tag::String(painting_id.to_vec()));
    put(
        &mut compound,
        b"Dir",
        nbt::Tag::Byte(painting.direction as i8),
    );
    put(
        &mut compound,
        b"Motive",
        nbt::Tag::String(painting.motive.to_vec()),
    );
    put(&mut compound, b"TileX", nbt::Tag::Int(painting.tile[0]));
    put(&mut compound, b"TileY", nbt::Tag::Int(painting.tile[1]));
    put(&mut compound, b"TileZ", nbt::Tag::Int(painting.tile[2]));
    nbt::Tag::Compound(compound)
}

// ---------------------------------------------------------------------------
// Field readers
// ---------------------------------------------------------------------------

fn short_field(compound: &nbt::Compound, key: &[u8], fallback: i16) -> i16 {
    match compound.get(key) {
        Some(nbt::Tag::Short(value)) => *value,
        _ => fallback,
    }
}

fn float_field(compound: &nbt::Compound, key: &[u8], fallback: f32) -> f32 {
    match compound.get(key) {
        Some(nbt::Tag::Float(value)) => *value,
        _ => fallback,
    }
}

fn bool_field(compound: &nbt::Compound, key: &[u8]) -> bool {
    match compound.get(key) {
        Some(nbt::Tag::Byte(value)) => *value != 0,
        _ => false,
    }
}

fn nibble_field(compound: &nbt::Compound, key: &[u8]) -> u8 {
    match compound.get(key) {
        Some(nbt::Tag::Byte(value)) => (*value as u8) & 0xF,
        _ => 0,
    }
}

fn doubles_field(compound: &nbt::Compound, key: &[u8], out: &mut Vec3) -> bool {
    let Some(tag) = compound.get(key) else {
        return false;
    };
    let nbt::Tag::List(list) = tag else {
        return false;
    };

    let mut values = [0.0f64; 3];
    let count = values.len();
    if list.items.len() < count {
        return false;
    }

    for (slot, item) in values.iter_mut().zip(list.items[..count].iter()) {
        *slot = match item {
            nbt::Tag::Double(value) => *value,
            _ => return false,
        };
    }
    *out = Vec3::new(values[0], values[1], values[2]);
    true
}

fn floats_field(compound: &nbt::Compound, key: &[u8], out: &mut [f32; 2]) {
    let Some(tag) = compound.get(key) else {
        return;
    };
    let nbt::Tag::List(list) = tag else {
        return;
    };
    let count = out.len();
    if list.items.len() < count {
        return;
    }

    for (slot, item) in out.iter_mut().zip(list.items[..count].iter()) {
        *slot = match item {
            nbt::Tag::Float(value) => *value,
            _ => return,
        };
    }
}

fn byte_field(compound: &nbt::Compound, key: &[u8], fallback: u8) -> u8 {
    match compound.get(key) {
        Some(nbt::Tag::Byte(value)) => *value as u8,
        _ => fallback,
    }
}

fn int_field(compound: &nbt::Compound, key: &[u8], fallback: i32) -> i32 {
    match compound.get(key) {
        Some(nbt::Tag::Int(value)) => *value,
        _ => fallback,
    }
}

fn string_field<'a>(compound: &'a nbt::Compound, key: &[u8]) -> Option<&'a [u8]> {
    match compound.get(key)? {
        nbt::Tag::String(value) => Some(value.as_slice()),
        _ => None,
    }
}

fn compound_field<'a>(compound: &'a nbt::Compound, key: &[u8]) -> Option<&'a nbt::Compound> {
    match compound.get(key)? {
        nbt::Tag::Compound(value) => Some(value),
        _ => None,
    }
}

fn has_id(compound: &nbt::Compound, id: &[u8]) -> bool {
    match compound.get(b"id".as_slice()) {
        Some(nbt::Tag::String(value)) => value.as_slice() == id,
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Kind predicates
// ---------------------------------------------------------------------------

pub fn is_pig(compound: &nbt::Compound) -> bool {
    has_id(compound, pig_id)
}

pub fn is_sheep(compound: &nbt::Compound) -> bool {
    has_id(compound, sheep_id)
}

pub fn is_cow(compound: &nbt::Compound) -> bool {
    has_id(compound, cow_id)
}

pub fn is_chicken(compound: &nbt::Compound) -> bool {
    has_id(compound, chicken_id)
}

pub fn is_slime(compound: &nbt::Compound) -> bool {
    has_id(compound, slime_id)
}

pub fn is_squid(compound: &nbt::Compound) -> bool {
    has_id(compound, squid_id)
}

pub fn is_ghast(compound: &nbt::Compound) -> bool {
    has_id(compound, ghast_id)
}

pub fn is_creeper(compound: &nbt::Compound) -> bool {
    has_id(compound, creeper_id)
}

pub fn is_skeleton(compound: &nbt::Compound) -> bool {
    has_id(compound, skeleton_id)
}

pub fn is_spider(compound: &nbt::Compound) -> bool {
    has_id(compound, spider_id)
}

pub fn is_giant(compound: &nbt::Compound) -> bool {
    has_id(compound, giant_id)
}

pub fn is_zombie(compound: &nbt::Compound) -> bool {
    has_id(compound, zombie_id)
}

pub fn is_pig_zombie(compound: &nbt::Compound) -> bool {
    has_id(compound, pig_zombie_id)
}

pub fn is_wolf(compound: &nbt::Compound) -> bool {
    has_id(compound, wolf_id)
}

pub fn is_item(compound: &nbt::Compound) -> bool {
    has_id(compound, item_id)
}

pub fn is_arrow(compound: &nbt::Compound) -> bool {
    has_id(compound, arrow_id)
}

pub fn is_painting(compound: &nbt::Compound) -> bool {
    has_id(compound, painting_id)
}

pub fn is_boat(compound: &nbt::Compound) -> bool {
    has_id(compound, boat_id)
}

pub fn is_minecart(compound: &nbt::Compound) -> bool {
    has_id(compound, minecart_id)
}

// ---------------------------------------------------------------------------
// Loading
// ---------------------------------------------------------------------------

fn double_field(compound: &nbt::Compound, key: &[u8], fallback: f64) -> f64 {
    match compound.get(key) {
        Some(nbt::Tag::Double(value)) => *value,
        _ => fallback,
    }
}

fn load_cart_stack(compound: &nbt::Compound) -> Option<Stack> {
    let raw: u16 = short_field(compound, b"id", 0) as u16;
    let count = match compound.get(b"Count".as_slice())? {
        nbt::Tag::Byte(value) => *value as u8,
        _ => return None,
    };
    if count == 0 {
        return None;
    }

    let id = if raw < 256 {
        Id::Block(Block::from_backing_int(raw as u8))
    } else {
        Id::Item(ItemId::from_backing_int(raw))
    };
    Some(Stack {
        id,
        count,
        meta: short_field(compound, b"Damage", 0) as u16,
    })
}

pub fn load_minecart(compound: &nbt::Compound) -> Option<Minecart> {
    if !is_minecart(compound) {
        return None;
    }
    let mut cart = Minecart {
        base: load_base(compound)?,
        ..Default::default()
    };

    cart.kind = MinecartKind::from_int(int_field(compound, b"Type", 0)).unwrap_or_default();
    cart.fuel = int_field(compound, b"Fuel", 0);
    cart.push = [
        double_field(compound, b"PushX", 0.0),
        double_field(compound, b"PushZ", 0.0),
    ];

    if let Some(nbt::Tag::List(list)) = compound.get(b"Items".as_slice()) {
        for entry in &list.items {
            if let nbt::Tag::Compound(slot_compound) = entry {
                let index = match slot_compound.get(b"Slot".as_slice()) {
                    Some(nbt::Tag::Byte(value)) => *value as u8,
                    _ => continue,
                };
                if usize::from(index) >= minecart_slots {
                    continue;
                }
                cart.items[usize::from(index)] = load_cart_stack(slot_compound);
            }
        }
    }

    Some(cart)
}

pub fn load_boat(compound: &nbt::Compound) -> Option<Boat> {
    if !is_boat(compound) {
        return None;
    }
    Some(Boat {
        base: load_base(compound)?,
    })
}

fn drop_wild_motion(motion: Vec3) -> Vec3 {
    Vec3 {
        x: if motion.x.abs() > max_stored_motion {
            0.0
        } else {
            motion.x
        },
        y: if motion.y.abs() > max_stored_motion {
            0.0
        } else {
            motion.y
        },
        z: if motion.z.abs() > max_stored_motion {
            0.0
        } else {
            motion.z
        },
    }
}

fn load_base(compound: &nbt::Compound) -> Option<Base> {
    let mut base = Base::default();
    if !doubles_field(compound, b"Pos", &mut base.position) {
        return None;
    }
    let _ = doubles_field(compound, b"Motion", &mut base.motion);
    base.motion = drop_wild_motion(base.motion);

    let mut rotation = [0.0f32; 2];
    floats_field(compound, b"Rotation", &mut rotation);
    base.yaw = rotation[0];
    base.pitch = rotation[1];

    base.fall_distance = float_field(compound, b"FallDistance", 0.0);
    base.fire = short_field(compound, b"Fire", 0);
    base.air = short_field(compound, b"Air", 300);
    base.on_ground = bool_field(compound, b"OnGround");

    Some(base)
}

pub fn load_item(compound: &nbt::Compound) -> Option<Item> {
    if !is_item(compound) {
        return None;
    }
    let base = load_base(compound)?;
    let stored = compound_field(compound, b"Item")?;

    let count = byte_field(stored, b"Count", 0);
    if count == 0 {
        return None;
    }

    let id = Id::resolve(
        short_field(stored, b"id", 0),
        string_field(stored, b"Key").unwrap_or(&[]),
    )?;

    Some(Item {
        base,
        stack: Stack {
            id,
            count,
            meta: short_field(stored, b"Damage", 0) as u16,
        },
        health: short_field(compound, b"Health", 5),
        age: short_field(compound, b"Age", 0),
    })
}

pub fn load_arrow(compound: &nbt::Compound) -> Option<Arrow> {
    if !is_arrow(compound) {
        return None;
    }
    let base = load_base(compound)?;
    Some(Arrow {
        base,
        tile: [
            short_field(compound, b"xTile", -1),
            short_field(compound, b"yTile", -1),
            short_field(compound, b"zTile", -1),
        ],
        in_tile: byte_field(compound, b"inTile", 0),
        in_data: byte_field(compound, b"inData", 0),
        shake: byte_field(compound, b"shake", 0),
        in_ground: byte_field(compound, b"inGround", 0) == 1,
        from_player: bool_field(compound, b"player"),
    })
}

pub fn load_painting<'a>(compound: &'a nbt::Compound) -> Option<Painting<'a>> {
    if !is_painting(compound) {
        return None;
    }
    Some(Painting {
        tile: [
            int_field(compound, b"TileX", 0),
            int_field(compound, b"TileY", 0),
            int_field(compound, b"TileZ", 0),
        ],
        direction: byte_field(compound, b"Dir", 0) & 0x3,
        motive: string_field(compound, b"Motive")?,
    })
}

fn load_living(compound: &nbt::Compound) -> Option<Living> {
    let mut living = Living::default();
    if !doubles_field(compound, b"Pos", &mut living.position) {
        return None;
    }
    let _ = doubles_field(compound, b"Motion", &mut living.motion);
    living.motion = drop_wild_motion(living.motion);

    let mut rotation = [0.0f32; 2];
    floats_field(compound, b"Rotation", &mut rotation);
    living.yaw = rotation[0];
    living.pitch = rotation[1];

    living.fall_distance = float_field(compound, b"FallDistance", 0.0);
    living.fire = short_field(compound, b"Fire", 0);
    living.air = short_field(compound, b"Air", 300);
    living.on_ground = bool_field(compound, b"OnGround");
    living.health = short_field(compound, b"Health", 10);
    living.hurt_time = short_field(compound, b"HurtTime", 0);
    living.death_time = short_field(compound, b"DeathTime", 0);

    Some(living)
}

pub fn load_pig(compound: &nbt::Compound) -> Option<Pig> {
    if !is_pig(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Pig {
        living,
        saddled: bool_field(compound, b"Saddle"),
    })
}

pub fn load_sheep(compound: &nbt::Compound) -> Option<Sheep> {
    if !is_sheep(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Sheep {
        living,
        sheared: bool_field(compound, b"Sheared"),
        color: nibble_field(compound, b"Color"),
    })
}

pub fn load_squid(compound: &nbt::Compound) -> Option<Squid> {
    if !is_squid(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Squid { living })
}

pub fn load_ghast(compound: &nbt::Compound) -> Option<Ghast> {
    if !is_ghast(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Ghast { living })
}

pub fn load_cow(compound: &nbt::Compound) -> Option<Cow> {
    if !is_cow(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Cow { living })
}

pub fn load_chicken(compound: &nbt::Compound) -> Option<Chicken> {
    if !is_chicken(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Chicken { living })
}

pub fn load_slime(compound: &nbt::Compound) -> Option<Slime> {
    if !is_slime(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Slime {
        living,
        size: int_field(compound, b"Size", 0),
    })
}

pub fn load_creeper(compound: &nbt::Compound) -> Option<Creeper> {
    if !is_creeper(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Creeper {
        living,
        powered: bool_field(compound, b"powered"),
    })
}

pub fn load_skeleton(compound: &nbt::Compound) -> Option<Skeleton> {
    if !is_skeleton(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Skeleton { living })
}

pub fn load_spider(compound: &nbt::Compound) -> Option<Spider> {
    if !is_spider(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Spider { living })
}

pub fn load_giant(compound: &nbt::Compound) -> Option<Giant> {
    if !is_giant(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Giant { living })
}

pub fn load_zombie(compound: &nbt::Compound) -> Option<Zombie> {
    if !is_zombie(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Zombie { living })
}

pub fn load_pig_zombie(compound: &nbt::Compound) -> Option<PigZombie> {
    if !is_pig_zombie(compound) {
        return None;
    }
    let living = load_living(compound)?;
    Some(PigZombie {
        living,
        anger: short_field(compound, b"Anger", 0),
    })
}

pub fn load_wolf(compound: &nbt::Compound) -> Option<Wolf> {
    if !is_wolf(compound) {
        return None;
    }
    let living = load_living(compound)?;
    let owner = string_field(compound, b"Owner").unwrap_or(&[]);
    Some(Wolf {
        living,
        angry: bool_field(compound, b"Angry"),
        sitting: bool_field(compound, b"Sitting"),
        owner: Owner::from(owner),
    })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const sample_living: Living = Living {
        position: Vec3::new(12.5, 64.0, -3.25),
        motion: Vec3::new(0.1, -0.2, 0.3),
        yaw: 137.5,
        pitch: -12.0,
        fall_distance: 2.5,
        fire: 40,
        air: 280,
        on_ground: true,
        health: 7,
        hurt_time: 4,
        death_time: 0,
    };

    fn compound_of(tag: &nbt::Tag) -> &nbt::Compound {
        match tag {
            nbt::Tag::Compound(compound) => compound,
            other => panic!("expected a compound tag, got {other:?}"),
        }
    }

    /// Serialises the two tests that mutate the shared item registry, which
    /// the Zig test runner does implicitly by running tests one at a time.
    fn registry_guard() -> std::sync::MutexGuard<'static, ()> {
        static REGISTRY_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        REGISTRY_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn a_sheep_is_stored_under_the_id_the_original_writes_and_colours_survive_it() {
        for color in 0..16u8 {
            let tag = store_sheep(&Sheep {
                living: Living {
                    position: Vec3::new(0.0, 64.0, 0.0),
                    ..Default::default()
                },
                color,
                ..Default::default()
            });
            let compound = compound_of(&tag);

            assert_eq!(string_field(compound, b"id"), Some(&b"Sheep"[..]));
            assert_eq!(color, load_sheep(compound).unwrap().color);
        }
    }

    #[test]
    fn a_dropped_item_survives_a_round_trip_with_its_stack_intact() {
        let original = Item {
            base: Base {
                position: Vec3::new(8.5, 65.0, -2.5),
                motion: Vec3::new(0.01, 0.2, -0.01),
                on_ground: true,
                ..Default::default()
            },
            stack: Stack {
                id: Id::Item(ItemId::diamond),
                count: 12,
                meta: 3,
            },
            health: 5,
            age: 240,
        };

        let tag = store_item(&original);
        let compound = compound_of(&tag);

        assert_eq!(string_field(compound, b"id"), Some(&b"Item"[..]));
        let loaded = load_item(compound).unwrap();
        assert_eq!(original.stack, loaded.stack);
        assert_eq!(original.age, loaded.age);
        assert_eq!(original.base.position, loaded.base.position);
    }

    #[test]
    fn a_block_stack_and_an_item_stack_both_survive_the_id_split_at_256() {
        let stacks = [
            Stack {
                id: Id::Block(Block::stone),
                count: 64,
                meta: 0,
            },
            Stack {
                id: Id::Block(Block::log),
                count: 1,
                meta: 2,
            },
            Stack {
                id: Id::Item(ItemId::diamond),
                count: 5,
                meta: 0,
            },
        ];

        for stack in stacks {
            let tag = store_item(&Item {
                base: Base {
                    position: Vec3::new(0.0, 64.0, 0.0),
                    ..Default::default()
                },
                stack,
                health: 5,
                age: 0,
            });
            assert_eq!(stack, load_item(compound_of(&tag)).unwrap().stack);
        }
    }

    #[test]
    fn an_arrow_survives_a_round_trip_stuck_in_the_block_it_hit() {
        let original = Arrow {
            base: Base {
                position: Vec3::new(-4.5, 70.0, 12.25),
                yaw: 90.0,
                pitch: -45.0,
                ..Default::default()
            },
            tile: [-5, 70, 12],
            in_tile: 1,
            in_data: 3,
            shake: 7,
            in_ground: true,
            from_player: true,
        };

        let tag = store_arrow(&original);
        let compound = compound_of(&tag);

        assert_eq!(string_field(compound, b"id"), Some(&b"Arrow"[..]));
        assert_eq!(original, load_arrow(compound).unwrap());
    }

    #[test]
    fn a_painting_survives_a_round_trip_through_its_motive() {
        let original = Painting {
            tile: [8, 64, -3],
            direction: 2,
            motive: b"Pigscene",
        };

        let tag = store_painting(&original);
        let compound = compound_of(&tag);

        assert_eq!(string_field(compound, b"id"), Some(&b"Painting"[..]));
        let loaded = load_painting(compound).unwrap();
        assert_eq!(original.tile, loaded.tile);
        assert_eq!(original.direction, loaded.direction);
        assert_eq!(original.motive, loaded.motive);
    }

    #[test]
    fn each_mob_is_read_back_only_as_its_own_kind() {
        let living = Living {
            position: Vec3::new(0.0, 64.0, 0.0),
            ..Default::default()
        };

        let pig = store_pig(&Pig {
            living,
            ..Default::default()
        });
        let sheep = store_sheep(&Sheep {
            living,
            ..Default::default()
        });
        let cow = store_cow(&Cow {
            living,
            ..Default::default()
        });
        let chicken = store_chicken(&Chicken {
            living,
            ..Default::default()
        });
        let wolf = store_wolf(&Wolf {
            living,
            ..Default::default()
        });

        let compounds = [pig, sheep, cow, chicken, wolf].map(|tag| match tag {
            nbt::Tag::Compound(compound) => compound,
            other => panic!("expected a compound tag, got {other:?}"),
        });
        for (kind, compound) in compounds.iter().enumerate() {
            assert_eq!(kind == 0, load_pig(compound).is_some());
            assert_eq!(kind == 1, load_sheep(compound).is_some());
            assert_eq!(kind == 2, load_cow(compound).is_some());
            assert_eq!(kind == 3, load_chicken(compound).is_some());
            assert_eq!(kind == 4, load_wolf(compound).is_some());
        }
    }

    #[test]
    fn a_wolf_survives_a_round_trip_through_its_nbt_compound() {
        let original = Wolf {
            living: sample_living,
            angry: false,
            sitting: true,
            owner: Owner::from(b"Notch"),
        };

        let tag = store_wolf(&original);
        let compound = compound_of(&tag);

        assert_eq!(string_field(compound, b"id"), Some(&b"Wolf"[..]));
        assert_eq!(string_field(compound, b"Owner"), Some(&b"Notch"[..]));
        assert_eq!(original, load_wolf(compound).unwrap());
    }

    #[test]
    fn an_entity_of_a_kind_we_do_not_know_is_read_as_nothing_at_all() {
        let mut tag = store_pig(&Pig {
            living: Living {
                position: Vec3::ZERO,
                ..Default::default()
            },
            ..Default::default()
        });

        {
            let nbt::Tag::Compound(compound) = &mut tag else {
                panic!("expected a compound tag");
            };
            let Some(nbt::Tag::String(id)) = compound.get_mut(b"id".as_slice()) else {
                panic!("expected an id string");
            };
            *id = b"Rosebug".to_vec();
        }

        let compound = compound_of(&tag);
        assert!(!is_pig(compound));
        assert!(load_pig(compound).is_none());
        assert!(load_sheep(compound).is_none());
        assert!(load_cow(compound).is_none());
        assert!(load_chicken(compound).is_none());
    }

    #[test]
    fn a_pig_compound_missing_its_position_is_rejected() {
        let mut tag = store_pig(&Pig {
            living: Living {
                position: Vec3::new(1.0, 2.0, 3.0),
                ..Default::default()
            },
            ..Default::default()
        });

        {
            let nbt::Tag::Compound(compound) = &mut tag else {
                panic!("expected a compound tag");
            };
            compound
                .remove(b"Pos".as_slice())
                .expect("a stored pig has a position");
        }

        assert!(load_pig(compound_of(&tag)).is_none());
    }

    #[test]
    fn a_dropped_modded_item_comes_back_at_whatever_id_its_key_holds_now() {
        let _guard = registry_guard();
        ItemId::reset_registry();

        let was = ItemId::from_backing_int(400);
        was.register(Def {
            key: b"rosebed:quartz_pickaxe",
            name: b"Quartz Pickaxe",
        });

        let tag = store_item(&Item {
            base: Base {
                position: Vec3::new(0.0, 64.0, 0.0),
                ..Default::default()
            },
            stack: Stack {
                id: Id::Item(was),
                count: 1,
                meta: 7,
            },
            health: 5,
            age: 0,
        });
        let compound = compound_of(&tag);
        assert_eq!(
            string_field(compound_field(compound, b"Item").unwrap(), b"Key"),
            Some(&b"rosebed:quartz_pickaxe"[..])
        );

        ItemId::reset_registry();
        let now = ItemId::from_backing_int(511);
        now.register(Def {
            key: b"rosebed:quartz_pickaxe",
            name: b"Quartz Pickaxe",
        });

        let loaded = load_item(compound).unwrap();
        assert_eq!(Id::Item(now), loaded.stack.id);
        assert_eq!(7u16, loaded.stack.meta);

        ItemId::reset_registry();
    }

    #[test]
    fn a_dropped_item_whose_mod_is_gone_is_read_as_nothing() {
        let _guard = registry_guard();
        ItemId::reset_registry();

        let was = ItemId::from_backing_int(400);
        was.register(Def {
            key: b"rosebed:quartz_pickaxe",
            ..Default::default()
        });

        let tag = store_item(&Item {
            base: Base {
                position: Vec3::new(0.0, 64.0, 0.0),
                ..Default::default()
            },
            stack: Stack {
                id: Id::Item(was),
                count: 1,
                meta: 0,
            },
            health: 5,
            age: 0,
        });

        ItemId::reset_registry();
        assert!(load_item(compound_of(&tag)).is_none());

        ItemId::reset_registry();
    }
}
