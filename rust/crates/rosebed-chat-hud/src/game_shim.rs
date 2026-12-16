// PORT-STUB: minimal local stand-in for the not-yet-ported `game` and `world`
// pieces the three renderers reach:
//
// - `src/game/Inventory.zig` (`Inventory`, `ItemStack`)
// - `src/game/Player.zig` (the HUD fields and `sleepFade`)
// - `src/game/achievements.zig` (`Id`, `Def`, `describe`, `get_banner`)
// - `src/world/block.zig` (`Stack`, `Id`) and `src/world/item.zig` (the block
//   and item ids that appear as achievement icons)
//
// Only the used surface is extracted; the real registries (item defs, armor
// stats, save entries, achievement stats) stay in their own ports.

pub mod world {
    /// Subset of `world.block.Block` used as achievement icons.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Block {
        Log,
        Workbench,
        BurningFurnace,
        Rail,
    }

    /// Subset of `world.item.Item` used as achievement icons.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Item {
        Book,
        PickaxeWood,
        IngotIron,
        HoeWood,
        Bread,
        Cake,
        PickaxeStone,
        FishCooked,
        SwordWood,
        Bone,
        Leather,
        Saddle,
    }

    /// `world.Id`: a block or an item.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Id {
        Block(Block),
        Item(Item),
    }

    /// `world.Stack` (`block.zig`): an item id, a count and damage metadata.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }
}

pub use world::Stack;

pub const SIZE: usize = 36;
pub const ARMOR_SIZE: usize = 4;

/// `game.Inventory`: 36 main slots, 4 armour slots and the selected hotbar
/// slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    pub slots: [Option<Stack>; SIZE],
    pub armor: [Option<Stack>; ARMOR_SIZE],
    pub selected: u8,
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory {
            slots: [None; SIZE],
            armor: [None; ARMOR_SIZE],
            selected: 0,
        }
    }
}

impl Inventory {
    pub const HOTBAR_SIZE: usize = 9;

    /// PORT-STUB: armour pieces and their protection values live in the
    /// not-yet-ported `world.item` registry. No armour is modelled here, so
    /// `capacity` is always zero and the original returns 0 as well.
    pub fn total_armor_value(&self) -> i32 {
        0
    }
}

pub const MAX_AIR: i32 = 300;
pub const SLEEP_FADE_TICKS: i32 = 100;

/// `game.Player`: only the fields the HUD reads are kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    pub health: i32,
    pub prev_health: i32,
    pub hurt_resistance: i32,
    pub air: i32,
    pub sleep_timer: i32,
}

impl Default for Player {
    fn default() -> Self {
        Player {
            health: 20,
            prev_health: 20,
            hurt_resistance: 0,
            air: MAX_AIR,
            sleep_timer: 0,
        }
    }
}

impl Player {
    /// `Player.sleepFade`, copied from the Zig original.
    pub fn sleep_fade(&self) -> f32 {
        if self.sleep_timer <= 0 {
            return 0.0;
        }
        let elapsed = self.sleep_timer as f32;
        let fade = elapsed / SLEEP_FADE_TICKS as f32;
        if fade <= 1.0 {
            return fade;
        }
        1.0 - (elapsed - SLEEP_FADE_TICKS as f32) / 10.0
    }
}

pub mod achievements {
    use super::world::{Block, Id as WorldId, Item};

    pub const KEY_PLACEHOLDER: &[u8] = b"%1$s";
    pub const GET_BANNER: &str = "Achievement get!";

    /// `achievements.Id`, declaration order preserved (it is the stat id).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(u8)]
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

    /// `achievements.Def`: only the fields the toast reads.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Def {
        pub title: &'static str,
        pub description: &'static str,
        pub icon: WorldId,
    }

    const TABLE: [Def; 16] = [
        Def {
            title: "Taking Inventory",
            description: "Press '%1$s' to open your inventory.",
            icon: WorldId::Item(Item::Book),
        },
        Def {
            title: "Getting Wood",
            description: "Attack a tree until a block of wood pops out",
            icon: WorldId::Block(Block::Log),
        },
        Def {
            title: "Benchmarking",
            description: "Craft a workbench with four blocks of planks",
            icon: WorldId::Block(Block::Workbench),
        },
        Def {
            title: "Time to Mine!",
            description: "Use planks and sticks to make a pickaxe",
            icon: WorldId::Item(Item::PickaxeWood),
        },
        Def {
            title: "Hot Topic",
            description: "Construct a furnace out of eight stone blocks",
            icon: WorldId::Block(Block::BurningFurnace),
        },
        Def {
            title: "Acquire Hardware",
            description: "Smelt an iron ingot",
            icon: WorldId::Item(Item::IngotIron),
        },
        Def {
            title: "Time to Farm!",
            description: "Use planks and sticks to make a hoe",
            icon: WorldId::Item(Item::HoeWood),
        },
        Def {
            title: "Bake Bread",
            description: "Turn wheat into bread",
            icon: WorldId::Item(Item::Bread),
        },
        Def {
            title: "The Lie",
            description: "Wheat, sugar, milk and eggs!",
            icon: WorldId::Item(Item::Cake),
        },
        Def {
            title: "Getting an Upgrade",
            description: "Construct a better pickaxe",
            icon: WorldId::Item(Item::PickaxeStone),
        },
        Def {
            title: "Delicious Fish",
            description: "Catch and cook fish!",
            icon: WorldId::Item(Item::FishCooked),
        },
        Def {
            title: "On A Rail",
            description: "Travel by minecart at least 1 km from where you started ",
            icon: WorldId::Block(Block::Rail),
        },
        Def {
            title: "Time to Strike!",
            description: "Use planks and sticks to make a sword",
            icon: WorldId::Item(Item::SwordWood),
        },
        Def {
            title: "Monster Hunter",
            description: "Attack and destroy a monster",
            icon: WorldId::Item(Item::Bone),
        },
        Def {
            title: "Cow Tipper",
            description: "Harvest some leather",
            icon: WorldId::Item(Item::Leather),
        },
        Def {
            title: "When Pigs Fly",
            description: "Fly a pig off a cliff",
            icon: WorldId::Item(Item::Saddle),
        },
    ];

    impl Id {
        pub fn def(self) -> Def {
            TABLE[self as usize]
        }
    }

    fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    /// `achievements.describe`: fill the `%1$s` placeholder with the inventory
    /// key, falling back to the raw description when there is no placeholder or
    /// the buffer is too small (`std.mem.print`'s `NoSpaceLeft`).
    pub fn describe<'a>(buffer: &'a mut [u8], id: Id, inventory_key: &[u8]) -> &'a [u8] {
        let raw = id.def().description.as_bytes();
        let Some(at) = find(raw, KEY_PLACEHOLDER) else {
            return raw;
        };
        let prefix = &raw[..at];
        let suffix = &raw[at + KEY_PLACEHOLDER.len()..];
        let total = prefix.len() + inventory_key.len() + suffix.len();
        if total > buffer.len() {
            return raw;
        }
        buffer[..prefix.len()].copy_from_slice(prefix);
        buffer[prefix.len()..prefix.len() + inventory_key.len()].copy_from_slice(inventory_key);
        buffer[prefix.len() + inventory_key.len()..total].copy_from_slice(suffix);
        &buffer[..total]
    }
}
