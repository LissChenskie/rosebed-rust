//! PORT-STUB: local stand-in for `src/game/` covering exactly what
//! `Session.zig` touches.
//!
//! The game layer is not ported yet. Types, names and the logic the session's
//! tests exercise are extracted from the Zig sources; everything else is a
//! reduced stand-in marked with `PORT-STUB:` comments.

use std::cell::RefCell;
use std::rc::Rc;

use rosebed_core::math::Vec3;

use super::world::{self, Block, BlockPos, Id, JavaRandom, Side, Stack, World};

// ---------------------------------------------------------------------------
// Entities
// ---------------------------------------------------------------------------

pub type EntityId = u32;
pub const NO_ID: EntityId = 0;

#[derive(Clone, Debug)]
pub struct Entity {
    pub id: EntityId,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub motion: Vec3,
    pub on_ground: bool,
    pub sneaking: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub width: f64,
    pub height: f64,
    pub step_height: f64,
}

impl Entity {
    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            id: NO_ID,
            position,
            prev_position: position,
            motion: Vec3::ZERO,
            on_ground: false,
            sneaking: false,
            yaw: 0.0,
            pitch: 0.0,
            width,
            height,
            step_height: 0.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

pub type PlayerRef = Rc<RefCell<Player>>;

pub const EYE_HEIGHT: f64 = 1.62;

#[derive(Clone, PartialEq, Eq)]
pub enum PortalStep {
    None,
    Trigger,
    Travel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepStatus {
    Ok,
    NotPossibleHere,
    NotPossibleNow,
    TooFarAway,
    OtherProblem,
}

pub struct Player {
    pub base: Entity,
    pub riding: EntityId,
    pub yaw: f32,
    pub pitch: f32,
    pub health: i32,
    pub prev_health: i32,
    pub name: String,
    pub spawn_point: Option<[i32; 3]>,
    pub sleeping: bool,
    pub sleep_timer: i32,
    pub bed: Option<[i32; 3]>,
    pub wake_pending: bool,
    pub hurt_time: i32,
    pub max_hurt_time: i32,
    pub death_time: i32,
    pub inventory: Inventory,
    pub fall_distance: f32,
    pub in_portal: bool,
    pub time_in_portal: f32,
    pub prev_time_in_portal: f32,
    pub time_until_portal: i32,
    pub ticks_existed: i32,
    pub fire: i32,
    pub hurt_resistance: i32,
    pub last_damage: i32,
    pub damage_taken: i32,
    pub damage_remainder: i32,
}

impl Player {
    pub const EYE_HEIGHT: f64 = EYE_HEIGHT;
    pub const MAX_HEALTH: i32 = 20;
    pub const WIDTH: f64 = 0.6;
    pub const HEIGHT: f64 = 1.8;
    pub const PORTAL_COOLDOWN: i32 = 20;
    pub const PORTAL_FADE_IN: f32 = 0.0125;
    pub const PORTAL_FADE_OUT: f32 = 0.05;
    pub const HURT_RESISTANCE_TICKS: i32 = 20;
    pub const HURT_ANIMATION_TICKS: i32 = 10;

    pub fn spawn(position: Vec3) -> Player {
        let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
        base.step_height = 0.5;
        Player {
            base,
            riding: NO_ID,
            yaw: 0.0,
            pitch: 0.0,
            health: 20,
            prev_health: 20,
            name: String::new(),
            spawn_point: None,
            sleeping: false,
            sleep_timer: 0,
            bed: None,
            wake_pending: false,
            hurt_time: 0,
            max_hurt_time: 0,
            death_time: 0,
            inventory: Inventory::default(),
            fall_distance: 0.0,
            in_portal: false,
            time_in_portal: 0.0,
            prev_time_in_portal: 0.0,
            time_until_portal: Self::PORTAL_COOLDOWN,
            ticks_existed: 0,
            fire: 0,
            hurt_resistance: 0,
            last_damage: 0,
            damage_taken: 0,
            damage_remainder: 0,
        }
    }

    pub fn eye_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + EYE_HEIGHT,
            self.base.position.z,
        )
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0
    }

    pub fn heal(&mut self, amount: i32) {
        if self.health <= 0 {
            return;
        }
        self.health = (self.health + amount).min(Self::MAX_HEALTH);
        self.hurt_resistance = Self::HURT_RESISTANCE_TICKS / 2;
    }

    pub fn hurt_from(&mut self, world_map: &World, amount: i32, source: Vec3) {
        let _ = (world_map, source);
        // PORT-STUB: armour, knockback and the hurt sound need the unported
        // physics/audio layers; the health bookkeeping is kept.
        self.health = (self.health - amount).max(0);
        self.hurt_time = Self::HURT_ANIMATION_TICKS;
        self.max_hurt_time = Self::HURT_ANIMATION_TICKS;
        self.last_damage = amount;
        self.damage_taken += amount;
    }

    pub fn respawn(&mut self, position: Vec3) {
        let id = self.base.id;
        self.base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
        self.base.id = id;
        self.base.step_height = 0.5;
        self.health = 20;
        self.prev_health = 20;
        self.fall_distance = 0.0;
        self.hurt_resistance = 0;
        self.hurt_time = 0;
        self.max_hurt_time = 0;
        self.death_time = 0;
        self.last_damage = 0;
        self.damage_remainder = 0;
        self.sleeping = false;
        self.sleep_timer = 0;
        self.bed = None;
        self.wake_pending = false;
    }

    pub fn tick_environment(&mut self, world_map: &World, dy: f64) {
        let _ = (world_map, dy);
        // PORT-STUB: drowning, fire, cactus and fall damage need physics.
        self.ticks_existed += 1;
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.hurt_resistance > 0 {
            self.hurt_resistance -= 1;
        }
    }

    pub fn tick_portal(&mut self) -> PortalStep {
        self.prev_time_in_portal = self.time_in_portal;

        let mut step = PortalStep::None;
        if self.in_portal {
            if self.time_in_portal == 0.0 {
                step = PortalStep::Trigger;
            }
            self.time_in_portal += Self::PORTAL_FADE_IN;
            if self.time_in_portal >= 1.0 {
                self.time_in_portal = 1.0;
                self.time_until_portal = Self::PORTAL_COOLDOWN;
                step = PortalStep::Travel;
            }
            self.in_portal = false;
        } else {
            if self.time_in_portal > 0.0 {
                self.time_in_portal -= Self::PORTAL_FADE_OUT;
            }
            if self.time_in_portal < 0.0 {
                self.time_in_portal = 0.0;
            }
        }

        if self.time_until_portal > 0 {
            self.time_until_portal -= 1;
        }
        step
    }

    pub fn tick_sleep(&mut self) {
        if self.sleeping {
            self.sleep_timer += 1;
            if self.sleep_timer > 100 {
                self.sleep_timer = 100;
            }
            return;
        }
        if self.sleep_timer > 0 {
            self.sleep_timer += 1;
            if self.sleep_timer >= 110 {
                self.sleep_timer = 0;
            }
        }
    }

    pub fn tick_sleep_wake(&mut self, world_map: &mut World) -> bool {
        if !self.sleeping {
            return false;
        }

        if self.wake_pending {
            self.wake_pending = false;
            self.wake_up(world_map, true, false);
        } else if !self.is_in_bed(world_map) {
            self.wake_up(world_map, true, false);
        } else if world_map.is_daytime() {
            self.wake_up(world_map, false, true);
        } else {
            return false;
        }
        true
    }

    pub fn is_in_bed(&self, world_map: &World) -> bool {
        let Some(spot) = self.bed else { return false };
        world_map.get_block(BlockPos::new(spot[0], spot[1], spot[2])) == Block::BED
    }

    pub fn wake_up(&mut self, world_map: &mut World, immediately: bool, set_spawn: bool) {
        self.base.width = Self::WIDTH;
        self.base.height = Self::HEIGHT;

        if let Some(spot) = self.bed {
            let at = BlockPos::new(spot[0], spot[1], spot[2]);
            if world_map.get_block(at) == Block::BED {
                world::block_update::set_bed_occupied(world_map, at, false);
                let stand = world::block_update::bed_respawn_spot(world_map, at, 0)
                    .unwrap_or([spot[0], spot[1] + 1, spot[2]]);
                self.base.position = Vec3::new(stand[0] as f64 + 0.5, stand[1] as f64 + 0.1, stand[2] as f64 + 0.5);
                self.base.prev_position = self.base.position;
            }
        }

        self.sleeping = false;
        self.sleep_timer = if immediately { 0 } else { 100 };
        if set_spawn {
            self.spawn_point = self.bed;
        }
    }

    pub fn sleep_in_bed_at(&mut self, world_map: &World, dimension: world::Dimension, pos: BlockPos) -> SleepStatus {
        if self.sleeping || self.is_dead() {
            return SleepStatus::OtherProblem;
        }
        if dimension == world::Dimension::Nether {
            return SleepStatus::NotPossibleHere;
        }
        if world_map.is_daytime() {
            return SleepStatus::NotPossibleNow;
        }
        if (self.base.position.x - pos.x as f64).abs() > 3.0 {
            return SleepStatus::TooFarAway;
        }
        if (self.base.position.y + EYE_HEIGHT - pos.y as f64).abs() > 2.0 {
            return SleepStatus::TooFarAway;
        }
        if (self.base.position.z - pos.z as f64).abs() > 3.0 {
            return SleepStatus::TooFarAway;
        }

        self.lay_in_bed(world_map, pos);
        SleepStatus::Ok
    }

    pub fn lay_in_bed(&mut self, world_map: &World, pos: BlockPos) {
        self.base.width = 0.2;
        self.base.height = 0.2;

        let mut toward_x = 0.5;
        let mut toward_z = 0.5;
        if world_map.get_chunk(pos.x >> 4, pos.z >> 4).is_some() {
            let facing = world_map.get_block_metadata(pos) & 3;
            match facing {
                0 => toward_z = 0.9,
                1 => toward_x = 0.1,
                2 => toward_z = 0.1,
                3 => toward_x = 0.9,
                _ => {}
            }
        }

        self.base.position = Vec3::new(
            pos.x as f64 + toward_x,
            pos.y as f64 + 15.0 / 16.0 - 0.2,
            pos.z as f64 + toward_z,
        );
        self.base.prev_position = self.base.position;
        self.sleeping = true;
        self.sleep_timer = 0;
        self.bed = Some([pos.x, pos.y, pos.z]);
        self.base.motion = Vec3::ZERO;
    }
}

// ---------------------------------------------------------------------------
// Inventory
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorSlot {
    Helmet = 0,
    Chestplate = 1,
    Leggings = 2,
    Boots = 3,
}

impl ArmorSlot {
    pub fn from_index(index: usize) -> ArmorSlot {
        match index {
            0 => ArmorSlot::Helmet,
            1 => ArmorSlot::Chestplate,
            2 => ArmorSlot::Leggings,
            _ => ArmorSlot::Boots,
        }
    }
}

#[derive(Clone)]
pub struct Inventory {
    pub slots: [Option<Stack>; Inventory::SIZE],
    pub armor: [Option<Stack>; Inventory::ARMOR_SIZE],
    pub selected: u8,
}

impl Default for Inventory {
    fn default() -> Inventory {
        Inventory {
            slots: [None; Inventory::SIZE],
            armor: [None; Inventory::ARMOR_SIZE],
            selected: 0,
        }
    }
}

impl Inventory {
    pub const MAX_STACK_SIZE: u8 = 64;
    pub const HOTBAR_SIZE: u8 = 9;
    pub const SIZE: usize = 36;
    pub const ARMOR_SIZE: usize = 4;

    pub fn selected_stack(&self) -> Option<Stack> {
        self.slots[self.selected as usize]
    }

    pub fn fits_armor_slot(stack: Stack, slot: ArmorSlot) -> bool {
        match stack.id {
            Id::Block(id) => id == Block::PUMPKIN && slot == ArmorSlot::Helmet,
            Id::Item(id) => armor_of(id).is_some_and(|worn| worn == slot),
        }
    }

    pub fn consume_item(&mut self, id: Id) -> bool {
        for slot in &mut self.slots {
            let Some(stack) = slot else { continue };
            if stack.id != id {
                continue;
            }
            if stack.count <= 1 {
                *slot = None;
            } else if let Some(stack) = slot {
                stack.count -= 1;
            }
            return true;
        }
        false
    }

    pub fn add_stack(&mut self, stack: Stack) -> u8 {
        let mut remaining = stack.count;
        let limit = stack.id.max_stack_size();
        while remaining > 0 {
            let slot_index = self
                .matching_slot(stack.id, stack.meta, limit)
                .or_else(|| self.first_empty_slot());
            let Some(slot_index) = slot_index else { break };
            let slot = &mut self.slots[slot_index];
            let existing = slot.map(|s| s.count).unwrap_or(0);
            let room = limit - existing;
            let added = room.min(remaining);
            *slot = Some(Stack {
                id: stack.id,
                count: existing + added,
                meta: stack.meta,
            });
            remaining -= added;
        }
        remaining
    }

    fn first_empty_slot(&self) -> Option<usize> {
        self.slots.iter().position(|slot| slot.is_none())
    }

    fn matching_slot(&self, id: Id, meta: u16, limit: u8) -> Option<usize> {
        self.slots.iter().position(|slot| {
            slot.is_some_and(|s| s.id == id && s.meta == meta && s.count < limit)
        })
    }
}

fn armor_of(id: world::Item) -> Option<ArmorSlot> {
    let raw = id.raw();
    if !(298..=317).contains(&raw) {
        return None;
    }
    Some(match (raw - 298) % 4 {
        0 => ArmorSlot::Helmet,
        1 => ArmorSlot::Chestplate,
        2 => ArmorSlot::Leggings,
        _ => ArmorSlot::Boots,
    })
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
pub const PLAYER_SLOT_COUNT: usize = Inventory::SIZE;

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
        let mut index = Inventory::HOTBAR_SIZE as usize;
        while index < Inventory::SIZE {
            self.add(Slot {
                stack: Some(&mut inventory.slots[index] as *mut _),
                ..Slot::default()
            });
            index += 1;
        }
        index = 0;
        while index < Inventory::HOTBAR_SIZE as usize {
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
        self.count - Inventory::HOTBAR_SIZE as usize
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
        if result.id != Id::Item(world::Item::MAP) {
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

pub mod crafting {
    use super::*;

    /// PORT-STUB: the recipe book is not ported; no recipe ever matches.
    pub fn find_match(grid: &[Option<Stack>], side: u8) -> Option<Stack> {
        let _ = (grid, side);
        None
    }

    pub fn consume(grid: &mut [Option<Stack>]) {
        for slot in grid {
            if let Some(stack) = slot {
                stack.count = stack.count.saturating_sub(1);
                if stack.count == 0 {
                    *slot = None;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

pub mod commands {

    pub const NO_SKY_LINE: &str = "There is no sky here to change.";
    pub const SET_WEATHER_LINE: &str = "Set the weather to {s}";

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Sky {
        Clear,
        Rain,
        Thunder,
    }

    impl Sky {
        pub fn tag_name(self) -> &'static str {
            match self {
                Sky::Clear => "clear",
                Sky::Rain => "rain",
                Sky::Thunder => "thunder",
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Weather {
        pub sky: Sky,
        pub duration: Option<i32>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Result {
        Nothing,
        Unknown,
        Weather(Weather),
    }

    /// PORT-STUB: only the `/weather` verb is parsed; the rest of the command
    /// table is not ported.
    pub fn parse(line: &str) -> Result {
        let Some(rest) = line.strip_prefix('/') else {
            return Result::Nothing;
        };
        let mut words = rest.split(' ').filter(|word| !word.is_empty());
        let Some(verb) = words.next() else {
            return Result::Nothing;
        };
        if verb != "weather" {
            return Result::Unknown;
        }
        let sky = match words.next() {
            Some("clear") => Sky::Clear,
            Some("rain") => Sky::Rain,
            Some("thunder") => Sky::Thunder,
            _ => return Result::Nothing,
        };
        let duration = words.next().and_then(|text| text.parse::<i32>().ok());
        Result::Weather(Weather { sky, duration })
    }

    pub fn apply_weather(weather: &mut rosebed_core::world::weather::Weather, asked: Weather) {
        weather.raining = asked.sky != Sky::Clear;
        weather.thundering = asked.sky == Sky::Thunder;
        weather.rain_time = asked.duration.unwrap_or(0);
        weather.thunder_time = asked.duration.unwrap_or(0);
    }
}

// ---------------------------------------------------------------------------
// Stats
// ---------------------------------------------------------------------------

pub mod stats {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum General {
        StartGame,
        CreateWorld,
        LoadWorld,
        JoinMultiplayer,
        LeaveGame,
        MinutesPlayed,
        DistanceWalked,
        DistanceSwum,
        DistanceFallen,
        DistanceClimbed,
        DistanceFlown,
        DistanceDove,
        DistanceByMinecart,
        DistanceByBoat,
        DistanceByPig,
        Jump,
        Drop,
        DamageDealt,
        DamageTaken,
        Deaths,
        MobKills,
        PlayerKills,
        FishCaught,
    }

    impl General {
        pub fn stat_id(self) -> u32 {
            match self {
                General::StartGame => 1000,
                General::CreateWorld => 1001,
                General::LoadWorld => 1002,
                General::JoinMultiplayer => 1003,
                General::LeaveGame => 1004,
                General::MinutesPlayed => 1100,
                General::DistanceWalked => 2000,
                General::DistanceSwum => 2001,
                General::DistanceFallen => 2002,
                General::DistanceClimbed => 2003,
                General::DistanceFlown => 2004,
                General::DistanceDove => 2005,
                General::DistanceByMinecart => 2006,
                General::DistanceByBoat => 2007,
                General::DistanceByPig => 2008,
                General::Jump => 2010,
                General::Drop => 2011,
                General::DamageDealt => 2020,
                General::DamageTaken => 2021,
                General::Deaths => 2022,
                General::MobKills => 2023,
                General::PlayerKills => 2024,
                General::FishCaught => 2025,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Key {
        General(General),
        Mined(Id),
        Crafted(Id),
        Used(Id),
        Depleted(Id),
    }

    const THING_STAT_BASE: u32 = 16777216;
    const THING_STAT_STRIDE: u32 = 65536;

    pub fn id_number(id: Id) -> u16 {
        match id {
            Id::Block(block) => block.0 as u16,
            Id::Item(item) => item.0,
        }
    }

    pub fn stat_id(stat: Key) -> u32 {
        match stat {
            Key::General(general) => general.stat_id(),
            Key::Mined(id) => THING_STAT_BASE + id_number(id) as u32,
            Key::Crafted(id) => THING_STAT_BASE + THING_STAT_STRIDE + id_number(id) as u32,
            Key::Used(id) => THING_STAT_BASE + 2 * THING_STAT_STRIDE + id_number(id) as u32,
            Key::Depleted(id) => THING_STAT_BASE + 3 * THING_STAT_STRIDE + id_number(id) as u32,
        }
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
    use super::*;
    use rosebed_net::packet::{MetadataValue, Watched};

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

    #[derive(Clone, Copy)]
    pub struct Type {
        pub name: &'static str,
        pub wire_id: Option<u8>,
    }

    pub fn get(id: Id) -> Type {
        match id {
            PIG => Type { name: "Pig", wire_id: Some(90) },
            SHEEP => Type { name: "Sheep", wire_id: Some(91) },
            COW => Type { name: "Cow", wire_id: Some(92) },
            CHICKEN => Type { name: "Chicken", wire_id: Some(93) },
            SLIME => Type { name: "Slime", wire_id: Some(55) },
            WOLF => Type { name: "Wolf", wire_id: Some(95) },
            GHAST => Type { name: "Ghast", wire_id: Some(56) },
            CREEPER => Type { name: "Creeper", wire_id: Some(50) },
            SKELETON => Type { name: "Skeleton", wire_id: Some(51) },
            SPIDER => Type { name: "Spider", wire_id: Some(52) },
            ZOMBIE => Type { name: "Zombie", wire_id: Some(54) },
            PIG_ZOMBIE => Type { name: "PigZombie", wire_id: Some(57) },
            SQUID => Type { name: "Squid", wire_id: Some(94) },
            GIANT => Type { name: "Giant", wire_id: Some(53) },
            _ => Type { name: "", wire_id: None },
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
        if held == world::Item::STICK {
            return Some(WolfUse::Refused);
        }
        if held == world::Item::APPLE {
            return Some(WolfUse::Fed);
        }
        None
    }

    pub fn defend_owner(_entities: &mut Entities, _owner: &PlayerRef, _attacker: Attacker, _join: bool) {
        // PORT-STUB: wolf retaliation AI is not ported.
    }
}

#[derive(Clone, Default)]
pub struct Cow;

impl Cow {
    pub fn interact(held: world::Item) -> Option<world::Item> {
        if held == world::Item::BUCKET {
            return Some(world::Item::BUCKET_MILK);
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
        world::Item::EGG => Some(ThrownKind::Egg),
        world::Item::SNOWBALL => Some(ThrownKind::Snowball),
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

#[derive(Clone)]
pub struct FishHook {
    pub base: Entity,
}

#[derive(Clone)]
pub struct Painting {
    pub base: Entity,
    pub art: Art,
    pub direction: i32,
    pub tile: [i32; 3],
}

#[derive(Clone, Copy)]
pub struct Art(pub u8);

impl Art {
    pub const KEBAB: Art = Art(0);
    pub const AZTEC: Art = Art(1);

    pub fn info(self) -> ArtInfo {
        match self.0 {
            0 => ArtInfo {
                title: "Kebab",
                size_x: 16,
                size_y: 16,
            },
            1 => ArtInfo {
                title: "Aztec",
                size_x: 16,
                size_y: 16,
            },
            _ => ArtInfo {
                title: "Kebab",
                size_x: 16,
                size_y: 16,
            },
        }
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

    pub fn pick_art(
        tile: [i32; 3],
        direction: i32,
        world_map: &World,
        others: &[Painting],
        rand: &mut JavaRandom,
    ) -> Option<Painting> {
        let _ = (world_map, others);
        // PORT-STUB: only Kebab is offered; the fit rules are not ported.
        let art = Art::KEBAB;
        let _ = rand.next_int_bound(1);
        let mut base = Entity::init(
            Vec3::new(tile[0] as f64 + 0.5, tile[1] as f64 + 0.5, tile[2] as f64 + 0.5),
            0.5,
            0.5,
        );
        base.yaw = 0.0;
        Some(Painting {
            base,
            art,
            direction,
            tile,
        })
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

    pub fn reel_hook(&mut self, player: &Player, rand: &mut JavaRandom) -> Option<u8> {
        let _ = (player, rand);
        // PORT-STUB: fishing is not ported; nothing is ever hooked.
        None
    }

    pub fn cast_hook(&mut self, player: &Player, rand: &mut JavaRandom) {
        let _ = (player, rand);
        // PORT-STUB: fishing is not ported.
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
        // PORT-STUB: particle effects are not ported.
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
            height: Player::HEIGHT,
            held: None,
            name: player.name.clone(),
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

#[derive(Clone)]
pub struct PlayerView {
    pub id: EntityId,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
    pub height: f64,
    pub held: Option<world::Item>,
    pub name: String,
}

#[derive(Clone, Copy)]
pub struct Players<'a> {
    pub views: &'a [PlayerView],
}

// ---------------------------------------------------------------------------
// Level
// ---------------------------------------------------------------------------

pub struct Occupant {
    pub player: PlayerRef,
    pub active: bool,
}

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
        // PORT-STUB: entity probes and the entity IO hooks of the world layer.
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
        Players { views: &self.views }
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
        // PORT-STUB: the full level tick (entity ticking, world updates,
        // mob spawning) is not ported. Views are refreshed like the original.
        self.world_map.time += 1;
        self.refresh_views();
    }
}

// ---------------------------------------------------------------------------
// Ray casting
// ---------------------------------------------------------------------------

pub mod raycast {
    use super::*;

    /// PORT-STUB: collision ray casting needs the unported physics layer; an
    /// unobstructed path is reported.
    pub fn cast_collision(
        world_map: &World,
        from: Vec3,
        direction: Vec3,
        reach: f64,
    ) -> Option<Vec3> {
        let _ = (world_map, from, direction, reach);
        None
    }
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
        // PORT-STUB: the explosion engine is not ported; the bed is cleared.
        level
            .world_map
            .set_block_with_notify(BlockPos::new(pillow[0], pillow[1], pillow[2]), Block::AIR);
    }
}
