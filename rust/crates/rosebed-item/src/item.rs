//! Port of `src/world/item.zig`.
//!
//! The item id space is a `u16` newtype (`Item`) with associated constants for
//! every named vanilla item, mirroring Zig's `enum(u16)` with its `_`
//! catch-all: any raw id is representable. The per-id [`Def`] registry and the
//! vanilla definition tables are ported one switch arm at a time.

use std::sync::{LazyLock, Mutex, MutexGuard};

use rosebed_core::world::block_pos::BlockPos;

// ---------------------------------------------------------------------------
// PORT-STUB shims for the not-yet-ported `block.zig` / `World.zig`
// ---------------------------------------------------------------------------
//
// `item.zig` only needs a handful of blocks, their `Material`, the `Side`
// enum, the `World` type name in the `on_use` hook signature, and the
// allocator error of that hook. Everything below is extracted from the real
// Zig sources; nothing else from those files is modelled.

/// PORT-STUB: the `Block` enum from `src/world/block.zig`, as a raw id with
/// constants for exactly the blocks `item.zig` names.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Block(u8);

impl Block {
    pub const fn from_raw(raw: u8) -> Block {
        Block(raw)
    }

    pub const fn raw(self) -> u8 {
        self.0
    }

    /// PORT-STUB: `Block.material` from `block.zig`. Only the variants
    /// `item.zig` can encounter are mapped; the rest stay on the authoritative
    /// `else => .rock` fallback of `vanillaMaterial`.
    pub fn material(self) -> Material {
        match self {
            Block::stone
            | Block::cobblestone
            | Block::cobblestone_mossy
            | Block::ore_gold
            | Block::ore_iron
            | Block::ore_coal
            | Block::ore_lapis
            | Block::ore_diamond
            | Block::ore_redstone
            | Block::ore_redstone_glowing
            | Block::block_lapis
            | Block::sandstone
            | Block::obsidian
            | Block::netherrack => Material::Rock,
            Block::block_gold | Block::block_iron | Block::block_diamond => Material::Iron,
            Block::grass => Material::Grass,
            Block::dirt => Material::Ground,
            Block::sand | Block::gravel => Material::Sand,
            Block::planks | Block::log | Block::bookshelf | Block::chest => Material::Wood,
            Block::leaves => Material::Leaves,
            Block::wool => Material::Cloth,
            Block::ice => Material::Ice,
            Block::snow_block => Material::BuiltSnow,
            Block::snow_layer => Material::Snow,
            Block::clay => Material::Clay,
            Block::flowing_water => Material::Water,
            Block::flowing_lava => Material::Lava,
            Block::redstone_wire | Block::repeater_off => Material::Circuits,
            Block::cake => Material::Cake,
            // `vanillaMaterial` has no `.web` arm in `block.zig`, so a cobweb
            // falls through to the `else => .rock` below.
            _ => Material::Rock,
        }
    }
}

macro_rules! block_ids {
    ($($name:ident = $id:expr),* $(,)?) => {
        impl Block {
            $(
                #[allow(non_upper_case_globals)]
                pub const $name: Block = Block::from_raw($id);
            )*
        }
    };
}

// Every block `item.zig` mentions, with the ids `block.zig` gives them.
block_ids! {
    stone = 1,
    grass = 2,
    dirt = 3,
    cobblestone = 4,
    planks = 5,
    flowing_water = 8,
    flowing_lava = 10,
    sand = 12,
    gravel = 13,
    ore_gold = 14,
    ore_iron = 15,
    ore_coal = 16,
    log = 17,
    leaves = 18,
    ore_lapis = 21,
    block_lapis = 22,
    sandstone = 24,
    web = 30,
    wool = 35,
    block_gold = 41,
    block_iron = 42,
    bookshelf = 47,
    cobblestone_mossy = 48,
    obsidian = 49,
    chest = 54,
    redstone_wire = 55,
    ore_diamond = 56,
    block_diamond = 57,
    ore_redstone = 73,
    ore_redstone_glowing = 74,
    snow_layer = 78,
    ice = 79,
    snow_block = 80,
    clay = 82,
    netherrack = 87,
    cake = 92,
    repeater_off = 93,
}

/// PORT-STUB: `Material` from `src/world/block.zig`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material {
    Air,
    Fire,
    Portal,
    Rock,
    Iron,
    Grass,
    Ground,
    Sand,
    Wood,
    Leaves,
    Plants,
    Sponge,
    Cloth,
    Glass,
    Tnt,
    Water,
    Lava,
    Snow,
    BuiltSnow,
    Ice,
    Clay,
    Pumpkin,
    Cactus,
    Circuits,
    Cake,
    Piston,
    Web,
}

/// PORT-STUB: `Side` from `src/world/block.zig` (only named by `on_use`).
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

/// PORT-STUB: `World` from `src/world/World.zig` is not ported yet; `item.zig`
/// only names the type in the `on_use` hook signature.
pub struct World;

/// PORT-STUB: analogue of `std.mem.Allocator.Error` (Zig's `OutOfMemory`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AllocError;

/// The `on_use` hook: `std.mem.Allocator.Error!bool` becomes a `Result`.
pub type OnUse = fn(&mut World, BlockPos, Side, Item, u16) -> Result<bool, AllocError>;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const SHEARS_MAX_DAMAGE: u16 = 238;
const FLINT_AND_STEEL_MAX_DAMAGE: u16 = 64;
const FISHING_ROD_MAX_DAMAGE: u16 = 64;
const COOKIE_MAX_STACK_SIZE: u8 = 8;

pub const DYE_META_INK: u16 = 0;
pub const DYE_META_CACTUS: u16 = 2;
pub const DYE_META_LAPIS: u16 = 4;
pub const DYE_META_BONE: u16 = 15;
pub const COAL_META_CHARCOAL: u16 = 1;

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolMaterial {
    Wood,
    Stone,
    Iron,
    Diamond,
    Gold,
}

impl ToolMaterial {
    pub fn harvest_level(self) -> u8 {
        match self {
            ToolMaterial::Wood | ToolMaterial::Gold => 0,
            ToolMaterial::Stone => 1,
            ToolMaterial::Iron => 2,
            ToolMaterial::Diamond => 3,
        }
    }

    pub fn max_uses(self) -> u16 {
        match self {
            ToolMaterial::Wood => 59,
            ToolMaterial::Stone => 131,
            ToolMaterial::Iron => 250,
            ToolMaterial::Diamond => 1561,
            ToolMaterial::Gold => 32,
        }
    }

    pub fn damage_vs_entity(self) -> i32 {
        match self {
            ToolMaterial::Wood | ToolMaterial::Gold => 0,
            ToolMaterial::Stone => 1,
            ToolMaterial::Iron => 2,
            ToolMaterial::Diamond => 3,
        }
    }

    pub fn efficiency(self) -> f32 {
        match self {
            ToolMaterial::Wood => 2.0,
            ToolMaterial::Stone => 4.0,
            ToolMaterial::Iron => 6.0,
            ToolMaterial::Diamond => 8.0,
            ToolMaterial::Gold => 12.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolKind {
    Sword,
    Shovel,
    Pickaxe,
    Axe,
    Hoe,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tool {
    pub kind: ToolKind,
    pub material: ToolMaterial,
}

impl Tool {
    fn is_effective_against(self, target: Block) -> bool {
        match self.kind {
            ToolKind::Pickaxe => match target {
                Block::cobblestone
                | Block::stone
                | Block::sandstone
                | Block::cobblestone_mossy
                | Block::ore_iron
                | Block::block_iron
                | Block::ore_coal
                | Block::block_gold
                | Block::ore_gold
                | Block::ore_diamond
                | Block::block_diamond
                | Block::ice
                | Block::netherrack
                | Block::ore_lapis
                | Block::block_lapis => true,
                _ => false,
            },
            ToolKind::Axe => match target {
                Block::planks | Block::bookshelf | Block::log | Block::chest => true,
                _ => false,
            },
            ToolKind::Shovel => match target {
                Block::grass
                | Block::dirt
                | Block::sand
                | Block::gravel
                | Block::snow_layer
                | Block::snow_block
                | Block::clay => true,
                _ => false,
            },
            ToolKind::Sword | ToolKind::Hoe => false,
        }
    }

    pub fn str_vs_block(self, target: Block) -> f32 {
        match self.kind {
            ToolKind::Sword => 1.5,
            ToolKind::Hoe => 1.0,
            _ => {
                if self.is_effective_against(target) {
                    self.material.efficiency()
                } else {
                    1.0
                }
            }
        }
    }

    pub fn can_harvest_block(self, target: Block) -> bool {
        let level = self.material.harvest_level();
        match self.kind {
            ToolKind::Pickaxe => match target {
                Block::obsidian => level == 3,
                Block::block_diamond
                | Block::ore_diamond
                | Block::block_gold
                | Block::ore_gold
                | Block::ore_redstone
                | Block::ore_redstone_glowing => level >= 2,
                Block::block_iron | Block::ore_iron | Block::block_lapis | Block::ore_lapis => {
                    level >= 1
                }
                _ => match target.material() {
                    Material::Rock | Material::Iron => true,
                    _ => false,
                },
            },
            ToolKind::Shovel => target == Block::snow_layer || target == Block::snow_block,
            _ => false,
        }
    }

    pub fn block_destroyed_cost(self) -> u16 {
        match self.kind {
            ToolKind::Sword => 2,
            ToolKind::Hoe => 0,
            _ => 1,
        }
    }
}

// ---------------------------------------------------------------------------
// Armor
// ---------------------------------------------------------------------------

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmorSlot {
    Helmet,
    Chestplate,
    Leggings,
    Boots,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmorMaterial {
    Leather,
    Chain,
    Iron,
    Diamond,
    Gold,
}

impl ArmorMaterial {
    pub fn level(self) -> u8 {
        match self {
            ArmorMaterial::Leather => 0,
            ArmorMaterial::Chain | ArmorMaterial::Gold => 1,
            ArmorMaterial::Iron => 2,
            ArmorMaterial::Diamond => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Armor {
    pub slot: ArmorSlot,
    pub material: ArmorMaterial,
}

impl Armor {
    pub fn damage_reduction(self) -> i32 {
        match self.slot {
            ArmorSlot::Helmet => 3,
            ArmorSlot::Chestplate => 8,
            ArmorSlot::Leggings => 6,
            ArmorSlot::Boots => 3,
        }
    }

    pub fn max_damage(self) -> u16 {
        let base: u16 = match self.slot {
            ArmorSlot::Helmet => 11,
            ArmorSlot::Chestplate => 16,
            ArmorSlot::Leggings => 15,
            ArmorSlot::Boots => 13,
        };
        (base * 3) << self.material.level()
    }
}

// ---------------------------------------------------------------------------
// Buckets and minecarts
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    Empty,
    Water,
    Lava,
    Milk,
}

impl Fill {
    pub fn poured(self) -> Option<Block> {
        match self {
            Fill::Water => Some(Block::flowing_water),
            Fill::Lava => Some(Block::flowing_lava),
            Fill::Empty | Fill::Milk => None,
        }
    }

    pub fn bucket_item(self) -> Item {
        match self {
            Fill::Empty => Item::bucket,
            Fill::Water => Item::bucket_water,
            Fill::Lava => Item::bucket_lava,
            Fill::Milk => Item::bucket_milk,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MinecartKind {
    Empty,
    Chest,
    Furnace,
}

// ---------------------------------------------------------------------------
// Item definitions and the registry
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub key: &'static str,
    pub name: &'static str,
    pub icon: Option<u8>,
    pub tool: Option<Tool>,
    pub armor: Option<Armor>,
    pub placed_block: Option<Block>,
    pub bucket_fill: Option<Fill>,
    pub record_name: Option<&'static str>,
    pub minecart_kind: Option<MinecartKind>,
    pub heal_amount: Option<u8>,
    pub max_damage: Option<u16>,
    pub max_stack_size: u8,
    pub icon_tile: Option<fn(Item, u16) -> Option<u8>>,
    pub display_name: Option<fn(Item, u16) -> &'static str>,
    pub on_use: Option<OnUse>,
}

const UNREGISTERED: Def = Def {
    key: "",
    name: "",
    icon: None,
    tool: None,
    armor: None,
    placed_block: None,
    bucket_fill: None,
    record_name: None,
    minecart_kind: None,
    heal_amount: None,
    max_damage: None,
    max_stack_size: 64,
    icon_tile: None,
    display_name: None,
    on_use: None,
};

impl Default for Def {
    fn default() -> Self {
        UNREGISTERED
    }
}

pub const FIRST_ITEM_ID: u16 = 256;
pub const DEF_CAPACITY: u16 = 2048;

/// An item id: Zig's `enum(u16)` with its `_` catch-all, so any `u16` is
/// representable via [`Item::from_raw`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Item(u16);

impl Item {
    pub const fn from_raw(raw: u16) -> Item {
        Item(raw)
    }

    pub const fn raw(self) -> u16 {
        self.0
    }
}

macro_rules! item_ids {
    ($($name:ident = $id:expr),* $(,)?) => {
        impl Item {
            $(
                #[allow(non_upper_case_globals)]
                pub const $name: Item = Item::from_raw($id);
            )*
        }

        /// `(tag, id)` pairs, the Rust analogue of `@typeInfo(Item).@"enum"`.
        const ITEM_TAGS: &[(&str, u16)] = &[$( (stringify!($name), $id) ),*];
    };
}

item_ids! {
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
}

// `keysFromEnum`: the registry key of each named id is its enum tag.
const VANILLA_KEYS: [&str; DEF_CAPACITY as usize] = keys_from_enum();

const fn keys_from_enum() -> [&'static str; DEF_CAPACITY as usize] {
    let mut out: [&'static str; DEF_CAPACITY as usize] = [""; DEF_CAPACITY as usize];
    let mut i = 0;
    while i < ITEM_TAGS.len() {
        let name = ITEM_TAGS[i].0;
        let value = ITEM_TAGS[i].1;
        if value >= FIRST_ITEM_ID && value - FIRST_ITEM_ID < DEF_CAPACITY {
            out[(value - FIRST_ITEM_ID) as usize] = name;
        }
        i += 1;
    }
    out
}

static DEFS: LazyLock<Mutex<[Def; DEF_CAPACITY as usize]>> =
    LazyLock::new(|| Mutex::new(vanilla_defs()));

fn lock_defs() -> MutexGuard<'static, [Def; DEF_CAPACITY as usize]> {
    DEFS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn vanilla_defs() -> [Def; DEF_CAPACITY as usize] {
    let mut out = [Def::default(); DEF_CAPACITY as usize];
    for (offset, entry) in out.iter_mut().enumerate() {
        let this = Item::from_raw(FIRST_ITEM_ID + offset as u16);
        *entry = Def {
            key: VANILLA_KEYS[offset],
            name: this.vanilla_name(),
            icon: this.vanilla_icon(),
            tool: this.vanilla_tool(),
            armor: this.vanilla_armor(),
            placed_block: this.vanilla_placed_block(),
            bucket_fill: this.vanilla_bucket_fill(),
            record_name: this.vanilla_record_name(),
            minecart_kind: this.vanilla_minecart_kind(),
            heal_amount: this.vanilla_heal_amount(),
            max_damage: this.vanilla_max_damage(),
            max_stack_size: this.vanilla_max_stack_size(),
            ..Def::default()
        };
    }
    out
}

impl Item {
    /// The definition registered for this id (a copy; the registry lives
    /// behind a mutex, where Zig returned a pointer into a global array).
    pub fn def(self) -> Def {
        let raw = self.raw();
        if raw < FIRST_ITEM_ID || raw - FIRST_ITEM_ID >= DEF_CAPACITY {
            return UNREGISTERED;
        }
        lock_defs()[(raw - FIRST_ITEM_ID) as usize]
    }

    pub fn register(self, definition: Def) {
        let raw = self.raw();
        assert!(raw >= FIRST_ITEM_ID && raw - FIRST_ITEM_ID < DEF_CAPACITY);
        lock_defs()[(raw - FIRST_ITEM_ID) as usize] = definition;
    }

    pub fn reset_registry() {
        *lock_defs() = vanilla_defs();
    }

    pub fn is_vanilla(self) -> bool {
        let raw = self.raw();
        if raw < FIRST_ITEM_ID || raw - FIRST_ITEM_ID >= DEF_CAPACITY {
            return false;
        }
        !VANILLA_KEYS[(raw - FIRST_ITEM_ID) as usize].is_empty()
    }

    pub fn from_key(key: &str) -> Option<Item> {
        if key.is_empty() {
            return None;
        }
        let defs = lock_defs();
        for (offset, entry) in defs.iter().enumerate() {
            if entry.key == key {
                return Some(Item::from_raw(FIRST_ITEM_ID + offset as u16));
            }
        }
        None
    }

    pub fn tool(self) -> Option<Tool> {
        self.def().tool
    }

    fn vanilla_tool(self) -> Option<Tool> {
        match self {
            Item::sword_wood => Some(Tool { kind: ToolKind::Sword, material: ToolMaterial::Wood }),
            Item::shovel_wood => Some(Tool { kind: ToolKind::Shovel, material: ToolMaterial::Wood }),
            Item::pickaxe_wood => Some(Tool { kind: ToolKind::Pickaxe, material: ToolMaterial::Wood }),
            Item::axe_wood => Some(Tool { kind: ToolKind::Axe, material: ToolMaterial::Wood }),
            Item::hoe_wood => Some(Tool { kind: ToolKind::Hoe, material: ToolMaterial::Wood }),
            Item::sword_stone => Some(Tool { kind: ToolKind::Sword, material: ToolMaterial::Stone }),
            Item::shovel_stone => Some(Tool { kind: ToolKind::Shovel, material: ToolMaterial::Stone }),
            Item::pickaxe_stone => Some(Tool { kind: ToolKind::Pickaxe, material: ToolMaterial::Stone }),
            Item::axe_stone => Some(Tool { kind: ToolKind::Axe, material: ToolMaterial::Stone }),
            Item::hoe_stone => Some(Tool { kind: ToolKind::Hoe, material: ToolMaterial::Stone }),
            Item::sword_iron => Some(Tool { kind: ToolKind::Sword, material: ToolMaterial::Iron }),
            Item::shovel_iron => Some(Tool { kind: ToolKind::Shovel, material: ToolMaterial::Iron }),
            Item::pickaxe_iron => Some(Tool { kind: ToolKind::Pickaxe, material: ToolMaterial::Iron }),
            Item::axe_iron => Some(Tool { kind: ToolKind::Axe, material: ToolMaterial::Iron }),
            Item::hoe_iron => Some(Tool { kind: ToolKind::Hoe, material: ToolMaterial::Iron }),
            Item::sword_diamond => Some(Tool { kind: ToolKind::Sword, material: ToolMaterial::Diamond }),
            Item::shovel_diamond => Some(Tool { kind: ToolKind::Shovel, material: ToolMaterial::Diamond }),
            Item::pickaxe_diamond => Some(Tool { kind: ToolKind::Pickaxe, material: ToolMaterial::Diamond }),
            Item::axe_diamond => Some(Tool { kind: ToolKind::Axe, material: ToolMaterial::Diamond }),
            Item::hoe_diamond => Some(Tool { kind: ToolKind::Hoe, material: ToolMaterial::Diamond }),
            Item::sword_gold => Some(Tool { kind: ToolKind::Sword, material: ToolMaterial::Gold }),
            Item::shovel_gold => Some(Tool { kind: ToolKind::Shovel, material: ToolMaterial::Gold }),
            Item::pickaxe_gold => Some(Tool { kind: ToolKind::Pickaxe, material: ToolMaterial::Gold }),
            Item::axe_gold => Some(Tool { kind: ToolKind::Axe, material: ToolMaterial::Gold }),
            Item::hoe_gold => Some(Tool { kind: ToolKind::Hoe, material: ToolMaterial::Gold }),
            _ => None,
        }
    }

    pub fn armor(self) -> Option<Armor> {
        self.def().armor
    }

    fn vanilla_armor(self) -> Option<Armor> {
        match self {
            Item::helmet_leather => Some(Armor { slot: ArmorSlot::Helmet, material: ArmorMaterial::Leather }),
            Item::chestplate_leather => Some(Armor { slot: ArmorSlot::Chestplate, material: ArmorMaterial::Leather }),
            Item::leggings_leather => Some(Armor { slot: ArmorSlot::Leggings, material: ArmorMaterial::Leather }),
            Item::boots_leather => Some(Armor { slot: ArmorSlot::Boots, material: ArmorMaterial::Leather }),
            Item::helmet_chain => Some(Armor { slot: ArmorSlot::Helmet, material: ArmorMaterial::Chain }),
            Item::chestplate_chain => Some(Armor { slot: ArmorSlot::Chestplate, material: ArmorMaterial::Chain }),
            Item::leggings_chain => Some(Armor { slot: ArmorSlot::Leggings, material: ArmorMaterial::Chain }),
            Item::boots_chain => Some(Armor { slot: ArmorSlot::Boots, material: ArmorMaterial::Chain }),
            Item::helmet_iron => Some(Armor { slot: ArmorSlot::Helmet, material: ArmorMaterial::Iron }),
            Item::chestplate_iron => Some(Armor { slot: ArmorSlot::Chestplate, material: ArmorMaterial::Iron }),
            Item::leggings_iron => Some(Armor { slot: ArmorSlot::Leggings, material: ArmorMaterial::Iron }),
            Item::boots_iron => Some(Armor { slot: ArmorSlot::Boots, material: ArmorMaterial::Iron }),
            Item::helmet_diamond => Some(Armor { slot: ArmorSlot::Helmet, material: ArmorMaterial::Diamond }),
            Item::chestplate_diamond => Some(Armor { slot: ArmorSlot::Chestplate, material: ArmorMaterial::Diamond }),
            Item::leggings_diamond => Some(Armor { slot: ArmorSlot::Leggings, material: ArmorMaterial::Diamond }),
            Item::boots_diamond => Some(Armor { slot: ArmorSlot::Boots, material: ArmorMaterial::Diamond }),
            Item::helmet_gold => Some(Armor { slot: ArmorSlot::Helmet, material: ArmorMaterial::Gold }),
            Item::chestplate_gold => Some(Armor { slot: ArmorSlot::Chestplate, material: ArmorMaterial::Gold }),
            Item::leggings_gold => Some(Armor { slot: ArmorSlot::Leggings, material: ArmorMaterial::Gold }),
            Item::boots_gold => Some(Armor { slot: ArmorSlot::Boots, material: ArmorMaterial::Gold }),
            _ => None,
        }
    }

    pub fn max_damage(self) -> u16 {
        if let Some(uses) = self.def().max_damage {
            return uses;
        }
        if let Some(t) = self.tool() {
            return t.material.max_uses();
        }
        if let Some(a) = self.armor() {
            return a.max_damage();
        }
        0
    }

    pub fn is_damageable(self) -> bool {
        self.max_damage() > 0
    }

    pub fn max_stack_size(self) -> u8 {
        self.def().max_stack_size
    }

    fn vanilla_max_damage(self) -> Option<u16> {
        if self == Item::shears {
            return Some(SHEARS_MAX_DAMAGE);
        }
        if self == Item::flint_and_steel {
            return Some(FLINT_AND_STEEL_MAX_DAMAGE);
        }
        if self == Item::fishing_rod {
            return Some(FISHING_ROD_MAX_DAMAGE);
        }
        if let Some(t) = self.vanilla_tool() {
            return Some(t.material.max_uses());
        }
        if let Some(a) = self.vanilla_armor() {
            return Some(a.max_damage());
        }
        None
    }

    fn vanilla_max_stack_size(self) -> u8 {
        if self == Item::door_wood
            || self == Item::door_iron
            || self == Item::cake
            || self == Item::bed
            || self == Item::bow
            || self == Item::sign
        {
            return 1;
        }
        if self == Item::map {
            return 1;
        }
        if self == Item::egg || self == Item::snowball {
            return 16;
        }
        if self == Item::boat || self == Item::saddle {
            return 1;
        }
        if self.vanilla_minecart_kind().is_some() {
            return 1;
        }
        if self.vanilla_bucket_fill().is_some() {
            return 1;
        }
        if self.vanilla_record_name().is_some() {
            return 1;
        }
        if self == Item::cookie {
            return COOKIE_MAX_STACK_SIZE;
        }
        if self.vanilla_heal_amount().is_some() {
            return 1;
        }
        if self.vanilla_max_damage().is_some() { 1 } else { 64 }
    }

    pub fn placed_block(self) -> Option<Block> {
        self.def().placed_block
    }

    fn vanilla_placed_block(self) -> Option<Block> {
        match self {
            Item::cake => Some(Block::cake),
            Item::redstone => Some(Block::redstone_wire),
            Item::repeater => Some(Block::repeater_off),
            _ => None,
        }
    }

    pub fn bucket_fill(self) -> Option<Fill> {
        self.def().bucket_fill
    }

    fn vanilla_bucket_fill(self) -> Option<Fill> {
        match self {
            Item::bucket => Some(Fill::Empty),
            Item::bucket_water => Some(Fill::Water),
            Item::bucket_lava => Some(Fill::Lava),
            Item::bucket_milk => Some(Fill::Milk),
            _ => None,
        }
    }

    pub fn minecart_kind(self) -> Option<MinecartKind> {
        self.def().minecart_kind
    }

    fn vanilla_minecart_kind(self) -> Option<MinecartKind> {
        match self {
            Item::minecart => Some(MinecartKind::Empty),
            Item::minecart_chest => Some(MinecartKind::Chest),
            Item::minecart_furnace => Some(MinecartKind::Furnace),
            _ => None,
        }
    }

    pub fn record_name(self) -> Option<&'static str> {
        self.def().record_name
    }

    fn vanilla_record_name(self) -> Option<&'static str> {
        match self {
            Item::record_13 => Some("13"),
            Item::record_cat => Some("cat"),
            _ => None,
        }
    }

    pub fn heal_amount(self) -> Option<u8> {
        self.def().heal_amount
    }

    fn vanilla_heal_amount(self) -> Option<u8> {
        match self {
            Item::apple => Some(4),
            Item::apple_gold => Some(42),
            Item::fish_raw => Some(2),
            Item::fish_cooked => Some(5),
            Item::mushroom_stew => Some(10),
            Item::bread => Some(5),
            Item::cookie => Some(1),
            Item::pork_raw => Some(3),
            Item::pork_cooked => Some(8),
            _ => None,
        }
    }

    pub fn damage_vs_entity(self) -> i32 {
        let Some(t) = self.tool() else {
            return 1;
        };
        match t.kind {
            ToolKind::Sword => 4 + t.material.damage_vs_entity() * 2,
            ToolKind::Axe => 3 + t.material.damage_vs_entity(),
            ToolKind::Pickaxe => 2 + t.material.damage_vs_entity(),
            ToolKind::Shovel => 1 + t.material.damage_vs_entity(),
            ToolKind::Hoe => 1,
        }
    }

    pub fn str_vs_block(self, target: Block) -> f32 {
        if self == Item::shears {
            return match target {
                Block::leaves | Block::web => 15.0,
                Block::wool => 5.0,
                _ => 1.0,
            };
        }
        let Some(t) = self.tool() else {
            return 1.0;
        };
        t.str_vs_block(target)
    }

    pub fn can_harvest_block(self, target: Block) -> bool {
        if self == Item::shears {
            return target == Block::web;
        }
        let Some(t) = self.tool() else {
            return false;
        };
        t.can_harvest_block(target)
    }

    pub fn block_destroyed_cost(self, target: Block) -> u16 {
        if self == Item::shears {
            return if target == Block::leaves || target == Block::web { 1 } else { 0 };
        }
        let Some(t) = self.tool() else {
            return 0;
        };
        t.block_destroyed_cost()
    }

    pub fn icon_tile(self, damage: u16) -> Option<u8> {
        if let Some(hook) = self.def().icon_tile {
            return hook(self, damage);
        }
        let dye_color = (damage & 0xf) as u8;
        match self {
            Item::dye => Some(4 * 16 + 14 + (dye_color % 8) * 16 + dye_color / 8),
            _ => self.def().icon,
        }
    }

    fn vanilla_icon(self) -> Option<u8> {
        match self {
            Item::bucket => Some(4 * 16 + 10),
            Item::bucket_water => Some(4 * 16 + 11),
            Item::bucket_lava => Some(4 * 16 + 12),
            Item::bucket_milk => Some(4 * 16 + 13),
            Item::sword_wood => Some(4 * 16 + 0),
            Item::shovel_wood => Some(5 * 16 + 0),
            Item::pickaxe_wood => Some(6 * 16 + 0),
            Item::axe_wood => Some(7 * 16 + 0),
            Item::hoe_wood => Some(8 * 16 + 0),
            Item::sword_stone => Some(4 * 16 + 1),
            Item::shovel_stone => Some(5 * 16 + 1),
            Item::pickaxe_stone => Some(6 * 16 + 1),
            Item::axe_stone => Some(7 * 16 + 1),
            Item::hoe_stone => Some(8 * 16 + 1),
            Item::sword_iron => Some(4 * 16 + 2),
            Item::shovel_iron => Some(5 * 16 + 2),
            Item::pickaxe_iron => Some(6 * 16 + 2),
            Item::axe_iron => Some(7 * 16 + 2),
            Item::hoe_iron => Some(8 * 16 + 2),
            Item::sword_diamond => Some(4 * 16 + 3),
            Item::shovel_diamond => Some(5 * 16 + 3),
            Item::pickaxe_diamond => Some(6 * 16 + 3),
            Item::axe_diamond => Some(7 * 16 + 3),
            Item::hoe_diamond => Some(8 * 16 + 3),
            Item::sword_gold => Some(4 * 16 + 4),
            Item::shovel_gold => Some(5 * 16 + 4),
            Item::pickaxe_gold => Some(6 * 16 + 4),
            Item::axe_gold => Some(7 * 16 + 4),
            Item::hoe_gold => Some(8 * 16 + 4),
            Item::helmet_leather => Some(0 * 16 + 0),
            Item::chestplate_leather => Some(1 * 16 + 0),
            Item::leggings_leather => Some(2 * 16 + 0),
            Item::boots_leather => Some(3 * 16 + 0),
            Item::helmet_chain => Some(0 * 16 + 1),
            Item::chestplate_chain => Some(1 * 16 + 1),
            Item::leggings_chain => Some(2 * 16 + 1),
            Item::boots_chain => Some(3 * 16 + 1),
            Item::helmet_iron => Some(0 * 16 + 2),
            Item::chestplate_iron => Some(1 * 16 + 2),
            Item::leggings_iron => Some(2 * 16 + 2),
            Item::boots_iron => Some(3 * 16 + 2),
            Item::helmet_diamond => Some(0 * 16 + 3),
            Item::chestplate_diamond => Some(1 * 16 + 3),
            Item::leggings_diamond => Some(2 * 16 + 3),
            Item::boots_diamond => Some(3 * 16 + 3),
            Item::helmet_gold => Some(0 * 16 + 4),
            Item::chestplate_gold => Some(1 * 16 + 4),
            Item::leggings_gold => Some(2 * 16 + 4),
            Item::boots_gold => Some(3 * 16 + 4),
            Item::leather => Some(6 * 16 + 7),
            Item::apple => Some(10),
            Item::apple_gold => Some(11),
            Item::bow => Some(1 * 16 + 5),
            Item::arrow => Some(2 * 16 + 5),
            Item::coal => Some(7),
            Item::diamond => Some(3 * 16 + 7),
            Item::ingot_iron => Some(1 * 16 + 7),
            Item::ingot_gold => Some(2 * 16 + 7),
            Item::stick => Some(3 * 16 + 5),
            Item::bowl => Some(4 * 16 + 7),
            Item::mushroom_stew => Some(4 * 16 + 8),
            Item::string => Some(8),
            Item::feather => Some(1 * 16 + 8),
            Item::gunpowder => Some(2 * 16 + 8),
            Item::seeds => Some(9),
            Item::wheat => Some(1 * 16 + 9),
            Item::bread => Some(2 * 16 + 9),
            Item::flint => Some(6),
            Item::pork_raw => Some(5 * 16 + 7),
            Item::pork_cooked => Some(5 * 16 + 8),
            Item::door_wood => Some(2 * 16 + 11),
            Item::door_iron => Some(2 * 16 + 12),
            Item::redstone => Some(3 * 16 + 8),
            Item::repeater => Some(5 * 16 + 6),
            Item::snowball => Some(14),
            Item::brick => Some(1 * 16 + 6),
            Item::clay_ball => Some(3 * 16 + 9),
            Item::reed => Some(1 * 16 + 11),
            Item::paper => Some(3 * 16 + 10),
            Item::book => Some(3 * 16 + 11),
            Item::slime_ball => Some(1 * 16 + 14),
            Item::egg => Some(12),
            Item::painting => Some(1 * 16 + 10),
            Item::sign => Some(2 * 16 + 10),
            Item::boat => Some(8 * 16 + 8),
            Item::saddle => Some(6 * 16 + 8),
            Item::minecart => Some(8 * 16 + 7),
            Item::minecart_chest => Some(9 * 16 + 7),
            Item::minecart_furnace => Some(10 * 16 + 7),
            Item::compass => Some(3 * 16 + 6),
            Item::fishing_rod => Some(4 * 16 + 5),
            Item::fish_raw => Some(5 * 16 + 9),
            Item::fish_cooked => Some(5 * 16 + 10),
            Item::clock => Some(4 * 16 + 6),
            Item::glowstone_dust => Some(4 * 16 + 9),
            Item::bone => Some(1 * 16 + 12),
            Item::sugar => Some(13),
            Item::cake => Some(1 * 16 + 13),
            Item::bed => Some(2 * 16 + 13),
            Item::cookie => Some(5 * 16 + 12),
            Item::map => Some(3 * 16 + 12),
            Item::shears => Some(5 * 16 + 13),
            Item::record_13 => Some(15 * 16 + 0),
            Item::record_cat => Some(15 * 16 + 1),
            Item::flint_and_steel => Some(5),
            _ => None,
        }
    }

    pub fn display_name(self, metadata: u16) -> &'static str {
        if let Some(hook) = self.def().display_name {
            return hook(self, metadata);
        }
        match self {
            Item::coal => {
                if metadata == COAL_META_CHARCOAL {
                    "Charcoal"
                } else {
                    "Coal"
                }
            }
            Item::dye => DYE_NAMES[(metadata & 0xf) as usize],
            _ => self.def().name,
        }
    }

    fn vanilla_name(self) -> &'static str {
        match self {
            Item::bucket => "Bucket",
            Item::bucket_water => "Water Bucket",
            Item::bucket_lava => "Lava bucket",
            Item::bucket_milk => "Milk",
            Item::sword_wood => "Wooden Sword",
            Item::shovel_wood => "Wooden Shovel",
            Item::pickaxe_wood => "Wooden Pickaxe",
            Item::axe_wood => "Wooden Axe",
            Item::hoe_wood => "Wooden Hoe",
            Item::sword_stone => "Stone Sword",
            Item::shovel_stone => "Stone Shovel",
            Item::pickaxe_stone => "Stone Pickaxe",
            Item::axe_stone => "Stone Axe",
            Item::hoe_stone => "Stone Hoe",
            Item::sword_iron => "Iron Sword",
            Item::shovel_iron => "Iron Shovel",
            Item::pickaxe_iron => "Iron Pickaxe",
            Item::axe_iron => "Iron Axe",
            Item::hoe_iron => "Iron Hoe",
            Item::sword_diamond => "Diamond Sword",
            Item::shovel_diamond => "Diamond Shovel",
            Item::pickaxe_diamond => "Diamond Pickaxe",
            Item::axe_diamond => "Diamond Axe",
            Item::hoe_diamond => "Diamond Hoe",
            Item::sword_gold => "Golden Sword",
            Item::shovel_gold => "Golden Shovel",
            Item::pickaxe_gold => "Golden Pickaxe",
            Item::axe_gold => "Golden Axe",
            Item::hoe_gold => "Golden Hoe",
            Item::helmet_leather => "Leather Cap",
            Item::chestplate_leather => "Leather Tunic",
            Item::leggings_leather => "Leather Pants",
            Item::boots_leather => "Leather Boots",
            Item::helmet_chain => "Chain Helmet",
            Item::chestplate_chain => "Chain Chestplate",
            Item::leggings_chain => "Chain Leggings",
            Item::boots_chain => "Chain Boots",
            Item::helmet_iron => "Iron Helmet",
            Item::chestplate_iron => "Iron Chestplate",
            Item::leggings_iron => "Iron Leggings",
            Item::boots_iron => "Iron Boots",
            Item::helmet_diamond => "Diamond Helmet",
            Item::chestplate_diamond => "Diamond Chestplate",
            Item::leggings_diamond => "Diamond Leggings",
            Item::boots_diamond => "Diamond Boots",
            Item::helmet_gold => "Golden Helmet",
            Item::chestplate_gold => "Golden Chestplate",
            Item::leggings_gold => "Golden Leggings",
            Item::boots_gold => "Golden boots",
            Item::leather => "Leather",
            Item::apple => "Apple",
            Item::apple_gold => "Golden apple",
            Item::bow => "Bow",
            Item::arrow => "Arrow",
            Item::diamond => "Diamond",
            Item::ingot_iron => "Iron Ingot",
            Item::ingot_gold => "Gold Ingot",
            Item::stick => "Stick",
            Item::bowl => "Bowl",
            Item::mushroom_stew => "Mushroom Stew",
            Item::string => "String",
            Item::feather => "Feather",
            Item::gunpowder => "Gunpowder",
            Item::seeds => "Seeds",
            Item::wheat => "Wheat",
            Item::bread => "Bread",
            Item::flint => "Flint",
            Item::pork_raw => "Raw Porkchop",
            Item::pork_cooked => "Cooked Porkchop",
            Item::door_wood => "Wooden Door",
            Item::door_iron => "Iron Door",
            Item::redstone => "Redstone",
            Item::repeater => "Redstone Repeater",
            Item::snowball => "Snowball",
            Item::brick => "Brick",
            Item::clay_ball => "Clay",
            Item::reed => "Sugar Canes",
            Item::paper => "Paper",
            Item::book => "Book",
            Item::slime_ball => "Slimeball",
            Item::egg => "Egg",
            Item::painting => "Painting",
            Item::sign => "Sign",
            Item::boat => "Boat",
            Item::saddle => "Saddle",
            Item::minecart => "Minecart",
            Item::minecart_chest => "Minecart with Chest",
            Item::minecart_furnace => "Minecart with Furnace",
            Item::compass => "Compass",
            Item::fishing_rod => "Fishing Rod",
            Item::fish_raw => "Raw Fish",
            Item::fish_cooked => "Cooked Fish",
            Item::clock => "Clock",
            Item::glowstone_dust => "Glowstone Dust",
            Item::bone => "Bone",
            Item::sugar => "Sugar",
            Item::cake => "Cake",
            Item::bed => "Bed",
            Item::cookie => "Cookie",
            Item::map => "Map",
            Item::shears => "Shears",
            Item::record_13 | Item::record_cat => "Music Disc",
            Item::flint_and_steel => "Flint and Steel",
            _ => "",
        }
    }
}

const DYE_NAMES: [&str; 16] = [
    "Ink Sac",
    "Rose Red",
    "Cactus Green",
    "Cocoa Beans",
    "Lapis Lazuli",
    "Purple Dye",
    "Cyan Dye",
    "Light Gray Dye",
    "Gray Dye",
    "Pink Dye",
    "Lime Dye",
    "Dandelion Yellow",
    "Light Blue Dye",
    "Magenta Dye",
    "Orange Dye",
    "Bone Meal",
];

// ---------------------------------------------------------------------------
// Tests (ported from `item.zig`; the registry behind a mutex replaces Zig's
// globals, so tests that touch raw ids >= 400 or reset the registry take a
// shared lock and restore the registry through drop guards).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    static REGISTRY_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn registry_test_lock() -> MutexGuard<'static, ()> {
        REGISTRY_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The Rust counterpart of `defer custom.register(restore);`.
    struct RestoreDef(Item, Def);

    impl Drop for RestoreDef {
        fn drop(&mut self) {
            self.0.register(self.1);
        }
    }

    /// The Rust counterpart of `defer Item.resetRegistry();`.
    struct ResetRegistry;

    impl Drop for ResetRegistry {
        fn drop(&mut self) {
            Item::reset_registry();
        }
    }

    #[test]
    fn buckets_do_not_stack_and_each_names_the_liquid_it_carries() {
        for id in [Item::bucket, Item::bucket_water, Item::bucket_lava, Item::bucket_milk] {
            assert_eq!(1, id.max_stack_size());
            assert!(id.bucket_fill().is_some());
        }
        assert!(Item::ingot_iron.bucket_fill().is_none());

        assert_eq!("Bucket", Item::bucket.display_name(0));
        assert_eq!("Water Bucket", Item::bucket_water.display_name(0));
        assert_eq!("Lava bucket", Item::bucket_lava.display_name(0));
        assert_eq!("Milk", Item::bucket_milk.display_name(0));
    }

    #[test]
    fn food_heals_the_amount_item_food_was_built_with_and_never_stacks() {
        assert_eq!(Some(4), Item::apple.heal_amount());
        assert_eq!(Some(10), Item::mushroom_stew.heal_amount());
        assert_eq!(Some(5), Item::bread.heal_amount());
        assert_eq!(Some(3), Item::pork_raw.heal_amount());
        assert_eq!(Some(8), Item::pork_cooked.heal_amount());

        for id in [Item::apple, Item::mushroom_stew, Item::bread, Item::pork_raw, Item::pork_cooked] {
            assert_eq!(1, id.max_stack_size());
        }

        assert!(Item::bowl.heal_amount().is_none());
        assert!(Item::wheat.heal_amount().is_none());
        assert!(Item::bone.heal_amount().is_none());
    }

    #[test]
    fn weapon_damage_follows_item_sword_and_item_tool_over_the_material_bonus() {
        assert_eq!(4, Item::sword_wood.damage_vs_entity());
        assert_eq!(6, Item::sword_stone.damage_vs_entity());
        assert_eq!(8, Item::sword_iron.damage_vs_entity());
        assert_eq!(10, Item::sword_diamond.damage_vs_entity());
        assert_eq!(4, Item::sword_gold.damage_vs_entity());

        assert_eq!(3, Item::axe_wood.damage_vs_entity());
        assert_eq!(5, Item::axe_iron.damage_vs_entity());
        assert_eq!(2, Item::pickaxe_wood.damage_vs_entity());
        assert_eq!(4, Item::pickaxe_iron.damage_vs_entity());
        assert_eq!(1, Item::shovel_wood.damage_vs_entity());
        assert_eq!(3, Item::shovel_iron.damage_vs_entity());
    }

    #[test]
    fn both_records_sit_one_after_the_other_on_the_bottom_row_and_never_stack() {
        assert_eq!("13", Item::record_13.record_name().unwrap());
        assert_eq!("cat", Item::record_cat.record_name().unwrap());
        assert_eq!(Some(240), Item::record_13.icon_tile(0));
        assert_eq!(Some(241), Item::record_cat.icon_tile(0));
        assert_eq!(1, Item::record_13.max_stack_size());
        assert_eq!(1, Item::record_cat.max_stack_size());
        assert_eq!("Music Disc", Item::record_13.display_name(0));
        assert_eq!("Music Disc", Item::record_cat.display_name(0));
        assert!(Item::record_13.is_vanilla() && Item::record_cat.is_vanilla());
        assert!(Item::diamond.record_name().is_none());
    }

    #[test]
    fn an_id_no_vanilla_item_claims_falls_back_to_the_empty_definition() {
        let _lock = registry_test_lock();
        for raw in [0u16, 255, 400, FIRST_ITEM_ID + DEF_CAPACITY] {
            let unclaimed = Item::from_raw(raw);
            assert!(unclaimed.tool().is_none());
            assert!(unclaimed.armor().is_none());
            assert!(unclaimed.placed_block().is_none());
            assert!(unclaimed.bucket_fill().is_none());
            assert_eq!(64, unclaimed.max_stack_size());
            assert_eq!(None, unclaimed.icon_tile(0));
            assert_eq!("", unclaimed.display_name(0));
        }
    }

    #[test]
    fn registering_over_an_unclaimed_id_changes_what_every_caller_sees() {
        let _lock = registry_test_lock();
        let custom = Item::from_raw(400);
        let restore = custom.def();
        let _restore = RestoreDef(custom, restore);

        custom.register(Def {
            name: "Quartz Pickaxe",
            icon: Some(6 * 16 + 5),
            tool: Some(Tool { kind: ToolKind::Pickaxe, material: ToolMaterial::Diamond }),
            max_stack_size: 1,
            ..Def::default()
        });

        assert_eq!("Quartz Pickaxe", custom.display_name(0));
        assert_eq!(Some(101), custom.icon_tile(0));
        assert_eq!(1, custom.max_stack_size());
        assert_eq!(1561, custom.max_damage());
        assert!(custom.is_damageable());
        assert_eq!(5, custom.damage_vs_entity());
        assert!(custom.can_harvest_block(Block::obsidian));
    }

    #[test]
    fn registry_keys_come_straight_off_the_enum_tags_so_they_cannot_drift() {
        assert_eq!("diamond", Item::diamond.def().key);
        assert_eq!("pickaxe_iron", Item::pickaxe_iron.def().key);
        assert_eq!(Item::bucket_lava, Item::from_key("bucket_lava").unwrap());
        assert!(Item::from_key("nothing_of_the_sort").is_none());
        assert!(Item::from_key("").is_none());

        assert!(Item::diamond.is_vanilla());
        assert!(!Item::from_raw(400).is_vanilla());
        assert!(!Item::from_raw(0).is_vanilla());
    }

    fn quartz_icon(_: Item, damage: u16) -> Option<u8> {
        Some(u8::try_from(100 + damage).expect("icon id does not fit in u8"))
    }

    fn quartz_label(_: Item, damage: u16) -> &'static str {
        if damage == 0 { "Quartz Pickaxe" } else { "Chipped Quartz Pickaxe" }
    }

    #[test]
    fn a_registered_items_metadata_hooks_answer_in_place_of_the_vanilla_switch() {
        let _lock = registry_test_lock();
        let _reset = ResetRegistry;

        let custom = Item::from_raw(400);
        custom.register(Def {
            key: "rosebed:quartz_pickaxe",
            name: "Quartz Pickaxe",
            icon: Some(12),
            icon_tile: Some(quartz_icon),
            display_name: Some(quartz_label),
            tool: Some(Tool { kind: ToolKind::Pickaxe, material: ToolMaterial::Diamond }),
            ..Def::default()
        });

        assert_eq!(Some(105), custom.icon_tile(5));
        assert_eq!("Chipped Quartz Pickaxe", custom.display_name(2));
        assert_eq!("Quartz Pickaxe", custom.display_name(0));
        assert_eq!(1561, custom.max_damage());
    }

    #[test]
    fn a_registered_item_with_no_hooks_falls_back_to_its_constant_icon_and_name() {
        let _lock = registry_test_lock();
        let _reset = ResetRegistry;

        let custom = Item::from_raw(401);
        custom.register(Def { key: "rosebed:marble", name: "Marble", icon: Some(55), ..Def::default() });

        assert_eq!(Some(55), custom.icon_tile(0));
        assert_eq!(Some(55), custom.icon_tile(9));
        assert_eq!("Marble", custom.display_name(3));
        assert!(custom.def().on_use.is_none());
    }
}
