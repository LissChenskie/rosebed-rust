//! Port of `src/game/commands.zig`.
//!
//! Chat commands are lines that start with `/`: the first word picks a
//! [`Verb`] and each verb parses its own arguments into a [`Result`]. A
//! `Result` is either the parsed command or the exact reason it was rejected
//! (unknown word, unparsable number, missing item, ...), so the caller can
//! print the matching message.

use std::sync::LazyLock;

pub const MAX_COUNT: u8 = 64;
pub const MAX_FILL_VOLUME: u32 = 32768;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verb {
    Help,
    Achievement,
    Clear,
    Freecam,
    Fill,
    Fly,
    Give,
    Kill,
    Spawn,
    Seed,
    Time,
    Tp,
    Weather,
}

/// Every verb in declaration order (`std.enums.values(Verb)`).
pub const VERBS: [Verb; 13] = [
    Verb::Help,
    Verb::Achievement,
    Verb::Clear,
    Verb::Freecam,
    Verb::Fill,
    Verb::Fly,
    Verb::Give,
    Verb::Kill,
    Verb::Spawn,
    Verb::Seed,
    Verb::Time,
    Verb::Tp,
    Verb::Weather,
];

impl Verb {
    pub fn tag_name(self) -> &'static str {
        match self {
            Verb::Help => "help",
            Verb::Achievement => "achievement",
            Verb::Clear => "clear",
            Verb::Freecam => "freecam",
            Verb::Fill => "fill",
            Verb::Fly => "fly",
            Verb::Give => "give",
            Verb::Kill => "kill",
            Verb::Spawn => "spawn",
            Verb::Seed => "seed",
            Verb::Time => "time",
            Verb::Tp => "tp",
            Verb::Weather => "weather",
        }
    }

    pub fn usage(self) -> &'static str {
        match self {
            Verb::Help => "",
            Verb::Achievement => "<grant|revoke> <name|everything>",
            Verb::Clear => "",
            Verb::Freecam => "",
            Verb::Fill => "<x1> <y1> <z1> <x2> <y2> <z2> <id|name>",
            Verb::Fly => "",
            Verb::Give => "<id|name> [num]",
            Verb::Kill => "",
            Verb::Spawn => "<mob> [num]",
            Verb::Seed => "<|copy>",
            Verb::Time => "<add|set> <amount>",
            Verb::Tp => "<x> <y> <z>",
            Verb::Weather => "<clear|rain|thunder> [duration]",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Verb::Help => "shows this message",
            Verb::Achievement => "grants or revokes an achievement",
            Verb::Clear => "empties your inventory, armor and all",
            Verb::Freecam => "detaches the camera from the player",
            Verb::Fill => "fills a box of blocks, corner to corner",
            Verb::Fly => "lets the player fly, free of gravity",
            Verb::Give => "gives the player a resource",
            Verb::Kill => "kills the player",
            Verb::Spawn => "spawns a mob where you look",
            Verb::Seed => "shows world seed",
            Verb::Time => "adds to or sets the world time (0-24000)",
            Verb::Tp => "teleports player to position in world",
            Verb::Weather => "sets the sky, for a while or until it turns",
        }
    }

    pub fn from_name(name: &str) -> Option<Verb> {
        Some(match name {
            "help" => Verb::Help,
            "achievement" => Verb::Achievement,
            "clear" => Verb::Clear,
            "freecam" => Verb::Freecam,
            "fill" => Verb::Fill,
            "fly" => Verb::Fly,
            "give" => Verb::Give,
            "kill" => Verb::Kill,
            "spawn" => Verb::Spawn,
            "seed" => Verb::Seed,
            "time" => Verb::Time,
            "tp" => Verb::Tp,
            "weather" => Verb::Weather,
            _ => return None,
        })
    }
}

fn signature(verb: Verb) -> String {
    if verb.usage().is_empty() {
        verb.tag_name().to_string()
    } else {
        format!("{} {}", verb.tag_name(), verb.usage())
    }
}

pub static HELP_LINES: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut lines = Vec::with_capacity(VERBS.len() + 1);
    lines.push("Commands:".to_string());
    for verb in VERBS {
        lines.push(format!("- {}: {}", signature(verb), verb.description()));
    }
    lines
});

pub const UNKNOWN_COMMAND_LINE: &str = "Unknown command. Type /help for a list.";

pub const KILL_LINE: &str = "Ouch. That look like it hurt.";

pub const FREECAM_ON_LINE: &str = "Freecam on. The camera flies, your body stays.";
pub const FREECAM_OFF_LINE: &str = "Freecam off.";

pub const FLY_ON_LINE: &str = "Flying on. Jump to rise, sneak to sink.";
pub const FLY_OFF_LINE: &str = "Flying off.";

pub const NO_SKY_LINE: &str = "There is no sky here to change.";

pub const SET_WEATHER_LINE: &str = "Set the weather to {s}";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mob {
    Pig,
    Cow,
    Sheep,
    Chicken,
    Slime,
    Wolf,
    Ghast,
    Creeper,
    Skeleton,
    Spider,
    Zombie,
    PigZombie,
    Squid,
}

impl Mob {
    pub fn from_name(name: &str) -> Option<Mob> {
        Some(match name {
            "pig" => Mob::Pig,
            "cow" => Mob::Cow,
            "sheep" => Mob::Sheep,
            "chicken" => Mob::Chicken,
            "slime" => Mob::Slime,
            "wolf" => Mob::Wolf,
            "ghast" => Mob::Ghast,
            "creeper" => Mob::Creeper,
            "skeleton" => Mob::Skeleton,
            "spider" => Mob::Spider,
            "zombie" => Mob::Zombie,
            "pigzombie" => Mob::PigZombie,
            "squid" => Mob::Squid,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Achievement {
    pub method: AchievementMethod,
    pub target: AchievementTarget,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AchievementMethod {
    Grant,
    Revoke,
}

impl AchievementMethod {
    pub fn from_name(name: &str) -> Option<AchievementMethod> {
        Some(match name {
            "grant" => AchievementMethod::Grant,
            "revoke" => AchievementMethod::Revoke,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AchievementTarget {
    Everything,
    One(achievements::Id),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fill {
    pub from: world::BlockPos,
    pub to: world::BlockPos,
    pub id: world::Block,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Give {
    pub id: world::Id,
    pub count: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seed {
    pub copy: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spawn {
    pub mob: Mob,
    pub count: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Time {
    pub method: TimeMethod,
    pub amount: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TimeMethod {
    Add,
    Set,
}

impl TimeMethod {
    pub fn from_name(name: &str) -> Option<TimeMethod> {
        Some(match name {
            "add" => TimeMethod::Add,
            "set" => TimeMethod::Set,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tp {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Weather {
    pub sky: Sky,
    pub duration: Option<i32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sky {
    Clear,
    Rain,
    Thunder,
}

impl Sky {
    pub fn from_name(name: &str) -> Option<Sky> {
        Some(match name {
            "clear" => Sky::Clear,
            "rain" => Sky::Rain,
            "thunder" => Sky::Thunder,
            _ => return None,
        })
    }
}

/// The tagged union `commands.zig` returns from [`parse`]: the command that
/// was understood, or the exact reason it was not.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Result<'a> {
    Nothing,
    Help,
    Freecam,
    Fly,
    Kill,
    Clear,
    Achievement(Achievement),
    Fill(Fill),
    Seed(Seed),
    Give(Give),
    Spawn(Spawn),
    Time(Time),
    Tp(Tp),
    Weather(Weather),
    MissingItem(u32),
    MissingBlock(&'a str),
    MissingAchievement(&'a str),
    MissingMob(&'a str),
    TooManyBlocks(u128),
    Unparsed(&'a str),
    UnparsedItem(&'a str),
    UnknownMethod(&'a str),
    Unknown(&'a str),
}

/// Applies a parsed `/weather` command to the world's sky.
pub fn apply_weather(sky: &mut world::Weather, asked: Weather) {
    sky.raining = asked.sky != Sky::Clear;
    sky.thundering = asked.sky == Sky::Thunder;

    sky.rain_time = asked.duration.unwrap_or(0);
    sky.thunder_time = asked.duration.unwrap_or(0);
}

fn try_parse(text: Option<&str>, fallback: u8) -> u8 {
    let Some(text) = text else {
        return fallback;
    };
    let Ok(raw) = text.parse::<u32>() else {
        return fallback;
    };
    raw.clamp(1, MAX_COUNT as u32) as u8
}

pub fn resolve_id(raw: u32) -> Option<world::Id> {
    if raw == 0 {
        return None;
    }
    if raw < 256 {
        let id = world::Block::from_id(raw as u8);
        return id.tag_name().map(|_| world::Id::Block(id));
    }
    if raw > u16::MAX as u32 {
        return None;
    }
    let id = world::Item::from_id(raw as u16);
    id.tag_name().map(|_| world::Id::Item(id))
}

pub fn resolve_block(raw: u32) -> Option<world::Block> {
    if raw > 255 {
        return None;
    }
    let id = world::Block::from_id(raw as u8);
    if id.tag_name().is_none() {
        return None;
    }
    Some(id)
}

fn verb_from_word(word: &str) -> Option<Verb> {
    if word == "?" {
        return Some(Verb::Help);
    }
    Verb::from_name(word)
}

pub fn resolve_name(name: &str) -> Option<world::Id> {
    if let Some(id) = world::Item::from_name(name) {
        return Some(world::Id::Item(id));
    }
    if let Some(id) = world::Block::from_name(name) {
        return Some(world::Id::Block(id));
    }
    None
}

pub fn parse<'a>(line: &'a str) -> Result<'a> {
    let Some(rest) = line.strip_prefix('/') else {
        return Result::Nothing;
    };

    let mut words = Words::new(rest);
    let Some(word) = words.next() else {
        return Result::Nothing;
    };

    let Some(verb) = verb_from_word(word) else {
        return Result::Unknown(word);
    };

    match verb {
        Verb::Help => Result::Help,
        Verb::Achievement => parse_achievement(&mut words),
        Verb::Clear => {
            if words.next().is_none() {
                Result::Clear
            } else {
                Result::Nothing
            }
        }
        Verb::Freecam => {
            if words.next().is_none() {
                Result::Freecam
            } else {
                Result::Nothing
            }
        }
        Verb::Fill => parse_fill(&mut words),
        Verb::Fly => {
            if words.next().is_none() {
                Result::Fly
            } else {
                Result::Nothing
            }
        }
        Verb::Kill => {
            if words.next().is_none() {
                Result::Kill
            } else {
                Result::Nothing
            }
        }
        Verb::Give => parse_give(&mut words),
        Verb::Spawn => parse_spawn(&mut words),
        Verb::Seed => parse_seed(&mut words),
        Verb::Time => parse_time(&mut words),
        Verb::Tp => parse_tp(&mut words),
        Verb::Weather => parse_weather(&mut words),
    }
}

/// `std.mem.TokenIterator(u8, .scalar)` over spaces: empty words are skipped.
struct Words<'a> {
    inner: std::str::Split<'a, char>,
}

impl<'a> Words<'a> {
    fn new(text: &'a str) -> Words<'a> {
        Words {
            inner: text.split(' '),
        }
    }

    fn next(&mut self) -> Option<&'a str> {
        self.inner.by_ref().find(|word| !word.is_empty())
    }
}

fn parse_achievement<'a>(words: &mut Words<'a>) -> Result<'a> {
    let Some(method_text) = words.next() else {
        return Result::Nothing;
    };
    let Some(target_text) = words.next() else {
        return Result::Nothing;
    };
    if words.next().is_some() {
        return Result::Nothing;
    }

    let target = if target_text == "everything" {
        AchievementTarget::Everything
    } else {
        match achievements::Id::from_name(target_text) {
            Some(id) => AchievementTarget::One(id),
            None => return Result::MissingAchievement(target_text),
        }
    };

    let Some(method) = AchievementMethod::from_name(method_text) else {
        return Result::UnknownMethod("either \"grant\" or \"revoke\"");
    };

    Result::Achievement(Achievement { method, target })
}

fn parse_fill<'a>(words: &mut Words<'a>) -> Result<'a> {
    let mut texts: [&'a str; 6] = [""; 6];
    for text in &mut texts {
        let Some(word) = words.next() else {
            return Result::Nothing;
        };
        *text = word;
    }
    let Some(id_text) = words.next() else {
        return Result::Nothing;
    };
    if words.next().is_some() {
        return Result::Nothing;
    }

    let mut coords = [0i32; 6];
    for (coord, text) in coords.iter_mut().zip(texts) {
        let Ok(value) = text.parse::<i32>() else {
            return Result::Unparsed(text);
        };
        *coord = value;
    }

    let id = match id_text.parse::<u32>() {
        Ok(raw) => match resolve_block(raw) {
            Some(id) => id,
            None => return Result::MissingBlock(id_text),
        },
        Err(_) => match world::Block::from_name(id_text) {
            Some(id) => id,
            None => return Result::MissingBlock(id_text),
        },
    };

    let from = world::BlockPos::new(
        coords[0].min(coords[3]),
        coords[1].min(coords[4]),
        coords[2].min(coords[5]),
    );
    let to = world::BlockPos::new(
        coords[0].max(coords[3]),
        coords[1].max(coords[4]),
        coords[2].max(coords[5]),
    );

    let volume = span(from.x, to.x) * span(from.y, to.y) * span(from.z, to.z);
    if volume > MAX_FILL_VOLUME as u128 {
        return Result::TooManyBlocks(volume);
    }

    Result::Fill(Fill { from, to, id })
}

fn span(low: i32, high: i32) -> u128 {
    (high as i64 - low as i64 + 1) as u128
}

fn parse_give<'a>(words: &mut Words<'a>) -> Result<'a> {
    let Some(id_text) = words.next() else {
        return Result::Nothing;
    };
    let count_text = words.next();
    if words.next().is_some() {
        return Result::Nothing;
    }

    let id = match id_text.parse::<u32>() {
        Ok(raw) => match resolve_id(raw) {
            Some(id) => id,
            None => return Result::MissingItem(raw),
        },
        Err(_) => match resolve_name(id_text) {
            Some(id) => id,
            None => return Result::UnparsedItem(id_text),
        },
    };

    Result::Give(Give {
        id,
        count: try_parse(count_text, 1),
    })
}

fn parse_spawn<'a>(words: &mut Words<'a>) -> Result<'a> {
    let Some(name) = words.next() else {
        return Result::Nothing;
    };
    let count_text = words.next();
    if words.next().is_some() {
        return Result::Nothing;
    }

    let Some(mob) = Mob::from_name(name) else {
        return Result::MissingMob(name);
    };
    Result::Spawn(Spawn {
        mob,
        count: try_parse(count_text, 1),
    })
}

fn parse_seed<'a>(words: &mut Words<'a>) -> Result<'a> {
    let Some(copy) = words.next() else {
        return Result::Seed(Seed { copy: false });
    };
    if words.next().is_some() {
        return Result::Nothing;
    }
    if copy != "copy" {
        return Result::UnknownMethod("either \"\" or \"copy\"");
    }
    Result::Seed(Seed { copy: true })
}

fn parse_time<'a>(words: &mut Words<'a>) -> Result<'a> {
    let Some(method_text) = words.next() else {
        return Result::Nothing;
    };
    let Some(amount_text) = words.next() else {
        return Result::Nothing;
    };
    if words.next().is_some() {
        return Result::Nothing;
    }

    let Ok(amount) = amount_text.parse::<i32>() else {
        return Result::Unparsed(amount_text);
    };
    let Some(method) = TimeMethod::from_name(method_text) else {
        return Result::UnknownMethod("either \"add\" or \"set\"");
    };
    Result::Time(Time { method, amount })
}

fn parse_weather<'a>(words: &mut Words<'a>) -> Result<'a> {
    let Some(sky_text) = words.next() else {
        return Result::Nothing;
    };
    let duration_text = words.next();
    if words.next().is_some() {
        return Result::Nothing;
    }

    let duration: Option<i32> = match duration_text {
        Some(text) => match text.parse::<i32>() {
            Ok(ticks) => Some(ticks),
            Err(_) => return Result::Unparsed(text),
        },
        None => None,
    };

    let Some(sky) = Sky::from_name(sky_text) else {
        return Result::UnknownMethod("either \"clear\", \"rain\" or \"thunder\"");
    };

    if let (Some(ticks), Some(text)) = (duration, duration_text) {
        if ticks < 0 {
            return Result::Unparsed(text);
        }
    }
    Result::Weather(Weather { sky, duration })
}

fn parse_tp<'a>(words: &mut Words<'a>) -> Result<'a> {
    let Some(x_text) = words.next() else {
        return Result::Nothing;
    };
    let Some(y_text) = words.next() else {
        return Result::Nothing;
    };
    let Some(z_text) = words.next() else {
        return Result::Nothing;
    };
    if words.next().is_some() {
        return Result::Nothing;
    }

    let Ok(x) = x_text.parse::<f64>() else {
        return Result::Unparsed(x_text);
    };
    let Ok(y) = y_text.parse::<f64>() else {
        return Result::Unparsed(y_text);
    };
    let Ok(z) = z_text.parse::<f64>() else {
        return Result::Unparsed(z_text);
    };
    Result::Tp(Tp { x, y, z })
}

// ---------------------------------------------------------------------------
// PORT-STUB shims
// ---------------------------------------------------------------------------
//
// `commands.zig` imports the `world` package and `achievements.zig`. Neither is
// a dependency of this crate yet: the pieces already ported (`BlockPos`,
// `Weather`) are re-exported from `rosebed-core`, and everything else this file
// touches is reproduced below. Each stub is marked `PORT-STUB:`; replace it
// with the real port when it lands.

/// PORT-STUB: stand-in for the `world` package root (`src/world/root.zig`),
/// narrowed to what `commands.zig` uses: `BlockPos`, `Weather`, `Block`,
/// `Item` and `Id`.
pub mod world {
    pub use rosebed_core::world::block_pos::BlockPos;
    pub use rosebed_core::world::weather::Weather;

    /// PORT-STUB: `block.zig`'s `Id`, the union of a block id or an item id.
    /// `commands.zig` only ever constructs and compares the two arms.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Id {
        Block(Block),
        Item(Item),
    }

    /// PORT-STUB: builds a newtype standing in for one of `block.zig`'s /
    /// `item.zig`'s non-exhaustive `enum(u8/u16) { ..., _ }` enums, together
    /// with the tag-name table `std.enums.tagName` / `std.meta.stringToEnum`
    /// consult.
    macro_rules! named_id {
        ($name:ident, $table:ident, $repr:ty, $($variant:ident = $value:expr),* $(,)?) => {
            #[derive(Clone, Copy, PartialEq, Eq, Debug)]
            pub struct $name($repr);

            impl $name {
                pub const fn from_id(id: $repr) -> $name {
                    $name(id)
                }

                pub const fn id(self) -> $repr {
                    self.0
                }

                /// `std.enums.tagName`: the field name, or `None` when the
                /// backing value is not a named variant.
                pub fn tag_name(self) -> Option<&'static str> {
                    $table
                        .iter()
                        .find(|(id, _)| *id == self.0)
                        .map(|(_, name)| *name)
                }

                /// `std.meta.stringToEnum`: exact field-name lookup.
                pub fn from_name(name: &str) -> Option<$name> {
                    $table
                        .iter()
                        .find(|(_, entry)| *entry == name)
                        .map(|(id, _)| $name(*id))
                }
            }

            const $table: &[($repr, &str)] = &[$(($value, stringify!($variant))),*];
        };
    }

    // Same names, values and order as the Zig `Block` enum.
    named_id!(
        Block,
        NAMED_BLOCKS,
        u8,
        air = 0,
        stone = 1,
        grass = 2,
        dirt = 3,
        cobblestone = 4,
        planks = 5,
        sapling = 6,
        bedrock = 7,
        flowing_water = 8,
        stationary_water = 9,
        flowing_lava = 10,
        stationary_lava = 11,
        sand = 12,
        gravel = 13,
        ore_gold = 14,
        ore_iron = 15,
        ore_coal = 16,
        log = 17,
        leaves = 18,
        sponge = 19,
        glass = 20,
        ore_lapis = 21,
        block_lapis = 22,
        dispenser = 23,
        sandstone = 24,
        note_block = 25,
        bed = 26,
        rail_powered = 27,
        rail_detector = 28,
        piston_sticky = 29,
        web = 30,
        ladder = 65,
        tall_grass = 31,
        crops = 59,
        farmland = 60,
        fence = 85,
        locked_chest = 95,
        dead_bush = 32,
        piston = 33,
        piston_head = 34,
        wool = 35,
        piston_moving = 36,
        dandelion = 37,
        rose = 38,
        mushroom_brown = 39,
        mushroom_red = 40,
        block_gold = 41,
        block_iron = 42,
        slab_double = 43,
        slab = 44,
        brick = 45,
        tnt = 46,
        bookshelf = 47,
        cobblestone_mossy = 48,
        obsidian = 49,
        torch = 50,
        fire = 51,
        mob_spawner = 52,
        stairs_wood = 53,
        chest = 54,
        redstone_wire = 55,
        ore_diamond = 56,
        block_diamond = 57,
        workbench = 58,
        furnace = 61,
        burning_furnace = 62,
        sign_post = 63,
        door_wood = 64,
        rail = 66,
        stairs_cobblestone = 67,
        wall_sign = 68,
        lever = 69,
        pressure_plate_stone = 70,
        door_iron = 71,
        pressure_plate_planks = 72,
        ore_redstone = 73,
        ore_redstone_glowing = 74,
        torch_redstone_off = 75,
        torch_redstone_on = 76,
        button = 77,
        snow_layer = 78,
        ice = 79,
        snow_block = 80,
        cactus = 81,
        clay = 82,
        reed = 83,
        jukebox = 84,
        pumpkin = 86,
        netherrack = 87,
        soul_sand = 88,
        glowstone = 89,
        portal = 90,
        jack_o_lantern = 91,
        cake = 92,
        repeater_off = 93,
        repeater_on = 94,
        trapdoor = 96,
    );

    // Same names, values and order as the Zig `Item` enum.
    named_id!(
        Item,
        NAMED_ITEMS,
        u16,
        shovel_iron = 256,
        pickaxe_iron = 257,
        axe_iron = 258,
        flint_and_steel = 259,
        apple = 260,
        bow = 261,
        arrow = 262,
        coal = 263,
        diamond = 264,
        ingot_iron = 265,
        ingot_gold = 266,
        sword_iron = 267,
        sword_wood = 268,
        shovel_wood = 269,
        pickaxe_wood = 270,
        axe_wood = 271,
        sword_stone = 272,
        shovel_stone = 273,
        pickaxe_stone = 274,
        axe_stone = 275,
        sword_diamond = 276,
        shovel_diamond = 277,
        pickaxe_diamond = 278,
        axe_diamond = 279,
        stick = 280,
        bowl = 281,
        mushroom_stew = 282,
        sword_gold = 283,
        shovel_gold = 284,
        pickaxe_gold = 285,
        axe_gold = 286,
        string = 287,
        feather = 288,
        gunpowder = 289,
        hoe_wood = 290,
        hoe_stone = 291,
        hoe_iron = 292,
        hoe_diamond = 293,
        hoe_gold = 294,
        seeds = 295,
        wheat = 296,
        bread = 297,
        helmet_leather = 298,
        chestplate_leather = 299,
        leggings_leather = 300,
        boots_leather = 301,
        helmet_chain = 302,
        chestplate_chain = 303,
        leggings_chain = 304,
        boots_chain = 305,
        helmet_iron = 306,
        chestplate_iron = 307,
        leggings_iron = 308,
        boots_iron = 309,
        helmet_diamond = 310,
        chestplate_diamond = 311,
        leggings_diamond = 312,
        boots_diamond = 313,
        helmet_gold = 314,
        chestplate_gold = 315,
        leggings_gold = 316,
        boots_gold = 317,
        flint = 318,
        pork_raw = 319,
        pork_cooked = 320,
        painting = 321,
        apple_gold = 322,
        sign = 323,
        door_wood = 324,
        bucket = 325,
        bucket_water = 326,
        bucket_lava = 327,
        minecart = 328,
        saddle = 329,
        door_iron = 330,
        redstone = 331,
        snowball = 332,
        boat = 333,
        leather = 334,
        bucket_milk = 335,
        brick = 336,
        clay_ball = 337,
        reed = 338,
        paper = 339,
        book = 340,
        slime_ball = 341,
        minecart_chest = 342,
        minecart_furnace = 343,
        egg = 344,
        compass = 345,
        fishing_rod = 346,
        clock = 347,
        glowstone_dust = 348,
        fish_raw = 349,
        fish_cooked = 350,
        dye = 351,
        bone = 352,
        sugar = 353,
        cake = 354,
        bed = 355,
        repeater = 356,
        cookie = 357,
        map = 358,
        shears = 359,
        record_13 = 2256,
        record_cat = 2257,
    );
}

/// PORT-STUB: stand-in for `src/game/achievements.zig`, of which
/// `commands.zig` only uses the id enum: it matches command text against the
/// Zig tag names.
pub mod achievements {
    /// PORT-STUB: `achievements.zig`'s `Id` (`enum(u8)`), same names and
    /// order. None of the definition table is needed by the parser.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
        /// `std.meta.stringToEnum`: exact field-name lookup.
        pub fn from_name(name: &str) -> Option<Id> {
            Some(match name {
                "open_inventory" => Id::OpenInventory,
                "mine_wood" => Id::MineWood,
                "build_work_bench" => Id::BuildWorkBench,
                "build_pickaxe" => Id::BuildPickaxe,
                "build_furnace" => Id::BuildFurnace,
                "acquire_iron" => Id::AcquireIron,
                "build_hoe" => Id::BuildHoe,
                "make_bread" => Id::MakeBread,
                "bake_cake" => Id::BakeCake,
                "build_better_pickaxe" => Id::BuildBetterPickaxe,
                "cook_fish" => Id::CookFish,
                "on_a_rail" => Id::OnARail,
                "build_sword" => Id::BuildSword,
                "kill_enemy" => Id::KillEnemy,
                "kill_cow" => Id::KillCow,
                "fly_pig" => Id::FlyPig,
                _ => return None,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(line: &str) -> Time {
        match parse(line) {
            Result::Time(parsed) => parsed,
            other => panic!("expected a time command, got {other:?}"),
        }
    }

    fn weather(line: &str) -> Weather {
        match parse(line) {
            Result::Weather(parsed) => parsed,
            other => panic!("expected a weather command, got {other:?}"),
        }
    }

    #[test]
    fn time_adds_to_or_sets_the_clock() {
        let added = time("/time add 1000");
        assert_eq!(TimeMethod::Add, added.method);
        assert_eq!(1000, added.amount);

        let set = time("/time set 18000");
        assert_eq!(TimeMethod::Set, set.method);
        assert_eq!(18000, set.amount);

        assert_eq!(-500, time("/time add -500").amount);
    }

    #[test]
    fn weather_names_a_sky_with_or_without_a_spell_to_hold_it() {
        let wet = weather("/weather rain");
        assert_eq!(Sky::Rain, wet.sky);
        assert!(wet.duration.is_none());

        let storm = weather("/weather thunder 600");
        assert_eq!(Sky::Thunder, storm.sky);
        assert_eq!(600, storm.duration.unwrap());

        assert_eq!(Sky::Clear, weather("/weather clear").sky);
    }

    #[test]
    fn help_lists_every_command_as_a_dash_its_signature_and_its_description() {
        for (verb, line) in VERBS.iter().zip(HELP_LINES.iter().skip(1)) {
            assert!(line.starts_with("- "));
            assert!(line.contains(": "));
            assert!(line.ends_with(verb.description()));
        }
    }

    #[test]
    fn fill_takes_corners_in_either_order_and_checks_the_volume() {
        let fill = match parse("/fill 1 2 3 0 0 0 stone") {
            Result::Fill(fill) => fill,
            other => panic!("expected a fill command, got {other:?}"),
        };
        assert_eq!(world::BlockPos::new(0, 0, 0), fill.from);
        assert_eq!(world::BlockPos::new(1, 2, 3), fill.to);
        assert_eq!(world::Block::from_id(1), fill.id);

        // 33 * 32 * 32 = 33792, one over MAX_FILL_VOLUME.
        assert_eq!(
            Result::TooManyBlocks(33792),
            parse("/fill 0 0 0 32 31 31 stone")
        );
        assert_eq!(
            Result::Unparsed("x"),
            parse("/fill 0 0 0 1 1 x stone")
        );
        assert_eq!(
            Result::MissingBlock("not_a_block"),
            parse("/fill 0 0 0 1 1 1 not_a_block")
        );
    }

    #[test]
    fn give_resolves_numbers_and_names_and_clamps_the_count() {
        assert_eq!(
            Result::Give(Give {
                id: world::Id::Block(world::Block::from_id(1)),
                count: 1,
            }),
            parse("/give stone")
        );
        assert_eq!(
            Result::Give(Give {
                id: world::Id::Item(world::Item::from_id(264)),
                count: 64,
            }),
            parse("/give diamond 300")
        );
        assert_eq!(Result::MissingItem(99999), parse("/give 99999"));
        assert_eq!(Result::UnparsedItem("nope"), parse("/give nope"));
    }

    #[test]
    fn seed_only_knows_copy() {
        assert_eq!(Result::Seed(Seed { copy: false }), parse("/seed"));
        assert_eq!(Result::Seed(Seed { copy: true }), parse("/seed copy"));
        assert_eq!(
            Result::UnknownMethod("either \"\" or \"copy\""),
            parse("/seed nope")
        );
        assert_eq!(Result::Nothing, parse("/seed copy extra"));
    }

    #[test]
    fn tp_needs_three_numbers() {
        assert_eq!(
            Result::Tp(Tp {
                x: 1.0,
                y: 2.5,
                z: -3.0
            }),
            parse("/tp 1 2.5 -3")
        );
        assert_eq!(Result::Nothing, parse("/tp 1 2"));
        assert_eq!(Result::Unparsed("a"), parse("/tp a 2 3"));
    }

    #[test]
    fn weather_rejects_a_negative_spell_and_checks_the_sky_first() {
        assert_eq!(Result::Unparsed("-5"), parse("/weather rain -5"));
        assert_eq!(
            Result::UnknownMethod("either \"clear\", \"rain\" or \"thunder\""),
            parse("/weather bogus -5")
        );
    }

    #[test]
    fn lines_that_are_not_commands_parse_to_nothing() {
        assert_eq!(Result::Nothing, parse("time add 1000"));
        assert_eq!(Result::Nothing, parse("/"));
        assert_eq!(Result::Nothing, parse("/   "));
        assert_eq!(Result::Unknown("bogus"), parse("/bogus 1 2 3"));
        assert_eq!(Result::Help, parse("/?"));
    }

    #[test]
    fn ids_resolve_like_the_zig_registry() {
        assert_eq!(None, resolve_id(0));
        assert_eq!(
            Some(world::Id::Block(world::Block::from_id(1))),
            resolve_id(1)
        );
        assert_eq!(
            Some(world::Id::Item(world::Item::from_id(256))),
            resolve_id(256)
        );
        assert_eq!(None, resolve_id(255));
        assert_eq!(None, resolve_id(65535));
        assert_eq!(None, resolve_id(65536));

        assert_eq!(None, resolve_block(256));
        assert_eq!(Some(world::Block::from_id(0)), resolve_block(0));

        // Items win when a name exists in both registries (`bed`, `cake`, ...).
        assert_eq!(
            Some(world::Id::Item(world::Item::from_id(355))),
            resolve_name("bed")
        );
        assert_eq!(
            Some(world::Id::Block(world::Block::from_id(1))),
            resolve_name("stone")
        );
        assert_eq!(None, resolve_name("not_a_thing"));
    }
}
