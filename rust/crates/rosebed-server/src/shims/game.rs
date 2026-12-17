//! The player/entity-facing half of the server adapter.
//!
//! The base [`Entity`], the [`Player`], [`Inventory`], crafting, statistics,
//! commands and armour slots come from the real `rosebed-entity`,
//! `rosebed-player`, `rosebed-inventory`, `rosebed-stats`, `rosebed-commands`
//! and `rosebed-item` ports.
//!
//! Kept locally (each marked `PORT-STUB:` with its reason): the [`Level`]
//! composition, the [`Window`] slot model and the mob/entity records. The
//! raycast, painting, fish-hook, door and bed helpers are the real ports.

use std::cell::RefCell;
use std::rc::Rc;

use rosebed_core::math::{Aabb, Vec3};

use super::world::{self, Block, BlockConsts, BlockPos, Id, JavaRandom, Side, Stack, World};

// ---------------------------------------------------------------------------
// Entities
// ---------------------------------------------------------------------------

// The real base entity, ported in `rosebed-entity`.
pub use rosebed_entity::entity::Entity;
pub use rosebed_entity::entity::NO_ID;
pub type EntityId = rosebed_entity::entity::Id;

// The real player, ported in `rosebed-player`; its methods are typed over the
// real `rosebed-world` world, which [`super::world::World`] derefs to.
pub use rosebed_player::player::{Player, PortalStep, SleepStatus};

pub const EYE_HEIGHT: f64 = rosebed_player::player::EYE_HEIGHT;

/// Converts the canonical dimension to the copy `rosebed-player` still uses.
pub fn player_dimension(dimension: world::Dimension) -> rosebed_player::shims::world::Dimension {
    match dimension {
        world::Dimension::Overworld => rosebed_player::shims::world::Dimension::Overworld,
        world::Dimension::Nether => rosebed_player::shims::world::Dimension::Nether,
    }
}

pub type PlayerRef = Rc<RefCell<Player>>;

// ---------------------------------------------------------------------------
// Inventory
// ---------------------------------------------------------------------------

pub use rosebed_inventory::inventory::Inventory;
pub use rosebed_item::item::ArmorSlot;

/// `ArmorSlot.fromIndex` from `Inventory.zig`; the real item registry has no
/// reverse mapping.
pub fn armor_slot_from_index(index: usize) -> ArmorSlot {
    match index {
        0 => ArmorSlot::Helmet,
        1 => ArmorSlot::Chestplate,
        2 => ArmorSlot::Leggings,
        _ => ArmorSlot::Boots,
    }
}

pub fn merge_stack(targets: &[*mut Option<Stack>], moving: &mut Stack) {
    let limit = moving.id.max_stack_size();

    if limit > 1 {
        for target in targets {
            if moving.count == 0 {
                break;
            }
            let cell = unsafe { &mut **target };
            if let Some(existing) = cell {
                if existing.id != moving.id || existing.meta != moving.meta {
                    continue;
                }
                let total = existing.count as u16 + moving.count as u16;
                if total <= limit as u16 {
                    existing.count = total as u8;
                    moving.count = 0;
                } else if existing.count < limit {
                    moving.count -= limit - existing.count;
                    existing.count = limit;
                }
            }
        }
    }

    if moving.count == 0 {
        return;
    }
    for target in targets {
        let cell = unsafe { &mut **target };
        if cell.is_some() {
            continue;
        }
        *cell = Some(*moving);
        moving.count = 0;
        return;
    }
}

// ---------------------------------------------------------------------------
// Window
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowKind {
    Plain,
    Armor,
    CraftInput,
    CraftResult,
    Output,
    Chest,
}

/// PORT-STUB: the Zig window slots are pointers into whichever container owns
/// the stack. Rust keeps the same pointer model with raw pointers because a
/// window mixes stacks from the session, the player and the world at once.
#[derive(Clone, Copy)]
pub struct Slot {
    pub stack: Option<*mut Option<Stack>>,
    pub kind: WindowKind,
    pub armor: Option<ArmorSlot>,
}

impl Default for Slot {
    fn default() -> Slot {
        Slot {
            stack: None,
            kind: WindowKind::Plain,
            armor: None,
        }
    }
}

pub const MAX_WINDOW_SLOTS: usize = 90;
pub const OUTSIDE_SLOT: i16 = -999;
pub const CRAFTING_GRID: usize = 4;
pub const CRAFTING_SIDE: u8 = 2;
pub const WORKBENCH_GRID: usize = 9;
pub const WORKBENCH_SIDE: u8 = 3;
pub const PLAYER_SLOT_COUNT: usize = rosebed_inventory::inventory::size;

pub struct Window {
    pub slots: [Slot; MAX_WINDOW_SLOTS],
    pub count: usize,
    grid: *mut Option<Stack>,
    grid_len: usize,
    pub grid_side: u8,
    pub store_count: usize,
    pub minted_map: Option<u16>,
}

impl Window {
    pub fn new() -> Window {
        Window {
            slots: [Slot::default(); MAX_WINDOW_SLOTS],
            count: 0,
            grid: std::ptr::null_mut(),
            grid_len: 0,
            grid_side: 0,
            store_count: 0,
            minted_map: None,
        }
    }

    pub fn add(&mut self, slot: Slot) {
        if self.count >= MAX_WINDOW_SLOTS {
            return;
        }
        self.slots[self.count] = slot;
        self.count += 1;
    }

    pub fn add_player(&mut self, inventory: &mut Inventory) {
        let mut index = rosebed_inventory::inventory::hotbar_size as usize;
        while index < rosebed_inventory::inventory::size {
            self.add(Slot {
                stack: Some(&mut inventory.slots[index] as *mut _),
                ..Slot::default()
            });
            index += 1;
        }
        index = 0;
        while index < rosebed_inventory::inventory::hotbar_size as usize {
            self.add(Slot {
                stack: Some(&mut inventory.slots[index] as *mut _),
                ..Slot::default()
            });
            index += 1;
        }
    }

    pub fn player_start(&self) -> usize {
        self.count - PLAYER_SLOT_COUNT
    }

    pub fn hotbar_start(&self) -> usize {
        self.count - rosebed_inventory::inventory::hotbar_size as usize
    }

    pub fn add_store(&mut self, slots: &mut [Option<Stack>], kind: WindowKind) {
        for slot in slots {
            self.add(Slot {
                stack: Some(slot as *mut _),
                kind,
                ..Slot::default()
            });
        }
        self.store_count = self.count;
    }

    pub fn add_grid(&mut self, grid: &mut [Option<Stack>], side: u8) {
        self.grid = grid.as_mut_ptr();
        self.grid_len = grid.len();
        self.grid_side = side;
        self.add(Slot {
            kind: WindowKind::CraftResult,
            ..Slot::default()
        });
        for slot in grid {
            self.add(Slot {
                stack: Some(slot as *mut _),
                kind: WindowKind::CraftInput,
                ..Slot::default()
            });
        }
    }

    fn grid_slice(&self) -> &[Option<Stack>] {
        if self.grid.is_null() || self.grid_len == 0 {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.grid, self.grid_len) }
    }

    pub fn grid_slice_public(&self) -> &[Option<Stack>] {
        self.grid_slice()
    }

    pub fn grid_is_empty(&self) -> bool {
        self.grid_len == 0
    }

    pub fn stack_at(&self, index: usize) -> Option<Stack> {
        if index >= self.count {
            return None;
        }
        let slot = self.slots[index];
        if slot.kind == WindowKind::CraftResult {
            let grid = self.grid_slice();
            if grid.is_empty() {
                return None;
            }
            return crafting::find_match(grid, self.grid_side);
        }
        let held = slot.stack?;
        unsafe { *held }
    }

    pub fn click(&mut self, index: i16, button: Click, shift: bool, carried: &mut Option<Stack>) -> Outcome {
        if index == OUTSIDE_SLOT {
            return Outcome {
                thrown: throw_carried(button, carried),
                ..Outcome::default()
            };
        }

        if index < 0 || index as usize >= self.count {
            return Outcome::default();
        }
        let at = index as usize;

        if shift {
            return self.quick_move(at);
        }

        match self.slots[at].kind {
            WindowKind::CraftResult => {
                return Outcome {
                    crafted: self.take_result(carried),
                    ..Outcome::default()
                };
            }
            WindowKind::Output => {
                return Outcome {
                    smelted: self.take_output(at, button, carried),
                    ..Outcome::default()
                };
            }
            _ => self.plain_click(at, button, carried),
        }
        Outcome::default()
    }

    fn take_output(&mut self, at: usize, button: Click, carried: &mut Option<Stack>) -> Option<Stack> {
        let storage = self.slots[at].stack?;
        take_into(unsafe { &mut *storage }, button, carried)
    }

    fn plain_click(&mut self, at: usize, button: Click, carried: &mut Option<Stack>) {
        click_slot(self.slots[at], button, carried);
    }

    fn stamp_minted(&self, result: &mut Stack) {
        let Some(meta) = self.minted_map else { return };
        if result.id != Id::Item(world::Item::map) {
            return;
        }
        result.meta = meta;
    }

    fn take_result(&mut self, carried: &mut Option<Stack>) -> Option<Stack> {
        let grid = self.grid_slice();
        let mut result = crafting::find_match(grid, self.grid_side)?;
        self.stamp_minted(&mut result);
        if let Some(held) = carried {
            if held.id != result.id || held.meta != result.meta {
                return None;
            }
            if held.count as u16 + result.count as u16 > result.id.max_stack_size() as u16 {
                return None;
            }
            held.count += result.count;
        } else {
            *carried = Some(result);
        }
        crafting::consume(unsafe { std::slice::from_raw_parts_mut(self.grid, self.grid_len) });
        Some(result)
    }

    fn quick_range(&self, from: usize) -> (usize, usize, bool) {
        let player_start = self.player_start();
        let hotbar_start = self.hotbar_start();

        if from < player_start {
            let reverse = matches!(
                self.slots[from].kind,
                WindowKind::CraftResult | WindowKind::Output | WindowKind::Chest
            );
            return (player_start, self.count, reverse);
        }

        if self.store_count > 0 {
            return (0, self.store_count, false);
        }

        if from < hotbar_start {
            return (hotbar_start, self.count, false);
        }
        (player_start, hotbar_start, false)
    }

    fn quick_move(&mut self, from: usize) -> Outcome {
        let (start, end, reverse) = self.quick_range(from);

        let mut targets: [*mut Option<Stack>; MAX_WINDOW_SLOTS] = [std::ptr::null_mut(); MAX_WINDOW_SLOTS];
        let mut count = 0;
        for step in 0..end - start {
            let index = if reverse { end - 1 - step } else { start + step };
            let Some(stack) = self.slots[index].stack else { continue };
            targets[count] = stack;
            count += 1;
        }

        if self.slots[from].kind == WindowKind::CraftResult {
            let grid = self.grid_slice();
            let result = match crafting::find_match(grid, self.grid_side) {
                Some(result) => result,
                None => return Outcome::default(),
            };
            let mut result = result;
            self.stamp_minted(&mut result);
            let mut moving = result;
            merge_stack(&targets[..count], &mut moving);
            if moving.count == result.count {
                return Outcome::default();
            }
            crafting::consume(unsafe { std::slice::from_raw_parts_mut(self.grid, self.grid_len) });
            return Outcome {
                crafted: Some(Stack {
                    id: result.id,
                    count: result.count - moving.count,
                    meta: result.meta,
                }),
                ..Outcome::default()
            };
        }

        let source = match self.slots[from].stack {
            Some(cell) => cell,
            None => return Outcome::default(),
        };
        let source = unsafe { &mut *source };
        let mut moving = match *source {
            Some(moving) => moving,
            None => return Outcome::default(),
        };
        let before = moving.count;
        merge_stack(&targets[..count], &mut moving);
        *source = if moving.count == 0 { None } else { Some(moving) };

        if self.slots[from].kind != WindowKind::Output || moving.count == before {
            return Outcome::default();
        }
        Outcome {
            smelted: Some(Stack {
                id: moving.id,
                count: before - moving.count,
                meta: moving.meta,
            }),
            ..Outcome::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
}

#[derive(Default)]
pub struct Outcome {
    pub thrown: Option<Stack>,
    pub crafted: Option<Stack>,
    pub smelted: Option<Stack>,
}

pub fn throw_carried(button: Click, carried: &mut Option<Stack>) -> Option<Stack> {
    let held = (*carried)?;
    let drop_count = if button == Click::Left { held.count } else { 1 };
    let kept = held.count - drop_count;
    *carried = if kept == 0 {
        None
    } else {
        Some(Stack {
            id: held.id,
            count: kept,
            meta: held.meta,
        })
    };
    Some(Stack {
        id: held.id,
        count: drop_count,
        meta: held.meta,
    })
}

pub fn take_into(storage: &mut Option<Stack>, button: Click, carried: &mut Option<Stack>) -> Option<Stack> {
    let ready = (*storage)?;
    let taken = if button == Click::Left {
        ready.count
    } else {
        (ready.count + 1) / 2
    };

    if let Some(held) = carried {
        if held.id != ready.id || held.meta != ready.meta {
            return None;
        }
        if held.count as u16 + taken as u16 > ready.id.max_stack_size() as u16 {
            return None;
        }
        held.count += taken;
    } else {
        *carried = Some(Stack {
            id: ready.id,
            count: taken,
            meta: ready.meta,
        });
    }

    if let Some(stored) = storage {
        stored.count -= taken;
        if stored.count == 0 {
            *storage = None;
        }
    }
    Some(Stack {
        id: ready.id,
        count: taken,
        meta: ready.meta,
    })
}

fn accepts(slot: Slot, stack: Stack) -> bool {
    let Some(piece) = slot.armor else { return true };
    Inventory::fits_armor_slot(stack, piece)
}

fn limit_of(slot: Slot, stack: Stack) -> u8 {
    if slot.armor.is_some() {
        return 1;
    }
    stack.id.max_stack_size()
}

pub fn click_slot(slot: Slot, button: Click, carried: &mut Option<Stack>) {
    let Some(storage) = slot.stack else { return };
    let storage = unsafe { &mut *storage };

    if let Some(existing) = storage {
        if let Some(held) = carried {
            if existing.id == held.id && existing.meta == held.meta {
                let room = limit_of(slot, *existing).saturating_sub(existing.count);
                let amount = (if button == Click::Left { held.count } else { 1 }).min(room);
                existing.count += amount;
                held.count -= amount;
                if held.count == 0 {
                    *carried = None;
                }
                return;
            }
            if !accepts(slot, *held) {
                return;
            }
            let swapped = *existing;
            *storage = Some(*held);
            *carried = Some(swapped);
            return;
        }
        let amount = if button == Click::Left {
            existing.count
        } else {
            (existing.count + 1) / 2
        };
        *carried = Some(Stack {
            id: existing.id,
            count: amount,
            meta: existing.meta,
        });
        existing.count -= amount;
        if existing.count == 0 {
            *storage = None;
        }
        return;
    }

    let Some(held) = carried else { return };
    if !accepts(slot, *held) {
        return;
    }
    let amount = (if button == Click::Left { held.count } else { 1 }).min(limit_of(slot, *held));
    *storage = Some(Stack {
        id: held.id,
        count: amount,
        meta: held.meta,
    });
    held.count -= amount;
    *carried = if held.count == 0 { None } else { Some(*held) };
}

// ---------------------------------------------------------------------------
// Crafting
// ---------------------------------------------------------------------------

// The real recipe book and grid consumption, ported in `rosebed-inventory`.
pub use rosebed_inventory::crafting;

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

pub mod commands {
    // The real command parser, ported in `rosebed-commands`.
    pub use rosebed_commands::commands::{
        parse, Result, Sky, Weather, NO_SKY_LINE, SET_WEATHER_LINE,
    };

    /// The real parser applies weather to its own world shim; the server world
    /// stores `rosebed_core`'s weather type, so the four field writes are
    /// repeated here.
    pub fn apply_weather(weather: &mut rosebed_core::world::weather::Weather, asked: Weather) {
        weather.raining = asked.sky != Sky::Clear;
        weather.thundering = asked.sky == Sky::Thunder;
        weather.rain_time = asked.duration.unwrap_or(0);
        weather.thunder_time = asked.duration.unwrap_or(0);
    }

    /// The real `Sky` has no name lookup; `/weather` echoes the tag it parsed.
    pub fn tag_name(sky: Sky) -> &'static str {
        match sky {
            Sky::Clear => "clear",
            Sky::Rain => "rain",
            Sky::Thunder => "thunder",
        }
    }
}

// ---------------------------------------------------------------------------
// Stats
// ---------------------------------------------------------------------------

pub mod stats {
    use super::*;

    // The real statistic table, ported in `rosebed-stats`.
    pub use rosebed_stats::stats::General;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Key {
        General(General),
        Mined(Id),
        Crafted(Id),
        Used(Id),
        Depleted(Id),
    }

    fn registry_id(id: Id) -> rosebed_stats::stats::world::Id {
        use rosebed_stats::stats::world;
        match id {
            Id::Block(block) => world::Id::Block(world::Block::from_backing_int(block.id())),
            Id::Item(item) => world::Id::Item(world::Item::from_backing_int(item.raw())),
        }
    }

    pub fn stat_id(stat: Key) -> u32 {
        let real = match stat {
            Key::General(general) => rosebed_stats::stats::Key::General(general),
            Key::Mined(id) => rosebed_stats::stats::Key::Mined(registry_id(id)),
            Key::Crafted(id) => rosebed_stats::stats::Key::Crafted(registry_id(id)),
            Key::Used(id) => rosebed_stats::stats::Key::Used(registry_id(id)),
            Key::Depleted(id) => rosebed_stats::stats::Key::Depleted(registry_id(id)),
        };
        rosebed_stats::stats::stat_id(real)
    }
}

// ---------------------------------------------------------------------------
// Wire helpers
// ---------------------------------------------------------------------------

pub mod wire {
    use super::*;
    use rosebed_net::packet;

    pub fn to_stack(stack: Option<Stack>) -> Option<packet::Stack> {
        let held = stack?;
        Some(packet::Stack {
            id: held.id.numeric(),
            count: held.count as i8,
            damage: held.meta as i16,
        })
    }

    pub fn from_stack(stack: Option<packet::Stack>) -> Option<Stack> {
        let held = stack?;
        if held.count <= 0 {
            return None;
        }
        Some(Stack {
            id: Id::from_numeric(held.id),
            count: held.count as u8,
            meta: held.damage as u16,
        })
    }

    pub fn sign_packet(pos: BlockPos, post: &world::sign::Sign) -> packet::Packet {
        packet::Packet::UpdateSign {
            x: pos.x,
            y: pos.y as i16,
            z: pos.z,
            lines: [
                String::from_utf8_lossy(post.line(0)).into_owned(),
                String::from_utf8_lossy(post.line(1)).into_owned(),
                String::from_utf8_lossy(post.line(2)).into_owned(),
                String::from_utf8_lossy(post.line(3)).into_owned(),
            ],
        }
    }
}

// ---------------------------------------------------------------------------
// Mob types and species
// ---------------------------------------------------------------------------

pub mod mob {
    // The real `rosebed-mobs` registry supplies the type ids, their names and
    // their wire ids. Only the watch payload stays local: the real
    // `rosebed_mobs::mob::watch` takes its own `shim::animal::Animal`, while
    // the server's mob records are value-based `rosebed_animal`-style bodies.
    use super::*;
    use rosebed_net::packet::{MetadataValue, Watched};

    pub use rosebed_mobs::mob::{
        Id, CHICKEN, COW, CREEPER, GHAST, GIANT, PIG, PIG_ZOMBIE, SHEEP, SKELETON, SLIME, SPIDER,
        SQUID, WOLF, ZOMBIE,
    };

    pub const FLAGS_KEY: u8 = rosebed_mobs::mob::FLAGS_KEY;

    #[derive(Clone, Copy)]
    pub struct Type {
        pub name: &'static str,
        pub wire_id: Option<u8>,
    }

    pub fn get(id: Id) -> Type {
        let real = rosebed_mobs::mob::get(id);
        Type {
            name: real.name,
            wire_id: real.wire_id,
        }
    }

    pub fn watch(type_id: Id, animal: &Animal, out: &mut Watched) {
        let mut flags: i8 = 0;
        if animal.fire > 0 {
            flags |= 1;
        }
        out.add(FLAGS_KEY, MetadataValue::Byte(flags));
        if type_id == SHEEP {
            let fleece = animal.sheep.fleece_color as i8;
            out.add(
                16,
                MetadataValue::Byte(if animal.sheep.sheared { fleece | 16 } else { fleece }),
            );
        }
    }
}

#[derive(Clone)]
pub struct Animal {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub health: i32,
    pub max_health: i32,
    pub hurt_time: i32,
    pub riding: EntityId,
    pub fire: i32,
    pub eye_fraction: f64,
    pub sheep: Sheep,
    pub pig: Pig,
    pub wolf: Wolf,
    pub cow: Cow,
}

impl Animal {
    pub fn spawn(position: Vec3, type_id: mob::Id, rand: &mut JavaRandom) -> Animal {
        let (width, height, health) = match type_id {
            mob::SHEEP => (0.9, 1.3, 8),
            mob::PIG => (0.9, 0.9, 10),
            mob::COW => (0.9, 1.3, 10),
            mob::WOLF => (0.6, 0.8, 8),
            mob::SPIDER => (1.4, 0.9, 16),
            mob::SKELETON => (0.6, 1.8, 20),
            _ => (0.6, 1.8, 10),
        };
        Animal {
            base: Entity::init(position, width, height),
            yaw: 0.0,
            pitch: 0.0,
            health,
            max_health: health,
            hurt_time: 0,
            riding: NO_ID,
            fire: 0,
            eye_fraction: 0.85,
            sheep: if type_id == mob::SHEEP {
                Sheep::spawn(rand)
            } else {
                Sheep::default()
            },
            pig: Pig::default(),
            wolf: Wolf::default(),
            cow: Cow::default(),
        }
    }

    pub fn eye_height(&self) -> f64 {
        self.base.height * self.eye_fraction
    }
}

#[derive(Clone)]
pub struct Mob {
    pub type_id: mob::Id,
    pub animal: Animal,
}

#[derive(Clone, Default)]
pub struct Sheep {
    pub fleece_color: u8,
    pub sheared: bool,
}

pub const SHEEP_WIRE_ID: u8 = 91;
pub const SHEEP_WATCHED_FLEECE: u8 = 16;

#[derive(Clone)]
pub struct SheepDrops {
    pub count: u8,
    pub color: u8,
}

impl Sheep {
    pub fn spawn(rand: &mut JavaRandom) -> Sheep {
        Sheep {
            fleece_color: random_fleece_color(rand),
            sheared: false,
        }
    }

    pub fn shear(&mut self, rand: &mut JavaRandom) -> Option<SheepDrops> {
        if self.sheared {
            return None;
        }
        self.sheared = true;
        Some(SheepDrops {
            count: 2 + rand.next_int_bound(3) as u8,
            color: self.fleece_color,
        })
    }

    pub fn stack(&self, drops: &SheepDrops) -> Stack {
        Stack {
            id: Id::Block(Block::WOOL),
            count: drops.count,
            meta: drops.color as u16,
        }
    }
}

pub fn random_fleece_color(rand: &mut JavaRandom) -> u8 {
    let roll = rand.next_int_bound(100);
    if roll < 5 {
        return 15; // black
    }
    if roll < 10 {
        return 7; // gray
    }
    if roll < 15 {
        return 8; // light gray
    }
    if roll < 18 {
        return 12; // brown
    }
    if rand.next_int_bound(500) == 0 {
        6 // pink
    } else {
        0 // white
    }
}

#[derive(Clone, Default)]
pub struct Pig {
    pub saddled: bool,
}

#[derive(Clone, Default)]
pub struct Wolf {
    pub owned: bool,
    pub angry: bool,
    pub sitting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WolfUse {
    Tamed,
    Refused,
    Fed,
    Sat,
    Stood,
}

impl Wolf {
    pub fn interact_with(
        &mut self,
        _player: &PlayerView,
        held: Option<world::Item>,
        _rand: &mut JavaRandom,
    ) -> Option<WolfUse> {
        let held = held?;
        if held == world::Item::stick {
            return Some(WolfUse::Refused);
        }
        if held == world::Item::apple {
            return Some(WolfUse::Fed);
        }
        None
    }

    pub fn defend_owner(_entities: &mut Entities, _owner: &PlayerRef, _attacker: Attacker, _join: bool) {
        // PORT-STUB: the wolf AI lives in the shim-based entity manager
        // (`rosebed-entities`' `shim::wolf::Wolf::defend_owner` takes its own
        // heap-pinned animal family); this value-based `Wolf` only carries the
        // flags the session reads.
    }
}

#[derive(Clone, Default)]
pub struct Cow;

impl Cow {
    pub fn interact(held: world::Item) -> Option<world::Item> {
        if held == world::Item::bucket {
            return Some(world::Item::bucket_milk);
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Entity kinds and the entity list
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct ItemEntity {
    pub base: Entity,
    pub stack: Stack,
    pub hover: f32,
}

impl ItemEntity {
    pub const WIDTH: f64 = 0.25;
    pub const HEIGHT: f64 = 0.25;

    pub fn spawn(position: Vec3, stack: Stack, rand: &mut JavaRandom) -> ItemEntity {
        let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
        base.motion = Vec3::new(
            rand.next_float() as f64 * 0.2 - 0.1,
            0.2,
            rand.next_float() as f64 * 0.2 - 0.1,
        );
        ItemEntity {
            base,
            stack,
            hover: (rand.next_double() * std::f64::consts::PI * 2.0) as f32,
        }
    }
}

#[derive(Clone)]
pub struct Arrow {
    pub base: Entity,
    pub owner: EntityId,
}

#[derive(Clone)]
pub struct Fireball {
    pub base: Entity,
    pub shooter: EntityId,
    pub acceleration: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrownKind {
    Egg,
    Snowball,
}

pub fn thrown_kind(item: Option<world::Item>) -> Option<ThrownKind> {
    match item? {
        world::Item::egg => Some(ThrownKind::Egg),
        world::Item::snowball => Some(ThrownKind::Snowball),
        _ => None,
    }
}

#[derive(Clone)]
pub struct Thrown {
    pub base: Entity,
    pub kind: ThrownKind,
}

#[derive(Clone)]
pub struct FallingBlock {
    pub base: Entity,
    pub block_id: Block,
}

#[derive(Clone)]
pub struct PrimedTntEntity {
    pub base: Entity,
}

#[derive(Clone)]
pub struct Boat {
    pub base: Entity,
}

#[derive(Clone)]
pub struct Minecart {
    pub base: Entity,
    pub kind: world::MinecartKind,
    pub items: [Option<Stack>; 27],
    pub fuel: i32,
    pub push: Vec3,
}

impl Minecart {
    pub const INVENTORY_NAME: &'static str = "Minecart";
    pub const COAL_FUEL: i32 = 3600;

    pub fn default_with(position: Vec3, kind: world::MinecartKind) -> Minecart {
        Minecart {
            base: Entity::init(position, 0.98, 0.7),
            kind,
            items: [None; 27],
            fuel: 0,
            push: Vec3::ZERO,
        }
    }
}

// The real fish hook, ported in `rosebed-entity-fx` against the real
// `rosebed-world` world and `rosebed-player` player.
pub use rosebed_entity_fx::fish_hook::{Catch, FishHook};

#[derive(Clone)]
pub struct Painting {
    pub base: Entity,
    pub art: Art,
    pub direction: i32,
    pub tile: [i32; 3],
}

pub const PAINTING_RECHECK_TICKS: u32 = 100;
const HANG_DEPTH: f32 = 9.0 / 16.0;
const PAINTING_BOX_SHRINK: f64 = 0.1 / 16.0;

#[derive(Clone, Copy)]
pub struct Art(pub u8);

fn painting_centre_offset(size: u8) -> f32 {
    if size == 32 || size == 64 { 0.5 } else { 0.0 }
}

impl Art {
    pub const KEBAB: Art = Art(0);
    pub const AZTEC: Art = Art(1);

    /// Declaration order, matching `std.enums.values(Art)` in `Painting.zig`.
    pub const ALL: [Art; 25] = [
        Art(0),
        Art(1),
        Art(2),
        Art(3),
        Art(4),
        Art(5),
        Art(6),
        Art(7),
        Art(8),
        Art(9),
        Art(10),
        Art(11),
        Art(12),
        Art(13),
        Art(14),
        Art(15),
        Art(16),
        Art(17),
        Art(18),
        Art(19),
        Art(20),
        Art(21),
        Art(22),
        Art(23),
        Art(24),
    ];

    pub fn info(self) -> ArtInfo {
        match self.0 {
            0 => ArtInfo { title: "Kebab", size_x: 16, size_y: 16 },
            1 => ArtInfo { title: "Aztec", size_x: 16, size_y: 16 },
            2 => ArtInfo { title: "Alban", size_x: 16, size_y: 16 },
            3 => ArtInfo { title: "Aztec2", size_x: 16, size_y: 16 },
            4 => ArtInfo { title: "Bomb", size_x: 16, size_y: 16 },
            5 => ArtInfo { title: "Plant", size_x: 16, size_y: 16 },
            6 => ArtInfo { title: "Wasteland", size_x: 16, size_y: 16 },
            7 => ArtInfo { title: "Pool", size_x: 32, size_y: 16 },
            8 => ArtInfo { title: "Courbet", size_x: 32, size_y: 16 },
            9 => ArtInfo { title: "Sea", size_x: 32, size_y: 16 },
            10 => ArtInfo { title: "Sunset", size_x: 32, size_y: 16 },
            11 => ArtInfo { title: "Creebet", size_x: 32, size_y: 16 },
            12 => ArtInfo { title: "Wanderer", size_x: 16, size_y: 32 },
            13 => ArtInfo { title: "Graham", size_x: 16, size_y: 32 },
            14 => ArtInfo { title: "Match", size_x: 32, size_y: 32 },
            15 => ArtInfo { title: "Bust", size_x: 32, size_y: 32 },
            16 => ArtInfo { title: "Stage", size_x: 32, size_y: 32 },
            17 => ArtInfo { title: "Void", size_x: 32, size_y: 32 },
            18 => ArtInfo { title: "SkullAndRoses", size_x: 32, size_y: 32 },
            19 => ArtInfo { title: "Fighters", size_x: 64, size_y: 32 },
            20 => ArtInfo { title: "Pointer", size_x: 64, size_y: 64 },
            21 => ArtInfo { title: "Pigscene", size_x: 64, size_y: 64 },
            22 => ArtInfo { title: "BurningSkull", size_x: 64, size_y: 64 },
            23 => ArtInfo { title: "Skeleton", size_x: 64, size_y: 48 },
            _ => ArtInfo { title: "DonkeyKong", size_x: 64, size_y: 48 },
        }
    }

    pub fn from_title(title: &str) -> Option<Art> {
        Self::ALL.into_iter().find(|art| art.info().title == title)
    }
}

pub struct ArtInfo {
    pub title: &'static str,
    pub size_x: u8,
    pub size_y: u8,
}

impl Painting {
    pub fn direction_from_face(face: Side) -> Option<i32> {
        match face {
            Side::Down | Side::Up => None,
            Side::North => Some(0),
            Side::West => Some(1),
            Side::South => Some(2),
            Side::East => Some(3),
        }
    }

    /// `Painting.place`: hangs the painting just clear of the tile it was
    /// placed against, centred on the grid for odd sizes.
    pub fn place(tile: [i32; 3], direction: i32, art: Art) -> Painting {
        let size = art.info();

        let mut x = tile[0] as f32 + 0.5;
        let mut y = tile[1] as f32 + 0.5;
        let mut z = tile[2] as f32 + 0.5;

        match direction {
            0 => z -= HANG_DEPTH,
            1 => x -= HANG_DEPTH,
            2 => z += HANG_DEPTH,
            _ => x += HANG_DEPTH,
        }
        match direction {
            0 => x -= painting_centre_offset(size.size_x),
            1 => z += painting_centre_offset(size.size_x),
            2 => x += painting_centre_offset(size.size_x),
            _ => z -= painting_centre_offset(size.size_x),
        }
        y += painting_centre_offset(size.size_y);

        Painting {
            base: Entity::init(
                Vec3::new(x as f64, y as f64, z as f64),
                size.size_x as f64 / 16.0,
                size.size_y as f64 / 16.0,
            ),
            art,
            direction,
            tile,
        }
    }

    fn box_(&self) -> Aabb {
        let size = self.art.info();

        let mut half_x = size.size_x as f32;
        let half_y = size.size_y as f32 / 32.0;
        let mut half_z = size.size_x as f32;
        if self.direction != 0 && self.direction != 2 {
            half_x = 0.5;
        } else {
            half_z = 0.5;
        }
        half_x /= 32.0;
        half_z /= 32.0;

        let x = self.base.position.x;
        let y = self.base.position.y;
        let z = self.base.position.z;

        Aabb::new(
            x - half_x as f64 + PAINTING_BOX_SHRINK,
            y - half_y as f64 + PAINTING_BOX_SHRINK,
            z - half_z as f64 + PAINTING_BOX_SHRINK,
            x + half_x as f64 - PAINTING_BOX_SHRINK,
            y + half_y as f64 - PAINTING_BOX_SHRINK,
            z + half_z as f64 - PAINTING_BOX_SHRINK,
        )
    }

    /// `Painting.fits`: the hanging space must be free, backed by solid blocks
    /// and clear of every other painting.
    pub fn fits(&self, world_map: &World, others: &[Painting], skip: Option<usize>) -> bool {
        if rosebed_game_physics::physics::is_box_obstructed(world_map, self.box_()) {
            return false;
        }

        let size = self.art.info();
        let across = size.size_x / 16;
        let down = size.size_y / 16;

        let mut origin_x = self.tile[0];
        let mut origin_z = self.tile[2];
        let half_across: f64 = size.size_x as f64 / 32.0;
        match self.direction {
            0 | 2 => origin_x = rosebed_core::math::util::floor_double(self.base.position.x - half_across),
            1 | 3 => origin_z = rosebed_core::math::util::floor_double(self.base.position.z - half_across),
            _ => unreachable!("a painting direction is a u2"),
        }
        let origin_y =
            rosebed_core::math::util::floor_double(self.base.position.y - size.size_y as f64 / 32.0);

        for column in 0..across {
            for row in 0..down {
                let step = column as i32;
                let lift = row as i32;
                let material = match self.direction {
                    0 | 2 => world_map
                        .get_block(BlockPos::new(origin_x + step, origin_y + lift, self.tile[2]))
                        .material(),
                    1 | 3 => world_map
                        .get_block(BlockPos::new(self.tile[0], origin_y + lift, origin_z + step))
                        .material(),
                    _ => unreachable!("a painting direction is a u2"),
                };
                if !material.is_solid() {
                    return false;
                }
            }
        }

        for (index, other) in others.iter().enumerate() {
            if skip == Some(index) {
                continue;
            }
            if self.box_().intersects(other.box_()) {
                return false;
            }
        }
        true
    }

    pub fn pick_art(
        tile: [i32; 3],
        direction: i32,
        world_map: &World,
        others: &[Painting],
        rand: &mut JavaRandom,
    ) -> Option<Painting> {
        let mut fitting = [Art::KEBAB; Art::ALL.len()];
        let mut count = 0usize;
        for art in Art::ALL {
            if Painting::place(tile, direction, art).fits(world_map, others, None) {
                fitting[count] = art;
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }

        let chosen = fitting[rand.next_int_bound(count as i32) as usize];
        Some(Painting::place(tile, direction, chosen))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Mob(EntityId),
    Painting(EntityId),
    Boat(EntityId),
    Minecart(EntityId),
    Player(EntityId),
}

#[derive(Clone, Copy)]
pub struct Blast {
    pub at: Vec3,
    pub size: f32,
}

/// PORT-STUB: the entity collection from `Entities.zig`.
///
/// The real port is `rosebed-entities::entities::Entities`, but it is typed
/// over its own shim family: heap-pinned `*mut shim::animal::Animal` bodies
/// (a reduced `Animal` with its own `shim::entity::Entity` and
/// `shim::item::Stack`), while this server keeps value-based mob records that
/// the session and its tests read directly (`entities.mobs[i].animal.sheep`,
/// `entities.items[0].stack` as `rosebed-inventory`'s stack). Adopting the real
/// manager would fork the animal type or turn every access into an unsafe
/// pointer dereference, so only the lists and methods the session calls stay
/// here. The mob type registry itself is the real `rosebed-mobs` one.
pub struct Entities {
    pub items: Vec<ItemEntity>,
    pub arrows: Vec<Arrow>,
    pub fireballs: Vec<Fireball>,
    pub thrown: Vec<Thrown>,
    pub falling_blocks: Vec<FallingBlock>,
    pub primed: Vec<PrimedTntEntity>,
    pub mobs: Vec<Mob>,
    pub paintings: Vec<Painting>,
    pub boats: Vec<Boat>,
    pub minecarts: Vec<Minecart>,
    pub hooks: Vec<FishHook>,
    pub next_entity_id: EntityId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireKind {
    Item,
    Arrow,
    Fireball,
    Thrown,
    FallingBlock,
    PrimedTnt,
    Boat,
    Minecart,
    Hook,
}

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
            paintings: Vec::new(),
            boats: Vec::new(),
            minecarts: Vec::new(),
            hooks: Vec::new(),
            next_entity_id: 1,
        }
    }
}

impl Entities {
    pub const WIRE_KINDS: [WireKind; 9] = [
        WireKind::Item,
        WireKind::Arrow,
        WireKind::Fireball,
        WireKind::Thrown,
        WireKind::FallingBlock,
        WireKind::PrimedTnt,
        WireKind::Boat,
        WireKind::Minecart,
        WireKind::Hook,
    ];

    pub fn take_id(&mut self) -> EntityId {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    pub fn mob_by_id(&self, id: EntityId) -> Option<&Mob> {
        self.mobs.iter().find(|entry| entry.animal.base.id == id)
    }

    pub fn mob_by_id_mut(&mut self, id: EntityId) -> Option<&mut Mob> {
        self.mobs.iter_mut().find(|entry| entry.animal.base.id == id)
    }

    /// `Entities.anyInBox`: mobs always count, everything else only when the
    /// caller is not asking for living entities.
    pub fn any_in_box(&self, box_: Aabb, living_only: bool) -> bool {
        for entry in &self.mobs {
            if entry.animal.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        if living_only {
            return false;
        }

        for dropped in &self.items {
            if dropped.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for arrow in &self.arrows {
            if arrow.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for ball in &self.fireballs {
            if ball.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for egg in &self.thrown {
            if egg.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for boat in &self.boats {
            if boat.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for cart in &self.minecarts {
            if cart.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        false
    }

    pub fn boat_by_id(&mut self, id: EntityId) -> Option<&mut Boat> {
        self.boats.iter_mut().find(|entry| entry.base.id == id)
    }

    pub fn minecart_by_id(&mut self, id: EntityId) -> Option<&mut Minecart> {
        self.minecarts.iter_mut().find(|entry| entry.base.id == id)
    }

    pub fn player_by_id(roster: &[PlayerRef], id: EntityId) -> Option<PlayerRef> {
        roster
            .iter()
            .find(|player| player.borrow().base.id == id)
            .cloned()
    }

    pub fn spawn_mob(&mut self, type_id: mob::Id, position: Vec3, rand: &mut JavaRandom) -> EntityId {
        let id = self.take_id();
        let mut animal = Animal::spawn(position, type_id, rand);
        animal.base.id = id;
        self.mobs.push(Mob { type_id, animal });
        id
    }

    pub fn drop_stack(&mut self, pos: BlockPos, stack: Stack, rand: &mut JavaRandom) {
        let position = Vec3::new(
            pos.x as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            pos.y as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            pos.z as f64 + rand.next_float() as f64 * 0.7 + 0.15,
        );
        self.items.push(ItemEntity::spawn(position, stack, rand));
    }

    pub fn drop_stack_at(&mut self, position: Vec3, stack: Stack, rand: &mut JavaRandom) {
        self.items.push(ItemEntity::spawn(position, stack, rand));
    }

    pub fn drop_sheared_wool(&mut self, sheep: &Sheep, drops: &SheepDrops, rand: &mut JavaRandom) {
        let position = Vec3::new(0.0, 1.0, 0.0);
        for _ in 0..drops.count {
            let mut wool = ItemEntity::spawn(position, sheep.stack(drops), rand);
            wool.base.motion.y += rand.next_float() as f64 * 0.05;
            wool.base.motion.x += (rand.next_float() - rand.next_float()) as f64 * 0.1;
            wool.base.motion.z += (rand.next_float() - rand.next_float()) as f64 * 0.1;
            self.items.push(wool);
        }
    }

    pub fn throw_from_player(&mut self, player: &Player, stack: Stack, rand: &mut JavaRandom) {
        let mut dropped = ItemEntity::spawn(player.base.position, stack, rand);
        dropped.base.motion = Vec3::new(
            player.base.motion.x * 0.3,
            0.3,
            player.base.motion.z * 0.3,
        );
        self.items.push(dropped);
    }

    pub fn spawn_painting(&mut self, mut painting: Painting) {
        painting.base.id = self.take_id();
        self.paintings.push(painting);
    }

    pub fn spawn_boat(&mut self, position: Vec3) -> EntityId {
        let id = self.take_id();
        let mut base = Entity::init(position, 1.5, 0.6);
        base.id = id;
        self.boats.push(Boat { base });
        id
    }

    pub fn spawn_minecart(&mut self, position: Vec3, kind: world::MinecartKind) -> EntityId {
        let id = self.take_id();
        let mut cart = Minecart::default_with(position, kind);
        cart.base.id = id;
        self.minecarts.push(cart);
        id
    }

    pub fn board_minecart(&mut self, cart_id: EntityId, player: EntityId) -> bool {
        let Some(cart) = self.minecart_by_id(cart_id) else {
            return false;
        };
        let _ = (cart, player);
        true
    }

    pub fn hook_of(&self, angler: EntityId) -> Option<&FishHook> {
        self.hooks
            .iter()
            .find(|hook| hook.angler == angler && !hook.dead)
    }

    pub fn cast_hook(&mut self, player: &Player, rand: &mut JavaRandom) {
        let mut hook = rosebed_entity_fx::fish_hook::cast_by(player, rand);
        hook.base.id = self.take_id();
        self.hooks.push(hook);
    }

    pub fn reel_hook(&mut self, player: &Player, rand: &mut JavaRandom) -> Option<u8> {
        let index = self
            .hooks
            .iter()
            .position(|hook| hook.angler == player.base.id && !hook.dead)?;
        let at = self.hooks[index].base.position;
        let toss = self.hooks[index].pull_toward(player.base.position);
        let caught = self.hooks[index].reel_in();

        if caught == Catch::Fish {
            let mut fish = ItemEntity::spawn(
                at,
                Stack {
                    id: Id::Item(world::Item::fish_raw),
                    count: 1,
                    meta: 0,
                },
                rand,
            );
            fish.base.motion = toss;
            self.items.push(fish);
        }

        self.hooks.retain(|hook| !hook.dead);
        Some(caught as u8)
    }

    /// `Entities.tickHooks`: floats each bobber, drops it when its angler is
    /// gone, dead or out of range, and removes it once it dies.
    pub fn tick_hooks(&mut self, roster: &[PlayerRef], world_map: &mut World) {
        let mut index = 0;
        while index < self.hooks.len() {
            match Entities::player_by_id(roster, self.hooks[index].angler) {
                None => {
                    self.hooks.swap_remove(index);
                    continue;
                }
                Some(player) => {
                    let borrowed = player.borrow();
                    if borrowed.health <= 0
                        || self.hooks[index].out_of_range(borrowed.base.position)
                    {
                        drop(borrowed);
                        self.hooks.swap_remove(index);
                        continue;
                    }
                }
            }

            // Zig passes `&world_map` and `&mut world_map.rand` together; the
            // RNG moves out and back instead.
            let hook = &mut self.hooks[index];
            let mut rand = world_map.rand.clone();
            let _step = hook.tick(world_map, &mut rand);
            world_map.rand = rand;

            if self.hooks[index].dead {
                self.hooks.swap_remove(index);
                continue;
            }
            index += 1;
        }
    }

    pub fn throw_item(&mut self, kind: ThrownKind, player: &Player, _rand: &mut JavaRandom) {
        let id = self.take_id();
        let mut base = Entity::init(player.base.position, 0.25, 0.25);
        base.id = id;
        self.thrown.push(Thrown { base, kind });
    }

    pub fn shoot_arrow(&mut self, player: &Player, rand: &mut JavaRandom) {
        let id = self.take_id();
        let mut base = Entity::init(player.base.position, 0.5, 0.5);
        base.id = id;
        self.arrows.push(Arrow {
            base,
            owner: player.base.id,
        });
        let _ = rand;
    }

    pub fn spawn_treat_reaction(&mut self, animal: &Animal, tamed: bool, rand: &mut JavaRandom) {
        let _ = (animal, tamed, rand);
        // PORT-STUB: `rosebed-entity-fx` has the real particle types, but this
        // entity list has no particle storage and the session sends no
        // particle packets, so nothing is spawned.
    }

    pub fn hurt_target(
        &mut self,
        world_map: &World,
        target: Target,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        let _ = (world_map, source, rand);
        match target {
            Target::Mob(id) => {
                if let Some(entry) = self.mob_by_id_mut(id) {
                    entry.animal.health -= amount;
                    entry.animal.hurt_time = 10;
                    return true;
                }
                false
            }
            Target::Player(id) => {
                let _ = id;
                false
            }
            _ => false,
        }
    }

    pub fn view_of(player: &Player) -> PlayerView {
        PlayerView {
            id: player.base.id,
            position: player.base.position,
            eye_height: EYE_HEIGHT,
            alive: !player.is_dead(),
            height: rosebed_player::player::HEIGHT,
            held: None,
            // The real view stores a static name; the server's usernames are
            // runtime strings and no ported code reads the field.
            name: "",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Attacker {
    pub position: Vec3,
    pub player: EntityId,
    pub mob: EntityId,
    pub mob_type: Option<mob::Id>,
}

// The real player view and roster, ported in `rosebed-animal`.
pub use rosebed_animal::animal::{PlayerView, Players};

// ---------------------------------------------------------------------------
// Level
// ---------------------------------------------------------------------------

pub struct Occupant {
    pub player: PlayerRef,
    pub active: bool,
}

/// PORT-STUB: the level composition from `Level.zig`.
///
/// The real port is `rosebed-level::level::Level`, and its world half is the
/// same [`World`] this adapter derefs to. It cannot be adopted because its
/// `entities` field is `rosebed-entities`' shim-based manager, while the
/// session and its tests drive the value-based [`Entities`] here. The world,
/// the player, the player views and the generator are the real types; only
/// this composition and its tick stay local.
pub struct Level {
    pub world_map: World,
    pub generator: world::Generator,
    pub entities: Entities,
    pub spawn: [i32; 3],
    pub tick_count: u64,
    pub occupants: Vec<Occupant>,
    pub roster: Vec<PlayerRef>,
    pub views: Vec<PlayerView>,
}

impl Level {
    pub fn init(generator: world::Generator) -> Level {
        Level {
            world_map: World::init(),
            generator,
            entities: Entities::default(),
            spawn: [0, 64, 0],
            tick_count: 0,
            occupants: Vec::new(),
            roster: Vec::new(),
            views: Vec::new(),
        }
    }

    pub fn deinit(&mut self) {
        self.entities = Entities::default();
        self.world_map.deinit();
        self.generator.deinit();
        self.occupants.clear();
        self.roster.clear();
        self.views.clear();
    }

    pub fn attach(&mut self) {
        self.world_map.entity_probe = Some(rosebed_world::world::EntityProbe {
            context: self as *mut Level as *mut (),
            any_in_box: probe_any_in_box,
            closest_player: Some(probe_closest_player),
        });
        // PORT-STUB: the world's entity IO hooks stay unset. The server keeps
        // value-based entities with no NBT records, so there is nothing to
        // collect or restore; `rosebed-entities`' real manager owns that IO.
    }

    pub fn enter(&mut self, player: PlayerRef) {
        {
            let mut borrowed = player.borrow_mut();
            borrowed.base.id = self.entities.take_id();
        }
        self.occupants.push(Occupant {
            player: player.clone(),
            active: true,
        });
        self.roster.push(player.clone());
        self.views.push(Entities::view_of(&player.borrow()));
    }

    pub fn leave(&mut self, player: &PlayerRef) {
        if let Some(index) = self
            .occupants
            .iter()
            .position(|occupant| Rc::ptr_eq(&occupant.player, player))
        {
            self.occupants.remove(index);
            self.roster.remove(index);
            self.views.remove(index);
        }
    }

    pub fn players(&self) -> Players<'_> {
        Players::of(&self.views)
    }

    /// `Level.standInPortals`: a player whose box touches a portal is marked
    /// as standing in one.
    pub fn stand_in_portals(&mut self) {
        for index in 0..self.occupants.len() {
            let (active, player) = {
                let occupant = &self.occupants[index];
                (occupant.active, occupant.player.clone())
            };
            if !active {
                continue;
            }
            if rosebed_game_physics::physics::touches_block(
                &self.world_map,
                player.borrow().base.bounding_box(),
                world::Block::portal,
            ) {
                player.borrow_mut().set_in_portal();
            }
        }
    }

    fn player_chunk_coord(player: &Player) -> world::ChunkCoord {
        let x = player.base.position.x.floor() as i32;
        let z = player.base.position.z.floor() as i32;
        let width = rosebed_chunk::chunk::WIDTH as i32;
        world::ChunkCoord {
            x: x.div_euclid(width),
            z: z.div_euclid(width),
        }
    }

    fn refresh_views(&mut self) {
        for (index, occupant) in self.occupants.iter().enumerate() {
            self.views[index] = Entities::view_of(&occupant.player.borrow());
        }
    }

    pub fn drop_stack_at(&mut self, pos: BlockPos, stack: Stack) {
        self.entities.drop_stack(pos, stack, &mut self.world_map.rand);
    }

    pub fn tick(&mut self) {
        if self.occupants.is_empty() {
            return;
        }
        self.tick_count += 1;
        self.refresh_views();
        self.entities.tick_hooks(&self.roster, &mut self.world_map);

        // The world-side half of `Level.tick`, on the real `rosebed-world`.
        self.world_map.tick_weather();
        let centers: Vec<world::ChunkCoord> = self
            .roster
            .iter()
            .map(|player| Level::player_chunk_coord(&player.borrow()))
            .collect();
        for center in centers {
            self.world_map.tick_random_blocks(center.x, center.z);
        }
        self.stand_in_portals();
        self.world_map.tick_updates();
        self.world_map.tick_furnaces();
        self.world_map.spill_orphan_chests();
        self.world_map.spill_orphan_jukeboxes();
        self.world_map.forget_orphan_notes();
        self.world_map.spill_orphan_dispensers();
        self.world_map.tick_pistons();
        self.world_map.forget_orphan_spawners();

        // PORT-STUB: entity ticking beyond fish hooks, mob/AI ticking, mob
        // spawning and applying queued block changes to entities are not
        // ported. `rosebed-level` has the real tick, but over
        // `rosebed-entities`' shim-based manager, not this value-based list.
        self.advance_time();
        self.refresh_views();
    }

    fn advance_time(&mut self) {
        self.world_map.time += 1;

        let subtracted = self.world_map.calculate_skylight_subtracted(1.0);
        if subtracted != self.world_map.skylight_subtracted {
            self.world_map.skylight_subtracted = subtracted;
            self.world_map.update_all_renderers();
        }
    }
}

fn probe_closest_player(context: *mut (), at: Vec3, range: f64) -> Option<Vec3> {
    let this = unsafe { &mut *(context as *mut Level) };
    let mut nearest: Option<Vec3> = None;
    let mut nearest_distance: f64 = range * range;
    for occupant in &this.occupants {
        if !occupant.active {
            continue;
        }
        let eye = occupant.player.borrow().eye_position();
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
    let this = unsafe { &mut *(context as *mut Level) };
    for occupant in &this.occupants {
        if occupant.active && occupant.player.borrow().base.bounding_box().intersects(box_) {
            return true;
        }
    }
    this.entities.any_in_box(box_, living_only)
}

// ---------------------------------------------------------------------------
// Ray casting
// ---------------------------------------------------------------------------

pub mod raycast {
    // The real ray casting, ported in `rosebed-game-physics` against the real
    // `rosebed-world` world (which [`World`] derefs to).
    pub use rosebed_game_physics::raycast::{cast, cast_blocks, cast_collision, cast_with, Hit};
}

// ---------------------------------------------------------------------------
// Beds
// ---------------------------------------------------------------------------

pub mod bed {
    use super::*;

    pub const OCCUPIED_LINE: &str = "This bed is occupied";
    pub const NO_SLEEP_LINE: &str = "You can only sleep at night";

    pub fn blow_up(level: &mut Level, pillow: [i32; 3], metadata: u8) {
        let _ = metadata;
        // PORT-STUB: `rosebed-bed-tnt`'s `bed::blow_up` is the real port, but
        // it takes that crate's own level/world shims; the explosion engine
        // (`rosebed-gameplay::explosion`) is likewise shim-bound. The bed is
        // only cleared here.
        level
            .world_map
            .set_block_with_notify(BlockPos::new(pillow[0], pillow[1], pillow[2]), Block::AIR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Ported from `Painting.zig`: only the arts whose hanging space is clear
    // and backed by solid blocks are offered.
    #[test]
    fn the_art_is_chosen_only_from_the_ones_that_fit_the_space() {
        let mut level = Level::init(world::Generator::init(world::Dimension::Overworld, 99));
        level.world_map.create_chunk(0, 0);
        level
            .world_map
            .set_block_with_notify(BlockPos::new(8, 2, 8), world::Block::STONE);

        let mut rand = JavaRandom::new(1);
        for _ in 0..40 {
            let hung = Painting::pick_art([8, 2, 8], 0, &level.world_map, &[], &mut rand).unwrap();
            let size = hung.art.info();
            assert_eq!(16, size.size_x);
            assert_eq!(16, size.size_y);
        }
    }
}
