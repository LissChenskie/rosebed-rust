// PORT-STUB: minimal `game` shim, extracted from `src/game/Settings.zig`,
// `src/game/stats.zig` and `src/game/Inventory.zig`. Only what the screen
// ports touch is modelled: the key-binding table, the stat enums and the
// counting map the statistics screen reads. Achievements, crafting, the
// registry of tracked things and the settings file stay in the unported
// modules.

pub mod settings {
    // From `src/game/Settings.zig`.

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Binding {
        Forward,
        Left,
        Back,
        Right,
        Jump,
        Sneak,
        Drop,
        Inventory,
        Chat,
        Fog,
    }

    impl Binding {
        /// `std.enums.values(Binding)`: declaration order.
        pub const ALL: [Binding; 10] = [
            Binding::Forward,
            Binding::Left,
            Binding::Back,
            Binding::Right,
            Binding::Jump,
            Binding::Sneak,
            Binding::Drop,
            Binding::Inventory,
            Binding::Chat,
            Binding::Fog,
        ];

        pub fn label(self) -> &'static str {
            match self {
                Binding::Forward => "Forward",
                Binding::Left => "Left",
                Binding::Back => "Back",
                Binding::Right => "Right",
                Binding::Jump => "Jump",
                Binding::Sneak => "Sneak",
                Binding::Drop => "Drop",
                Binding::Inventory => "Inventory",
                Binding::Chat => "Chat",
                Binding::Fog => "Toggle Fog",
            }
        }
    }

    const SCANCODE_MASK: u32 = 1 << 30;
    const LEFT_SHIFT: u32 = SCANCODE_MASK | 225;

    /// `std.EnumArray(Binding, u32)`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct KeyBindings {
        values: [u32; Binding::ALL.len()],
    }

    impl KeyBindings {
        pub const fn init(values: [u32; Binding::ALL.len()]) -> KeyBindings {
            KeyBindings { values }
        }

        pub fn get(&self, binding: Binding) -> u32 {
            self.values[binding as usize]
        }

        pub fn set(&mut self, binding: Binding, code: u32) {
            self.values[binding as usize] = code;
        }

        pub fn values(&self) -> &[u32; Binding::ALL.len()] {
            &self.values
        }
    }

    impl Default for KeyBindings {
        fn default() -> KeyBindings {
            KeyBindings::init([
                b'w' as u32, // forward
                b'a' as u32, // left
                b's' as u32, // back
                b'd' as u32, // right
                b' ' as u32, // jump
                LEFT_SHIFT,  // sneak
                b'q' as u32, // drop
                b'e' as u32, // inventory
                b't' as u32, // chat
                b'f' as u32, // fog
            ])
        }
    }

    /// `game.Settings`, reduced to the bindings.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Settings {
        pub keys: KeyBindings,
    }
}

pub mod stats {
    // From `src/game/stats.zig`.

    use std::collections::{HashMap, HashSet};

    use crate::shims::world::{Block, Id};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Unit {
        Count,
        Time,
        Distance,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
        /// `std.enums.values(General)`: declaration order.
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

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kind {
        Mined,
        Crafted,
        Used,
        Depleted,
    }

    /// `stats.Key`, without the achievement arm (achievements are not part of
    /// this shim).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Key {
        General(General),
        Mined(Id),
        Crafted(Id),
        Used(Id),
        Depleted(Id),
    }

    pub fn key(kind: Kind, id: Id) -> Key {
        match kind {
            Kind::Mined => Key::Mined(id),
            Kind::Crafted => Key::Crafted(id),
            Kind::Used => Key::Used(id),
            Kind::Depleted => Key::Depleted(id),
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct Stats {
        pub counts: HashMap<Key, i32>,
        pub dirty: bool,
    }

    impl Stats {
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

        pub fn mine(&mut self, block: Block) {
            // PORT-STUB: `tracksMining`/`canonical` need the full block table;
            // every block counts as itself.
            self.add(Key::Mined(Id::Block(block)), 1);
        }

        pub fn deinit(&mut self) {
            self.counts.clear();
        }
    }

    fn registered(stat: Key) -> bool {
        // PORT-STUB: the per-thing registry lives in the unported world,
        // crafting and item modules; every key the screen can build counts as
        // registered here.
        match stat {
            Key::General(_) | Key::Mined(_) | Key::Crafted(_) | Key::Used(_) | Key::Depleted(_) => {
                true
            }
        }
    }

    fn collect_rows(stats: &Stats, want_blocks: bool) -> Vec<Id> {
        // PORT-STUB: the block tab skips untracked blocks via `tracksMining`
        // in the real module; with the id table stubbed every id is kept.
        let mut rows = Vec::new();
        let mut seen = HashSet::new();

        for (&stat, &count) in &stats.counts {
            if count <= 0 {
                continue;
            }
            let id = match stat {
                Key::General(_) => continue,
                Key::Mined(value) | Key::Crafted(value) | Key::Used(value) | Key::Depleted(value) => {
                    value
                }
            };
            let is_block = matches!(id, Id::Block(_));
            if is_block != want_blocks {
                continue;
            }
            if !seen.insert(id) {
                continue;
            }
            rows.push(id);
        }

        rows.sort_by_key(|id| id.id_number());
        rows
    }

    pub fn block_rows(stats: &Stats) -> Vec<Id> {
        collect_rows(stats, true)
    }

    pub fn item_rows(stats: &Stats) -> Vec<Id> {
        collect_rows(stats, false)
    }

    pub fn sort_rows(rows: &mut [Id], stats: &Stats, kind: Option<Kind>, ascending: bool) {
        match kind {
            None => rows.sort_by_key(|id| id.id_number()),
            Some(kind) => rows.sort_by(|a, b| {
                let left = stats.value(key(kind, *a));
                let right = stats.value(key(kind, *b));
                if left.is_some() || right.is_some() {
                    let (Some(left), Some(right)) = (left, right) else {
                        // Unregistered stats sort last in both directions.
                        return if left.is_none() {
                            std::cmp::Ordering::Greater
                        } else {
                            std::cmp::Ordering::Less
                        };
                    };
                    if left != right {
                        return if ascending { left.cmp(&right) } else { right.cmp(&left) };
                    }
                }
                a.id_number().cmp(&b.id_number())
            }),
        }
    }

    fn copy_into<'a>(buffer: &'a mut [u8], text: &str) -> &'a str {
        let len = text.len().min(buffer.len());
        buffer[..len].copy_from_slice(&text.as_bytes()[..len]);
        std::str::from_utf8(&buffer[..len]).unwrap_or("")
    }

    fn append_grouped<'a>(buffer: &'a mut [u8], value: i64) -> &'a str {
        let digits = value.to_string();
        let text = digits.as_bytes();
        let negative = text[0] == b'-';
        let body = if negative { &text[1..] } else { text };

        let mut written = 0usize;
        if negative {
            if buffer.is_empty() {
                return "";
            }
            buffer[0] = b'-';
            written = 1;
        }
        for (index, &digit) in body.iter().enumerate() {
            if index > 0 && (body.len() - index) % 3 == 0 {
                if written == buffer.len() {
                    return std::str::from_utf8(&buffer[..written]).unwrap_or("");
                }
                buffer[written] = b',';
                written += 1;
            }
            if written == buffer.len() {
                return std::str::from_utf8(&buffer[..written]).unwrap_or("");
            }
            buffer[written] = digit;
            written += 1;
        }
        std::str::from_utf8(&buffer[..written]).unwrap_or("")
    }

    fn java_double<'a>(buffer: &'a mut [u8], value: f64) -> &'a str {
        let text = value.to_string();
        let len = text.len().min(buffer.len());
        buffer[..len].copy_from_slice(&text.as_bytes()[..len]);
        if !text.contains('.') && len + 2 <= buffer.len() {
            buffer[len] = b'.';
            buffer[len + 1] = b'0';
            return std::str::from_utf8(&buffer[..len + 2]).unwrap_or("");
        }
        std::str::from_utf8(&buffer[..len]).unwrap_or("")
    }

    pub fn format_value<'a>(buffer: &'a mut [u8], unit: Unit, value: i32) -> &'a str {
        match unit {
            Unit::Count => append_grouped(buffer, i64::from(value)),
            Unit::Time => {
                let seconds = f64::from(value) / 20.0;
                let minutes = seconds / 60.0;
                let hours = minutes / 60.0;
                let days = hours / 24.0;
                let years = days / 365.0;
                if years > 0.5 {
                    return copy_into(buffer, &format!("{years:.2} y"));
                }
                if days > 0.5 {
                    return copy_into(buffer, &format!("{days:.2} d"));
                }
                if hours > 0.5 {
                    return copy_into(buffer, &format!("{hours:.2} h"));
                }
                if minutes > 0.5 {
                    return copy_into(buffer, &format!("{minutes:.2} m"));
                }
                let mut number = [0u8; 32];
                let text = java_double(&mut number, seconds);
                copy_into(buffer, &format!("{text} s"))
            }
            Unit::Distance => {
                let meters = f64::from(value) / 100.0;
                let kilometers = meters / 1000.0;
                if kilometers > 0.5 {
                    return copy_into(buffer, &format!("{kilometers:.2} km"));
                }
                if meters > 0.5 {
                    return copy_into(buffer, &format!("{meters:.2} m"));
                }
                copy_into(buffer, &format!("{value} cm"))
            }
        }
    }

    pub fn display_name(id: Id) -> &'static str {
        match id {
            Id::Block(block) => block.display_name(0),
            Id::Item(item) => item.display_name(0),
        }
    }
}

pub mod inventory {
    // From `src/game/Inventory.zig`: `ItemStack = world.Stack`.

    use crate::shims::world::Id;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ItemStack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }

    impl ItemStack {
        pub fn new(id: Id, count: u8) -> ItemStack {
            ItemStack { id, count, meta: 0 }
        }
    }
}
