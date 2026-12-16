//! Port of `src/game/stats.zig`: the statistic keys, the per-player counter
//! map and the sorting/formatting helpers the stats screens use.
//!
//! The Zig original threads a `std.mem.Allocator` through `Stats.add`,
//! `Stats.award`, `collectRows` and friends. Rust collections own their
//! storage, so those parameters disappear and the `!void`/`!bool` error unions
//! (which only ever carried `OutOfMemory`) become plain returns.

#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------------------
// PORT-STUB: `world`, `achievements` and `crafting`
// ---------------------------------------------------------------------------
//
// `stats.zig` imports the whole `world` package plus `achievements.zig` and
// `crafting.zig`. Those ports are being written in parallel in other crates,
// so this crate keeps the smallest local stand-ins:
//
// - [`world`]: `Block`/`Item` as their backing integers (both Zig enums have a
//   catch-all `_` arm, so a newtype is the faithful shape), the `Id` union and
//   the display names `tracksMining`/`displayName` read.
// - [`achievements`]: the 16 `Id`s, their declaration order (stat ids) and
//   the parent links `canUnlock` walks.
// - [`crafting`]: the craftable-output predicate, seeded with the recipes the
//   carried-over tests exercise.
//
// Replace them with the real ports once they are integrated.

pub mod world {
    //! PORT-STUB: minimal stand-in for `src/world/root.zig` - only
    //! `block.zig`'s `Block`, `Item` and the `Id` union, reduced to what
    //! `stats.zig` touches: backing integers and display names.

    /// PORT-STUB: `block.zig`'s `Block` (`enum(u8)` with a catch-all `_`).
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub struct Block(u8);

    impl Block {
        pub const air: Block = Block(0);
        pub const stone: Block = Block(1);
        pub const grass: Block = Block(2);
        pub const dirt: Block = Block(3);
        pub const cobblestone: Block = Block(4);
        pub const planks: Block = Block(5);
        pub const bedrock: Block = Block(7);
        pub const flowing_water: Block = Block(8);
        pub const stationary_water: Block = Block(9);
        pub const flowing_lava: Block = Block(10);
        pub const stationary_lava: Block = Block(11);
        pub const leaves: Block = Block(18);
        pub const mushroom_brown: Block = Block(39);
        pub const mushroom_red: Block = Block(40);
        pub const mob_spawner: Block = Block(52);
        pub const door_wood: Block = Block(64);
        pub const door_iron: Block = Block(71);
        pub const reed: Block = Block(83);
        pub const pumpkin: Block = Block(86);
        pub const jack_o_lantern: Block = Block(91);
        pub const trapdoor: Block = Block(96);

        pub const fn from_backing_int(value: u8) -> Block {
            Block(value)
        }

        pub const fn backing_int(self) -> u8 {
            self.0
        }

        /// PORT-STUB: `Block.displayName` from `block.zig`, limited to the
        /// vanilla name switch (metadata-dependent wool/slab names included).
        /// Blocks without a vanilla name return `""`, exactly like the Zig
        /// `vanillaName` default arm.
        pub fn display_name(self, metadata: u8) -> &'static str {
            match self.0 {
                1 => "Stone",
                2 => "Grass",
                3 => "Dirt",
                4 => "Cobblestone",
                5 => "Wooden Planks",
                6 => "Sapling",
                7 => "Bedrock",
                8 | 9 => "Water",
                10 | 11 => "Lava",
                12 => "Sand",
                13 => "Gravel",
                14 => "Gold Ore",
                15 => "Iron Ore",
                16 => "Coal Ore",
                17 => "Wood",
                18 => "Leaves",
                19 => "Sponge",
                20 => "Glass",
                21 => "Lapis Lazuli Ore",
                22 => "Lapis Lazuli Block",
                23 => "Dispenser",
                24 => "Sandstone",
                25 => "Note Block",
                26 => "Bed",
                27 => "Powered Rail",
                28 => "Detector Rail",
                30 => "Cobweb",
                35 => wool_names[usize::from(15 - (metadata & 15))],
                37 => "Flower",
                38 => "Rose",
                39 | 40 => "Mushroom",
                41 => "Block of Gold",
                42 => "Block of Iron",
                43 | 44 => slab_name(metadata),
                45 => "Bricks",
                46 => "TNT",
                47 => "Bookshelf",
                48 => "Moss Stone",
                49 => "Obsidian",
                50 => "Torch",
                51 => "Fire",
                52 => "Monster Spawner",
                53 => "Wooden Stairs",
                54 => "Chest",
                55 => "Redstone Dust",
                56 => "Diamond Ore",
                57 => "Block of Diamond",
                58 => "Crafting Table",
                59 => "Crops",
                60 => "Farmland",
                61 | 62 => "Furnace",
                63 => "Sign",
                64 => "Wooden Door",
                65 => "Ladder",
                66 => "Rail",
                67 => "Stone Stairs",
                68 => "Sign",
                69 => "Lever",
                70 | 72 => "Pressure Plate",
                71 => "Iron Door",
                73 | 74 => "Redstone Ore",
                75 | 76 => "Redstone Torch",
                77 => "Button",
                78 => "Snow",
                79 => "Ice",
                80 => "Snow",
                81 => "Cactus",
                82 => "Clay",
                83 => "Sugar cane",
                84 => "Jukebox",
                85 => "Fence",
                86 => "Pumpkin",
                87 => "Netherrack",
                88 => "Soul Sand",
                89 => "Glowstone",
                90 => "Portal",
                91 => "Jack 'o' Lantern",
                92 => "Cake",
                93 | 94 => "Redstone Repeater",
                95 => "Locked chest",
                96 => "Trapdoor",
                _ => "",
            }
        }
    }

    const wool_names: [&str; 16] = [
        "Black Wool",
        "Red Wool",
        "Green Wool",
        "Brown Wool",
        "Blue Wool",
        "Purple Wool",
        "Cyan Wool",
        "Light Gray Wool",
        "Gray Wool",
        "Pink Wool",
        "Lime Wool",
        "Yellow Wool",
        "Light Blue Wool",
        "Magenta Wool",
        "Orange Wool",
        "Wool",
    ];

    fn slab_name(metadata: u8) -> &'static str {
        match metadata {
            1 => "Sandstone Slab",
            2 => "Wooden Slab",
            _ => "Stone Slab",
        }
    }

    /// PORT-STUB: `item.zig`'s `Item` (`enum(u16)` with a catch-all `_`).
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub struct Item(u16);

    impl Item {
        pub const diamond: Item = Item(264);
        pub const stick: Item = Item(280);

        pub const fn from_backing_int(value: u16) -> Item {
            Item(value)
        }

        pub const fn backing_int(self) -> u16 {
            self.0
        }

        /// PORT-STUB: `Item.displayName` from `item.zig`. Only the items this
        /// crate's tests name have a local name; everything else is `""`.
        pub fn display_name(self, metadata: u16) -> &'static str {
            match self.0 {
                264 => "Diamond",
                280 => "Stick",
                _ => {
                    let _ = metadata;
                    ""
                }
            }
        }

        /// PORT-STUB: `Item.isDamageable` (`maxDamage() > 0`). For vanilla
        /// items that is true exactly for the tools, the armour, shears,
        /// flint and steel and the fishing rod; custom registry entries are
        /// not modelled.
        pub fn is_damageable(self) -> bool {
            matches!(
                self.0,
                256..=258 // iron shovel/pickaxe/axe
                    | 259 // flint and steel
                    | 267..=279 // swords/shovels/pickaxes/axes, iron through diamond
                    | 283..=286 // golden sword/shovel/pickaxe/axe
                    | 290..=294 // hoes
                    | 298..=317 // armour
                    | 346 // fishing rod
                    | 359 // shears
            )
        }
    }

    /// PORT-STUB: `block.zig`'s `Id` union of a block or an item id.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub enum Id {
        Block(Block),
        Item(Item),
    }
}

pub mod achievements {
    //! PORT-STUB: minimal stand-in for `src/game/achievements.zig`. Only the
    //! `Id` enum, its declaration order (stat ids start at `stat_base`) and the
    //! parent links `Stats.canUnlock` walks are modelled.

    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub enum Id {
        OpenInventory,
        MineWood,
        BuildWorkBench,
        BuildPickaxe,
        BuildFurnace,
        AcquireIron,
        BuildHoe,
        MakeBread,
        BakeCake,
        BuildBetterPickaxe,
        CookFish,
        OnARail,
        BuildSword,
        KillEnemy,
        KillCow,
        FlyPig,
    }

    impl Id {
        pub const ALL: [Id; 16] = [
            Id::OpenInventory,
            Id::MineWood,
            Id::BuildWorkBench,
            Id::BuildPickaxe,
            Id::BuildFurnace,
            Id::AcquireIron,
            Id::BuildHoe,
            Id::MakeBread,
            Id::BakeCake,
            Id::BuildBetterPickaxe,
            Id::CookFish,
            Id::OnARail,
            Id::BuildSword,
            Id::KillEnemy,
            Id::KillCow,
            Id::FlyPig,
        ];

        pub fn index(self) -> usize {
            self as usize
        }

        /// PORT-STUB: the `parent` field of `achievements.zig`'s `Def`; the
        /// rest of the definition (key, title, description, icon, ...) is not
        /// needed here.
        pub fn def(self) -> Def {
            Def {
                parent: match self {
                    Id::OpenInventory => None,
                    Id::MineWood => Some(Id::OpenInventory),
                    Id::BuildWorkBench => Some(Id::MineWood),
                    Id::BuildPickaxe => Some(Id::BuildWorkBench),
                    Id::BuildFurnace => Some(Id::BuildPickaxe),
                    Id::AcquireIron => Some(Id::BuildFurnace),
                    Id::BuildHoe => Some(Id::BuildWorkBench),
                    Id::MakeBread => Some(Id::BuildHoe),
                    Id::BakeCake => Some(Id::BuildHoe),
                    Id::BuildBetterPickaxe => Some(Id::BuildPickaxe),
                    Id::CookFish => Some(Id::BuildFurnace),
                    Id::OnARail => Some(Id::AcquireIron),
                    Id::BuildSword => Some(Id::BuildWorkBench),
                    Id::KillEnemy => Some(Id::BuildSword),
                    Id::KillCow => Some(Id::BuildSword),
                    Id::FlyPig => Some(Id::KillCow),
                },
            }
        }

        pub fn stat_id(self) -> u32 {
            stat_base + self.index() as u32
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Def {
        pub parent: Option<Id>,
    }

    pub const stat_base: u32 = 5242880;

    pub fn from_stat_id(id: u32) -> Option<Id> {
        if id < stat_base {
            return None;
        }
        let offset = id - stat_base;
        Id::ALL.get(offset as usize).copied()
    }
}

pub mod crafting {
    //! PORT-STUB: minimal stand-in for `src/game/crafting.zig`. Only the
    //! craftable-output predicate is modelled, and only for the outputs the
    //! carried-over tests use.

    use super::world;

    pub fn is_craftable(id: world::Id) -> bool {
        match id {
            world::Id::Block(block) => block == world::Block::planks,
            world::Id::Item(item) => item == world::Item::stick,
        }
    }
}

// ---------------------------------------------------------------------------
// Keys
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Count,
    Time,
    Distance,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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
    pub const ALL: [General; 23] = [
        General::StartGame,
        General::CreateWorld,
        General::LoadWorld,
        General::JoinMultiplayer,
        General::LeaveGame,
        General::MinutesPlayed,
        General::DistanceWalked,
        General::DistanceSwum,
        General::DistanceFallen,
        General::DistanceClimbed,
        General::DistanceFlown,
        General::DistanceDove,
        General::DistanceByMinecart,
        General::DistanceByBoat,
        General::DistanceByPig,
        General::Jump,
        General::Drop,
        General::DamageDealt,
        General::DamageTaken,
        General::Deaths,
        General::MobKills,
        General::PlayerKills,
        General::FishCaught,
    ];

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

    pub fn label(self) -> &'static str {
        match self {
            General::StartGame => "Times played",
            General::CreateWorld => "Worlds played",
            General::LoadWorld => "Saves loaded",
            General::JoinMultiplayer => "Multiplayer joins",
            General::LeaveGame => "Games quit",
            General::MinutesPlayed => "Minutes Played",
            General::DistanceWalked => "Distance Walked",
            General::DistanceSwum => "Distance Swum",
            General::DistanceFallen => "Distance Fallen",
            General::DistanceClimbed => "Distance Climbed",
            General::DistanceFlown => "Distance Flown",
            General::DistanceDove => "Distance Dove",
            General::DistanceByMinecart => "Distance by Minecart",
            General::DistanceByBoat => "Distance by Boat",
            General::DistanceByPig => "Distance by Pig",
            General::Jump => "Jumps",
            General::Drop => "Items Dropped",
            General::DamageDealt => "Damage Dealt",
            General::DamageTaken => "Damage Taken",
            General::Deaths => "Number of Deaths",
            General::MobKills => "Mob Kills",
            General::PlayerKills => "Player Kills",
            General::FishCaught => "Fish Caught",
        }
    }

    pub fn unit(self) -> Unit {
        match self {
            General::MinutesPlayed => Unit::Time,
            General::DistanceWalked
            | General::DistanceSwum
            | General::DistanceFallen
            | General::DistanceClimbed
            | General::DistanceFlown
            | General::DistanceDove
            | General::DistanceByMinecart
            | General::DistanceByBoat
            | General::DistanceByPig => Unit::Distance,
            _ => Unit::Count,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Mined,
    Crafted,
    Used,
    Depleted,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    General(General),
    Achievement(achievements::Id),
    Mined(world::Id),
    Crafted(world::Id),
    Used(world::Id),
    Depleted(world::Id),
}

pub fn key(kind: Kind, id: world::Id) -> Key {
    match kind {
        Kind::Mined => Key::Mined(id),
        Kind::Crafted => Key::Crafted(id),
        Kind::Used => Key::Used(id),
        Kind::Depleted => Key::Depleted(id),
    }
}

const thing_stat_base: u32 = 16777216;
const thing_stat_stride: u32 = 65536;

pub fn id_number(id: world::Id) -> u16 {
    match id {
        world::Id::Block(block) => block.backing_int() as u16,
        world::Id::Item(item) => item.backing_int(),
    }
}

fn id_from_number(raw: u16) -> world::Id {
    if raw < 256 {
        return world::Id::Block(world::Block::from_backing_int(raw as u8));
    }
    world::Id::Item(world::Item::from_backing_int(raw))
}

pub fn stat_id(stat: Key) -> u32 {
    match stat {
        Key::General(general) => general.stat_id(),
        Key::Achievement(id) => id.stat_id(),
        Key::Mined(id) => thing_stat_base + id_number(id) as u32,
        Key::Crafted(id) => thing_stat_base + thing_stat_stride + id_number(id) as u32,
        Key::Used(id) => thing_stat_base + 2 * thing_stat_stride + id_number(id) as u32,
        Key::Depleted(id) => thing_stat_base + 3 * thing_stat_stride + id_number(id) as u32,
    }
}

pub fn key_from_stat_id(id: u32) -> Option<Key> {
    if let Some(achievement) = achievements::from_stat_id(id) {
        return Some(Key::Achievement(achievement));
    }
    if id < thing_stat_base {
        for general in General::ALL {
            if general.stat_id() == id {
                return Some(Key::General(general));
            }
        }
        return None;
    }

    let offset = id - thing_stat_base;
    let raw = offset % thing_stat_stride;
    let thing = id_from_number(raw as u16);
    match offset / thing_stat_stride {
        0 => {
            if raw < 256 {
                Some(Key::Mined(thing))
            } else {
                None
            }
        }
        1 => Some(Key::Crafted(thing)),
        2 => Some(Key::Used(thing)),
        3 => Some(Key::Depleted(thing)),
        _ => None,
    }
}

pub fn canonical(id: world::Id) -> world::Id {
    let block = match id {
        world::Id::Block(value) => value,
        world::Id::Item(_) => return id,
    };
    world::Id::Block(match block {
        world::Block::grass => world::Block::dirt,
        world::Block::mushroom_red => world::Block::mushroom_brown,
        world::Block::jack_o_lantern => world::Block::pumpkin,
        other => other,
    })
}

pub fn tracks_mining(id: world::Id) -> bool {
    let block = match id {
        world::Id::Block(value) => value,
        world::Id::Item(_) => return false,
    };
    match block {
        world::Block::air
        | world::Block::bedrock
        | world::Block::flowing_water
        | world::Block::stationary_water
        | world::Block::flowing_lava
        | world::Block::stationary_lava
        | world::Block::leaves
        | world::Block::mob_spawner
        | world::Block::reed
        | world::Block::door_wood
        | world::Block::door_iron
        | world::Block::trapdoor => false,
        other => !other.display_name(0).is_empty(),
    }
}

pub fn registered(stat: Key) -> bool {
    match stat {
        Key::General(_) | Key::Achievement(_) => true,
        Key::Mined(id) => tracks_mining(id),
        Key::Used(_) => true,
        Key::Crafted(id) => crafting::is_craftable(id),
        Key::Depleted(id) => match id {
            world::Id::Block(_) => false,
            world::Id::Item(value) => value.is_damageable(),
        },
    }
}

// ---------------------------------------------------------------------------
// The counter map
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Stats {
    pub counts: HashMap<Key, i32>,
    pub dirty: bool,
}

impl Stats {
    pub fn deinit(&mut self) {
        self.counts.clear();
    }

    pub fn get(&self, stat: Key) -> i32 {
        self.counts.get(&stat).copied().unwrap_or(0)
    }

    pub fn value(&self, stat: Key) -> Option<i32> {
        if !registered(stat) {
            return None;
        }
        Some(self.get(stat))
    }

    pub fn add(&mut self, stat: Key, amount: i32) {
        if amount == 0 {
            return;
        }
        let entry = self.counts.entry(stat).or_insert(0);
        *entry = entry.saturating_add(amount);
        self.dirty = true;
    }

    pub fn has_achievement(&self, id: achievements::Id) -> bool {
        self.get(Key::Achievement(id)) > 0
    }

    pub fn can_unlock(&self, id: achievements::Id) -> bool {
        let Some(parent) = id.def().parent else {
            return true;
        };
        self.has_achievement(parent)
    }

    pub fn award(&mut self, id: achievements::Id) -> bool {
        if !self.can_unlock(id) {
            return false;
        }
        let fresh = !self.has_achievement(id);
        self.add(Key::Achievement(id), 1);
        fresh
    }

    pub fn revoke(&mut self, id: achievements::Id) -> bool {
        if self.counts.remove(&Key::Achievement(id)).is_none() {
            return false;
        }
        self.dirty = true;
        true
    }

    pub fn mine(&mut self, block: world::Block) {
        let id = world::Id::Block(block);
        if !tracks_mining(id) {
            return;
        }
        self.add(Key::Mined(canonical(id)), 1);
    }

    /// `Stats.use` in the Zig original; `use` is a Rust keyword.
    pub fn use_item(&mut self, id: world::Id) {
        self.add(Key::Used(canonical(id)), 1);
    }

    pub fn craft(&mut self, id: world::Id, count: u8) {
        self.add(Key::Crafted(canonical(id)), i32::from(count));
    }

    pub fn deplete(&mut self, id: world::Id) {
        self.add(Key::Depleted(canonical(id)), 1);
    }
}

// ---------------------------------------------------------------------------
// Row collection and sorting
// ---------------------------------------------------------------------------

fn id_less(a: world::Id, b: world::Id) -> bool {
    id_number(a) < id_number(b)
}

fn row_less(stats: &Stats, kind: Kind, ascending: bool, a: world::Id, b: world::Id) -> bool {
    let left = stats.value(key(kind, a));
    let right = stats.value(key(kind, b));
    if left.is_some() || right.is_some() {
        match (left, right) {
            (None, _) => return false,
            (_, None) => return true,
            (Some(left), Some(right)) => {
                if left != right {
                    return if ascending { left < right } else { left > right };
                }
            }
        }
    }
    id_less(a, b)
}

pub fn sort_rows(rows: &mut [world::Id], stats: &Stats, kind: Option<Kind>, ascending: bool) {
    match kind {
        None => rows.sort_by_key(|id| id_number(*id)),
        Some(sort_kind) => rows.sort_by(|a, b| {
            if row_less(stats, sort_kind, ascending, *a, *b) {
                std::cmp::Ordering::Less
            } else if row_less(stats, sort_kind, ascending, *b, *a) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        }),
    }
}

fn collect_rows(stats: &Stats, want_blocks: bool) -> Vec<world::Id> {
    let mut rows: Vec<world::Id> = Vec::new();
    let mut seen: HashSet<world::Id> = HashSet::new();

    for (key, value) in &stats.counts {
        if *value <= 0 {
            continue;
        }
        let id = match key {
            Key::General(_) | Key::Achievement(_) => continue,
            Key::Mined(id) | Key::Crafted(id) | Key::Used(id) | Key::Depleted(id) => *id,
        };
        let is_block = matches!(id, world::Id::Block(_));
        if is_block != want_blocks {
            continue;
        }
        if want_blocks && !tracks_mining(id) {
            continue;
        }
        if !seen.insert(id) {
            continue;
        }
        rows.push(id);
    }

    rows.sort_by_key(|id| id_number(*id));
    rows
}

pub fn block_rows(stats: &Stats) -> Vec<world::Id> {
    collect_rows(stats, true)
}

pub fn item_rows(stats: &Stats) -> Vec<world::Id> {
    collect_rows(stats, false)
}

// ---------------------------------------------------------------------------
// Display formatting
// ---------------------------------------------------------------------------

fn append_grouped(buffer: &mut [u8], value: i64) -> &[u8] {
    let text = value.to_string();
    let text = text.as_bytes();
    let negative = text[0] == b'-';
    let body = if negative { &text[1..] } else { text };

    let mut written: usize = 0;
    if negative {
        if buffer.is_empty() {
            return &buffer[..0];
        }
        buffer[0] = b'-';
        written = 1;
    }
    for (index, digit) in body.iter().enumerate() {
        if index > 0 && (body.len() - index) % 3 == 0 {
            if written == buffer.len() {
                return &buffer[..written];
            }
            buffer[written] = b',';
            written += 1;
        }
        if written == buffer.len() {
            return &buffer[..written];
        }
        buffer[written] = *digit;
        written += 1;
    }
    &buffer[..written]
}

fn java_double(buffer: &mut [u8], value: f64) -> &[u8] {
    let text = value.to_string();
    let text = text.as_bytes();
    if text.len() > buffer.len() {
        return &buffer[..0];
    }
    buffer[..text.len()].copy_from_slice(text);
    if text.contains(&b'.') {
        return &buffer[..text.len()];
    }
    if text.len() + 2 > buffer.len() {
        return &buffer[..text.len()];
    }
    buffer[text.len()] = b'.';
    buffer[text.len() + 1] = b'0';
    &buffer[..text.len() + 2]
}

fn print_text<'a>(buffer: &'a mut [u8], text: &str) -> &'a [u8] {
    let bytes = text.as_bytes();
    if bytes.len() > buffer.len() {
        return &buffer[..0];
    }
    buffer[..bytes.len()].copy_from_slice(bytes);
    &buffer[..bytes.len()]
}

pub fn format_value(buffer: &mut [u8], unit: Unit, value: i32) -> &[u8] {
    match unit {
        Unit::Count => append_grouped(buffer, i64::from(value)),
        Unit::Time => {
            let seconds = f64::from(value) / 20.0;
            let minutes = seconds / 60.0;
            let hours = minutes / 60.0;
            let days = hours / 24.0;
            let years = days / 365.0;
            if years > 0.5 {
                return print_text(buffer, &format!("{years:.2} y"));
            }
            if days > 0.5 {
                return print_text(buffer, &format!("{days:.2} d"));
            }
            if hours > 0.5 {
                return print_text(buffer, &format!("{hours:.2} h"));
            }
            if minutes > 0.5 {
                return print_text(buffer, &format!("{minutes:.2} m"));
            }
            let mut number = [0u8; 32];
            let double = java_double(&mut number, seconds);
            let needed = double.len() + 2;
            if needed > buffer.len() {
                return &buffer[..0];
            }
            buffer[..double.len()].copy_from_slice(double);
            buffer[double.len()] = b' ';
            buffer[double.len() + 1] = b's';
            &buffer[..needed]
        }
        Unit::Distance => {
            let meters = f64::from(value) / 100.0;
            let kilometers = meters / 1000.0;
            if kilometers > 0.5 {
                return print_text(buffer, &format!("{kilometers:.2} km"));
            }
            if meters > 0.5 {
                return print_text(buffer, &format!("{meters:.2} m"));
            }
            print_text(buffer, &format!("{value} cm"))
        }
    }
}

pub fn display_name(id: world::Id) -> &'static str {
    match id {
        world::Id::Block(block) => block.display_name(0),
        world::Id::Item(item) => item.display_name(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stat_id_round_trips_back_to_its_key() {
        for general in General::ALL {
            let stat = Key::General(general);
            assert_eq!(stat, key_from_stat_id(stat_id(stat)).unwrap());
        }

        for id in achievements::Id::ALL {
            let stat = Key::Achievement(id);
            assert_eq!(stat, key_from_stat_id(stat_id(stat)).unwrap());
        }

        let cases = [
            Key::Mined(world::Id::Block(world::Block::cobblestone)),
            Key::Crafted(world::Id::Block(world::Block::planks)),
            Key::Used(world::Id::Item(world::Item::stick)),
            Key::Depleted(world::Id::Item(world::Item::diamond)),
        ];
        for stat in cases {
            assert_eq!(stat, key_from_stat_id(stat_id(stat)).unwrap());
        }

        assert_eq!(None, key_from_stat_id(1234));
    }

    #[test]
    fn mining_a_block_with_stats_disabled_records_nothing() {
        let mut stats = Stats::default();

        stats.mine(world::Block::leaves);
        stats.mine(world::Block::bedrock);
        stats.mine(world::Block::stationary_water);
        assert_eq!(0, stats.counts.len());

        stats.mine(world::Block::grass);
        assert_eq!(
            1,
            stats.get(Key::Mined(world::Id::Block(world::Block::dirt)))
        );
    }

    #[test]
    fn the_blocks_tab_lists_only_mineable_blocks_and_the_items_tab_only_items() {
        let mut stats = Stats::default();

        stats.mine(world::Block::stone);
        stats.use_item(world::Id::Block(world::Block::leaves));
        stats.craft(world::Id::Block(world::Block::planks), 4);
        stats.craft(world::Id::Item(world::Item::stick), 4);

        let blocks = block_rows(&stats);
        assert_eq!(2, blocks.len());
        assert_eq!(world::Id::Block(world::Block::stone), blocks[0]);
        assert_eq!(world::Id::Block(world::Block::planks), blocks[1]);

        let items = item_rows(&stats);
        assert_eq!(1, items.len());
        assert_eq!(world::Id::Item(world::Item::stick), items[0]);
    }

    #[test]
    fn sorting_a_column_puts_unregistered_stats_last_in_both_directions() {
        let mut stats = Stats::default();

        stats.craft(world::Id::Block(world::Block::planks), 4);
        stats.mine(world::Block::dirt);
        stats.mine(world::Block::stone);
        stats.mine(world::Block::stone);

        let mut rows = [
            world::Id::Block(world::Block::dirt),
            world::Id::Block(world::Block::stone),
            world::Id::Block(world::Block::planks),
        ];

        sort_rows(&mut rows, &stats, Some(Kind::Crafted), false);
        assert_eq!(world::Id::Block(world::Block::planks), rows[0]);

        sort_rows(&mut rows, &stats, Some(Kind::Crafted), true);
        assert_eq!(world::Id::Block(world::Block::planks), rows[0]);

        sort_rows(&mut rows, &stats, Some(Kind::Mined), false);
        assert_eq!(world::Id::Block(world::Block::stone), rows[0]);

        sort_rows(&mut rows, &stats, None, false);
        assert_eq!(world::Id::Block(world::Block::stone), rows[0]);
        assert_eq!(world::Id::Block(world::Block::dirt), rows[1]);
        assert_eq!(world::Id::Block(world::Block::planks), rows[2]);
    }

    #[test]
    fn an_achievement_only_counts_once_its_parent_is_unlocked() {
        let mut tally = Stats::default();

        assert!(!tally.award(achievements::Id::MineWood));
        assert!(!tally.has_achievement(achievements::Id::MineWood));

        assert!(tally.award(achievements::Id::OpenInventory));
        assert!(tally.has_achievement(achievements::Id::OpenInventory));

        assert!(tally.award(achievements::Id::MineWood));
        assert!(tally.has_achievement(achievements::Id::MineWood));
    }
}
