//! PORT-STUB: minimal stand-in for `src/game/achievements.zig`.
//!
//! The full achievement table is kept (the map bounds and home position are
//! computed from it) together with the text helpers the achievements screen
//! calls. The `world` ids are the shim's marker enums.

use crate::shims::world;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Id {
    OpenInventory = 0,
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

    pub fn def(self) -> Def {
        TABLE[self as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub key: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub column: i32,
    pub row: i32,
    pub icon: world::Id,
    pub parent: Option<Id>,
    pub special: bool,
}

pub const STAT_BASE: u32 = 5242880;

const TABLE: [Def; 16] = [
    Def {
        key: "openInventory",
        title: "Taking Inventory",
        description: "Press '%1$s' to open your inventory.",
        column: 0,
        row: 0,
        icon: world::Id::Item(world::Item::Book),
        parent: None,
        special: false,
    },
    Def {
        key: "mineWood",
        title: "Getting Wood",
        description: "Attack a tree until a block of wood pops out",
        column: 2,
        row: 1,
        icon: world::Id::Block(world::Block::Log),
        parent: Some(Id::OpenInventory),
        special: false,
    },
    Def {
        key: "buildWorkBench",
        title: "Benchmarking",
        description: "Craft a workbench with four blocks of planks",
        column: 4,
        row: -1,
        icon: world::Id::Block(world::Block::Workbench),
        parent: Some(Id::MineWood),
        special: false,
    },
    Def {
        key: "buildPickaxe",
        title: "Time to Mine!",
        description: "Use planks and sticks to make a pickaxe",
        column: 4,
        row: 2,
        icon: world::Id::Item(world::Item::PickaxeWood),
        parent: Some(Id::BuildWorkBench),
        special: false,
    },
    Def {
        key: "buildFurnace",
        title: "Hot Topic",
        description: "Construct a furnace out of eight stone blocks",
        column: 3,
        row: 4,
        icon: world::Id::Block(world::Block::BurningFurnace),
        parent: Some(Id::BuildPickaxe),
        special: false,
    },
    Def {
        key: "acquireIron",
        title: "Acquire Hardware",
        description: "Smelt an iron ingot",
        column: 1,
        row: 4,
        icon: world::Id::Item(world::Item::IngotIron),
        parent: Some(Id::BuildFurnace),
        special: false,
    },
    Def {
        key: "buildHoe",
        title: "Time to Farm!",
        description: "Use planks and sticks to make a hoe",
        column: 2,
        row: -3,
        icon: world::Id::Item(world::Item::HoeWood),
        parent: Some(Id::BuildWorkBench),
        special: false,
    },
    Def {
        key: "makeBread",
        title: "Bake Bread",
        description: "Turn wheat into bread",
        column: -1,
        row: -3,
        icon: world::Id::Item(world::Item::Bread),
        parent: Some(Id::BuildHoe),
        special: false,
    },
    Def {
        key: "bakeCake",
        title: "The Lie",
        description: "Wheat, sugar, milk and eggs!",
        column: 0,
        row: -5,
        icon: world::Id::Item(world::Item::Cake),
        parent: Some(Id::BuildHoe),
        special: false,
    },
    Def {
        key: "buildBetterPickaxe",
        title: "Getting an Upgrade",
        description: "Construct a better pickaxe",
        column: 6,
        row: 2,
        icon: world::Id::Item(world::Item::PickaxeStone),
        parent: Some(Id::BuildPickaxe),
        special: false,
    },
    Def {
        key: "cookFish",
        title: "Delicious Fish",
        description: "Catch and cook fish!",
        column: 2,
        row: 6,
        icon: world::Id::Item(world::Item::FishCooked),
        parent: Some(Id::BuildFurnace),
        special: false,
    },
    Def {
        key: "onARail",
        title: "On A Rail",
        description: "Travel by minecart at least 1 km from where you started ",
        column: 2,
        row: 3,
        icon: world::Id::Block(world::Block::Rail),
        parent: Some(Id::AcquireIron),
        special: true,
    },
    Def {
        key: "buildSword",
        title: "Time to Strike!",
        description: "Use planks and sticks to make a sword",
        column: 6,
        row: -1,
        icon: world::Id::Item(world::Item::SwordWood),
        parent: Some(Id::BuildWorkBench),
        special: false,
    },
    Def {
        key: "killEnemy",
        title: "Monster Hunter",
        description: "Attack and destroy a monster",
        column: 8,
        row: -1,
        icon: world::Id::Item(world::Item::Bone),
        parent: Some(Id::BuildSword),
        special: false,
    },
    Def {
        key: "killCow",
        title: "Cow Tipper",
        description: "Harvest some leather",
        column: 7,
        row: -3,
        icon: world::Id::Item(world::Item::Leather),
        parent: Some(Id::BuildSword),
        special: false,
    },
    Def {
        key: "flyPig",
        title: "When Pigs Fly",
        description: "Fly a pig off a cliff",
        column: 8,
        row: -4,
        icon: world::Id::Item(world::Item::Saddle),
        parent: Some(Id::KillCow),
        special: true,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub min_column: i32,
    pub min_row: i32,
    pub max_column: i32,
    pub max_row: i32,
}

pub const BOUNDS: Bounds = {
    let mut found = Bounds {
        min_column: 0,
        min_row: 0,
        max_column: 0,
        max_row: 0,
    };
    let mut index = 0;
    while index < TABLE.len() {
        let entry = TABLE[index];
        if entry.column < found.min_column {
            found.min_column = entry.column;
        }
        if entry.row < found.min_row {
            found.min_row = entry.row;
        }
        if entry.column > found.max_column {
            found.max_column = entry.column;
        }
        if entry.row > found.max_row {
            found.max_row = entry.row;
        }
        index += 1;
    }
    found
};

pub const KEY_PLACEHOLDER: &str = "%1$s";
pub const GET_BANNER: &str = "Achievement get!";
pub const TAKEN_BANNER: &str = "Taken!";

pub fn describe<'a>(buffer: &'a mut [u8], id: Id, inventory_key: &[u8]) -> &'a [u8] {
    let raw = id.def().description.as_bytes();
    let Some(at) = find(raw, KEY_PLACEHOLDER.as_bytes()) else {
        return raw;
    };
    let parts: [&[u8]; 3] = [
        &raw[..at],
        inventory_key,
        &raw[at + KEY_PLACEHOLDER.len()..],
    ];
    let mut written = 0;
    for part in parts {
        if written + part.len() > buffer.len() {
            // `std.mem.print` fails with NoSpaceLeft; the original catches
            // that and falls back to the raw description.
            return raw;
        }
        buffer[written..written + part.len()].copy_from_slice(part);
        written += part.len();
    }
    &buffer[..written]
}

pub fn requires_text<'a>(buffer: &'a mut [u8], parent: Id) -> &'a [u8] {
    let formatted = format!("Requires '{}'", parent.def().title);
    let bytes = formatted.as_bytes();
    if bytes.len() > buffer.len() {
        return b"";
    }
    buffer[..bytes.len()].copy_from_slice(bytes);
    &buffer[..bytes.len()]
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
