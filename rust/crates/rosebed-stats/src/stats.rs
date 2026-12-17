//! Port of `src/game/stats.zig`: the statistic keys, the per-player counter
//! map and the sorting/formatting helpers the stats screens use.
//!
//! The Zig original threads a `std.mem.Allocator` through `Stats.add`,
//! `Stats.award`, `collectRows` and friends. Rust collections own their
//! storage, so those parameters disappear and the `!void`/`!bool` error unions
//! (which only ever carried `OutOfMemory`) become plain returns.

#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

pub use rosebed_achievements::achievements;

// ---------------------------------------------------------------------------
// `world`: adapters over the real block and item registries
// ---------------------------------------------------------------------------
//
// `stats.zig` imports the whole `world` package. Both halves of it are now
// ported as `rosebed-block` (`Block`) and `rosebed-item` (`Item`), while
// `rosebed-achievements` and `rosebed-inventory` provide the achievement tree
// and the crafting tables used below. Only the `Id` union stays local:
// `rosebed-block`'s own `Id` is tied to its local `item` stub module, so it is
// rebuilt here over the real item registry. The `from_backing_int`/
// `backing_int` spellings are kept because other workspace crates call them.

pub mod world {
    //! `block.zig`'s `Block`, `Item` and `Id`, joined from the real
    //! `rosebed-block` and `rosebed-item` ports.

    use rosebed_block::block::Block as RegistryBlock;
    use rosebed_item::item::Item as RegistryItem;

    /// Compatibility newtype over `rosebed_block::block::Block` (the real
    /// `block.zig` port). It only preserves this crate's public
    /// `from_backing_int`/`backing_int` spellings; everything else forwards to
    /// the registry.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub struct Block(RegistryBlock);

    macro_rules! block_ids {
        ($($name:ident),* $(,)?) => {
            impl Block {
                $(
                    #[allow(non_upper_case_globals)]
                    pub const $name: Block = Block(RegistryBlock::$name);
                )*
            }
        };
    }

    // The blocks `stats.zig` names, forwarded to the registry constants.
    block_ids!(
        air,
        stone,
        grass,
        dirt,
        cobblestone,
        planks,
        bedrock,
        flowing_water,
        stationary_water,
        flowing_lava,
        stationary_lava,
        leaves,
        mushroom_brown,
        mushroom_red,
        mob_spawner,
        door_wood,
        door_iron,
        reed,
        pumpkin,
        jack_o_lantern,
        trapdoor,
    );

    impl Block {
        pub const fn from_backing_int(value: u8) -> Block {
            Block(RegistryBlock::from_id(value))
        }

        pub const fn backing_int(self) -> u8 {
            self.0.id()
        }

        const fn registry(self) -> RegistryBlock {
            self.0
        }

        /// `Block.displayName` from `block.zig`, via the real registry.
        pub fn display_name(self, metadata: u8) -> &'static str {
            self.0.display_name(metadata)
        }
    }

    /// Compatibility newtype over `rosebed_item::item::Item` (the real
    /// `item.zig` port), preserving `from_backing_int`/`backing_int`.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub struct Item(RegistryItem);

    impl Item {
        pub const diamond: Item = Item(RegistryItem::diamond);
        pub const stick: Item = Item(RegistryItem::stick);

        pub const fn from_backing_int(value: u16) -> Item {
            Item(RegistryItem::from_raw(value))
        }

        pub const fn backing_int(self) -> u16 {
            self.0.raw()
        }

        /// `Item.displayName` from `item.zig`, via the real registry.
        pub fn display_name(self, metadata: u16) -> &'static str {
            self.0.display_name(metadata)
        }

        /// `Item.isDamageable` (`maxDamage() > 0`) from `item.zig`.
        pub fn is_damageable(self) -> bool {
            self.0.is_damageable()
        }

        const fn registry(self) -> RegistryItem {
            self.0
        }
    }

    /// `block.zig`'s `Id` union of a block or an item id.
    ///
    /// PORT-STUB (kept): `rosebed-block`'s `Id` is still bound to its local
    /// `item` stub (`rosebed_block::item::Item`), while the real item registry
    /// lives in `rosebed-item`. `rosebed-inventory` now mirrors this union over
    /// both real registries, but adopting it would drop the `Hash` this crate's
    /// key map needs and change the `world::Block`/`world::Item` payloads whose
    /// `from_backing_int`/`backing_int` spellings other workspace crates call;
    /// this union stays as that compatibility surface.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub enum Id {
        Block(Block),
        Item(Item),
    }

    impl Id {
        /// The matching `rosebed-inventory` id, for the crafting tables.
        pub(crate) fn registry(self) -> rosebed_inventory::inventory::Id {
            match self {
                Id::Block(block) => rosebed_inventory::inventory::Id::Block(block.registry()),
                Id::Item(item) => rosebed_inventory::inventory::Id::Item(item.registry()),
            }
        }
    }
}

pub mod crafting {
    //! Adapter to `rosebed-inventory`'s port of `src/game/crafting.zig`. The
    //! full recipe tables live in `rosebed_inventory::crafting`; this module
    //! only maps this crate's [`world::Id`] into the inventory id space.

    use super::world;

    pub fn is_craftable(id: world::Id) -> bool {
        rosebed_inventory::crafting::is_craftable(id.registry())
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    General(General),
    Achievement(achievements::Id),
    Mined(world::Id),
    Crafted(world::Id),
    Used(world::Id),
    Depleted(world::Id),
}

// `rosebed_achievements::achievements::Id` does not implement `Hash`, so `Key`
// cannot derive it; hash the discriminant plus the same payload fields.
impl Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Key::General(general) => general.hash(state),
            Key::Achievement(id) => (*id as u8).hash(state),
            Key::Mined(id) | Key::Crafted(id) | Key::Used(id) | Key::Depleted(id) => id.hash(state),
        }
    }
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

    #[test]
    fn the_world_adapter_forwards_to_the_real_registries() {
        use rosebed_block::block::Block as RegistryBlock;
        use rosebed_item::item::Item as RegistryItem;

        assert_eq!(RegistryBlock::stone.id(), world::Block::stone.backing_int());
        assert_eq!(
            RegistryBlock::stone.display_name(0),
            world::Block::stone.display_name(0)
        );
        assert_eq!(RegistryItem::stick.raw(), world::Item::stick.backing_int());
        assert_eq!(
            RegistryItem::stick.display_name(0),
            world::Item::stick.display_name(0)
        );

        let pickaxe = world::Item::from_backing_int(257);
        assert!(pickaxe.is_damageable());
        assert!(!world::Item::diamond.is_damageable());
    }

    #[test]
    fn crafting_uses_the_real_recipe_table() {
        assert!(crafting::is_craftable(world::Id::Block(world::Block::planks)));
        assert!(crafting::is_craftable(world::Id::Item(world::Item::stick)));
        assert!(!crafting::is_craftable(world::Id::Block(world::Block::bedrock)));
    }
}
